#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3", feature = "gen4")))]

use poke_engine::choices::{Choices, MOVES};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeVolatileStatusDurationInstruction,
    HealInstruction, Instruction, StateInstructions, SwitchInstruction,
};
use poke_engine::state::{
    LastUsedMove, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonStatus, PokemonType,
    SideReference, State,
};

use PokemonBoostableStat::{Attack, Defense, SpecialAttack, Speed};
use PokemonIndex::{P0, P1};
use PokemonMoveIndex::M0;
use SideReference::{SideOne, SideTwo};

fn battle(move_id: Choices) -> State {
    let mut state = State::default();
    for (side, speed, move_id, ability) in [
        (&mut state.side_one, 120, move_id, Abilities::NONE),
        (
            &mut state.side_two,
            80,
            Choices::SPLASH,
            Abilities::MAGICBOUNCE,
        ),
    ] {
        for index in [
            P1,
            PokemonIndex::P2,
            PokemonIndex::P3,
            PokemonIndex::P4,
            PokemonIndex::P5,
        ] {
            side.pokemon[index].hp = 0;
        }
        let active = side.get_active();
        active.replace_move(M0, move_id);
        active.moves[&M0].pp = 16;
        active.ability = ability;
        active.speed = speed;
    }
    state
}

fn play(state: &mut State) -> Vec<StateInstructions> {
    let action = MoveChoice::Move(M0);
    let before = format!("{state:?}");
    let out = generate_instructions_from_move_pair(state, &action, &action, false);
    assert_eq!(format!("{state:?}"), before);
    for branch in &out {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
    out
}

fn boost(side_ref: SideReference, stat: PokemonBoostableStat, amount: i8) -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref,
        stat,
        amount,
    })
}

fn certain(branches: &[StateInstructions], expected: &[Instruction]) {
    assert_eq!(branches.len(), 1, "{branches:?}");
    assert!((branches[0].percentage - 100.0).abs() < 0.001);
    assert_eq!(&branches[0].instruction_list, expected);
}

#[test]
fn magic_bounce_reruns_boosts_accuracy_and_ability_checks() {
    for (move_id, stat, amount) in [
        (Choices::CHARM, Attack, -2),
        (Choices::GROWL, Attack, -1),
        (Choices::SCREECH, Defense, -2),
        (Choices::SCARYFACE, Speed, -2),
    ] {
        let mut state = battle(move_id);
        let hit = MOVES[&move_id].accuracy.min(100.0);
        let out = play(&mut state);
        if hit < 100.0 {
            assert_eq!(out.len(), 2);
            assert!(out[0].instruction_list.is_empty());
            assert!((out[0].percentage - (100.0 - hit)).abs() < 0.001);
        } else {
            assert_eq!(out.len(), 1);
        }
        let branch = out.last().unwrap();
        assert!((branch.percentage - hit).abs() < 0.001);
        assert_eq!(branch.instruction_list, [boost(SideOne, stat, amount)]);
    }

    for (move_id, amount) in [
        (Choices::TARSHOT, -1),
        (
            Choices::TOXICTHREAD,
            if cfg!(feature = "champions") { -2 } else { -1 },
        ),
    ] {
        let mut state = battle(move_id);
        let out = play(&mut state);
        assert_eq!(out.len(), 1);
        assert!(out[0]
            .instruction_list
            .contains(&boost(SideOne, Speed, amount)));
        assert!(!out[0]
            .instruction_list
            .contains(&boost(SideTwo, Speed, amount)));
    }

    for (user, suppress, recipient) in [
        (Abilities::MAGICBOUNCE, false, SideOne),
        (Abilities::MOLDBREAKER, false, SideTwo),
        (Abilities::NONE, true, SideTwo),
    ] {
        let mut state = battle(Choices::CHARM);
        state.side_one.get_active().ability = user;
        if suppress {
            state
                .side_two
                .volatile_statuses
                .insert(PokemonVolatileStatus::GASTROACID);
        }
        certain(&play(&mut state), &[boost(recipient, Attack, -2)]);
    }
}

#[test]
fn magic_bounce_uses_the_reflector_for_healing_and_switching() {
    let mut state = battle(Choices::STRENGTHSAP);
    state.side_one.get_active().attack = 50;
    state.side_two.get_active().hp = 1;
    let heal_amount = 50.min(state.side_two.get_active().maxhp - 1);
    certain(
        &play(&mut state),
        &[
            Instruction::Heal(HealInstruction {
                side_ref: SideTwo,
                heal_amount,
            }),
            boost(SideOne, Attack, -1),
        ],
    );

    let mut state = battle(Choices::PARTINGSHOT);
    state.side_two.pokemon[P1].hp = 1;
    state
        .side_two
        .get_active()
        .replace_move(M0, Choices::SWORDSDANCE);
    state.side_two.get_active().moves[&M0].pp = 16;
    certain(
        &play(&mut state),
        &[
            boost(SideOne, Attack, -1),
            boost(SideOne, SpecialAttack, -1),
            Instruction::ToggleSideTwoForceSwitch,
        ],
    );

    for move_id in [Choices::ROAR, Choices::WHIRLWIND] {
        let mut state = battle(move_id);
        state.side_one.pokemon[P1].hp = 1;
        let out = play(&mut state);
        let hit = MOVES[&move_id].accuracy.min(100.0);
        let branch = out.last().unwrap();
        assert!((branch.percentage - hit).abs() < 0.001);
        assert_eq!(
            branch.instruction_list,
            [Instruction::Switch(SwitchInstruction {
                side_ref: SideOne,
                previous_index: P0,
                next_index: P1,
            })]
        );
    }
}

#[test]
fn magic_bounce_respects_status_defenses_and_absorption() {
    for move_id in [Choices::WILLOWISP, Choices::THUNDERWAVE, Choices::TOXIC] {
        for substitute in [false, true] {
            let mut state = battle(move_id);
            if substitute {
                state
                    .side_one
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::SUBSTITUTE);
                state.side_one.substitute_health = 10;
            } else {
                state.side_one.side_conditions.safeguard = 2;
            }
            certain(&play(&mut state), &[]);
        }
    }

    for kind in [PokemonType::GROUND, PokemonType::ELECTRIC] {
        let mut state = battle(Choices::THUNDERWAVE);
        state.side_one.get_active().types.0 = kind;
        let out = play(&mut state);
        if cfg!(feature = "gen5") && kind == PokemonType::ELECTRIC {
            assert!(out.iter().any(|b| b.instruction_list.iter().any(|i| matches!(
                i, Instruction::ChangeStatus(change) if change.side_ref == SideOne && change.new_status == PokemonStatus::PARALYZE
            ))));
        } else {
            certain(&out, &[]);
        }
    }

    let mut state = battle(Choices::THUNDERWAVE);
    state.side_one.get_active().ability = Abilities::LIGHTNINGROD;
    certain(&play(&mut state), &[boost(SideOne, SpecialAttack, 1)]);

    let mut state = battle(Choices::THUNDERWAVE);
    let user = state.side_one.get_active();
    user.ability = Abilities::VOLTABSORB;
    user.hp = 1;
    let heal_amount = user.maxhp / 4;
    certain(
        &play(&mut state),
        &[Instruction::Heal(HealInstruction {
            side_ref: SideOne,
            heal_amount,
        })],
    );
}

#[test]
fn magic_bounce_checks_powder_immunity_from_gen_six() {
    for (kind, ability) in [
        (PokemonType::GRASS, Abilities::NONE),
        (PokemonType::NORMAL, Abilities::OVERCOAT),
    ] {
        let mut state = battle(Choices::SPORE);
        let user = state.side_one.get_active();
        user.types.0 = kind;
        user.ability = ability;
        let out = play(&mut state);
        assert_eq!(out.len(), 1);
        if cfg!(feature = "gen5") {
            assert!(out[0].instruction_list.iter().any(|i| matches!(
                i, Instruction::ChangeStatus(change) if change.side_ref == SideOne && change.new_status == PokemonStatus::SLEEP
            )));
        } else {
            certain(&out, &[]);
        }
    }
}

#[test]
fn a_reflected_disable_targets_a_pokemon_that_has_already_acted() {
    for speed in [50, 150] {
        let mut state = battle(Choices::DISABLE);
        state.side_one.last_used_move = LastUsedMove::Move(M0);
        state.side_two.get_active().speed = speed;
        certain(
            &play(&mut state),
            &[
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideOne,
                    volatile_status: PokemonVolatileStatus::DISABLE,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideOne,
                        volatile_status: PokemonVolatileStatus::DISABLE,
                        amount: 5,
                    },
                ),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideOne,
                        volatile_status: PokemonVolatileStatus::DISABLE,
                        amount: -1,
                    },
                ),
            ],
        );
    }
}
