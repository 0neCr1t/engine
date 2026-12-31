#![cfg(any(feature = "gen1", feature = "gen2", feature = "gen3"))]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
#[cfg(feature = "gen2")]
use poke_engine::engine::items::Items;
use poke_engine::engine::state::MoveChoice;
#[cfg(any(feature = "gen1", feature = "gen2"))]
use poke_engine::engine::state::PokemonVolatileStatus;
#[cfg(feature = "gen2")]
use poke_engine::instruction::ApplyVolatileStatusInstruction;
use poke_engine::instruction::{
    BoostInstruction, DamageInstruction, Instruction, StateInstructions,
};
#[cfg(any(feature = "gen1", feature = "gen2"))]
use poke_engine::pokemon::PokemonName;
#[cfg(any(feature = "gen1", feature = "gen2"))]
use poke_engine::state::PokemonType;
use poke_engine::state::{PokemonBoostableStat, PokemonMoveIndex, SideReference, State};

fn turn(state: &mut State, move_id: Choices, branch_on_damage: bool) -> Vec<StateInstructions> {
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_id);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    let before = format!("{state:?}");
    let branches = generate_instructions_from_move_pair(
        state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        branch_on_damage,
    );
    assert_eq!(format!("{state:?}"), before);
    assert!((branches.iter().map(|branch| branch.percentage).sum::<f32>() - 100.0).abs() < 0.0001);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
    branches
}

fn damage_to_foe(branch: &StateInstructions) -> Option<i16> {
    branch
        .instruction_list
        .iter()
        .find_map(|instruction| match instruction {
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount,
            }) => Some(*damage_amount),
            _ => None,
        })
}

fn boost(side_ref: SideReference, stat: PokemonBoostableStat, amount: i8) -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref,
        stat,
        amount,
    })
}

#[test]
fn tackle_accuracy_and_evasion_stages() {
    let mut state = State::default();
    #[cfg(feature = "gen1")]
    let expected = [159.0 / 256.0, 60.0 / 256.0, 104.0 / 256.0, 15.0 / 256.0];
    #[cfg(feature = "gen2")]
    let expected = [181.0 / 256.0, 79.0 / 256.0, 136.0 / 256.0, 26.0 / 256.0];
    #[cfg(feature = "gen3")]
    let expected = [0.72, 0.32, 0.54, 0.11];
    let cases = [
        (0, 0, 0.95),
        (-1, 0, expected[0]),
        (0, 1, expected[0]),
        (-6, 0, expected[1]),
        (0, 6, expected[1]),
        (-1, 1, expected[2]),
        (-6, 6, expected[3]),
    ];
    for (accuracy, evasion, expected_hit) in cases {
        state.side_one.accuracy_boost = accuracy;
        state.side_two.evasion_boost = evasion;
        let branches = turn(&mut state, Choices::TACKLE, false);
        let hit: f32 = branches
            .iter()
            .filter(|branch| damage_to_foe(branch).is_some())
            .map(|branch| branch.percentage)
            .sum();
        assert!(
            (hit - expected_hit * 100.0).abs() < 0.0001,
            "{}/{}: {:?}",
            accuracy,
            evasion,
            branches
        );
    }

    state.side_one.accuracy_boost = 0;
    state.side_two.evasion_boost = 0;
    let swift = turn(&mut state, Choices::SWIFT, false);
    state.side_one.accuracy_boost = -6;
    state.side_two.evasion_boost = 6;
    assert_eq!(turn(&mut state, Choices::SWIFT, false), swift);
}

#[test]
fn evasion_moves_emit_reversible_boosts() {
    for move_id in [Choices::DOUBLETEAM, Choices::MINIMIZE] {
        let mut state = State::default();
        state.side_one.accuracy_boost = -6;
        let branches = turn(&mut state, move_id, false);
        assert_eq!(branches.len(), 1);
        assert_eq!(branches[0].percentage, 100.0);
        assert!(branches[0].instruction_list.contains(&boost(
            SideReference::SideOne,
            PokemonBoostableStat::Evasion,
            1
        )));
    }

    #[cfg(any(feature = "gen2", feature = "gen3"))]
    {
        let branches = turn(&mut State::default(), Choices::SWEETSCENT, false);
        assert_eq!(
            branches[0].instruction_list,
            [boost(
                SideReference::SideTwo,
                PokemonBoostableStat::Evasion,
                -1
            )]
        );
    }
}

#[cfg(any(feature = "gen1", feature = "gen2"))]
#[test]
fn boosted_stats_cover_every_stage_and_value_through_999() {
    let mut state = State::default();
    for stage in -6..=6 {
        state.side_one.defense_boost = stage;
        for stat in 1..=999 {
            state.side_one.get_active().defense = stat;
            let boosted = state
                .side_one
                .calculate_boosted_stat(PokemonBoostableStat::Defense);
            assert!((1..=999).contains(&boosted));
        }
    }
    state.side_one.get_active().defense = 558;
    state.side_one.defense_boost = -1;
    assert_eq!(
        state
            .side_one
            .calculate_boosted_stat(PokemonBoostableStat::Defense),
        368
    );
}

#[cfg(any(feature = "gen1", feature = "gen2"))]
#[test]
fn swords_dance_at_the_stat_cap_follows_the_generation() {
    let mut state = State::default();
    state.side_one.get_active().attack = 358;
    state.side_one.attack_boost = 4;
    let branches = turn(&mut state, Choices::SWORDSDANCE, false);
    #[cfg(feature = "gen1")]
    assert_eq!(
        branches[0].instruction_list,
        [boost(
            SideReference::SideOne,
            PokemonBoostableStat::Attack,
            1
        )]
    );
    #[cfg(feature = "gen2")]
    assert!(branches[0].instruction_list.is_empty());
}

#[cfg(feature = "gen1")]
#[test]
fn gen1_special_cap_and_reflect_rollover() {
    let mut state = State::default();
    let attacker = state.side_one.get_active();
    attacker.id = PokemonName::ALAKAZAM;
    attacker.level = 100;
    attacker.types = (PokemonType::PSYCHIC, PokemonType::TYPELESS);
    attacker.special_attack = 368;
    let defender = state.side_two.get_active();
    defender.hp = 703;
    defender.maxhp = 703;
    defender.special_attack = 308;
    state.side_one.special_attack_boost = 6;
    let branches = turn(&mut state, Choices::PSYCHIC, false);
    assert_eq!(damage_to_foe(&branches[0]), Some(341));
    assert_eq!(
        state
            .side_one
            .calculate_boosted_stat(PokemonBoostableStat::SpecialAttack),
        999
    );

    let attacker = state.side_one.get_active();
    attacker.id = PokemonName::TAUROS;
    attacker.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
    attacker.attack = 298;
    state.side_two.get_active().defense = 916;
    let plain = turn(&mut state, Choices::TACKLE, false);
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::REFLECT);
    let screened = turn(&mut state, Choices::TACKLE, false);
    assert_eq!(plain.iter().find_map(damage_to_foe), Some(14));
    assert_eq!(screened.iter().find_map(damage_to_foe), Some(16));
}

#[cfg(feature = "gen2")]
#[test]
fn gen2_shuckle_defense_drop_and_snorlax_attack_cap() {
    let mut state = State::default();
    let attacker = state.side_one.get_active();
    attacker.id = PokemonName::SNORLAX;
    attacker.level = 100;
    attacker.attack = 318;
    let defender = state.side_two.get_active();
    defender.id = PokemonName::SHUCKLE;
    defender.types = (PokemonType::BUG, PokemonType::ROCK);
    defender.defense = 558;
    let plain = turn(&mut state, Choices::TACKLE, false);
    state.side_two.defense_boost = -1;
    let lowered = turn(&mut state, Choices::TACKLE, false);
    assert_eq!(plain.iter().find_map(damage_to_foe), Some(12));
    assert_eq!(lowered.iter().find_map(damage_to_foe), Some(18));

    state.side_two.get_active().hp = 999;
    state.side_one.attack_boost = 5;
    let five = turn(&mut state, Choices::TACKLE, false);
    state.side_one.attack_boost = 6;
    assert_eq!(turn(&mut state, Choices::TACKLE, false), five);
}

#[cfg(feature = "gen2")]
#[test]
fn gen2_thick_club_rollover_and_belly_drum_reaching_the_stat_cap() {
    let mut state = State::default();
    let attacker = state.side_one.get_active();
    attacker.id = PokemonName::MAROWAK;
    attacker.types = (PokemonType::GROUND, PokemonType::TYPELESS);
    attacker.item = Items::THICKCLUB;
    attacker.level = 100;
    attacker.attack = 258;
    let defender = state.side_two.get_active();
    defender.id = PokemonName::SHUCKLE;
    defender.types = (PokemonType::BUG, PokemonType::ROCK);
    defender.defense = 558;
    state.side_one.attack_boost = 2;
    state.side_two.defense_boost = 2;
    let branches = turn(&mut state, Choices::EARTHQUAKE, false);
    assert_eq!(branches.iter().find_map(damage_to_foe), Some(3));
    state.side_one.attack_boost = 0;
    let branches = turn(&mut state, Choices::BELLYDRUM, false);
    assert_eq!(
        branches[0].instruction_list[1],
        boost(SideReference::SideOne, PokemonBoostableStat::Attack, 3)
    );

    let mut state = State::default();
    state.side_one.get_active().attack = 358;
    let branches = turn(&mut state, Choices::BELLYDRUM, false);
    assert_eq!(
        branches[0].instruction_list[1],
        boost(SideReference::SideOne, PokemonBoostableStat::Attack, 5)
    );
}

#[cfg(feature = "gen2")]
#[test]
fn gen2_curse_still_raises_defense_when_attack_is_capped() {
    let mut state = State::default();
    state.side_one.get_active().attack = 400;
    state.side_one.attack_boost = 5;
    let branches = turn(&mut state, Choices::CURSE, false);
    assert_eq!(
        branches[0].instruction_list,
        [
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::CURSE,
            }),
            boost(SideReference::SideOne, PokemonBoostableStat::Defense, 1),
            boost(SideReference::SideOne, PokemonBoostableStat::Speed, -1),
        ]
    );
}

#[cfg(feature = "gen2")]
#[test]
fn gen2_critical_hit_stages_for_all_high_crit_moves_and_focus_energy() {
    let mut state = State::default();
    state.side_two.get_active().hp = 999;
    for move_id in [
        Choices::AEROBLAST,
        Choices::CRABHAMMER,
        Choices::CROSSCHOP,
        Choices::KARATECHOP,
        Choices::RAZORLEAF,
        Choices::RAZORWIND,
        Choices::SLASH,
        Choices::POUND,
    ] {
        for focus in [false, true] {
            if focus {
                state
                    .side_one
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::FOCUSENERGY);
            } else {
                state
                    .side_one
                    .volatile_statuses
                    .remove(&PokemonVolatileStatus::FOCUSENERGY);
            }
            if move_id == Choices::RAZORWIND {
                state
                    .side_one
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::RAZORWIND);
            }
            let branches = turn(&mut state, move_id, true);
            let hits: Vec<_> = branches
                .iter()
                .filter_map(|branch| {
                    damage_to_foe(branch).map(|damage| (damage, branch.percentage))
                })
                .collect();
            assert_eq!(hits.len(), 2, "{move_id:?}: {branches:?}");
            assert!(hits[1].0 > hits[0].0);
            let expected = match (move_id == Choices::POUND, focus) {
                (true, false) => 17.0 / 256.0,
                (true, true) => 32.0 / 256.0,
                (false, false) => 64.0 / 256.0,
                (false, true) => 85.0 / 256.0,
            };
            assert!(
                (hits[1].1 / (hits[0].1 + hits[1].1) - expected).abs() < 0.000001,
                "{:?}/{}: {:?}",
                move_id,
                focus,
                branches
            );
        }
    }
}
