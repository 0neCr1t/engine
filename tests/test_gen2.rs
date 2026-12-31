#![cfg(feature = "gen2")]

use poke_engine::choices::{Choices, MoveCategory};
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Weather};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeDamageDealtDamageInstruction,
    ChangeDamageDealtMoveCategoryInstruction, ChangeItemInstruction,
    ChangeSideConditionInstruction, ChangeStatusInstruction,
    ChangeVolatileStatusDurationInstruction, DamageInstruction, DecrementFutureSightInstruction,
    DecrementRestTurnsInstruction, HealInstruction, Instruction, RemoveVolatileStatusInstruction,
    SetSecondMoveSwitchOutMoveInstruction, SetSleepTurnsInstruction, StateInstructions,
    SwitchInstruction, ToggleBatonPassingInstruction, ToggleDamageDealtHitSubstituteInstruction,
};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonSideCondition, PokemonStatus,
    PokemonType, Side, SideReference, State,
};

pub fn generate_instructions_with_state_assertion(
    state: &mut State,
    side_one_move: &MoveChoice,
    side_two_move: &MoveChoice,
) -> Vec<StateInstructions> {
    let before_state_string = format!("{:?}", state);
    let instructions =
        generate_instructions_from_move_pair(state, side_one_move, side_two_move, false);
    let after_state_string = format!("{:?}", state);
    assert_eq!(before_state_string, after_state_string);
    instructions
}

fn set_moves_on_pkmn_and_call_generate_instructions(
    state: &mut State,
    move_one: Choices,
    move_two: Choices,
) -> Vec<StateInstructions> {
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_one);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_two);

    let instructions = generate_instructions_with_state_assertion(
        state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );
    instructions
}

#[test]
fn test_branch_when_a_roll_can_kill() {
    let mut state = State::default();
    state.side_two.get_active().hp = 50;

    let move_one = Choices::POUND;
    let move_two = Choices::SPLASH;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_one);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_two);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        true,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 70.01953,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 46,
            })],
        },
        StateInstructions {
            percentage: 29.980469,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 50,
                }),
                Instruction::ToggleEndOfTurnPending,
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_branch_on_crit() {
    let mut state = State::default();
    state.side_two.get_active().hp = 100;

    let move_one = Choices::POUND;
    let move_two = Choices::SPLASH;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_one);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_two);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        true,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 93.359375,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 48,
            })],
        },
        StateInstructions {
            percentage: 6.640625,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 94,
            })],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_highcrit_move() {
    let mut state = State::default();
    state.side_two.get_active().hp = 100;

    let move_one = Choices::RAZORLEAF;
    let move_two = Choices::SPLASH;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_one);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_two);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        true,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 5.000001,
            instruction_list: vec![],
        },
        StateInstructions {
            percentage: 71.25,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 44,
            })],
        },
        StateInstructions {
            percentage: 23.75,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 86,
            })],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_crit_does_not_overkill() {
    let mut state = State::default();
    state.side_two.get_active().hp = 85;

    let move_one = Choices::POUND;
    let move_two = Choices::SPLASH;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_one);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_two);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        true,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 93.359375,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 48,
            })],
        },
        StateInstructions {
            percentage: 6.640625,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 85,
                }),
                Instruction::ToggleEndOfTurnPending,
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_branch_when_a_roll_can_kill_on_the_low_side() {
    let mut state = State::default();
    state.side_two.get_active().hp = 45;

    let move_one = Choices::POUND;
    let move_two = Choices::SPLASH;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_one);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_two);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        true,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 11.669922,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 44,
            })],
        },
        StateInstructions {
            percentage: 88.33008,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 45,
                }),
                Instruction::ToggleEndOfTurnPending,
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_min_damage_killing_does_not_branch() {
    let mut state = State::default();
    state.side_two.get_active().hp = 44;

    let move_one = Choices::POUND;
    let move_two = Choices::SPLASH;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_one);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_two);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        true,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.00,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 44,
            }),
            Instruction::ToggleEndOfTurnPending,
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_toxic_turns_into_poison_when_switching() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::TOXIC;

    let vec_of_instructions = generate_instructions_with_state_assertion(
        &mut state,
        &MoveChoice::Switch(PokemonIndex::P1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::TOXIC,
                new_status: PokemonStatus::POISON,
            }),
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_sleeptalk_rest_has_no_effect_at_full_hp() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    state.side_one.get_active().rest_turns = 3;
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::REST);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M1, Choices::SLEEPTALK);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M2, Choices::POUND);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M3, Choices::CURSE);
    let vec_of_instructions = generate_instructions_with_state_assertion(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 33.333336,
            instruction_list: vec![Instruction::DecrementRestTurns(
                DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                },
            )],
        },
        StateInstructions {
            percentage: 33.333336,
            instruction_list: vec![
                Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 48,
                }),
            ],
        },
        StateInstructions {
            percentage: 33.333336,
            instruction_list: vec![
                Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::CURSE,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Defense,
                    amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: -1,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_guaranteed_to_stay_asleep_sleeptalk_move_when_not_rested() {
    let mut state = State::default();
    state.side_one.get_active().hp = 50;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SLEEPTALK);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M1, Choices::REST);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M2, Choices::POUND);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M3, Choices::CURSE);

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SLEEPTALK,
        Choices::SPORE,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 33.333336,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::SLEEP,
                }),
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 1,
                    previous_turns: 0,
                }),
                Instruction::SetRestTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 3,
                    previous_turns: 0,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 50,
                }),
            ],
        },
        StateInstructions {
            percentage: 33.333336,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::SLEEP,
                }),
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 1,
                    previous_turns: 0,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 48,
                }),
            ],
        },
        StateInstructions {
            percentage: 33.333336,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::SLEEP,
                }),
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 1,
                    previous_turns: 0,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::CURSE,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Defense,
                    amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: -1,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_small_chance_to_awaken_sleeptalk_move_when_not_rested() {
    let mut state = State::default();
    state.side_one.get_active().hp = 50;
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    state.side_one.get_active().sleep_turns = 1;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SLEEPTALK);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M1, Choices::REST);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M2, Choices::POUND);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M3, Choices::CURSE);

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SLEEPTALK,
        Choices::SPLASH,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 16.666668,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 0,
                    previous_turns: 1,
                }),
            ],
        },
        StateInstructions {
            percentage: 27.777777,
            instruction_list: vec![
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 2,
                    previous_turns: 1,
                }),
                Instruction::SetRestTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 3,
                    previous_turns: 0,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 50,
                }),
            ],
        },
        StateInstructions {
            percentage: 27.777777,
            instruction_list: vec![
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 2,
                    previous_turns: 1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 48,
                }),
            ],
        },
        StateInstructions {
            percentage: 27.777777,
            instruction_list: vec![
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 2,
                    previous_turns: 1,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::CURSE,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Defense,
                    amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: -1,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_destinybond_is_removed_if_non_destinybond_is_used() {
    let mut state = State::default();
    state.side_one.get_active().speed = 150;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::DESTINYBOND);

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::DESTINYBOND,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 48,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_switching_out_while_other_side_is_partiallytrapped() {
    let mut state = State::default();
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::PARTIALLYTRAPPED);

    let vec_of_instructions = generate_instructions_with_state_assertion(
        &mut state,
        &MoveChoice::Switch(PokemonIndex::P1),
        &MoveChoice::None,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::PARTIALLYTRAPPED,
            }),
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_same_speed_branch() {
    let mut state = State::default();
    state.side_one.get_active().speed = 100;
    state.side_one.get_active().hp = 1;
    state.side_two.get_active().speed = 100;
    state.side_two.get_active().hp = 1;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::POUND,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 1,
                }),
                Instruction::ToggleEndOfTurnPending,
            ],
        },
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::ToggleEndOfTurnPending,
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_same_speed_branch_with_residuals() {
    let mut state = State::default();
    state.side_one.get_active().speed = 100;
    state.side_one.get_active().hp = 1;
    state.side_one.get_active().item = Items::LEFTOVERS;
    state.side_two.get_active().speed = 100;
    state.side_two.get_active().hp = 1;
    state.side_two.get_active().item = Items::LEFTOVERS;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::POUND,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 1,
                }),
                Instruction::ToggleEndOfTurnPending,
            ],
        },
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::ToggleEndOfTurnPending,
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_same_speed_branch_with_residuals_for_both_sides() {
    let mut state = State::default();
    state.side_one.get_active().speed = 100;
    state.side_one.get_active().hp = 100;
    state.side_one.get_active().item = Items::LEFTOVERS;
    state.side_two.get_active().speed = 100;
    state.side_two.get_active().hp = 100;
    state.side_two.get_active().item = Items::LEFTOVERS;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::POUND,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 48,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 48,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 6,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideTwo,
                    heal_amount: 6,
                }),
            ],
        },
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 48,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 48,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideTwo,
                    heal_amount: 6,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 6,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_nothing_happens_if_destinybond_is_used_while_already_having_destinybond() {
    let mut state = State::default();
    state.side_one.get_active().speed = 150;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::DESTINYBOND);

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::DESTINYBOND,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_sleeptalk_can_call_rest() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    state.side_one.get_active().rest_turns = 2;
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::POUND);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::REST);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M1, Choices::SLEEPTALK);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M2, Choices::POUND);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M3, Choices::CURSE);
    let vec_of_instructions = generate_instructions_with_state_assertion(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 33.333336,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 48,
                }),
                Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                }),
                Instruction::SetRestTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 3,
                    previous_turns: 1,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 48,
                }),
            ],
        },
        StateInstructions {
            percentage: 33.333336,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 48,
                }),
                Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 48,
                }),
            ],
        },
        StateInstructions {
            percentage: 33.333336,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 48,
                }),
                Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::CURSE,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Defense,
                    amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: -1,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_hyperbeam_sets_mustrecharge() {
    let mut state = State::default();
    state.side_two.get_active().hp = 500;
    state.side_two.get_active().maxhp = 500;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::HYPERBEAM,
        Choices::SPLASH,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 10.000002,
            instruction_list: vec![],
        },
        StateInstructions {
            percentage: 90.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 177,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_mintberry_cures_rest() {
    let mut state = State::default();
    state.side_one.get_active().hp = 50;
    state.side_one.get_active().item = Items::MINTBERRY;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::REST,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::SLEEP,
            }),
            Instruction::SetRestTurns(SetSleepTurnsInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                new_turns: 3,
                previous_turns: 0,
            }),
            Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 50,
            }),
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::SLEEP,
                new_status: PokemonStatus::NONE,
            }),
            Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideReference::SideOne,
                current_item: Items::MINTBERRY,
                new_item: Items::NONE,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_miracleberry_cures_rest() {
    let mut state = State::default();
    state.side_one.get_active().hp = 50;
    state.side_one.get_active().item = Items::MIRACLEBERRY;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::REST,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::SLEEP,
            }),
            Instruction::SetRestTurns(SetSleepTurnsInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                new_turns: 3,
                previous_turns: 0,
            }),
            Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 50,
            }),
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::SLEEP,
                new_status: PokemonStatus::NONE,
            }),
            Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideReference::SideOne,
                current_item: Items::MIRACLEBERRY,
                new_item: Items::NONE,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_miracleberry_cures_paralysis_and_attack_does_not_branch() {
    let mut state = State::default();
    state.side_one.get_active().hp = 50;
    state.side_one.get_active().item = Items::MIRACLEBERRY;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::THUNDERWAVE,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideReference::SideOne,
                current_item: Items::MIRACLEBERRY,
                new_item: Items::NONE,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 48,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_bellydrum() {
    let mut state = State::default();

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::BELLYDRUM,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 50,
            }),
            Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Attack,
                amount: 6,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_bellydrum_with_negative_prior_boost() {
    let mut state = State::default();
    state.side_one.attack_boost = -1;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::BELLYDRUM,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 50,
            }),
            Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Attack,
                amount: 7,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_bellydrum_below_50_percent_boosts_by_2_bug() {
    let mut state = State::default();
    state.side_one.get_active().hp = 49;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::BELLYDRUM,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Boost(BoostInstruction {
            side_ref: SideReference::SideOne,
            stat: PokemonBoostableStat::Attack,
            amount: 2,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_bellydrum_below_50_percent_boosts_by_2_bug_does_not_overboost() {
    let mut state = State::default();
    state.side_one.get_active().hp = 49;
    state.side_one.attack_boost = 5;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::BELLYDRUM,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Boost(BoostInstruction {
            side_ref: SideReference::SideOne,
            stat: PokemonBoostableStat::Attack,
            amount: 1,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_bellydrum_at_75_percent() {
    let mut state = State::default();
    state.side_one.get_active().hp = 75;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::BELLYDRUM,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 50,
            }),
            Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Attack,
                amount: 6,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_bellydrum_at_exactly_50_percent() {
    let mut state = State::default();
    state.side_one.get_active().hp = 50;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::BELLYDRUM,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Boost(BoostInstruction {
            side_ref: SideReference::SideOne,
            stat: PokemonBoostableStat::Attack,
            amount: 2,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_freeze_clause() {
    let mut state = State::default();
    state.side_two.pokemon[PokemonIndex::P1].status = PokemonStatus::FREEZE;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::ICEBEAM,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount: 74,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_counter_cannot_hit_ghost_type() {
    let mut state = State::default();
    state.use_damage_dealt = true;
    state.side_two.get_active().types.0 = PokemonType::GHOST;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::COUNTER);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::POUND);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 32,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 32,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_counter_reflects_special_hiddenpower() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::COUNTER);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::HIDDENPOWERWATER70);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 55,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 55,
            }),
            Instruction::ChangeDamageDealtMoveCatagory(ChangeDamageDealtMoveCategoryInstruction {
                side_ref: SideReference::SideTwo,
                move_category: MoveCategory::Special,
                previous_move_category: MoveCategory::Physical,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 100,
            }),
            record_damage(SideReference::SideOne, 100),
            Instruction::ToggleEndOfTurnPending,
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_mirrorcoat_does_not_reflect_special_hiddenpower() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::MIRRORCOAT);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::HIDDENPOWERWATER70);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 55,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 55,
            }),
            Instruction::ChangeDamageDealtMoveCatagory(ChangeDamageDealtMoveCategoryInstruction {
                side_ref: SideReference::SideTwo,
                move_category: MoveCategory::Special,
                previous_move_category: MoveCategory::Physical,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_confuseray_into_substitute() {
    let mut state = State::default();
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 20;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::CONFUSERAY,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_mint_berry_does_not_cure_paralysis() {
    let mut state = State::default();
    state.side_one.get_active().hp = 50;
    state.side_one.get_active().item = Items::MINTBERRY;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::THUNDERWAVE,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: SideReference::SideOne,
            pokemon_index: PokemonIndex::P0,
            old_status: PokemonStatus::NONE,
            new_status: PokemonStatus::PARALYZE,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_using_none_with_mustrecharge_removes_volatile() {
    let mut state = State::default();
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::MUSTRECHARGE);

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::NONE,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::RemoveVolatileStatus(
            RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
            },
        )],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_mustrecharge_move_only_allows_none() {
    let mut state = State::default();
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::MUSTRECHARGE);

    let options = state.get_all_options();

    let expected_options = (
        vec![MoveChoice::None],
        vec![
            MoveChoice::Move(PokemonMoveIndex::M0),
            MoveChoice::Move(PokemonMoveIndex::M1),
            MoveChoice::Move(PokemonMoveIndex::M2),
            MoveChoice::Move(PokemonMoveIndex::M3),
            MoveChoice::Switch(PokemonIndex::P1),
            MoveChoice::Switch(PokemonIndex::P2),
            MoveChoice::Switch(PokemonIndex::P3),
            MoveChoice::Switch(PokemonIndex::P4),
            MoveChoice::Switch(PokemonIndex::P5),
        ],
    );
    assert_eq!(expected_options, options);
}

#[test]
fn test_seismictoss_against_sub_breaking() {
    let mut state = State::default();
    state.side_one.get_active().level = 88;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 50;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SEISMICTOSS,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::DamageSubstitute(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 50,
            }),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::SUBSTITUTE,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_seismictoss_versus_ghost() {
    let mut state = State::default();
    state.side_two.get_active().types.0 = PokemonType::GHOST;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SEISMICTOSS,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_nightshade() {
    let mut state = State::default();
    state.side_one.get_active().level = 44;
    state.side_two.get_active().types.0 = PokemonType::FIRE;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::NIGHTSHADE,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount: 44,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_superfang_at_1hp() {
    let mut state = State::default();
    state.side_two.get_active().hp = 1;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SUPERFANG,
        Choices::SPLASH,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 10.000002,
            instruction_list: vec![],
        },
        StateInstructions {
            percentage: 90.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 1,
                }),
                Instruction::ToggleEndOfTurnPending,
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

fn assert_hit_and_crit_damage(
    move_name: Choices,
    attack_stage: i8,
    defense_stage: i8,
    burned_behind_screens: bool,
    normal_damage: i16,
    crit_damage: i16,
) {
    let mut state = State::default();
    state.side_two.get_active().hp = 703;
    state.side_two.get_active().maxhp = 703;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_name);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    if move_name == Choices::POUND {
        state.side_one.get_active().attack = 318;
        state.side_two.get_active().defense = 108;
        state.side_one.attack_boost = attack_stage;
        state.side_two.defense_boost = defense_stage;
    } else {
        state.side_one.get_active().types.0 = PokemonType::WATER;
        state.side_one.get_active().special_attack = 318;
        state.side_two.get_active().special_defense = 108;
        state.side_one.special_attack_boost = attack_stage;
        state.side_two.special_defense_boost = defense_stage;
    }
    let mut residuals = vec![];
    if burned_behind_screens {
        state.side_one.get_active().status = PokemonStatus::BURN;
        state.side_two.side_conditions.reflect = 5;
        state.side_two.side_conditions.light_screen = 5;
        residuals.push(Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideOne,
            damage_amount: 12,
        }));
    }
    let initial_state = format!("{:?}", state);

    let branches = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        true,
    );

    let expected_branches =
        [(93.359375, normal_damage), (6.640625, crit_damage)].map(|(percentage, damage_amount)| {
            let mut instruction_list = vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount,
            })];
            instruction_list.extend(residuals.clone());
            StateInstructions {
                percentage,
                instruction_list,
            }
        });
    assert_eq!(
        expected_branches.to_vec(),
        branches,
        "{move_name} {attack_stage} {defense_stage}"
    );
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(initial_state, format!("{:?}", state));
    }
}

#[test]
fn test_crit_keeps_stat_stages_only_when_attack_stage_is_higher() {
    for (attack_stage, defense_stage, normal_damage, crit_damage) in [
        (0, 0, 138, 274),
        (2, 0, 275, 549),
        (-2, 0, 70, 274),
        (0, 2, 70, 274),
    ] {
        for move_name in [Choices::POUND, Choices::WATERGUN] {
            assert_hit_and_crit_damage(
                move_name,
                attack_stage,
                defense_stage,
                false,
                normal_damage,
                crit_damage,
            );
        }
    }
}

#[test]
fn test_crit_ignores_burn_and_screens_only_when_it_ignores_stat_stages() {
    for (move_name, attack_stage, defense_stage, normal_damage, crit_damage) in [
        (Choices::POUND, 2, 0, 70, 138),
        (Choices::POUND, 0, 0, 36, 274),
        (Choices::POUND, 0, 2, 19, 274),
        (Choices::WATERGUN, 2, 0, 138, 274),
        (Choices::WATERGUN, 0, 0, 70, 274),
        (Choices::WATERGUN, 0, 2, 36, 274),
    ] {
        assert_hit_and_crit_damage(
            move_name,
            attack_stage,
            defense_stage,
            true,
            normal_damage,
            crit_damage,
        );
    }
}

const ONLY_MOVES: [MoveChoice; 4] = [
    MoveChoice::Move(PokemonMoveIndex::M0),
    MoveChoice::Move(PokemonMoveIndex::M1),
    MoveChoice::Move(PokemonMoveIndex::M2),
    MoveChoice::Move(PokemonMoveIndex::M3),
];

const RESERVE_SWITCHES: [MoveChoice; 5] = [
    MoveChoice::Switch(PokemonIndex::P1),
    MoveChoice::Switch(PokemonIndex::P2),
    MoveChoice::Switch(PokemonIndex::P3),
    MoveChoice::Switch(PokemonIndex::P4),
    MoveChoice::Switch(PokemonIndex::P5),
];

fn generate_reversible_instructions(
    state: &mut State,
    side_one_move: MoveChoice,
    side_two_move: MoveChoice,
) -> Vec<StateInstructions> {
    let branches =
        generate_instructions_with_state_assertion(state, &side_one_move, &side_two_move);
    let before = format!("{:?}", state);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before, format!("{:?}", state));
    }
    branches
}

fn state_with_side_two_trapped() -> State {
    let mut state = State::default();
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::TRAPPED);
    state
}

fn remove_side_two_trapped() -> Instruction {
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref: SideReference::SideTwo,
        volatile_status: PokemonVolatileStatus::TRAPPED,
    })
}

#[test]
fn test_mean_look_and_spider_web_remove_the_switches_of_the_target() {
    for trapping_move in [Choices::MEANLOOK, Choices::SPIDERWEB] {
        let mut state = State::default();
        state
            .side_one
            .get_active()
            .replace_move(PokemonMoveIndex::M0, trapping_move);
        state
            .side_two
            .get_active()
            .replace_move(PokemonMoveIndex::M0, Choices::BATONPASS);
        state
            .side_two
            .get_active()
            .replace_move(PokemonMoveIndex::M1, Choices::SPLASH);
        let initial_state = format!("{:?}", state);

        let branches = generate_reversible_instructions(
            &mut state,
            MoveChoice::Move(PokemonMoveIndex::M0),
            MoveChoice::Move(PokemonMoveIndex::M1),
        );

        assert_eq!(
            vec![StateInstructions {
                percentage: 100.0,
                instruction_list: vec![Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        volatile_status: PokemonVolatileStatus::TRAPPED,
                    },
                )],
            }],
            branches,
            "{trapping_move:?}"
        );
        state.apply_instructions(&branches[0].instruction_list);
        assert_eq!(
            ONLY_MOVES.to_vec(),
            state.get_all_options().1,
            "{trapping_move:?}"
        );
        state.reverse_instructions(&branches[0].instruction_list);
        assert_eq!(initial_state, format!("{:?}", state));
    }
}

#[test]
fn test_switching_out_the_trapper_frees_the_target() {
    let mut state = state_with_side_two_trapped();

    let branches = generate_reversible_instructions(
        &mut state,
        MoveChoice::Switch(PokemonIndex::P1),
        MoveChoice::None,
    );

    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                remove_side_two_trapped(),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
        }],
        branches
    );
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(
        [&ONLY_MOVES[..], &RESERVE_SWITCHES[..]].concat(),
        state.get_all_options().1
    );
}

#[test]
fn test_replacing_a_fainted_trapper_frees_the_target() {
    let mut state = state_with_side_two_trapped();
    state.side_one.get_active().hp = 0;

    let branches = generate_reversible_instructions(
        &mut state,
        MoveChoice::Switch(PokemonIndex::P1),
        MoveChoice::None,
    );

    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                remove_side_two_trapped(),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
        }],
        branches
    );
}

#[test]
fn test_roaring_out_the_trapper_frees_the_target() {
    let mut state = state_with_side_two_trapped();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::ROAR);

    let branches = generate_reversible_instructions(
        &mut state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::Move(PokemonMoveIndex::M0),
    );

    let expected_branches = [
        PokemonIndex::P1,
        PokemonIndex::P2,
        PokemonIndex::P3,
        PokemonIndex::P4,
        PokemonIndex::P5,
    ]
    .map(|next_index| StateInstructions {
        percentage: 20.0,
        instruction_list: vec![
            remove_side_two_trapped(),
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index,
            }),
        ],
    });
    assert_eq!(expected_branches.to_vec(), branches);
}

#[test]
fn test_baton_pass_by_the_trapper_keeps_the_target_trapped() {
    let mut state = state_with_side_two_trapped();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::BATONPASS);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    let initial_state = format!("{:?}", state);

    let baton_pass = generate_reversible_instructions(
        &mut state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::Move(PokemonMoveIndex::M0),
    );
    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ToggleBatonPassing(ToggleBatonPassingInstruction {
                    side_ref: SideReference::SideOne,
                }),
                Instruction::ToggleSideOneForceSwitch,
                Instruction::SetSideTwoMoveSecondSwitchOutMove(
                    SetSecondMoveSwitchOutMoveInstruction {
                        new_choice: Choices::NONE,
                        previous_choice: Choices::NONE,
                    },
                ),
            ],
        }],
        baton_pass
    );
    state.apply_instructions(&baton_pass[0].instruction_list);

    let pass_on = generate_reversible_instructions(
        &mut state,
        MoveChoice::Switch(PokemonIndex::P1),
        MoveChoice::None,
    );
    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ToggleSideOneForceSwitch,
                Instruction::ToggleBatonPassing(ToggleBatonPassingInstruction {
                    side_ref: SideReference::SideOne,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
        }],
        pass_on
    );
    state.apply_instructions(&pass_on[0].instruction_list);
    assert_eq!(ONLY_MOVES.to_vec(), state.get_all_options().1);

    let recipient_leaves = generate_reversible_instructions(
        &mut state,
        MoveChoice::Switch(PokemonIndex::P0),
        MoveChoice::None,
    );
    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                remove_side_two_trapped(),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P1,
                    next_index: PokemonIndex::P0,
                }),
            ],
        }],
        recipient_leaves
    );

    state.reverse_instructions(&pass_on[0].instruction_list);
    state.reverse_instructions(&baton_pass[0].instruction_list);
    assert_eq!(initial_state, format!("{:?}", state));
}

#[test]
fn test_trapped_pokemon_can_still_baton_pass_out() {
    let mut state = state_with_side_two_trapped();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::BATONPASS);
    let initial_state = format!("{:?}", state);
    assert_eq!(ONLY_MOVES.to_vec(), state.get_all_options().1);

    let branches = generate_reversible_instructions(
        &mut state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::Move(PokemonMoveIndex::M0),
    );

    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ToggleBatonPassing(ToggleBatonPassingInstruction {
                    side_ref: SideReference::SideTwo,
                }),
                Instruction::ToggleSideTwoForceSwitch,
                Instruction::SetSideOneMoveSecondSwitchOutMove(
                    SetSecondMoveSwitchOutMoveInstruction {
                        new_choice: Choices::SPLASH,
                        previous_choice: Choices::NONE,
                    },
                ),
            ],
        }],
        branches
    );
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(RESERVE_SWITCHES.to_vec(), state.get_all_options().1);
    state.reverse_instructions(&branches[0].instruction_list);
    assert_eq!(initial_state, format!("{:?}", state));
}

#[test]
fn test_recharge_turn_runs_the_end_of_turn_when_the_foe_switches() {
    for (recharging_side, side_one_move, side_two_move) in [
        (
            SideReference::SideOne,
            MoveChoice::None,
            MoveChoice::Switch(PokemonIndex::P1),
        ),
        (
            SideReference::SideTwo,
            MoveChoice::Switch(PokemonIndex::P1),
            MoveChoice::None,
        ),
    ] {
        let mut state = State::default();
        let side = state.get_side(&recharging_side);
        side.get_active().status = PokemonStatus::POISON;
        side.volatile_statuses
            .insert(PokemonVolatileStatus::MUSTRECHARGE);
        let before = format!("{:?}", state);

        let branches = generate_reversible_instructions(&mut state, side_one_move, side_two_move);

        assert_eq!(
            vec![StateInstructions {
                percentage: 100.0,
                instruction_list: vec![
                    Instruction::Switch(SwitchInstruction {
                        side_ref: recharging_side.get_other_side(),
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P1,
                    }),
                    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                        side_ref: recharging_side,
                        volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
                    }),
                    Instruction::Damage(DamageInstruction {
                        side_ref: recharging_side,
                        damage_amount: 12,
                    }),
                ],
            }],
            branches
        );
        state.apply_instructions(&branches[0].instruction_list);
        assert_eq!(state.get_side(&recharging_side).get_active().hp, 88);
        state.reverse_instructions(&branches[0].instruction_list);
        assert_eq!(before, format!("{:?}", state));
    }
}

#[test]
fn test_slow_baton_pass_runs_the_end_of_turn_after_the_relay() {
    let mut state = State::default();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::BATONPASS);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    state.side_two.get_active().status = PokemonStatus::POISON;
    let recipient = &mut state.side_one.pokemon[PokemonIndex::P1];
    recipient.hp = 50;
    recipient.item = Items::LEFTOVERS;
    let initial_state = format!("{:?}", state);

    let baton_pass = generate_reversible_instructions(
        &mut state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::Move(PokemonMoveIndex::M0),
    );
    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 12,
                }),
                Instruction::ToggleBatonPassing(ToggleBatonPassingInstruction {
                    side_ref: SideReference::SideOne,
                }),
                Instruction::ToggleSideOneForceSwitch,
                Instruction::SetSideTwoMoveSecondSwitchOutMove(
                    SetSecondMoveSwitchOutMoveInstruction {
                        new_choice: Choices::NONE,
                        previous_choice: Choices::NONE,
                    },
                ),
            ],
        }],
        baton_pass
    );
    state.apply_instructions(&baton_pass[0].instruction_list);

    let relay = generate_reversible_instructions(
        &mut state,
        MoveChoice::Switch(PokemonIndex::P1),
        MoveChoice::None,
    );
    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ToggleSideOneForceSwitch,
                Instruction::ToggleBatonPassing(ToggleBatonPassingInstruction {
                    side_ref: SideReference::SideOne,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 6,
                }),
            ],
        }],
        relay
    );
    state.apply_instructions(&relay[0].instruction_list);
    assert_eq!(state.side_one.get_active().hp, 56);
    assert_eq!(state.side_two.get_active().hp, 88);

    state.reverse_instructions(&relay[0].instruction_list);
    state.reverse_instructions(&baton_pass[0].instruction_list);
    assert_eq!(initial_state, format!("{:?}", state));
}

#[test]
fn test_replacing_fainted_pokemon_does_not_run_the_end_of_turn() {
    for (fainted_side, side_one_move, side_two_move) in [
        (
            SideReference::SideOne,
            MoveChoice::Switch(PokemonIndex::P1),
            MoveChoice::None,
        ),
        (
            SideReference::SideTwo,
            MoveChoice::None,
            MoveChoice::Switch(PokemonIndex::P1),
        ),
    ] {
        let mut state = State::default();
        state.weather.weather_type = Weather::SAND;
        state.weather.turns_remaining = 3;
        state
            .get_side(&fainted_side.get_other_side())
            .get_active()
            .status = PokemonStatus::POISON;
        let side = state.get_side(&fainted_side);
        side.get_active().hp = 0;
        side.pokemon[PokemonIndex::P1].status = PokemonStatus::POISON;

        let branches = generate_reversible_instructions(&mut state, side_one_move, side_two_move);

        assert_eq!(
            vec![StateInstructions {
                percentage: 100.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: fainted_side,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                })],
            }],
            branches
        );
    }
}

fn damage_side(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

fn switch_to_first_reserve(side_ref: SideReference) -> Instruction {
    Instruction::Switch(SwitchInstruction {
        side_ref,
        previous_index: PokemonIndex::P0,
        next_index: PokemonIndex::P1,
    })
}

fn boost_side_two_attack() -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref: SideReference::SideTwo,
        stat: PokemonBoostableStat::Attack,
        amount: 2,
    })
}

fn single_branch(instruction_list: Vec<Instruction>) -> Vec<StateInstructions> {
    vec![StateInstructions {
        percentage: 100.0,
        instruction_list,
    }]
}

fn state_with_moves(move_one: Choices, move_two: Choices) -> State {
    let mut state = State::default();
    state.side_one.get_active().speed = 200;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_one);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, move_two);
    state
}

fn generate_with_first_moves(state: &mut State) -> Vec<StateInstructions> {
    generate_reversible_instructions(
        state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::Move(PokemonMoveIndex::M0),
    )
}

fn burn(side: &mut Side) {
    side.get_active().status = PokemonStatus::BURN;
}

fn poison(side: &mut Side) {
    side.get_active().status = PokemonStatus::POISON;
}

fn toxic(side: &mut Side) {
    side.get_active().status = PokemonStatus::TOXIC;
}

fn leech_seed(side: &mut Side) {
    side.volatile_statuses
        .insert(PokemonVolatileStatus::LEECHSEED);
}

#[test]
fn test_fainting_from_residuals_cancels_the_slower_action() {
    for afflict in [burn, poison, leech_seed] {
        for slower_move in [Choices::SWORDSDANCE, Choices::SEISMICTOSS] {
            let mut state = state_with_moves(Choices::SPLASH, slower_move);
            state.side_one.get_active().hp = 10;
            afflict(&mut state.side_one);
            poison(&mut state.side_two);
            state.side_two.get_active().hp = 50;
            state.side_two.get_active().item = Items::LEFTOVERS;

            let branches = generate_with_first_moves(&mut state);

            state.apply_instructions(&branches[0].instruction_list);
            assert_eq!(1, branches.len());
            assert_eq!(0, state.side_one.get_active().hp);
            assert_eq!(0, state.side_two.attack_boost);
            let leeched = if state.side_one.volatile_statuses.is_empty() {
                0
            } else {
                10
            };
            assert_eq!(50 + leeched, state.side_two.get_active().hp);
            let replacement = generate_reversible_instructions(
                &mut state,
                MoveChoice::Switch(PokemonIndex::P1),
                MoveChoice::None,
            );
            state.apply_instructions(&replacement[0].instruction_list);
            assert_eq!(56 + leeched, state.side_two.get_active().hp);
        }
    }
}

#[test]
fn test_knocking_out_the_foe_avoids_the_residuals() {
    for afflict in [burn, poison, toxic, leech_seed] {
        let mut state = state_with_moves(Choices::SEISMICTOSS, Choices::SWORDSDANCE);
        state.side_two.get_active().hp = 1;
        afflict(&mut state.side_one);
        poison(&mut state.side_two);

        let branches = generate_with_first_moves(&mut state);

        assert_eq!(
            single_branch(vec![
                damage_side(SideReference::SideTwo, 1),
                Instruction::ToggleEndOfTurnPending,
            ]),
            branches
        );
    }
}

#[test]
fn test_residuals_follow_each_action_and_keep_their_total() {
    let mut state = state_with_moves(Choices::SPLASH, Choices::SWORDSDANCE);
    for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
        let side = state.get_side(&side_ref);
        side.get_active().hp = 50;
        side.get_active().item = Items::LEFTOVERS;
        poison(side);
        leech_seed(side);
    }
    let heal = |side_ref, heal_amount| {
        Instruction::Heal(HealInstruction {
            side_ref,
            heal_amount,
        })
    };

    let branches = generate_with_first_moves(&mut state);

    assert_eq!(
        single_branch(vec![
            damage_side(SideReference::SideOne, 12),
            damage_side(SideReference::SideOne, 12),
            heal(SideReference::SideTwo, 12),
            boost_side_two_attack(),
            damage_side(SideReference::SideTwo, 12),
            damage_side(SideReference::SideTwo, 12),
            heal(SideReference::SideOne, 12),
            heal(SideReference::SideOne, 6),
            heal(SideReference::SideTwo, 6),
        ]),
        branches
    );
}

#[test]
fn test_residuals_reach_a_pokemon_that_cannot_act() {
    let mut state = state_with_moves(Choices::SWORDSDANCE, Choices::SPLASH);
    state.side_one.get_active().status = PokemonStatus::FREEZE;
    leech_seed(&mut state.side_one);

    let branches = generate_with_first_moves(&mut state);

    assert_eq!(2, branches.len());
    assert_eq!(
        vec![damage_side(SideReference::SideOne, 12)],
        branches[0].instruction_list
    );
    assert_eq!(
        Some(&damage_side(SideReference::SideOne, 12)),
        branches[1].instruction_list.last()
    );

    let mut state = state_with_moves(Choices::SWORDSDANCE, Choices::SPLASH);
    poison(&mut state.side_one);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::FLINCH);

    let branches = generate_with_first_moves(&mut state);

    assert_eq!(
        single_branch(vec![
            damage_side(SideReference::SideOne, 12),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::FLINCH,
            }),
        ]),
        branches
    );
}

#[test]
fn test_residuals_after_hurting_itself_cancel_the_slower_action() {
    let mut state = state_with_moves(Choices::SPLASH, Choices::SWORDSDANCE);
    state.side_one.get_active().hp = 40;
    poison(&mut state.side_one);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::CONFUSION);

    let branches = generate_with_first_moves(&mut state);
    let one_more_attempt =
        Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
            side_ref: SideReference::SideOne,
            volatile_status: PokemonVolatileStatus::CONFUSION,
            amount: 1,
        });

    assert_eq!(
        vec![
            StateInstructions {
                percentage: 50.0,
                instruction_list: vec![
                    one_more_attempt.clone(),
                    damage_side(SideReference::SideOne, 35),
                    damage_side(SideReference::SideOne, 5),
                    Instruction::ToggleEndOfTurnPending,
                ],
            },
            StateInstructions {
                percentage: 50.0,
                instruction_list: vec![
                    one_more_attempt,
                    damage_side(SideReference::SideOne, 12),
                    boost_side_two_attack(),
                ],
            },
        ],
        branches
    );
}

#[test]
fn test_explosion_cancels_the_slower_action_and_its_residuals() {
    let mut state = state_with_moves(Choices::EXPLOSION, Choices::SWORDSDANCE);
    state.side_two.get_active().hp = 900;
    state.side_two.get_active().maxhp = 900;
    burn(&mut state.side_one);
    poison(&mut state.side_two);

    let branches = generate_with_first_moves(&mut state);

    assert_eq!(1, branches.len());
    assert_eq!(
        single_branch(vec![
            damage_side(SideReference::SideOne, 100),
            damage_side(SideReference::SideTwo, 294),
            Instruction::ToggleEndOfTurnPending,
        ]),
        branches
    );
}

#[test]
fn test_explosion_cancels_the_slower_status_move() {
    for slower_move in [
        Choices::SWORDSDANCE,
        Choices::REST,
        Choices::RECOVER,
        Choices::SUBSTITUTE,
        Choices::CURSE,
        Choices::SPIKES,
        Choices::PAINSPLIT,
    ] {
        let mut state = state_with_moves(Choices::EXPLOSION, slower_move);
        state.side_two.get_active().hp = 900;
        state.side_two.get_active().maxhp = 1000;

        let branches = generate_with_first_moves(&mut state);

        for branch in branches {
            assert_eq!(3, branch.instruction_list.len(), "{:?}", slower_move);
            assert!(matches!(
                branch.instruction_list.as_slice(),
                [
                    Instruction::Damage(_),
                    Instruction::Damage(_),
                    Instruction::ToggleEndOfTurnPending
                ]
            ));
        }
    }
}

#[test]
fn test_status_from_the_slower_side_waits_until_the_next_action() {
    for (speed, residual) in [
        (50, None),
        (200, Some(damage_side(SideReference::SideTwo, 12))),
    ] {
        let mut state = state_with_moves(Choices::LEECHSEED, Choices::SPLASH);
        state.side_one.get_active().speed = speed;

        let branches = generate_with_first_moves(&mut state);

        let mut seeded = vec![Instruction::ApplyVolatileStatus(
            ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::LEECHSEED,
            },
        )];
        seeded.extend(residual);
        assert_eq!(seeded, branches[1].instruction_list);
    }
}

#[test]
fn test_two_turn_move_takes_the_residual_on_the_charging_turn() {
    let mut state = state_with_moves(Choices::SOLARBEAM, Choices::SPLASH);
    burn(&mut state.side_one);

    let branches = generate_with_first_moves(&mut state);

    assert_eq!(
        single_branch(vec![
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::SOLARBEAM,
            }),
            damage_side(SideReference::SideOne, 12),
        ]),
        branches
    );
}

#[test]
fn test_sleep_talk_takes_the_residual_once() {
    let mut state = state_with_moves(Choices::SLEEPTALK, Choices::SPLASH);
    let user = state.side_one.get_active();
    user.status = PokemonStatus::SLEEP;
    user.rest_turns = 3;
    user.replace_move(PokemonMoveIndex::M1, Choices::SWORDSDANCE);
    leech_seed(&mut state.side_one);

    let branches = generate_with_first_moves(&mut state);

    let residuals = branches[0]
        .instruction_list
        .iter()
        .filter(|instruction| **instruction == damage_side(SideReference::SideOne, 12))
        .count();
    assert_eq!(1, residuals, "{:?}", branches);
    assert_eq!(
        Some(&damage_side(SideReference::SideOne, 12)),
        branches[0].instruction_list.last()
    );
}

#[test]
fn test_sleep_talk_calling_baton_pass_takes_the_residual() {
    let mut state = state_with_moves(Choices::SLEEPTALK, Choices::SPLASH);
    let user = state.side_one.get_active();
    user.status = PokemonStatus::SLEEP;
    user.rest_turns = 3;
    user.replace_move(PokemonMoveIndex::M1, Choices::BATONPASS);
    leech_seed(&mut state.side_one);

    let branches = generate_with_first_moves(&mut state);

    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(1, branches.len());
    assert!(state.side_one.force_switch);
    assert_eq!(88, state.side_one.get_active().hp);
}

#[test]
fn test_switching_in_takes_the_status_damage_before_the_foe_acts() {
    let mut state = state_with_moves(Choices::SPLASH, Choices::SWORDSDANCE);
    state.side_one.pokemon[PokemonIndex::P1].status = PokemonStatus::BURN;
    let own_switch = MoveChoice::Switch(PokemonIndex::P1);
    let foe_move = MoveChoice::Move(PokemonMoveIndex::M0);

    let branches = generate_reversible_instructions(&mut state, own_switch, foe_move);

    assert_eq!(
        single_branch(vec![
            switch_to_first_reserve(SideReference::SideOne),
            damage_side(SideReference::SideOne, 12),
            boost_side_two_attack(),
        ]),
        branches
    );

    state.side_one.pokemon[PokemonIndex::P1].hp = 10;
    let entry_faint = vec![
        switch_to_first_reserve(SideReference::SideOne),
        damage_side(SideReference::SideOne, 10),
    ];
    let branches = generate_reversible_instructions(&mut state, own_switch, foe_move);

    let mut entry_faint_before_move = entry_faint.clone();
    entry_faint_before_move.push(Instruction::ToggleEndOfTurnPending);
    assert_eq!(single_branch(entry_faint_before_move), branches);

    let branches = generate_reversible_instructions(&mut state, own_switch, own_switch);

    let mut both_switch = entry_faint;
    both_switch.push(switch_to_first_reserve(SideReference::SideTwo));
    both_switch.push(Instruction::ToggleEndOfTurnPending);
    assert_eq!(single_branch(both_switch), branches);
}

#[test]
fn test_dragged_pokemon_takes_no_status_damage_on_entry() {
    let mut state = state_with_moves(Choices::ROAR, Choices::SPLASH);
    poison(&mut state.side_one);
    burn(&mut state.side_two);
    state.side_two.pokemon[PokemonIndex::P1].status = PokemonStatus::BURN;
    for index in [
        PokemonIndex::P2,
        PokemonIndex::P3,
        PokemonIndex::P4,
        PokemonIndex::P5,
    ] {
        state.side_two.pokemon[index].hp = 0;
    }

    let branches = generate_with_first_moves(&mut state);

    assert_eq!(
        single_branch(vec![
            damage_side(SideReference::SideTwo, 12),
            switch_to_first_reserve(SideReference::SideTwo),
            damage_side(SideReference::SideOne, 12),
        ]),
        branches
    );
}

#[test]
fn test_pursuit_knockout_leaves_no_status_damage() {
    let mut state = state_with_moves(Choices::PURSUIT, Choices::SPLASH);
    burn(&mut state.side_one);
    state.side_two.get_active().hp = 1;
    state.side_two.pokemon[PokemonIndex::P1].status = PokemonStatus::BURN;

    let branches = generate_reversible_instructions(
        &mut state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::Switch(PokemonIndex::P1),
    );

    assert_eq!(
        single_branch(vec![
            damage_side(SideReference::SideTwo, 1),
            switch_to_first_reserve(SideReference::SideTwo),
        ]),
        branches
    );
}

#[test]
fn test_fast_baton_pass_charges_the_recipient_and_the_pending_foe() {
    let mut state = state_with_moves(Choices::BATONPASS, Choices::SWORDSDANCE);
    poison(&mut state.side_one);
    leech_seed(&mut state.side_one);
    burn(&mut state.side_two);
    state.side_one.pokemon[PokemonIndex::P1].status = PokemonStatus::BURN;

    let baton_pass = generate_with_first_moves(&mut state);

    assert_eq!(1, baton_pass.len());
    assert!(!baton_pass[0]
        .instruction_list
        .iter()
        .any(|instruction| matches!(instruction, Instruction::Damage(_))));

    state.apply_instructions(&baton_pass[0].instruction_list);
    let relay = generate_reversible_instructions(
        &mut state,
        MoveChoice::Switch(PokemonIndex::P1),
        MoveChoice::Move(PokemonMoveIndex::M0),
    );

    assert_eq!(
        single_branch(vec![
            Instruction::ToggleSideOneForceSwitch,
            Instruction::ToggleBatonPassing(ToggleBatonPassingInstruction {
                side_ref: SideReference::SideOne,
            }),
            switch_to_first_reserve(SideReference::SideOne),
            damage_side(SideReference::SideOne, 12),
            boost_side_two_attack(),
            damage_side(SideReference::SideTwo, 12),
        ]),
        relay
    );
}

#[test]
fn test_pursuit_against_baton_pass_takes_the_residual_once() {
    for (afflict, residual) in [
        (burn as fn(&mut Side), 12),
        (poison, 12),
        (toxic, 6),
        (leech_seed, 12),
    ] {
        for passing_move in [Choices::BATONPASS, Choices::SLEEPTALK] {
            for (speed, pending_move, first_step_residual) in [
                (200, MoveChoice::Move(PokemonMoveIndex::M0), 0),
                (50, MoveChoice::None, residual),
            ] {
                let mut state = state_with_moves(passing_move, Choices::PURSUIT);
                let user = state.side_one.get_active();
                user.speed = speed;
                if passing_move == Choices::SLEEPTALK {
                    user.status = PokemonStatus::SLEEP;
                    user.rest_turns = 3;
                    user.replace_move(PokemonMoveIndex::M1, Choices::BATONPASS);
                }
                afflict(&mut state.side_two);

                let baton_pass = generate_with_first_moves(&mut state);

                assert_eq!(1, baton_pass.len());
                state.apply_instructions(&baton_pass[0].instruction_list);
                assert!(state.side_one.force_switch);
                assert_eq!(100 - first_step_residual, state.side_two.get_active().hp);
                assert_eq!(vec![pending_move.clone()], state.get_all_options().1);

                let relay = generate_reversible_instructions(
                    &mut state,
                    MoveChoice::Switch(PokemonIndex::P1),
                    pending_move,
                );

                assert_eq!(1, relay.len());
                state.apply_instructions(&relay[0].instruction_list);
                assert_eq!(100 - residual, state.side_two.get_active().hp);
            }
        }
    }
}

#[test]
fn test_fainting_after_sleep_talk_calls_baton_pass_asks_for_a_replacement() {
    let mut state = state_with_moves(Choices::SLEEPTALK, Choices::SWORDSDANCE);
    let user = state.side_one.get_active();
    user.hp = 10;
    user.status = PokemonStatus::SLEEP;
    user.rest_turns = 3;
    user.replace_move(PokemonMoveIndex::M1, Choices::BATONPASS);
    leech_seed(&mut state.side_one);
    for index in [PokemonIndex::P0, PokemonIndex::P1] {
        let foe = &mut state.side_two.pokemon[index];
        foe.hp = 50;
        foe.item = Items::LEFTOVERS;
    }

    for (foe_choice, foe_switch) in [
        (MoveChoice::Move(PokemonMoveIndex::M0), None),
        (
            MoveChoice::Switch(PokemonIndex::P1),
            Some(switch_to_first_reserve(SideReference::SideTwo)),
        ),
    ] {
        let saved_move = if foe_switch.is_some() {
            Choices::NONE
        } else {
            Choices::SWORDSDANCE
        };
        let toggle_baton_passing = Instruction::ToggleBatonPassing(ToggleBatonPassingInstruction {
            side_ref: SideReference::SideOne,
        });
        let heal_foe = |heal_amount| {
            Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideTwo,
                heal_amount,
            })
        };
        let mut expected: Vec<Instruction> = foe_switch.into_iter().collect();
        expected.extend([
            Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                side_ref: SideReference::SideOne,
            }),
            toggle_baton_passing.clone(),
            Instruction::ToggleSideOneForceSwitch,
            Instruction::SetSideTwoMoveSecondSwitchOutMove(SetSecondMoveSwitchOutMoveInstruction {
                new_choice: saved_move,
                previous_choice: Choices::NONE,
            }),
            damage_side(SideReference::SideOne, 10),
            heal_foe(10),
            Instruction::ToggleSideOneForceSwitch,
            toggle_baton_passing,
            Instruction::ToggleEndOfTurnPending,
        ]);

        let turn = generate_reversible_instructions(
            &mut state,
            MoveChoice::Move(PokemonMoveIndex::M0),
            foe_choice,
        );

        assert_eq!(single_branch(expected), turn);
        state.apply_instructions(&turn[0].instruction_list);
        assert_eq!(
            (RESERVE_SWITCHES.to_vec(), vec![MoveChoice::None]),
            state.get_all_options()
        );

        let replacement = generate_reversible_instructions(
            &mut state,
            MoveChoice::Switch(PokemonIndex::P1),
            MoveChoice::None,
        );

        assert_eq!(
            single_branch(vec![
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::LEECHSEED,
                }),
                switch_to_first_reserve(SideReference::SideOne),
                Instruction::ToggleEndOfTurnPending,
                heal_foe(6),
            ]),
            replacement
        );
        state.reverse_instructions(&turn[0].instruction_list);
    }
}

#[test]
fn test_baton_pass_without_reserves_avoids_the_residuals() {
    let mut state = state_with_moves(Choices::BATONPASS, Choices::SPLASH);
    poison(&mut state.side_one);
    for pokemon in state.side_one.pokemon.pkmn.iter_mut().skip(1) {
        pokemon.hp = 0;
    }

    let branches = generate_with_first_moves(&mut state);

    assert_eq!(single_branch(vec![]), branches);
}

#[test]
fn test_recharging_against_a_fast_baton_pass_takes_the_residual_once() {
    let mut state = state_with_moves(Choices::BATONPASS, Choices::SPLASH);
    poison(&mut state.side_two);
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::MUSTRECHARGE);

    let baton_pass = generate_reversible_instructions(
        &mut state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::None,
    );
    state.apply_instructions(&baton_pass[0].instruction_list);
    let relay = generate_reversible_instructions(
        &mut state,
        MoveChoice::Switch(PokemonIndex::P1),
        MoveChoice::None,
    );
    state.apply_instructions(&relay[0].instruction_list);

    assert_eq!(88, state.side_two.get_active().hp);
}

fn heal_side(side_ref: SideReference, heal_amount: i16) -> Instruction {
    Instruction::Heal(HealInstruction {
        side_ref,
        heal_amount,
    })
}

#[test]
fn test_partial_trap_damage_comes_before_leftovers_and_perish_song() {
    let mut state = state_with_moves(Choices::SPLASH, Choices::SPLASH);
    let active = state.side_one.get_active();
    active.hp = 10;
    active.maxhp = 400;
    active.item = Items::LEFTOVERS;
    for volatile_status in [
        PokemonVolatileStatus::PARTIALLYTRAPPED,
        PokemonVolatileStatus::PERISH1,
    ] {
        state.side_one.volatile_statuses.insert(volatile_status);
    }

    let branches = generate_with_first_moves(&mut state);

    assert_eq!(
        single_branch(vec![damage_side(SideReference::SideOne, 10)]),
        branches
    );
}

#[test]
fn test_perish_song_comes_before_leftovers() {
    let mut state = state_with_moves(Choices::SPLASH, Choices::SPLASH);
    state.side_one.get_active().hp = 50;
    state.side_one.get_active().item = Items::LEFTOVERS;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::PERISH1);

    let branches = generate_with_first_moves(&mut state);

    assert_eq!(
        single_branch(vec![damage_side(SideReference::SideOne, 50)]),
        branches
    );
}

#[test]
fn test_future_sight_hits_before_sand_damage() {
    let mut state = state_with_moves(Choices::SPLASH, Choices::SPLASH);
    state.weather.weather_type = Weather::SAND;
    state.weather.turns_remaining = -1;
    state.side_one.get_active().types.0 = PokemonType::ROCK;
    state.side_one.future_sight = (1, PokemonIndex::P0);
    state.side_two.get_active().hp = 1;

    let branches = generate_with_first_moves(&mut state);

    assert_eq!(
        single_branch(vec![
            damage_side(SideReference::SideTwo, 1),
            Instruction::DecrementFutureSight(DecrementFutureSightInstruction {
                side_ref: SideReference::SideOne,
            }),
        ]),
        branches
    );
}

#[test]
fn test_leftovers_start_with_the_faster_side_after_a_priority_move() {
    let mut state = state_with_moves(Choices::SPLASH, Choices::PROTECT);
    for side in [&mut state.side_one, &mut state.side_two] {
        side.get_active().hp = 50;
        side.get_active().item = Items::LEFTOVERS;
    }

    let branches = generate_with_first_moves(&mut state);

    assert_eq!(
        single_branch(vec![
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::PROTECT,
            }),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::PROTECT,
            }),
            Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                side_ref: SideReference::SideTwo,
                side_condition: PokemonSideCondition::Protect,
                amount: 1,
            }),
            heal_side(SideReference::SideOne, 6),
            heal_side(SideReference::SideTwo, 6),
        ]),
        branches
    );
}

#[test]
fn test_knockout_on_switch_in_keeps_the_pending_switch() {
    let mut state = State::default();
    state.side_one.get_active().speed = 200;
    state.side_one.side_conditions.spikes = 1;
    state.side_one.pokemon[PokemonIndex::P1].hp = 1;

    let branches = generate_reversible_instructions(
        &mut state,
        MoveChoice::Switch(PokemonIndex::P1),
        MoveChoice::Switch(PokemonIndex::P1),
    );

    assert_eq!(
        single_branch(vec![
            switch_to_first_reserve(SideReference::SideOne),
            damage_side(SideReference::SideOne, 1),
            switch_to_first_reserve(SideReference::SideTwo),
            Instruction::ToggleEndOfTurnPending,
        ]),
        branches
    );
}

#[test]
fn test_roar_and_whirlwind_only_work_as_the_last_action() {
    for drag_move in [Choices::ROAR, Choices::WHIRLWIND] {
        for user_is_faster in [true, false] {
            let mut state = state_with_moves(drag_move, Choices::VITALTHROW);
            state.side_one.get_active().speed = if user_is_faster { 200 } else { 50 };
            state.side_one.get_active().hp = 400;
            state.side_one.get_active().maxhp = 400;

            let branches = generate_with_first_moves(&mut state);

            assert!(
                branches
                    .iter()
                    .all(|branch| dragged(branch) != user_is_faster),
                "{:?}: {:?}",
                drag_move,
                branches
            );
            assert!(
                branches.iter().all(damaged_side_one),
                "{:?}: {:?}",
                drag_move,
                branches
            );
        }
    }
}

#[test]
fn test_sleep_talk_roar_only_works_as_the_last_action() {
    for (reply, expect_drag) in [(Choices::VITALTHROW, false), (Choices::SPLASH, true)] {
        let mut state = state_with_moves(Choices::SLEEPTALK, reply);
        state.side_one.get_active().speed = 50;
        let user = state.side_one.get_active();
        user.hp = 400;
        user.maxhp = 400;
        user.status = PokemonStatus::SLEEP;
        user.rest_turns = 3;
        user.replace_move(PokemonMoveIndex::M1, Choices::ROAR);

        let branches = generate_with_first_moves(&mut state);

        assert!(
            branches.iter().all(|branch| dragged(branch) == expect_drag),
            "{:?}: {:?}",
            reply,
            branches
        );
    }
}

fn dragged(branch: &StateInstructions) -> bool {
    branch.instruction_list.iter().any(|instruction| {
        matches!(instruction, Instruction::Switch(s) if s.side_ref == SideReference::SideTwo)
    })
}

fn damaged_side_one(branch: &StateInstructions) -> bool {
    branch.instruction_list.iter().any(|instruction| {
        matches!(instruction, Instruction::Damage(d) if d.side_ref == SideReference::SideOne)
    })
}

#[test]
fn test_recharge_waits_while_the_knocked_out_target_is_replaced() {
    let mut state = state_with_moves(Choices::HYPERBEAM, Choices::SPLASH);
    let recharge = Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref: SideReference::SideOne,
        volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
    });

    let knockout = generate_with_first_moves(&mut state);
    assert_eq!(
        vec![
            damage_side(SideReference::SideTwo, 100),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
            }),
            Instruction::ToggleEndOfTurnPending,
        ],
        knockout[1].instruction_list
    );
    state.apply_instructions(&knockout[1].instruction_list);

    let replacement = generate_reversible_instructions(
        &mut state,
        MoveChoice::None,
        MoveChoice::Switch(PokemonIndex::P1),
    );
    assert_eq!(
        single_branch(vec![
            switch_to_first_reserve(SideReference::SideTwo),
            Instruction::ToggleEndOfTurnPending,
        ]),
        replacement
    );
    state.apply_instructions(&replacement[0].instruction_list);

    assert_eq!(
        single_branch(vec![recharge]),
        generate_reversible_instructions(&mut state, MoveChoice::None, MoveChoice::None)
    );
}

#[test]
fn test_recharge_waits_for_the_recipient_of_a_slower_baton_pass() {
    let mut state = state_with_moves(Choices::HYPERBEAM, Choices::BATONPASS);
    state.side_two.get_active().hp = 500;
    state.side_two.get_active().maxhp = 500;
    let recharge = Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref: SideReference::SideOne,
        volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
    });

    let hit = generate_with_first_moves(&mut state);
    state.apply_instructions(&hit[1].instruction_list);
    assert!(state.side_two.force_switch);

    let relay = generate_reversible_instructions(
        &mut state,
        MoveChoice::None,
        MoveChoice::Switch(PokemonIndex::P1),
    );
    assert_eq!(1, relay.len());
    assert!(!relay[0].instruction_list.contains(&recharge));
    state.apply_instructions(&relay[0].instruction_list);

    assert_eq!(
        single_branch(vec![recharge]),
        generate_reversible_instructions(&mut state, MoveChoice::None, MoveChoice::None)
    );
}

fn give_substitute(side: &mut Side, substitute_health: i16) {
    side.volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    side.substitute_health = substitute_health;
}

fn damage_substitute(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::DamageSubstitute(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

fn remove_volatile(side_ref: SideReference, volatile_status: PokemonVolatileStatus) -> Instruction {
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref,
        volatile_status,
    })
}

fn record_damage(side_ref: SideReference, damage_change: i16) -> Instruction {
    Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
        side_ref,
        damage_change,
    })
}

fn record_special_move(side_ref: SideReference) -> Instruction {
    Instruction::ChangeDamageDealtMoveCatagory(ChangeDamageDealtMoveCategoryInstruction {
        side_ref,
        move_category: MoveCategory::Special,
        previous_move_category: MoveCategory::Physical,
    })
}

fn record_substitute_hit(side_ref: SideReference) -> Instruction {
    Instruction::ToggleDamageDealtHitSubstitute(ToggleDamageDealtHitSubstituteInstruction {
        side_ref,
    })
}

fn bulky_state_with_moves(move_one: Choices, move_two: Choices) -> State {
    let mut state = state_with_moves(move_one, move_two);
    state.use_damage_dealt = true;
    state.side_two.get_active().hp = 400;
    state.side_two.get_active().maxhp = 400;
    state
}

fn category_record(side_ref: SideReference, category: MoveCategory) -> Vec<Instruction> {
    match category {
        MoveCategory::Special => vec![record_special_move(side_ref)],
        _ => vec![],
    }
}

const REFLECTING_MOVES: [(Choices, Choices, i16, MoveCategory); 2] = [
    (Choices::POUND, Choices::COUNTER, 48, MoveCategory::Physical),
    (
        Choices::WATERGUN,
        Choices::MIRRORCOAT,
        32,
        MoveCategory::Special,
    ),
];

#[test]
fn test_counter_and_mirror_coat_damage_the_substitute_of_the_foe() {
    for (attack, reflection, damage, category) in REFLECTING_MOVES {
        for substitute_health in [500, 20] {
            let mut state = bulky_state_with_moves(attack, reflection);
            give_substitute(&mut state.side_one, substitute_health);

            let branches = generate_with_first_moves(&mut state);

            let returned = substitute_health.min(2 * damage);
            let mut expected = vec![
                damage_side(SideReference::SideTwo, damage),
                record_damage(SideReference::SideOne, damage),
            ];
            expected.extend(category_record(SideReference::SideOne, category));
            expected.push(damage_substitute(SideReference::SideOne, returned));
            expected.push(record_damage(SideReference::SideTwo, returned));
            expected.extend(category_record(SideReference::SideTwo, category));
            expected.push(record_substitute_hit(SideReference::SideTwo));
            if substitute_health == returned {
                expected.push(remove_volatile(
                    SideReference::SideOne,
                    PokemonVolatileStatus::SUBSTITUTE,
                ));
            }
            assert_eq!(single_branch(expected), branches);
        }
    }
}

#[test]
fn test_counter_and_mirror_coat_fail_when_the_own_substitute_took_the_hit() {
    for (attack, reflection, damage, category) in REFLECTING_MOVES {
        for substitute_health in [500, 10] {
            let mut state = bulky_state_with_moves(attack, reflection);
            give_substitute(&mut state.side_two, substitute_health);

            let branches = generate_with_first_moves(&mut state);

            let taken = substitute_health.min(damage);
            let mut expected = vec![
                damage_substitute(SideReference::SideTwo, taken),
                record_damage(SideReference::SideOne, taken),
            ];
            expected.extend(category_record(SideReference::SideOne, category));
            expected.push(record_substitute_hit(SideReference::SideOne));
            if substitute_health == taken {
                expected.push(remove_volatile(
                    SideReference::SideTwo,
                    PokemonVolatileStatus::SUBSTITUTE,
                ));
            }
            assert_eq!(single_branch(expected), branches);
        }
    }
}

#[test]
fn test_counter_fails_after_the_foe_hurts_itself_in_confusion() {
    let mut state = bulky_state_with_moves(Choices::POUND, Choices::SPLASH);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M1, Choices::COUNTER);
    let first_turn = generate_with_first_moves(&mut state);
    state.apply_instructions(&first_turn[0].instruction_list);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::CONFUSION);

    let branches = generate_reversible_instructions(
        &mut state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::Move(PokemonMoveIndex::M1),
    );

    let self_hit = branches
        .iter()
        .find(|branch| {
            branch
                .instruction_list
                .contains(&damage_side(SideReference::SideOne, 35))
        })
        .unwrap();
    assert_eq!(50.0, self_hit.percentage);
    assert_eq!(
        vec![
            record_damage(SideReference::SideOne, -48),
            Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::CONFUSION,
                amount: 1,
            }),
            damage_side(SideReference::SideOne, 35),
        ],
        self_hit.instruction_list
    );
}

#[test]
fn test_drain_moves_fail_against_a_substitute() {
    for (substitute_health, expected) in [
        (130, vec![]),
        (
            0,
            vec![
                damage_side(SideReference::SideTwo, 48),
                heal_side(SideReference::SideOne, 24),
            ],
        ),
    ] {
        let mut state = bulky_state_with_moves(Choices::GIGADRAIN, Choices::SPLASH);
        state.use_damage_dealt = false;
        state.side_one.get_active().hp = 50;
        if substitute_health > 0 {
            give_substitute(&mut state.side_two, substitute_health);
        }

        let branches = generate_with_first_moves(&mut state);

        assert_eq!(single_branch(expected), branches);
    }
}

#[test]
fn test_recoil_from_hitting_a_substitute_is_one_hp() {
    for (substitute_health, expected) in [
        (
            20,
            vec![
                damage_substitute(SideReference::SideTwo, 20),
                remove_volatile(SideReference::SideTwo, PokemonVolatileStatus::SUBSTITUTE),
                damage_side(SideReference::SideOne, 1),
            ],
        ),
        (
            500,
            vec![
                damage_substitute(SideReference::SideTwo, 141),
                damage_side(SideReference::SideOne, 1),
            ],
        ),
        (
            0,
            vec![
                damage_side(SideReference::SideTwo, 141),
                damage_side(SideReference::SideOne, 35),
            ],
        ),
    ] {
        let mut state = bulky_state_with_moves(Choices::DOUBLEEDGE, Choices::SPLASH);
        state.use_damage_dealt = false;
        if substitute_health > 0 {
            give_substitute(&mut state.side_two, substitute_health);
        }

        let branches = generate_with_first_moves(&mut state);

        assert_eq!(single_branch(expected), branches);
    }
}

#[test]
fn test_trapping_moves_do_not_trap_through_a_substitute() {
    for (substitute_health, hit) in [
        (130, vec![damage_substitute(SideReference::SideTwo, 19)]),
        (
            0,
            vec![
                damage_side(SideReference::SideTwo, 19),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::PARTIALLYTRAPPED,
                }),
                damage_side(SideReference::SideTwo, 25),
            ],
        ),
    ] {
        let mut state = bulky_state_with_moves(Choices::WRAP, Choices::SPLASH);
        state.use_damage_dealt = false;
        if substitute_health > 0 {
            give_substitute(&mut state.side_two, substitute_health);
        }

        let branches = generate_with_first_moves(&mut state);

        assert_eq!(
            vec![
                StateInstructions {
                    percentage: 14.999998,
                    instruction_list: vec![],
                },
                StateInstructions {
                    percentage: 85.0,
                    instruction_list: hit,
                },
            ],
            branches
        );
    }
}

#[test]
fn test_swagger_raises_attack_behind_a_substitute_without_confusing() {
    let confusion = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref: SideReference::SideTwo,
        volatile_status: PokemonVolatileStatus::CONFUSION,
    });
    let attempt =
        Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
            side_ref: SideReference::SideTwo,
            volatile_status: PokemonVolatileStatus::CONFUSION,
            amount: 1,
        });
    for (substitute_health, hits) in [
        (130, vec![(90.0, vec![boost_side_two_attack()])]),
        (
            0,
            vec![
                (
                    45.0,
                    vec![
                        confusion.clone(),
                        boost_side_two_attack(),
                        attempt.clone(),
                        damage_side(SideReference::SideTwo, 69),
                    ],
                ),
                (
                    45.0,
                    vec![confusion.clone(), boost_side_two_attack(), attempt.clone()],
                ),
            ],
        ),
    ] {
        let mut state = bulky_state_with_moves(Choices::SWAGGER, Choices::SPLASH);
        state.use_damage_dealt = false;
        if substitute_health > 0 {
            give_substitute(&mut state.side_two, substitute_health);
        }

        let branches = generate_with_first_moves(&mut state);

        let mut expected = vec![StateInstructions {
            percentage: 10.000002,
            instruction_list: vec![],
        }];
        expected.extend(
            hits.into_iter()
                .map(|(percentage, instruction_list)| StateInstructions {
                    percentage,
                    instruction_list,
                }),
        );
        assert_eq!(expected, branches);
    }
}

#[test]
fn test_confusion_damage_uses_the_modified_stats() {
    let mut reflect = State::default();
    reflect.side_one.side_conditions.reflect = 1;

    let mut thick_club = State::default();
    let marowak = thick_club.side_one.get_active();
    marowak.id = PokemonName::MAROWAK;
    marowak.item = Items::THICKCLUB;
    marowak.attack = 200;
    marowak.defense = 198;

    let mut overflow = thick_club.clone();
    overflow.side_one.get_active().attack = 258;
    overflow.side_one.attack_boost = 2;

    let mut metal_powder = State::default();
    let ditto = metal_powder.side_one.get_active();
    ditto.id = PokemonName::DITTO;
    ditto.item = Items::METALPOWDER;

    for (mut state, damage) in [
        (reflect, 18),
        (thick_club, 70),
        (overflow, 3),
        (metal_powder, 24),
    ] {
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);
        state.side_one.get_active().speed = 200;
        state
            .side_one
            .get_active()
            .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
        state
            .side_two
            .get_active()
            .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);

        let branches = generate_with_first_moves(&mut state);

        let attempt =
            Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::CONFUSION,
                amount: 1,
            });
        assert_eq!(
            vec![
                StateInstructions {
                    percentage: 50.0,
                    instruction_list: vec![
                        attempt.clone(),
                        damage_side(SideReference::SideOne, damage),
                    ],
                },
                StateInstructions {
                    percentage: 50.0,
                    instruction_list: vec![attempt],
                },
            ],
            branches
        );
    }
}
