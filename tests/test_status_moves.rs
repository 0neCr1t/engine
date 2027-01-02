#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Terrain};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeAbilityInstruction,
    ChangeStatInstruction, ChangeType, ChangeVolatileStatusDurationInstruction, Instruction,
    RemoveVolatileStatusInstruction, StateInstructions,
};
use poke_engine::state::{
    Move, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonStatus, PokemonType,
    SideReference, State,
};

use PokemonBoostableStat::{
    Accuracy, Attack, Defense, Evasion, SpecialAttack, SpecialDefense, Speed,
};
use SideReference::{SideOne, SideTwo};

fn battle(move_name: &str) -> State {
    let mut state = State::default();
    let source = state.side_one.get_active();
    source.speed = 200;
    source.moves.m0 = Move::deserialize(&format!("{move_name};false;10"));
    state
}

fn check_reversal(state: &mut State, before: &str, branches: &[StateInstructions]) {
    assert_eq!(format!("{state:?}"), before);
    let total: f32 = branches.iter().map(|branch| branch.percentage).sum();
    assert!((total - 100.0).abs() < 0.001);
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
}

fn turn(state: &mut State, one: MoveChoice, two: MoveChoice) -> Vec<StateInstructions> {
    let before = format!("{state:?}");
    let branches = generate_instructions_from_move_pair(state, &one, &two, false);
    check_reversal(state, &before, &branches);
    branches
}

fn play(state: &mut State) -> Vec<StateInstructions> {
    turn(
        state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::None,
    )
}

fn effects(branch: &StateInstructions) -> Vec<Instruction> {
    branch
        .instruction_list
        .iter()
        .filter(|instruction| {
            matches!(
                instruction,
                Instruction::Boost(_)
                    | Instruction::ChangeType(_)
                    | Instruction::ChangeAbility(_)
                    | Instruction::ApplyVolatileStatus(_)
                    | Instruction::RemoveVolatileStatus(_)
                    | Instruction::ChangeAttack(_)
                    | Instruction::ChangeDefense(_)
            )
        })
        .cloned()
        .collect()
}

fn boost(side_ref: SideReference, stat: PokemonBoostableStat, amount: i8) -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref,
        stat,
        amount,
    })
}

fn ability(side_ref: SideReference, from: Abilities, to: Abilities) -> Instruction {
    Instruction::ChangeAbility(ChangeAbilityInstruction {
        side_ref,
        ability_change: to as i16 - from as i16,
    })
}

#[test]
fn direct_stage_moves_bypass_boost_modifiers() {
    let mut state = battle("PSYCHUP");
    state.side_one.attack_boost = -3;
    state.side_one.get_active().ability = Abilities::CONTRARY;
    state.side_two.attack_boost = 2;
    state.side_two.evasion_boost = 1;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::LASERFOCUS);
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::FOCUSENERGY);
    let mut expected = vec![boost(SideOne, Attack, 5), boost(SideOne, Evasion, 1)];
    if !cfg!(any(feature = "gen4", feature = "gen5")) {
        expected.extend([
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideOne,
                volatile_status: PokemonVolatileStatus::FOCUSENERGY,
            }),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideOne,
                volatile_status: PokemonVolatileStatus::LASERFOCUS,
            }),
        ]);
    }
    assert_eq!(effects(&play(&mut state)[0]), expected);
    if !cfg!(any(feature = "gen4", feature = "gen5")) {
        let mut no_crit = state.clone();
        no_crit
            .side_two
            .volatile_statuses
            .remove(&PokemonVolatileStatus::FOCUSENERGY);
        assert_eq!(
            effects(&play(&mut no_crit)[0]),
            [
                boost(SideOne, Attack, 5),
                boost(SideOne, Evasion, 1),
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideOne,
                    volatile_status: PokemonVolatileStatus::LASERFOCUS,
                }),
            ]
        );
    }

    for (name, expected) in [
        (
            "POWERSWAP",
            vec![boost(SideOne, Attack, 5), boost(SideTwo, Attack, -5)],
        ),
        (
            "GUARDSWAP",
            vec![boost(SideOne, Defense, -1), boost(SideTwo, Defense, 1)],
        ),
        (
            "HEARTSWAP",
            vec![
                boost(SideTwo, Attack, -5),
                boost(SideTwo, Defense, 1),
                boost(SideTwo, Evasion, -1),
                boost(SideOne, Attack, 5),
                boost(SideOne, Defense, -1),
                boost(SideOne, Evasion, 1),
            ],
        ),
        (
            "TOPSYTURVY",
            vec![
                boost(SideTwo, Attack, -4),
                boost(SideTwo, Defense, 2),
                boost(SideTwo, Evasion, -2),
            ],
        ),
        (
            "SPECTRALTHIEF",
            vec![
                boost(SideOne, Attack, -2),
                boost(SideOne, Evasion, -1),
                boost(SideTwo, Attack, -2),
                boost(SideTwo, Evasion, -1),
            ],
        ),
    ] {
        state.side_one.get_active().moves.m0 = Move::deserialize(&format!("{name};false;10"));
        state.side_two.get_active().types = (PokemonType::PSYCHIC, PokemonType::TYPELESS);
        state.side_two.defense_boost = -1;
        let branches = play(&mut state);
        assert!(
            branches.iter().any(|branch| effects(branch) == expected),
            "{}: {:?}",
            name,
            branches
        );
    }

    let mut state = battle("POWERSWAP");
    state.side_two.attack_boost = 2;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::DIG);
    assert!(effects(&play(&mut state)[0]).is_empty());
    state.side_one.get_active().ability = Abilities::NOGUARD;
    assert_eq!(
        effects(&play(&mut state)[0]),
        [boost(SideOne, Attack, 2), boost(SideTwo, Attack, -2)]
    );
}

#[test]
fn conditional_boosts_and_status_cure() {
    let mut state = battle("VENOMDRENCH");
    assert!(effects(&play(&mut state)[0]).is_empty());
    for status in [PokemonStatus::POISON, PokemonStatus::TOXIC] {
        state.side_two.get_active().status = status;
        assert_eq!(
            effects(&play(&mut state)[0]),
            [
                boost(SideTwo, Attack, -1),
                boost(SideTwo, SpecialAttack, -1),
                boost(SideTwo, Speed, -1),
            ]
        );
    }

    let mut state = battle("TAKEHEART");
    state.side_one.get_active().status = PokemonStatus::BURN;
    let branch = &play(&mut state)[0];
    assert_eq!(
        effects(branch),
        [
            boost(SideOne, SpecialAttack, 1),
            boost(SideOne, SpecialDefense, 1)
        ]
    );
    state.apply_instructions(&branch.instruction_list);
    assert_eq!(
        state.side_one.get_active_immutable().status,
        PokemonStatus::NONE
    );
}

#[test]
fn grass_and_plus_minus_boosts_check_eligibility() {
    let grass = (PokemonType::GRASS, PokemonType::TYPELESS);
    let mut state = battle("ROTOTILLER");
    state.side_one.get_active().types = grass;
    state.side_two.get_active().types = grass;
    state.side_two.get_active().item = Items::AIRBALLOON;
    assert_eq!(
        effects(&play(&mut state)[0]),
        [boost(SideOne, Attack, 1), boost(SideOne, SpecialAttack, 1)]
    );

    state.side_one.get_active().moves.m0 = Move::deserialize("FLOWERSHIELD;false;10");
    assert_eq!(
        effects(&play(&mut state)[0]),
        [boost(SideOne, Defense, 1), boost(SideTwo, Defense, 1)]
    );

    for (name, stats) in [
        ("GEARUP", [Attack, SpecialAttack]),
        ("MAGNETICFLUX", [Defense, SpecialDefense]),
    ] {
        let mut state = battle(name);
        state.side_one.get_active().ability = Abilities::PLUS;
        assert_eq!(
            effects(&play(&mut state)[0]),
            stats.map(|stat| boost(SideOne, stat, 1))
        );
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::GASTROACID);
        assert!(effects(&play(&mut state)[0]).is_empty());
    }
}

#[test]
fn acupressure_branches_over_uncapped_stages() {
    let mut state = battle("ACUPRESSURE");
    state.side_one.attack_boost = 6;
    state.side_one.defense_boost = 6;
    state.side_one.special_attack_boost = 6;
    state.side_one.special_defense_boost = 6;
    state.side_one.speed_boost = 6;
    state.side_one.accuracy_boost = 5;
    let branches = play(&mut state);
    assert_eq!(branches.len(), 2);
    assert_eq!(branches[0].percentage, 50.0);
    assert_eq!(branches[1].percentage, 50.0);
    assert_eq!(effects(&branches[0]), [boost(SideOne, Accuracy, 1)]);
    assert_eq!(effects(&branches[1]), [boost(SideOne, Evasion, 2)]);
}

#[test]
fn type_moves_change_only_on_hit_and_restore_on_switch() {
    use PokemonType::{DARK, ELECTRIC, FIRE, NORMAL, PSYCHIC, TYPELESS, WATER};
    for (name, side_ref, new_type) in [
        ("SOAK", SideTwo, WATER),
        ("MAGICPOWDER", SideTwo, PSYCHIC),
        ("REFLECTTYPE", SideOne, DARK),
        ("CONVERSION", SideOne, FIRE),
        (
            "CAMOUFLAGE",
            SideOne,
            if cfg!(feature = "gen4") {
                NORMAL
            } else if cfg!(feature = "gen5") {
                PokemonType::GROUND
            } else {
                ELECTRIC
            },
        ),
    ] {
        let mut state = battle(name);
        state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
        state.terrain.turns_remaining = 4;
        state.side_one.get_active().types = (PSYCHIC, TYPELESS);
        state.side_one.get_active().base_types = (PSYCHIC, TYPELESS);
        state.side_two.get_active().types = (DARK, TYPELESS);
        state.side_two.get_active().base_types = (DARK, TYPELESS);
        if name == "CONVERSION" {
            state.side_one.get_active().moves.m1 = Move::deserialize("CONVERSION;false;10");
            state.side_one.get_active().moves.m0 = Move::deserialize("FLAMETHROWER;false;10");
        }
        let old_types = state
            .get_side_immutable(&side_ref)
            .get_active_immutable()
            .types;
        let moveslot = if name == "CONVERSION" {
            PokemonMoveIndex::M1
        } else {
            PokemonMoveIndex::M0
        };
        let branches = turn(&mut state, MoveChoice::Move(moveslot), MoveChoice::None);
        assert_eq!(
            effects(&branches[0]),
            [
                Instruction::ChangeType(ChangeType {
                    side_ref,
                    old_types,
                    new_types: (new_type, TYPELESS)
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref,
                    volatile_status: PokemonVolatileStatus::TYPECHANGE,
                }),
            ]
        );
        state.apply_instructions(&branches[0].instruction_list);
        let switch = MoveChoice::Switch(PokemonIndex::P1);
        let (one, two) = if side_ref == SideOne {
            (switch, MoveChoice::None)
        } else {
            (MoveChoice::None, switch)
        };
        let branches = turn(&mut state, one, two);
        state.apply_instructions(&branches[0].instruction_list);
        assert_eq!(
            state.get_side_immutable(&side_ref).pokemon.pkmn[0].types,
            old_types
        );
    }

    let mut state = battle("SOAK");
    state.side_one.accuracy_boost = -1;
    let branches = play(&mut state);
    assert!(branches.iter().any(|branch| effects(branch).is_empty()));
    assert!(branches.iter().any(|branch| matches!(
        effects(branch).as_slice(),
        [
            Instruction::ChangeType(_),
            Instruction::ApplyVolatileStatus(_)
        ]
    )));
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    assert!(effects(&play(&mut state)[0]).is_empty());

    if !cfg!(any(feature = "gen4", feature = "gen5")) {
        let mut state = battle("MAGICPOWDER");
        state.side_two.get_active().item = Items::SAFETYGOGGLES;
        assert!(effects(&play(&mut state)[0]).is_empty());
        state.side_two.get_active().ability = Abilities::KLUTZ;
        assert!(matches!(
            effects(&play(&mut state)[0]).as_slice(),
            [
                Instruction::ChangeType(_),
                Instruction::ApplyVolatileStatus(_)
            ]
        ));
    }
}

#[test]
fn ability_moves_change_and_restore_the_correct_pokemon() {
    for (name, expected) in [
        (
            "SKILLSWAP",
            vec![
                ability(SideOne, Abilities::PRESSURE, Abilities::LEVITATE),
                ability(SideTwo, Abilities::LEVITATE, Abilities::PRESSURE),
            ],
        ),
        (
            "ROLEPLAY",
            vec![ability(SideOne, Abilities::PRESSURE, Abilities::LEVITATE)],
        ),
        (
            "DOODLE",
            vec![ability(SideOne, Abilities::PRESSURE, Abilities::LEVITATE)],
        ),
        (
            "ENTRAINMENT",
            vec![ability(SideTwo, Abilities::LEVITATE, Abilities::PRESSURE)],
        ),
        (
            "SIMPLEBEAM",
            vec![ability(SideTwo, Abilities::LEVITATE, Abilities::SIMPLE)],
        ),
        (
            "WORRYSEED",
            vec![ability(SideTwo, Abilities::LEVITATE, Abilities::INSOMNIA)],
        ),
    ] {
        let mut state = battle(name);
        state.side_one.get_active().base_ability = Abilities::PRESSURE;
        state.side_one.get_active().ability = Abilities::PRESSURE;
        state.side_two.get_active().base_ability = Abilities::LEVITATE;
        state.side_two.get_active().ability = Abilities::LEVITATE;
        let branch = &play(&mut state)[0];
        assert_eq!(effects(branch), expected, "{name}");
        state.apply_instructions(&branch.instruction_list);
        let switch = MoveChoice::Switch(PokemonIndex::P1);
        let branches = turn(&mut state, switch, switch);
        state.apply_instructions(&branches[0].instruction_list);
        assert_eq!(state.side_one.pokemon.pkmn[0].ability, Abilities::PRESSURE);
        assert_eq!(state.side_two.pokemon.pkmn[0].ability, Abilities::LEVITATE);
    }
}

#[test]
fn worry_seed_cures_sleep_and_skill_swap_respects_ability_shield() {
    let mut state = battle("WORRYSEED");
    state.side_two.get_active().status = PokemonStatus::SLEEP;
    state.side_two.get_active().sleep_turns = 1;
    let branches = play(&mut state);
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(
        state.side_two.get_active_immutable().status,
        PokemonStatus::NONE
    );
    assert_eq!(state.side_two.get_active_immutable().sleep_turns, 0);

    if !cfg!(any(
        feature = "gen4",
        feature = "gen5",
        feature = "gen6",
        feature = "gen7",
        feature = "gen8"
    )) {
        let mut state = battle("SKILLSWAP");
        state.side_one.get_active().ability = Abilities::PRESSURE;
        state.side_two.get_active().ability = Abilities::LEVITATE;
        state.side_two.get_active().item = Items::ABILITYSHIELD;
        assert!(effects(&play(&mut state)[0]).is_empty());
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::EMBARGO);
        assert_eq!(
            effects(&play(&mut state)[0]),
            [
                ability(SideOne, Abilities::PRESSURE, Abilities::LEVITATE),
                ability(SideTwo, Abilities::LEVITATE, Abilities::PRESSURE),
            ]
        );
    }
}

#[test]
fn simple_beam_ends_slow_start_before_replacing_the_ability() {
    let mut state = battle("SIMPLEBEAM");
    state.side_two.get_active().ability = Abilities::SLOWSTART;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SLOWSTART);
    state.side_two.volatile_status_durations.slowstart = 3;

    let branches = play(&mut state);
    assert!(branches[0].instruction_list.windows(3).any(|window| window
        == [
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideTwo,
                volatile_status: PokemonVolatileStatus::SLOWSTART,
            }),
            Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
                side_ref: SideTwo,
                volatile_status: PokemonVolatileStatus::SLOWSTART,
                amount: -3,
            }),
            ability(SideTwo, Abilities::SLOWSTART, Abilities::SIMPLE),
        ]));
}

#[test]
fn power_moves_swap_raw_stats_toggle_and_restore_on_switch() {
    for (name, volatile_status) in [
        ("POWERTRICK", PokemonVolatileStatus::POWERTRICK),
        ("POWERSHIFT", PokemonVolatileStatus::POWERSHIFT),
    ] {
        let mut state = battle(name);
        state.side_one.get_active().attack = 65;
        state.side_one.get_active().defense = 115;
        let branch = &play(&mut state)[0];
        assert_eq!(
            effects(branch),
            [
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideOne,
                    volatile_status
                }),
                Instruction::ChangeAttack(ChangeStatInstruction {
                    side_ref: SideOne,
                    amount: 50
                }),
                Instruction::ChangeDefense(ChangeStatInstruction {
                    side_ref: SideOne,
                    amount: -50
                }),
            ]
        );
        state.apply_instructions(&branch.instruction_list);
        let branch = &play(&mut state)[0];
        assert_eq!(
            effects(branch),
            [
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideOne,
                    volatile_status
                }),
                Instruction::ChangeAttack(ChangeStatInstruction {
                    side_ref: SideOne,
                    amount: -50
                }),
                Instruction::ChangeDefense(ChangeStatInstruction {
                    side_ref: SideOne,
                    amount: 50
                }),
            ]
        );
        let branches = turn(
            &mut state,
            MoveChoice::Switch(PokemonIndex::P1),
            MoveChoice::None,
        );
        state.apply_instructions(&branches[0].instruction_list);
        assert_eq!(state.side_one.pokemon.pkmn[0].attack, 65);
        assert_eq!(state.side_one.pokemon.pkmn[0].defense, 115);
    }
}

#[cfg(feature = "doubles")]
#[test]
fn status_moves_reach_the_second_foe_and_the_ally() {
    use poke_engine::decision::{generate_instructions_from_side_actions, side_action_from_string};
    use poke_engine::state::ActiveSlot;

    for (name, selected, status) in [
        ("SOAK", "soak,1", None),
        ("SIMPLEBEAM", "simplebeam,-1", Some(Abilities::SIMPLE)),
    ] {
        let mut state = battle(name);
        state.side_one.pokemon.pkmn.swap(0, 1);
        for side in [&mut state.side_one, &mut state.side_two] {
            side.slot_b = Some(ActiveSlot {
                active_index: PokemonIndex::P1,
                ..Default::default()
            });
            for pokemon in &mut side.pokemon.pkmn[..2] {
                pokemon.ability = Abilities::LEVITATE;
                pokemon.base_ability = Abilities::LEVITATE;
            }
        }
        state.validate().unwrap();
        let one = side_action_from_string(&format!("none;{selected}"), &state.side_one).unwrap();
        let two = side_action_from_string("none;none", &state.side_two).unwrap();
        let before = format!("{state:?}");
        let branches = generate_instructions_from_side_actions(&mut state, &one, &two, false);
        check_reversal(&mut state, &before, &branches);
        state.apply_instructions(&branches[0].instruction_list);
        if let Some(ability) = status {
            assert_eq!(state.side_one.pokemon.pkmn[0].ability, ability);
            assert_eq!(state.side_one.pokemon.pkmn[1].ability, Abilities::LEVITATE);
        } else {
            assert_eq!(state.side_two.pokemon.pkmn[1].types.0, PokemonType::WATER);
            assert_eq!(state.side_two.pokemon.pkmn[0].types.0, PokemonType::NORMAL);
        }
    }
}
