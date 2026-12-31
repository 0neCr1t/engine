#![cfg(feature = "doubles")]

use poke_engine::choices::{Choices, MOVES};
use poke_engine::decision::{generate_instructions_from_side_actions, get_all_side_options};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::damage_calc::{calculate_damage, DamageRolls};
use poke_engine::engine::doubles::ally::generate_instructions_against_ally;
use poke_engine::engine::doubles::preview::generate_instructions_for_vgc_team_preview;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, SlotChoice, SlotTarget, Weather};
use poke_engine::instruction::{
    ChangeStatusInstruction, DamageInstruction, DecrementPPInstruction, DisableMoveInstruction,
    Instruction, StateInstructions,
};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    ActiveSlot, BattlePosition, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex,
    PokemonStatus, PokemonType, SideReference, State,
};

fn doubles_state() -> State {
    let mut state = State::default();
    for side in [&mut state.side_one, &mut state.side_two] {
        side.slot_b = Some(ActiveSlot {
            active_index: PokemonIndex::P1,
            ..Default::default()
        });
        for pkmn in side.pokemon.pkmn.iter_mut() {
            pkmn.speed = 50;
        }
    }
    state
}

fn assert_branches(state: &mut State, branches: &[StateInstructions]) {
    let total: f32 = branches.iter().map(|b| b.percentage).sum();
    assert!((total - 100.0).abs() < 1e-3, "branches sum to {}", total);
    let before = format!("{state:?}");
    for branch in branches {
        for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
            let swaps = branch
                .instruction_list
                .iter()
                .filter(|i| matches!(i, Instruction::SwapSlots(s) if *s == side_ref))
                .count();
            assert_eq!(0, swaps % 2, "non-canonical branch {:?}", branch);
        }
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before, format!("{state:?}"));
    }
}

fn preview(
    state: &mut State,
    s1: [PokemonIndex; 4],
    s2: [PokemonIndex; 4],
) -> Vec<StateInstructions> {
    let before = format!("{:?}", state);
    let branches = generate_instructions_for_vgc_team_preview(state, s1, s2);
    assert_eq!(before, format!("{:?}", state));
    assert_branches(state, &branches);
    branches
}

const PICK_ONE: [PokemonIndex; 4] = [
    PokemonIndex::P2,
    PokemonIndex::P4,
    PokemonIndex::P0,
    PokemonIndex::P5,
];
const PICK_TWO: [PokemonIndex; 4] = [
    PokemonIndex::P1,
    PokemonIndex::P3,
    PokemonIndex::P5,
    PokemonIndex::P0,
];

#[test]
fn test_vgc_preview_installs_leads_and_faints_unselected() {
    let mut state = doubles_state();
    state.team_preview = true;
    let branches = preview(&mut state, PICK_ONE, PICK_TWO);
    assert_eq!(1, branches.len());

    state.apply_instructions(&branches[0].instruction_list);
    assert!(!state.team_preview);
    for (side, pick) in [(&state.side_one, PICK_ONE), (&state.side_two, PICK_TWO)] {
        assert_eq!(Some(pick[0]), side.active_index_of(0));
        assert_eq!(Some(pick[1]), side.active_index_of(1));
        let mut bench = side.bench_indices();
        bench.sort_by_key(|i| *i as usize);
        let mut reserves = vec![pick[2], pick[3]];
        reserves.sort_by_key(|i| *i as usize);
        assert_eq!(reserves, bench);
        for index in [
            PokemonIndex::P0,
            PokemonIndex::P1,
            PokemonIndex::P2,
            PokemonIndex::P3,
            PokemonIndex::P4,
            PokemonIndex::P5,
        ] {
            assert_eq!(pick.contains(&index), side.pokemon[index].hp > 0);
        }
    }
}

#[test]
fn test_vgc_preview_entry_abilities_run_by_speed() {
    let mut state = doubles_state();
    state.team_preview = true;
    state.side_one.pokemon[PokemonIndex::P4].ability = Abilities::INTIMIDATE;
    state.side_one.pokemon[PokemonIndex::P4].speed = 80;
    state.side_one.pokemon[PokemonIndex::P2].ability = Abilities::DROUGHT;
    state.side_one.pokemon[PokemonIndex::P2].speed = 150;
    state.side_two.pokemon[PokemonIndex::P3].ability = Abilities::DRIZZLE;
    state.side_two.pokemon[PokemonIndex::P3].speed = 60;

    let branches = preview(&mut state, PICK_ONE, PICK_TWO);
    assert_eq!(1, branches.len());
    let effects: Vec<&Instruction> = branches[0]
        .instruction_list
        .iter()
        .filter(|i| matches!(i, Instruction::ChangeWeather(_) | Instruction::Boost(_)))
        .collect();
    assert_eq!(4, effects.len());
    let (sun, intimidate, rain) = if cfg!(feature = "gen4") {
        (0, 2..4, 1)
    } else {
        (0, 1..3, 3)
    };
    assert!(matches!(effects[sun], Instruction::ChangeWeather(w) if w.new_weather == Weather::SUN));
    for effect in &effects[intimidate] {
        assert!(matches!(effect, Instruction::Boost(b)
            if b.side_ref == SideReference::SideTwo
                && b.stat == PokemonBoostableStat::Attack && b.amount == -1));
    }
    assert!(
        matches!(effects[rain], Instruction::ChangeWeather(w) if w.new_weather == Weather::RAIN)
    );

    let before = format!("{state:?}");
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(Weather::RAIN, state.weather.weather_type);
    assert_eq!(-1, state.side_two.attack_boost);
    assert_eq!(-1, state.side_two.slot_b.as_ref().unwrap().attack_boost);
    state.reverse_instructions(&branches[0].instruction_list);
    assert_eq!(before, format!("{state:?}"));
}

#[test]
fn test_vgc_preview_speed_tie_branches_evenly() {
    let mut state = doubles_state();
    state.team_preview = true;
    state.side_one.pokemon[PokemonIndex::P2].ability = Abilities::DROUGHT;
    state.side_one.pokemon[PokemonIndex::P2].speed = 100;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::DRIZZLE;
    state.side_two.pokemon[PokemonIndex::P1].speed = 100;

    let branches = preview(&mut state, PICK_ONE, PICK_TWO);
    assert_eq!(2, branches.len());
    let mut final_weather = vec![];
    for branch in &branches {
        assert!((branch.percentage - 50.0).abs() < 1e-3);
        state.apply_instructions(&branch.instruction_list);
        final_weather.push(state.weather.weather_type);
        state.reverse_instructions(&branch.instruction_list);
    }
    assert!(final_weather.contains(&Weather::SUN) && final_weather.contains(&Weather::RAIN));
}

fn use_on_ally(
    state: &mut State,
    slot: usize,
    move_id: Choices,
    branch_on_damage: bool,
) -> Vec<StateInstructions> {
    let attacker = BattlePosition {
        side: SideReference::SideOne,
        slot,
    };
    let index = state.side_one.active_index_of(slot).unwrap();
    state.side_one.pokemon[index].replace_move(PokemonMoveIndex::M0, move_id);
    let mut choice = MOVES.get(&move_id).unwrap().clone();
    choice.move_index = PokemonMoveIndex::M0;
    let before = format!("{:?}", state);
    let branches =
        generate_instructions_against_ally(state, &attacker, &mut choice, branch_on_damage);
    assert_eq!(before, format!("{:?}", state));
    assert_branches(state, &branches);
    branches
}

fn expected_tackle_damage(state: &State) -> i16 {
    let mut singles = State::default();
    singles.side_one.pokemon[PokemonIndex::P0] = state.side_one.pokemon[PokemonIndex::P0].clone();
    singles.side_two.pokemon[PokemonIndex::P0] = state.side_one.pokemon[PokemonIndex::P1].clone();
    let choice = MOVES.get(&Choices::TACKLE).unwrap();
    let (max, _) =
        calculate_damage(&singles, &SideReference::SideOne, choice, DamageRolls::Max).unwrap();
    (max as f32 * 0.925) as i16
}

fn spend_ally_attack_pp() -> Instruction {
    Instruction::DecrementPP(DecrementPPInstruction {
        side_ref: SideReference::SideOne,
        move_index: PokemonMoveIndex::M0,
        amount: 1,
    })
}

#[test]
fn test_tackle_damages_only_the_ally() {
    let mut state = doubles_state();
    state.side_one.pokemon[PokemonIndex::P1].defense = 80;
    let damage = expected_tackle_damage(&state);
    let branches = use_on_ally(&mut state, 0, Choices::TACKLE, false);
    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                spend_ally_attack_pp(),
                Instruction::SwapSlots(SideReference::SideOne),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: damage,
                }),
                Instruction::SwapSlots(SideReference::SideOne),
            ],
        }],
        branches
    );

    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(100 - damage, state.side_one.pokemon[PokemonIndex::P1].hp);
    assert_eq!(100, state.side_one.pokemon[PokemonIndex::P0].hp);
    assert_eq!(100, state.side_two.pokemon[PokemonIndex::P0].hp);
    assert_eq!(100, state.side_two.pokemon[PokemonIndex::P1].hp);
    assert_eq!(PokemonIndex::P0, state.side_one.active_index);
}

#[test]
fn test_slot_one_attacker_hits_slot_zero_ally() {
    let mut state = doubles_state();
    let branches = use_on_ally(&mut state, 1, Choices::TACKLE, false);
    assert_eq!(1, branches.len());
    state.apply_instructions(&branches[0].instruction_list);
    assert!(state.side_one.pokemon[PokemonIndex::P0].hp < 100);
    assert_eq!(100, state.side_one.pokemon[PokemonIndex::P1].hp);
    assert_eq!(PokemonIndex::P0, state.side_one.active_index);
}

#[test]
fn test_ally_can_be_knocked_out() {
    let mut state = doubles_state();
    state.side_one.pokemon[PokemonIndex::P1].hp = 5;
    let branches = use_on_ally(&mut state, 0, Choices::TACKLE, true);
    assert_eq!(1, branches.len());
    assert!(branches[0]
        .instruction_list
        .contains(&Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideOne,
            damage_amount: 5,
        })));
    state.apply_instructions(&branches[0].instruction_list);
    assert!(!state.side_one.slot_alive(1));
}

#[test]
fn test_branch_on_damage_against_ally_splits_crits() {
    let mut state = doubles_state();
    let branches = use_on_ally(&mut state, 0, Choices::TACKLE, true);
    assert_eq!(2, branches.len());
}

#[test]
fn test_ground_move_has_no_effect_on_flying_ally() {
    let mut state = doubles_state();
    state.side_one.pokemon[PokemonIndex::P1].types = (PokemonType::FLYING, PokemonType::TYPELESS);
    let branches = use_on_ally(&mut state, 0, Choices::DRILLRUN, true);
    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![spend_ally_attack_pp()],
        }],
        branches
    );
}

#[test]
fn test_thunder_wave_paralyzes_the_ally() {
    let mut state = doubles_state();
    let branches = use_on_ally(&mut state, 0, Choices::THUNDERWAVE, false);
    let paralyze = Instruction::ChangeStatus(ChangeStatusInstruction {
        side_ref: SideReference::SideOne,
        pokemon_index: PokemonIndex::P1,
        old_status: PokemonStatus::NONE,
        new_status: PokemonStatus::PARALYZE,
    });
    let hit = branches
        .iter()
        .find(|b| b.instruction_list.contains(&paralyze))
        .unwrap();
    state.apply_instructions(&hit.instruction_list);
    assert_eq!(
        PokemonStatus::PARALYZE,
        state.side_one.pokemon[PokemonIndex::P1].status
    );
    assert_eq!(
        PokemonStatus::NONE,
        state.side_one.pokemon[PokemonIndex::P0].status
    );
}

#[test]
fn test_thunder_wave_fails_on_ground_ally() {
    let mut state = doubles_state();
    state.side_one.pokemon[PokemonIndex::P1].types = (PokemonType::GROUND, PokemonType::TYPELESS);
    let branches = use_on_ally(&mut state, 0, Choices::THUNDERWAVE, false);
    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![spend_ally_attack_pp()],
        }],
        branches
    );
}

#[test]
fn test_fainted_ally_makes_the_move_fail() {
    let mut state = doubles_state();
    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    let branches = use_on_ally(&mut state, 0, Choices::TACKLE, false);
    assert_eq!(vec![StateInstructions::default()], branches);
}

#[test]
fn test_actor_bookkeeping_stays_on_the_actor() {
    let mut state = doubles_state();
    state.side_one.pokemon[PokemonIndex::P1].item = Items::CHOICESCARF;
    state.side_one.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M1, Choices::SPLASH);
    state.side_one.pokemon[PokemonIndex::P1].moves[&PokemonMoveIndex::M0].pp = 5;
    let branches = use_on_ally(&mut state, 1, Choices::TACKLE, false);
    let list = &branches[0].instruction_list;
    assert_eq!(Instruction::SwapSlots(SideReference::SideOne), list[0]);
    assert!(
        list.contains(&Instruction::DisableMove(DisableMoveInstruction {
            side_ref: SideReference::SideOne,
            move_index: PokemonMoveIndex::M1,
        }))
    );
    assert!(
        list.contains(&Instruction::DecrementPP(DecrementPPInstruction {
            side_ref: SideReference::SideOne,
            move_index: PokemonMoveIndex::M0,
            amount: 1,
        }))
    );

    state.apply_instructions(list);
    let actor = &state.side_one.pokemon[PokemonIndex::P1];
    assert_eq!(4, actor.moves[&PokemonMoveIndex::M0].pp);
    assert!(actor.moves[&PokemonMoveIndex::M1].disabled);
    assert!(state.side_one.pokemon[PokemonIndex::P0].hp < 100);
}

#[test]
fn vgc_preview_unselected_do_not_boost_last_respects_or_supreme_overlord() {
    let mut state = doubles_state();
    let s1_species = [
        PokemonName::BASCULEGION,
        PokemonName::KINGAMBIT,
        PokemonName::SNORLAX,
        PokemonName::PIKACHU,
        PokemonName::GLACEON,
        PokemonName::SYLVEON,
    ];
    let s2_species = [
        PokemonName::HIPPOWDON,
        PokemonName::DONPHAN,
        PokemonName::CLEFABLE,
        PokemonName::AUDINO,
        PokemonName::AZUMARILL,
        PokemonName::ESPEON,
    ];
    for (i, &id) in s1_species.iter().enumerate() {
        let p = &mut state.side_one.pokemon.pkmn[i];
        p.id = id;
        p.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
        p.base_types = p.types;
        p.hp = 300;
        p.maxhp = 300;
        p.attack = 200;
        p.defense = 100;
        p.speed = 200 - i as i16 * 10;
        p.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    }
    for (i, &id) in s2_species.iter().enumerate() {
        let p = &mut state.side_two.pokemon.pkmn[i];
        p.id = id;
        p.types = (PokemonType::GROUND, PokemonType::TYPELESS);
        p.base_types = p.types;
        p.hp = 2000;
        p.maxhp = 2000;
        p.defense = 100;
        p.speed = 20 - i as i16;
        p.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    }
    state.side_one.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::LASTRESPECTS);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::SUPREMEOVERLORD;
    state.side_one.pokemon[PokemonIndex::P1].base_ability = Abilities::SUPREMEOVERLORD;
    state.side_one.pokemon[PokemonIndex::P1]
        .replace_move(PokemonMoveIndex::M0, Choices::KOWTOWCLEAVE);
    state.team_preview = true;

    let pick = [
        PokemonIndex::P0,
        PokemonIndex::P1,
        PokemonIndex::P2,
        PokemonIndex::P3,
    ];
    let before = format!("{state:?}");
    let branches = preview(&mut state, pick, pick);
    assert_eq!(branches.len(), 1);
    let list = &branches[0].instruction_list;
    for expected in [
        Instruction::TeamPreviewFaintIndex(
            SideReference::SideOne,
            PokemonIndex::P4,
            PokemonName::GLACEON,
            300,
        ),
        Instruction::TeamPreviewFaintIndex(
            SideReference::SideOne,
            PokemonIndex::P5,
            PokemonName::SYLVEON,
            300,
        ),
        Instruction::TeamPreviewFaintIndex(
            SideReference::SideTwo,
            PokemonIndex::P4,
            PokemonName::AZUMARILL,
            2000,
        ),
        Instruction::TeamPreviewFaintIndex(
            SideReference::SideTwo,
            PokemonIndex::P5,
            PokemonName::ESPEON,
            2000,
        ),
    ] {
        assert!(list.contains(&expected));
    }

    state.apply_instructions(list);
    assert!(!state.team_preview);
    assert_eq!(state.side_one.num_fainted_pkmn(), 0);
    assert_eq!(state.side_two.num_fainted_pkmn(), 0);
    assert_eq!(
        state.side_one.bench_indices(),
        vec![PokemonIndex::P2, PokemonIndex::P3]
    );
    assert_eq!(state.battle_is_over(), 0.0);
    assert!(!state.battle_has_ended());
    for unselected in [PokemonIndex::P4, PokemonIndex::P5] {
        assert_eq!(state.side_one.pokemon[unselected].id, PokemonName::NONE);
        assert_eq!(state.side_one.pokemon[unselected].hp, 0);
        assert_eq!(state.side_two.pokemon[unselected].id, PokemonName::NONE);
        assert_eq!(state.side_two.pokemon[unselected].hp, 0);
    }

    let reloaded = State::try_deserialize(&state.serialize()).unwrap();
    assert_eq!(reloaded.side_one.num_fainted_pkmn(), 0);
    let (s1_opts, _) = get_all_side_options(&state);
    assert!(s1_opts.iter().all(|a| {
        !matches!(
            a[0].choice,
            MoveChoice::Switch(PokemonIndex::P4 | PokemonIndex::P5)
        ) && !matches!(
            a[1].choice,
            MoveChoice::Switch(PokemonIndex::P4 | PokemonIndex::P5)
        )
    }));

    let s1_turn = [
        SlotChoice {
            choice: MoveChoice::Move(PokemonMoveIndex::M0),
            target: SlotTarget::Foe(0),
        },
        SlotChoice {
            choice: MoveChoice::Move(PokemonMoveIndex::M0),
            target: SlotTarget::Foe(1),
        },
    ];
    let s2_turn = [
        SlotChoice {
            choice: MoveChoice::Move(PokemonMoveIndex::M0),
            target: SlotTarget::None,
        },
        SlotChoice {
            choice: MoveChoice::Move(PokemonMoveIndex::M0),
            target: SlotTarget::None,
        },
    ];

    let turn_0 = generate_instructions_from_side_actions(&mut state, &s1_turn, &s2_turn, false);
    assert_eq!(turn_0.len(), 1);
    assert_branches(&mut state, &turn_0);
    let mut after_0 = state.clone();
    after_0.apply_instructions(&turn_0[0].instruction_list);
    assert_eq!(2000 - after_0.side_two.pokemon[PokemonIndex::P0].hp, 79);
    assert_eq!(2000 - after_0.side_two.pokemon[PokemonIndex::P1].hp, 133);

    let mut swapped = state.clone();
    swapped.side_one.swap_slots();
    let kowtow = MOVES.get(&Choices::KOWTOWCLEAVE).unwrap();
    assert_eq!(
        calculate_damage(&swapped, &SideReference::SideOne, kowtow, DamageRolls::Max)
            .map(|(d, _)| d),
        Some(144)
    );

    let ally_0 = [
        SlotChoice::NONE,
        SlotChoice {
            choice: MoveChoice::Move(PokemonMoveIndex::M0),
            target: SlotTarget::Own(0),
        },
    ];
    let ally_turn_0 = generate_instructions_from_side_actions(&mut state, &ally_0, &s2_turn, false);
    assert_eq!(ally_turn_0.len(), 1);
    assert_branches(&mut state, &ally_turn_0);
    let mut after_ally_0 = state.clone();
    after_ally_0.apply_instructions(&ally_turn_0[0].instruction_list);
    assert_eq!(
        300 - after_ally_0.side_one.pokemon[PokemonIndex::P0].hp,
        133
    );

    state.side_one.pokemon[PokemonIndex::P2].hp = 0;
    assert_eq!(state.side_one.num_fainted_pkmn(), 1);
    let mut swapped_1 = state.clone();
    swapped_1.side_one.swap_slots();
    assert_eq!(
        calculate_damage(
            &swapped_1,
            &SideReference::SideOne,
            kowtow,
            DamageRolls::Max
        )
        .map(|(d, _)| d),
        Some(159)
    );
    let turn_1 = generate_instructions_from_side_actions(&mut state, &s1_turn, &s2_turn, false);
    assert_eq!(turn_1.len(), 1);
    assert_branches(&mut state, &turn_1);
    let mut after_1 = state.clone();
    after_1.apply_instructions(&turn_1[0].instruction_list);
    assert_eq!(2000 - after_1.side_two.pokemon[PokemonIndex::P0].hp, 157);
    assert_eq!(2000 - after_1.side_two.pokemon[PokemonIndex::P1].hp, 147);

    let ally_turn_1 = generate_instructions_from_side_actions(&mut state, &ally_0, &s2_turn, false);
    assert_eq!(ally_turn_1.len(), 1);
    assert_branches(&mut state, &ally_turn_1);
    let mut after_ally_1 = state.clone();
    after_ally_1.apply_instructions(&ally_turn_1[0].instruction_list);
    assert_eq!(
        300 - after_ally_1.side_one.pokemon[PokemonIndex::P0].hp,
        147
    );

    let mut gas_state = state.clone();
    gas_state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::NEUTRALIZINGGAS;
    let turn_gas =
        generate_instructions_from_side_actions(&mut gas_state, &s1_turn, &s2_turn, false);
    let mut after_gas = gas_state.clone();
    after_gas.apply_instructions(&turn_gas[0].instruction_list);
    assert_eq!(2000 - after_gas.side_two.pokemon[PokemonIndex::P0].hp, 157);
    assert_eq!(2000 - after_gas.side_two.pokemon[PokemonIndex::P1].hp, 133);

    let mut end_state = state.clone();
    for idx in pick {
        end_state.side_one.pokemon[idx].hp = 0;
    }
    assert_eq!(end_state.battle_is_over(), -1.0);
    assert!(end_state.battle_has_ended());

    state.side_one.pokemon[PokemonIndex::P2].hp = 300;
    state.reverse_instructions(list);
    assert_eq!(format!("{state:?}"), before);
}
