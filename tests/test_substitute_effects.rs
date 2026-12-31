#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeItemInstruction, DamageInstruction,
    Instruction, RemoveVolatileStatusInstruction, StateInstructions,
};
use poke_engine::state::{
    LastUsedMove, PokemonBoostableStat, PokemonMoveIndex, PokemonType, SideReference, State,
};

use PokemonBoostableStat::{Attack, Defense, SpecialAttack, SpecialDefense, Speed};

const GEN4_OR_GEN5: bool = cfg!(any(feature = "gen4", feature = "gen5"));

fn battle(attack: Choices) -> State {
    let mut state = State::default();
    let attacker = state.side_one.get_active();
    attacker.ability = Abilities::NOGUARD;
    attacker.replace_move(PokemonMoveIndex::M0, attack);
    let defender = state.side_two.get_active();
    defender.hp = 400;
    defender.maxhp = 400;
    defender.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    state
}

fn substituted(attack: Choices, substitute_health: i16) -> State {
    let mut state = battle(attack);
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = substitute_health;
    state
}

fn branches(state: &mut State) -> Vec<StateInstructions> {
    let before = format!("{state:?}");
    let action = MoveChoice::Move(PokemonMoveIndex::M0);

    let branches = generate_instructions_from_move_pair(state, &action, &action, false);

    assert_eq!(format!("{state:?}"), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
    branches
}

fn turn(state: &mut State) -> Vec<Instruction> {
    let mut branches = branches(state);

    assert_eq!(branches.len(), 1, "{branches:?}");
    let branch = branches.remove(0);
    assert_eq!(branch.percentage, 100.0);
    branch.instruction_list
}

fn boost(stat: PokemonBoostableStat, amount: i8) -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref: SideReference::SideTwo,
        stat,
        amount,
    })
}

fn volatile(volatile_status: PokemonVolatileStatus) -> Instruction {
    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref: SideReference::SideTwo,
        volatile_status,
    })
}

fn breaks_substitute(damage_amount: i16) -> [Instruction; 2] {
    [
        Instruction::DamageSubstitute(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount,
        }),
        Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
            side_ref: SideReference::SideTwo,
            volatile_status: PokemonVolatileStatus::SUBSTITUTE,
        }),
    ]
}

#[test]
fn weakness_policy_raises_a_holder_of_a_drop_blocking_ability() {
    for ability in [
        Abilities::CLEARBODY,
        Abilities::WHITESMOKE,
        Abilities::FULLMETALBODY,
        Abilities::HYPERCUTTER,
    ] {
        let mut state = battle(Choices::EARTHQUAKE);
        let defender = state.side_two.get_active();
        defender.types.0 = PokemonType::STEEL;
        defender.ability = ability;
        defender.item = Items::WEAKNESSPOLICY;

        let instructions = turn(&mut state);

        assert!(
            matches!(instructions[0], Instruction::Damage(_)),
            "{:?}",
            ability
        );
        assert_eq!(
            instructions[1..],
            [
                boost(Attack, 2),
                boost(SpecialAttack, 2),
                Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideTwo,
                    current_item: Items::WEAKNESSPOLICY,
                    new_item: Items::NONE,
                }),
            ],
            "{ability:?}"
        );
    }
}

#[test]
fn raising_moves_reach_a_holder_of_clear_body_or_clear_amulet() {
    let confusion = volatile(PokemonVolatileStatus::CONFUSION);
    let cases = [
        (Choices::SWAGGER, vec![confusion.clone(), boost(Attack, 2)]),
        (Choices::FLATTER, vec![confusion, boost(SpecialAttack, 1)]),
        (
            Choices::DECORATE,
            vec![boost(Attack, 2), boost(SpecialAttack, 2)],
        ),
    ];
    for (ability, item) in [
        (Abilities::CLEARBODY, Items::NONE),
        (Abilities::NONE, Items::CLEARAMULET),
    ] {
        for (attack, expected) in &cases {
            let mut state = battle(*attack);
            let defender = state.side_two.get_active();
            defender.ability = ability;
            defender.item = item;

            assert_eq!(
                &turn(&mut state),
                expected,
                "{attack:?} {ability:?} {item:?}"
            );
        }
    }
}

#[test]
fn raising_moves_fail_against_a_substitute() {
    for attack in [
        Choices::SWAGGER,
        Choices::FLATTER,
        Choices::DECORATE,
        Choices::SPICYEXTRACT,
    ] {
        let mut state = substituted(attack, 100);

        assert_eq!(turn(&mut state), [], "{attack:?}");
    }
}

#[test]
fn drops_from_the_opponent_stay_blocked() {
    for (attack, ability, item) in [
        (Choices::CHARM, Abilities::CLEARBODY, Items::NONE),
        (Choices::CHARM, Abilities::WHITESMOKE, Items::NONE),
        (Choices::CHARM, Abilities::FULLMETALBODY, Items::NONE),
        (Choices::CHARM, Abilities::HYPERCUTTER, Items::NONE),
        (Choices::CHARM, Abilities::NONE, Items::CLEARAMULET),
    ] {
        let mut state = battle(attack);
        let defender = state.side_two.get_active();
        defender.ability = ability;
        defender.item = item;

        assert_eq!(turn(&mut state), [], "{ability:?} {item:?}");
    }
    assert_eq!(turn(&mut substituted(Choices::CHARM, 100)), []);
}

#[test]
fn a_contrary_holder_of_clear_amulet_is_not_lowered_by_a_raising_move() {
    let mut state = battle(Choices::SWAGGER);
    let defender = state.side_two.get_active();
    defender.ability = Abilities::CONTRARY;
    defender.item = Items::CLEARAMULET;

    assert_eq!(
        turn(&mut state),
        [volatile(PokemonVolatileStatus::CONFUSION)]
    );
}

#[test]
fn hit_triggered_abilities_raise_a_holder_of_clear_amulet() {
    for (attack, ability, stat) in [
        (Choices::BITE, Abilities::JUSTIFIED, Attack),
        (Choices::TACKLE, Abilities::STAMINA, Defense),
        (Choices::THUNDERBOLT, Abilities::MOTORDRIVE, Speed),
    ] {
        let mut state = battle(attack);
        let defender = state.side_two.get_active();
        defender.ability = ability;
        defender.item = Items::CLEARAMULET;

        let instructions = turn(&mut state);

        assert_eq!(instructions.last(), Some(&boost(stat, 1)), "{ability:?}");
    }
}

#[test]
fn absorbing_abilities_raise_their_holder_behind_a_substitute() {
    let mut cases = vec![
        (Choices::THUNDERBOLT, Abilities::MOTORDRIVE, Speed, 1),
        (Choices::THUNDERWAVE, Abilities::MOTORDRIVE, Speed, 1),
        (Choices::VINEWHIP, Abilities::SAPSIPPER, Attack, 1),
        (Choices::STRENGTHSAP, Abilities::SAPSIPPER, Attack, 1),
        (Choices::SPICYEXTRACT, Abilities::SAPSIPPER, Attack, 1),
        (Choices::EMBER, Abilities::WELLBAKEDBODY, Defense, 2),
        (Choices::GUST, Abilities::WINDRIDER, Attack, 1),
    ];
    if !cfg!(feature = "gen4") {
        cases.extend([
            (Choices::WATERGUN, Abilities::STORMDRAIN, SpecialAttack, 1),
            (
                Choices::THUNDERBOLT,
                Abilities::LIGHTNINGROD,
                SpecialAttack,
                1,
            ),
        ]);
    }
    for (attack, ability, stat, amount) in cases {
        let mut state = substituted(attack, 100);
        state.side_two.get_active().ability = ability;

        assert_eq!(
            turn(&mut state),
            [boost(stat, amount)],
            "{attack:?} {ability:?}"
        );
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn absorbing_abilities_raise_a_holder_of_clear_amulet() {
    let mut state = battle(Choices::WATERGUN);
    let defender = state.side_two.get_active();
    defender.ability = Abilities::STORMDRAIN;
    defender.item = Items::CLEARAMULET;

    assert_eq!(turn(&mut state), [boost(SpecialAttack, 1)]);
}

const ATTACKS_WITH_A_VOLATILE: [Choices; 14] = [
    Choices::BIND,
    Choices::CLAMP,
    Choices::FIRESPIN,
    Choices::INFESTATION,
    Choices::MAGMASTORM,
    Choices::SANDTOMB,
    Choices::SNAPTRAP,
    Choices::THUNDERCAGE,
    Choices::WHIRLPOOL,
    Choices::WRAP,
    Choices::SMACKDOWN,
    Choices::THOUSANDARROWS,
    Choices::SALTCURE,
    Choices::THROATCHOP,
];

#[test]
fn an_attack_that_breaks_a_substitute_applies_no_volatile() {
    for attack in ATTACKS_WITH_A_VOLATILE {
        let mut state = substituted(attack, 1);

        assert_eq!(turn(&mut state), breaks_substitute(1), "{attack:?}");
    }
}

#[test]
fn an_attack_stopped_by_a_substitute_applies_no_volatile() {
    for attack in ATTACKS_WITH_A_VOLATILE {
        let mut state = substituted(attack, 1000);

        let instructions = turn(&mut state);

        assert!(
            matches!(instructions[..], [Instruction::DamageSubstitute(_)]),
            "{:?} {:?}",
            attack,
            instructions
        );
    }
}

const STATUS_MOVES_WITH_A_VOLATILE: [(Choices, PokemonVolatileStatus); 9] = [
    (Choices::TARSHOT, PokemonVolatileStatus::TARSHOT),
    (Choices::TELEKINESIS, PokemonVolatileStatus::TELEKINESIS),
    (Choices::EMBARGO, PokemonVolatileStatus::EMBARGO),
    (Choices::HEALBLOCK, PokemonVolatileStatus::HEALBLOCK),
    (Choices::OCTOLOCK, PokemonVolatileStatus::OCTOLOCK),
    (Choices::GASTROACID, PokemonVolatileStatus::GASTROACID),
    (Choices::NIGHTMARE, PokemonVolatileStatus::NIGHTMARE),
    (Choices::ELECTRIFY, PokemonVolatileStatus::ELECTRIFY),
    (Choices::SPOTLIGHT, PokemonVolatileStatus::SPOTLIGHT),
];

#[test]
fn status_moves_apply_no_volatile_behind_a_substitute() {
    for (attack, volatile_status) in STATUS_MOVES_WITH_A_VOLATILE {
        let reaches = turn(&mut battle(attack));
        let stopped = turn(&mut substituted(attack, 100));

        assert!(reaches.contains(&volatile(volatile_status)), "{:?}", attack);
        assert_eq!(stopped, [], "{attack:?}");
    }
}

#[test]
fn strength_sap_fails_against_a_substitute() {
    let mut state = substituted(Choices::STRENGTHSAP, 100);
    state.side_one.get_active().hp = 40;

    assert_eq!(turn(&mut state), []);
}

#[test]
fn moves_that_bypass_substitute_still_apply_their_volatile() {
    for (attack, volatile_status) in [
        (Choices::ATTRACT, PokemonVolatileStatus::ATTRACT),
        (Choices::TAUNT, PokemonVolatileStatus::TAUNT),
        (Choices::TORMENT, PokemonVolatileStatus::TORMENT),
        (Choices::ENCORE, PokemonVolatileStatus::ENCORE),
        (Choices::DISABLE, PokemonVolatileStatus::DISABLE),
        (Choices::PSYCHICNOISE, PokemonVolatileStatus::HEALBLOCK),
    ] {
        let mut state = substituted(attack, 100);
        state.side_two.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M0);

        let branches = branches(&mut state);

        assert!(
            branches
                .iter()
                .all(|branch| branch.instruction_list.contains(&volatile(volatile_status))),
            "{:?} {:?}",
            attack,
            branches
        );
    }
}

#[test]
fn effects_on_the_user_survive_a_substitute() {
    let locked = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref: SideReference::SideOne,
        volatile_status: PokemonVolatileStatus::LOCKEDMOVE,
    });
    let raised = Instruction::Boost(BoostInstruction {
        side_ref: SideReference::SideOne,
        stat: Attack,
        amount: 1,
    });
    for (attack, effect) in [(Choices::OUTRAGE, locked), (Choices::POWERUPPUNCH, raised)] {
        let mut state = substituted(attack, 1000);

        let instructions = turn(&mut state);

        assert!(
            instructions
                .iter()
                .any(|instruction| matches!(instruction, Instruction::DamageSubstitute(_))),
            "{:?} {:?}",
            attack,
            instructions
        );
        assert!(
            instructions.contains(&effect),
            "{:?} {:?}",
            attack,
            instructions
        );
    }
}

#[test]
fn hit_triggered_items_raise_a_holder_of_clear_body() {
    for (attack, item, stat) in [
        (Choices::WATERGUN, Items::ABSORBBULB, SpecialAttack),
        (Choices::THUNDERBOLT, Items::CELLBATTERY, Attack),
    ] {
        let mut state = battle(attack);
        let defender = state.side_two.get_active();
        defender.ability = Abilities::CLEARBODY;
        defender.item = item;

        let branches = branches(&mut state);

        assert!(
            branches
                .iter()
                .all(|branch| branch.instruction_list.contains(&boost(stat, 1))),
            "{:?} {:?}",
            item,
            branches
        );
    }
}

#[test]
fn moves_without_damage_trigger_no_hit_reaction_behind_a_substitute() {
    for (attack, ability, item) in [
        (Choices::WILLOWISP, Abilities::STEAMENGINE, Items::NONE),
        (Choices::WILLOWISP, Abilities::THERMALEXCHANGE, Items::NONE),
        (Choices::SOAK, Abilities::WATERCOMPACTION, Items::NONE),
        (Choices::TAUNT, Abilities::JUSTIFIED, Items::NONE),
        (Choices::TAUNT, Abilities::RATTLED, Items::NONE),
        (Choices::THUNDERWAVE, Abilities::NONE, Items::CELLBATTERY),
        (Choices::SOAK, Abilities::NONE, Items::ABSORBBULB),
    ] {
        let mut state = substituted(attack, 100);
        let defender = state.side_two.get_active();
        defender.ability = ability;
        defender.item = item;

        let branches = branches(&mut state);

        assert!(
            branches
                .iter()
                .all(
                    |branch| branch.instruction_list.iter().all(|instruction| !matches!(
                        instruction,
                        Instruction::Boost(_) | Instruction::ChangeItem(_)
                    ))
                ),
            "{:?} {:?} {:?} {:?}",
            attack,
            ability,
            item,
            branches
        );
    }
}

#[test]
fn an_absorbed_move_consumes_no_item_behind_a_substitute() {
    let mut state = substituted(Choices::WATERGUN, 100);
    let defender = state.side_two.get_active();
    defender.ability = Abilities::STORMDRAIN;
    defender.item = Items::ABSORBBULB;

    let instructions = turn(&mut state);

    assert!(
        instructions
            .iter()
            .all(|instruction| !matches!(instruction, Instruction::ChangeItem(_))),
        "{:?}",
        instructions
    );
}

#[test]
fn infiltrator_passes_a_substitute_from_gen6() {
    let mut state = substituted(Choices::GASTROACID, 100);
    state.side_one.get_active().ability = Abilities::INFILTRATOR;

    let expected = if GEN4_OR_GEN5 {
        vec![]
    } else {
        vec![volatile(PokemonVolatileStatus::GASTROACID)]
    };
    assert_eq!(turn(&mut state), expected);
}

#[test]
fn clear_smog_keeps_the_boosts_of_a_substituted_target() {
    for substitute_health in [1000, 1] {
        let mut state = substituted(Choices::CLEARSMOG, substitute_health);
        state.side_two.defense_boost = 2;
        state.side_two.special_defense_boost = 1;

        let instructions = turn(&mut state);

        assert!(
            instructions
                .iter()
                .all(|instruction| !matches!(instruction, Instruction::Boost(_))),
            "{:?}",
            instructions
        );
    }
}

#[test]
fn clear_smog_resets_the_boosts_it_reaches() {
    let mut cases = vec![(battle(Choices::CLEARSMOG), Abilities::NOGUARD)];
    if !GEN4_OR_GEN5 {
        cases.push((substituted(Choices::CLEARSMOG, 100), Abilities::INFILTRATOR));
    }
    for (mut state, ability) in cases {
        state.side_one.get_active().ability = ability;
        state.side_two.defense_boost = 2;
        state.side_two.special_defense_boost = 1;

        let instructions = turn(&mut state);

        assert_eq!(
            instructions[1..],
            [boost(Defense, -2), boost(SpecialDefense, -1)],
            "{ability:?}"
        );
    }
}

fn dragon_claw(hits_the_substitute: bool) -> Instruction {
    let damage = DamageInstruction {
        side_ref: SideReference::SideTwo,
        damage_amount: 63,
    };
    if hits_the_substitute {
        Instruction::DamageSubstitute(damage)
    } else {
        Instruction::Damage(damage)
    }
}

#[test]
fn champions_stalwart_attacks_pass_a_substitute() {
    let mut state = substituted(Choices::DRAGONCLAW, 75);
    state.side_one.get_active().ability = Abilities::STALWART;

    assert_eq!(
        turn(&mut state),
        [dragon_claw(!cfg!(feature = "champions"))]
    );
}

#[test]
fn a_substitute_takes_the_attacks_without_stalwart() {
    let mut state = substituted(Choices::DRAGONCLAW, 75);

    assert_eq!(turn(&mut state), [dragon_claw(true)]);
}

#[test]
fn champions_stalwart_status_moves_pass_a_substitute() {
    for (attack, effect) in [
        (
            Choices::GASTROACID,
            volatile(PokemonVolatileStatus::GASTROACID),
        ),
        (Choices::DECORATE, boost(Attack, 2)),
    ] {
        let mut state = substituted(attack, 100);
        state.side_one.get_active().ability = Abilities::STALWART;

        let instructions = turn(&mut state);

        assert_eq!(
            instructions.contains(&effect),
            cfg!(feature = "champions"),
            "{attack:?} {instructions:?}"
        );
    }
}

#[test]
fn a_foe_neutralizing_gas_stops_champions_stalwart() {
    let mut state = substituted(Choices::DRAGONCLAW, 75);
    state.side_one.get_active().ability = Abilities::STALWART;
    state.side_two.get_active().ability = Abilities::NEUTRALIZINGGAS;

    assert_eq!(turn(&mut state), [dragon_claw(true)]);
}
