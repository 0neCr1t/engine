#![cfg(feature = "gen1")]

use poke_engine::choices::{Choices, MoveCategory, MOVES};
use poke_engine::engine::generate_instructions::{
    calculate_damage_rolls, generate_instructions_from_move_pair, moves_first, MAX_SLEEP_TURNS,
};
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeDamageDealtDamageInstruction,
    ChangeDamageDealtMoveCategoryInstruction, ChangeSideConditionInstruction,
    ChangeStatusInstruction, ChangeVolatileStatusDurationInstruction, DamageInstruction,
    DecrementRestTurnsInstruction, HealInstruction, Instruction, RemoveVolatileStatusInstruction,
    SetSleepTurnsInstruction, StateInstructions, SwitchInstruction,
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
fn test_bodyslam_cannot_paralyze_normal_type() {
    let mut state = State::default();
    state.side_two.get_active().types.0 = PokemonType::NORMAL;
    state.side_two.get_active().hp = 500;
    state.side_two.get_active().maxhp = 500;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::BODYSLAM,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount: 100,
        })],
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
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 1,
            })],
        },
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 1,
            })],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_same_speed_branch_with_residuals() {
    let mut state = State::default();
    state.side_one.get_active().speed = 100;
    state.side_one.get_active().hp = 1;
    state.side_one.get_active().status = PokemonStatus::BURN;
    state.side_two.get_active().speed = 100;
    state.side_two.get_active().hp = 1;
    state.side_two.get_active().status = PokemonStatus::BURN;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::POUND,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 1,
            })],
        },
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 1,
            })],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_same_speed_branch_with_residuals_for_both_sides() {
    let mut state = State::default();
    state.side_one.get_active().speed = 100;
    state.side_one.get_active().hp = 100;
    state.side_one.get_active().status = PokemonStatus::BURN;
    state.side_two.get_active().speed = 100;
    state.side_two.get_active().hp = 100;
    state.side_two.get_active().status = PokemonStatus::BURN;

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
                    damage_amount: 24,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 6,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 24,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 6,
                }),
            ],
        },
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 24,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 6,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 24,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 6,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_thunderbolt_cannot_paralyze_electric_type() {
    let mut state = State::default();
    state.side_two.get_active().types.0 = PokemonType::ELECTRIC;
    state.side_two.get_active().hp = 500;
    state.side_two.get_active().maxhp = 500;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::THUNDERBOLT,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount: 37,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_thunderwave_can_paralyze_electric_type() {
    let mut state = State::default();
    state.side_two.get_active().types.0 = PokemonType::ELECTRIC;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::THUNDERWAVE,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: SideReference::SideTwo,
            pokemon_index: PokemonIndex::P0,
            old_status: PokemonStatus::NONE,
            new_status: PokemonStatus::PARALYZE,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_thunderwave_can_paralyze_normal_type() {
    let mut state = State::default();
    state.side_two.get_active().types.0 = PokemonType::NORMAL;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::THUNDERWAVE,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: SideReference::SideTwo,
            pokemon_index: PokemonIndex::P0,
            old_status: PokemonStatus::NONE,
            new_status: PokemonStatus::PARALYZE,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_paralysis_nullify_ignores_paralysis() {
    let mut state = State::default();
    state.side_one.get_active().speed = 100;
    state.side_one.speed_boost = 2;
    state.side_one.get_active().status = PokemonStatus::PARALYZE;
    state.side_two.get_active().speed = 195;

    let s1_choice = MOVES.get(&Choices::TACKLE).unwrap().clone();
    let s2_choice = MOVES.get(&Choices::TACKLE).unwrap().clone();

    let moves_first_before = moves_first(&state, &s1_choice, &s2_choice);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::GEN1PARALYSISNULLIFY);
    let moves_first_after_volatile = moves_first(&state, &s1_choice, &s2_choice);

    assert_ne!(moves_first_before, moves_first_after_volatile);
}

#[test]
fn test_gen1_swordsdance_while_burned_volatile_increases_damage() {
    let mut state = State::default();
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::GEN1BURNNULLIFY);
    state.side_one.get_active().status = PokemonStatus::BURN;
    state.side_one.attack_boost = 2;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 95,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 6,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_gen1_swordsdance_while_burned_sets_burn_nullify_volatile() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::BURN;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SWORDSDANCE,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Attack,
                amount: 2,
            }),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::GEN1BURNNULLIFY,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 6,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_does_not_set_burn_nullify_if_already_exists() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::BURN;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::GEN1BURNNULLIFY);

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SWORDSDANCE,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Attack,
                amount: 2,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 6,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_gen1_agility_while_paralyzed_sets_paralysis_nullify_volatile() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::PARALYZE;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::AGILITY,
        Choices::SPLASH,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 25.0,
            instruction_list: vec![],
        },
        StateInstructions {
            percentage: 75.0,
            instruction_list: vec![
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: 2,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::GEN1PARALYSISNULLIFY,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_does_not_set_paralysisnullify_if_already_exists() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::PARALYZE;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::GEN1PARALYSISNULLIFY);

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::AGILITY,
        Choices::SPLASH,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 25.0,
            instruction_list: vec![],
        },
        StateInstructions {
            percentage: 75.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Speed,
                amount: 2,
            })],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_gen1_agility_while_burned_does_not_set_burn_nullify_volatile() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::BURN;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::AGILITY,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Speed,
                amount: 2,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 6,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_reflect_halves_physical_damage_as_volatile() {
    let mut state = State::default();
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::REFLECT);

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount: 24,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_reflect_and_lightscreen_set_volatiles_instead_of_sideconditions() {
    let mut state = State::default();

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::REFLECT,
        Choices::LIGHTSCREEN,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::LIGHTSCREEN,
            }),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::REFLECT,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_light_screen_doubles_special_defense_as_volatile() {
    let mut state = State::default();
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::LIGHTSCREEN);

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::WATERGUN,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount: 16,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_thunderwave_into_substitute() {
    let mut state = State::default();
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 20;

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::THUNDERWAVE, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: SideReference::SideTwo,
            pokemon_index: PokemonIndex::P0,
            old_status: PokemonStatus::NONE,
            new_status: PokemonStatus::PARALYZE,
        })]),
        vec_of_instructions
    );
}

#[test]
fn test_sleep_powder_into_substitute() {
    let mut state = state_with_substituted_target(100);

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::SLEEPPOWDER, Choices::SPLASH);

    let expected_instructions = vec![
        StateInstructions {
            percentage: 25.0,
            instruction_list: vec![],
        },
        StateInstructions {
            percentage: 75.0,
            instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideTwo,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::SLEEP,
            })],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_leech_seed_into_substitute_drains_the_pokemon_behind_it() {
    let mut state = state_with_substituted_target(100);
    state.side_one.get_active().hp = 50;
    state.side_one.get_active().speed = 200;

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::LEECHSEED, Choices::SPLASH);

    let expected_instructions = vec![
        StateInstructions {
            percentage: 10.000002,
            instruction_list: vec![],
        },
        StateInstructions {
            percentage: 90.0,
            instruction_list: vec![
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::LEECHSEED,
                }),
                damage_side_two(25),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 25,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_substitute_blocks_poison_and_stat_drop_moves() {
    for blocked_move in [Choices::TOXIC, Choices::POISONPOWDER, Choices::GROWL] {
        let mut state = state_with_substituted_target(100);

        let vec_of_instructions =
            generate_with_round_trip(&mut state, blocked_move, Choices::SPLASH);

        assert_eq!(
            single_branch(vec![]),
            vec_of_instructions,
            "{:?}",
            blocked_move
        );
    }
}

#[test]
fn test_substitute_blocks_secondary_burn_freeze_and_paralysis() {
    for damaging_move in [
        Choices::FLAMETHROWER,
        Choices::ICEBEAM,
        Choices::THUNDERBOLT,
    ] {
        let mut state = state_with_substituted_target(100);

        let vec_of_instructions =
            generate_with_round_trip(&mut state, damaging_move, Choices::SPLASH);

        assert_eq!(
            single_branch(vec![damage_side_two_substitute(74)]),
            vec_of_instructions,
            "{:?}",
            damaging_move
        );
    }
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
fn test_counter_into_normal_move() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::COUNTER,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 48,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideOne,
                damage_change: 48,
            }),
            record_uncounterable_move(SideReference::SideTwo),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 96,
            }),
            record_damage(SideReference::SideTwo, 96),
            record_damage(SideReference::SideOne, -48),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_counter_into_fighting_move() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::KARATECHOP,
        Choices::COUNTER,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 61,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideOne,
                damage_change: 61,
            }),
            record_uncounterable_move(SideReference::SideTwo),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 100,
            }),
            record_damage(SideReference::SideTwo, 100),
            record_damage(SideReference::SideOne, -61),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_counter_into_flying_move_fails() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::DRILLPECK,
        Choices::COUNTER,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            record_uncounterable_move(SideReference::SideOne),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 63,
            }),
            record_damage(SideReference::SideOne, 63),
            record_uncounterable_move(SideReference::SideTwo),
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
fn test_gen1_bite_flinch_with_counter() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::BITE,
        Choices::COUNTER,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 90.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 72,
                }),
                Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_change: 72,
                }),
                record_uncounterable_move(SideReference::SideTwo),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 100,
                }),
                record_damage(SideReference::SideTwo, 100),
                record_damage(SideReference::SideOne, -72),
            ],
        },
        StateInstructions {
            percentage: 10.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 72,
                }),
                Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_change: 72,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::FLINCH,
                }),
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::FLINCH,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_special_attack_boosts_defense() {
    let mut state = State::default();

    let un_boosted_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::WATERGUN,
        Choices::SPLASH,
    );

    state.side_two.special_attack_boost = 1;

    let boosted_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::WATERGUN,
        Choices::SPLASH,
    );

    assert_ne!(un_boosted_instructions, boosted_instructions);
}

#[test]
fn test_cannot_use_move_when_waking_from_sleep() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    state.side_one.get_active().sleep_turns = MAX_SLEEP_TURNS;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::TACKLE,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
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
                previous_turns: 7,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_cannot_use_move_after_waking_when_only_a_chance_to_wake_up() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    state.side_one.get_active().sleep_turns = 5;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::TACKLE,
        Choices::SPLASH,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 50.0,
            instruction_list: vec![Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                new_turns: 6,
                previous_turns: 5,
            })],
        },
        StateInstructions {
            percentage: 50.0,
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
                    previous_turns: 5,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_sleep_can_end_on_the_first_turn() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::SLEEP;

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::TACKLE, Choices::SPLASH);

    let expected_instructions = vec![
        StateInstructions {
            percentage: 85.71429,
            instruction_list: vec![Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                new_turns: 1,
                previous_turns: 0,
            })],
        },
        StateInstructions {
            percentage: 14.285715,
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
                    previous_turns: 0,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_sleep_lasts_one_to_seven_turns_with_equal_chance() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    let mut chance_still_asleep = 1.0;

    for turns_lost in 0..7 {
        state.side_one.get_active().sleep_turns = turns_lost;

        let branches = generate_with_round_trip(&mut state, Choices::TACKLE, Choices::SPLASH);

        let mut chance_to_wake = 0.0;
        for branch in &branches {
            for instruction in &branch.instruction_list {
                assert!(!matches!(instruction, Instruction::Damage(_)));
                if matches!(instruction, Instruction::ChangeStatus(_)) {
                    chance_to_wake += branch.percentage / 100.0;
                }
            }
        }
        let chance_to_wake_now = chance_still_asleep * chance_to_wake;
        assert!((chance_to_wake_now - 1.0 / 7.0_f32).abs() < 0.0001);
        chance_still_asleep -= chance_to_wake_now;
    }

    assert!(chance_still_asleep.abs() < 0.0001);
}

#[test]
fn test_foe_acts_once_when_a_sleeping_pokemon_selects_a_missable_move() {
    let mut state = State::default();
    state.side_one.get_active().speed = 200;
    state.side_one.get_active().status = PokemonStatus::SLEEP;

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::HYDROPUMP, Choices::POUND);

    let pound = Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideOne,
        damage_amount: 48,
    });
    let expected_instructions = vec![
        StateInstructions {
            percentage: 85.71429,
            instruction_list: vec![
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 1,
                    previous_turns: 0,
                }),
                pound.clone(),
            ],
        },
        StateInstructions {
            percentage: 14.285715,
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
                    previous_turns: 0,
                }),
                pound,
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_confused_sleeping_pokemon_does_not_hit_itself() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::CONFUSION);

    let branches = generate_with_round_trip(&mut state, Choices::TACKLE, Choices::SPLASH);

    assert_eq!(2, branches.len());
    assert!(!branches
        .iter()
        .flat_map(|branch| &branch.instruction_list)
        .any(|instruction| matches!(instruction, Instruction::Damage(_))));
}

#[test]
fn test_rest_wake_up_cannot_use_move() {
    let mut state = State::default();
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    state.side_one.get_active().rest_turns = 1;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::TACKLE,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::SLEEP,
                new_status: PokemonStatus::NONE,
            }),
            Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                side_ref: SideReference::SideOne,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_using_rest_sets_rest_turns_to_2() {
    let mut state = State::default();
    state.side_one.get_active().hp = 1;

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
                new_turns: 2,
                previous_turns: 0,
            }),
            Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 99,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_rest_loses_two_turns() {
    let mut state = State::default();
    state.side_one.get_active().hp = 1;
    let rest = generate_with_round_trip(&mut state, Choices::REST, Choices::SPLASH);
    state.apply_instructions(&rest[0].instruction_list);

    for turn in 0..2 {
        let branches = generate_with_round_trip(&mut state, Choices::TACKLE, Choices::SPLASH);

        assert_eq!(1, branches.len());
        assert_eq!(100.0, branches[0].percentage);
        assert!(!branches[0]
            .instruction_list
            .iter()
            .any(|instruction| matches!(instruction, Instruction::Damage(_))));
        state.apply_instructions(&branches[0].instruction_list);
        let expected_status = [PokemonStatus::SLEEP, PokemonStatus::NONE][turn];
        assert_eq!(expected_status, state.side_one.get_active().status);
    }
}

#[test]
fn test_persion_using_slash_guaranteed_crit() {
    let mut state = State::default();
    state.side_one.get_active().id = PokemonName::PERSIAN;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SLASH,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount: 100,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_persion_using_pound_rolls_crit() {
    let mut state = State::default();
    state.side_one.get_active().id = PokemonName::PERSIAN;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::SPLASH,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 77.64706,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 48,
            })],
        },
        StateInstructions {
            percentage: 22.352942,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 94,
            })],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_using_reflect() {
    let mut state = State::default();

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::REFLECT,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.00,
        instruction_list: vec![Instruction::ApplyVolatileStatus(
            ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::REFLECT,
            },
        )],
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
fn test_counter_hits_ghost_type() {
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
            record_uncounterable_move(SideReference::SideOne),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 64,
            }),
            record_damage(SideReference::SideOne, 64),
            record_damage(SideReference::SideTwo, -32),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_crit_roll_ignores_reflect() {
    let mut state = State::default();
    state.side_one.get_active().id = PokemonName::PERSIAN;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::REFLECT);

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::SPLASH,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 77.64706,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 24,
            })],
        },
        StateInstructions {
            percentage: 22.352942,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 94,
            })],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_crit_roll_ignores_own_boost() {
    let mut state = State::default();
    state.side_one.get_active().id = PokemonName::PERSIAN;
    state.side_one.attack_boost = 1;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::SPLASH,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 77.64706,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 72,
            })],
        },
        StateInstructions {
            percentage: 22.352942,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 94,
            })],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_crit_roll_ignores_other_boost() {
    let mut state = State::default();
    state.side_one.get_active().id = PokemonName::PERSIAN;
    state.side_two.defense_boost = 1;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::SPLASH,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 77.64706,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 33,
            })],
        },
        StateInstructions {
            percentage: 22.352942,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 94,
            })],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_crit_roll_ignores_other_boost_negative_boost() {
    let mut state = State::default();
    state.side_one.get_active().id = PokemonName::PERSIAN;
    state.side_two.defense_boost = -1;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::SPLASH,
    );

    let expected_instructions = vec![
        StateInstructions {
            percentage: 77.64706,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 72,
            })],
        },
        StateInstructions {
            percentage: 22.352942,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 94,
            })],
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
fn test_hyperbeam_does_not_set_mustrecharge_on_ko() {
    let mut state = State::default();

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
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 100,
            })],
        },
    ];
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

fn generate_with_round_trip(
    state: &mut State,
    move_one: Choices,
    move_two: Choices,
) -> Vec<StateInstructions> {
    let instructions = set_moves_on_pkmn_and_call_generate_instructions(state, move_one, move_two);
    assert_branches_round_trip(state, &instructions);
    instructions
}

fn generate_with_choices(
    state: &mut State,
    side_one_move: &MoveChoice,
    side_two_move: &MoveChoice,
) -> Vec<StateInstructions> {
    let instructions =
        generate_instructions_with_state_assertion(state, side_one_move, side_two_move);
    assert_branches_round_trip(state, &instructions);
    instructions
}

fn assert_branches_round_trip(state: &mut State, branches: &[StateInstructions]) {
    let before_state_string = format!("{:?}", state);
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before_state_string, format!("{:?}", state));
    }
}

fn state_with_bulky_target() -> State {
    let mut state = State::default();
    state.side_two.get_active().hp = 400;
    state.side_two.get_active().maxhp = 400;
    state
}

fn state_with_substituted_target(substitute_health: i16) -> State {
    let mut state = state_with_bulky_target();
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = substitute_health;
    state
}

fn damage_side_two(damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideTwo,
        damage_amount,
    })
}

fn damage_side_two_substitute(damage_amount: i16) -> Instruction {
    Instruction::DamageSubstitute(DamageInstruction {
        side_ref: SideReference::SideTwo,
        damage_amount,
    })
}

fn remove_side_two_substitute() -> Instruction {
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref: SideReference::SideTwo,
        volatile_status: PokemonVolatileStatus::SUBSTITUTE,
    })
}

fn single_branch(instruction_list: Vec<Instruction>) -> Vec<StateInstructions> {
    vec![StateInstructions {
        percentage: 100.0,
        instruction_list,
    }]
}

fn super_fang_branches(instruction_list: Vec<Instruction>) -> Vec<StateInstructions> {
    vec![
        StateInstructions {
            percentage: 10.000002,
            instruction_list: vec![],
        },
        StateInstructions {
            percentage: 90.0,
            instruction_list,
        },
    ]
}

#[test]
fn test_night_shade_deals_user_level_to_a_normal_type() {
    let mut state = state_with_bulky_target();
    state.side_one.get_active().level = 68;
    state.side_two.get_active().types.0 = PokemonType::NORMAL;

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::NIGHTSHADE, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![damage_side_two(68)]),
        vec_of_instructions
    );
}

#[test]
fn test_super_fang_halves_the_current_hp_of_a_ghost_type() {
    let mut state = state_with_bulky_target();
    state.side_two.get_active().hp = 303;
    state.side_two.get_active().types.0 = PokemonType::GHOST;

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::SUPERFANG, Choices::SPLASH);

    assert_eq!(
        super_fang_branches(vec![damage_side_two(151)]),
        vec_of_instructions
    );
}

#[test]
fn test_fixed_damage_is_capped_at_the_target_hp() {
    let mut state = state_with_bulky_target();
    state.side_two.get_active().hp = 50;

    let seismic_toss = generate_with_round_trip(&mut state, Choices::SEISMICTOSS, Choices::SPLASH);
    let night_shade = generate_with_round_trip(&mut state, Choices::NIGHTSHADE, Choices::SPLASH);

    assert_eq!(single_branch(vec![damage_side_two(50)]), seismic_toss);
    assert_eq!(single_branch(vec![damage_side_two(50)]), night_shade);
}

#[test]
fn test_seismic_toss_breaks_a_weak_substitute_without_hurting_its_owner() {
    let mut state = state_with_substituted_target(60);

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::SEISMICTOSS, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            damage_side_two_substitute(60),
            remove_side_two_substitute(),
        ]),
        vec_of_instructions
    );
}

#[test]
fn test_seismic_toss_takes_the_user_level_from_a_strong_substitute() {
    let mut state = state_with_substituted_target(150);

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::SEISMICTOSS, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![damage_side_two_substitute(100)]),
        vec_of_instructions
    );
}

#[test]
fn test_seismic_toss_without_substitute_deals_the_user_level() {
    let mut state = state_with_bulky_target();

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::SEISMICTOSS, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![damage_side_two(100)]),
        vec_of_instructions
    );
}

#[test]
fn test_night_shade_goes_to_the_substitute() {
    let mut state = state_with_substituted_target(60);

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::NIGHTSHADE, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            damage_side_two_substitute(60),
            remove_side_two_substitute(),
        ]),
        vec_of_instructions
    );
}

#[test]
fn test_super_fang_damages_the_substitute_by_half_the_hp_behind_it() {
    let mut state = state_with_substituted_target(150);
    state.side_two.get_active().hp = 101;

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::SUPERFANG, Choices::SPLASH);

    assert_eq!(
        super_fang_branches(vec![damage_side_two_substitute(50)]),
        vec_of_instructions
    );
}

#[test]
fn test_fixed_damage_misses_a_digging_target() {
    let mut state = state_with_bulky_target();
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::DIG);

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::NIGHTSHADE, Choices::SPLASH);

    assert_eq!(single_branch(vec![]), vec_of_instructions);
}

#[test]
fn test_calculate_damage_matches_the_fixed_damage_instructions() {
    for (move_id, target_hp, expected_damage) in [
        (Choices::SEISMICTOSS, 400, 100),
        (Choices::NIGHTSHADE, 400, 100),
        (Choices::SUPERFANG, 303, 151),
        (Choices::SUPERFANG, 1, 1),
    ] {
        let mut state = state_with_bulky_target();
        state.side_two.get_active().hp = target_hp;

        let damage_rolls = calculate_damage_rolls(
            state.clone(),
            &SideReference::SideOne,
            MOVES.get(&move_id).unwrap().clone(),
            MOVES.get(&Choices::SPLASH).unwrap(),
        );
        let vec_of_instructions = generate_with_round_trip(&mut state, move_id, Choices::SPLASH);

        assert_eq!(Some(vec![expected_damage]), damage_rolls);
        assert_eq!(
            vec![damage_side_two(expected_damage)],
            vec_of_instructions.last().unwrap().instruction_list
        );
    }
}

#[test]
fn test_counter_returns_twice_the_seismic_toss_damage() {
    let mut state = state_with_bulky_target();
    state.use_damage_dealt = true;
    state.side_one.get_active().hp = 400;
    state.side_one.get_active().maxhp = 400;

    let vec_of_instructions =
        generate_with_round_trip(&mut state, Choices::SEISMICTOSS, Choices::COUNTER);

    assert_eq!(
        single_branch(vec![
            damage_side_two(100),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideOne,
                damage_change: 100,
            }),
            record_uncounterable_move(SideReference::SideTwo),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 200,
            }),
            record_damage(SideReference::SideTwo, 200),
            record_damage(SideReference::SideOne, -100),
        ]),
        vec_of_instructions
    );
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

        let branches =
            generate_instructions_with_state_assertion(&mut state, &side_one_move, &side_two_move);

        assert_eq!(
            single_branch(vec![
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
                    damage_amount: 6,
                }),
            ]),
            branches
        );
        state.apply_instructions(&branches[0].instruction_list);
        assert_eq!(state.get_side(&recharging_side).get_active().hp, 94);
        state.reverse_instructions(&branches[0].instruction_list);
        assert_eq!(before, format!("{:?}", state));
    }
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
        state
            .get_side(&fainted_side.get_other_side())
            .get_active()
            .status = PokemonStatus::POISON;
        let side = state.get_side(&fainted_side);
        side.get_active().hp = 0;
        side.pokemon[PokemonIndex::P1].status = PokemonStatus::POISON;
        let before = format!("{:?}", state);

        let branches =
            generate_instructions_with_state_assertion(&mut state, &side_one_move, &side_two_move);

        assert_eq!(
            single_branch(vec![Instruction::Switch(SwitchInstruction {
                side_ref: fainted_side,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })]),
            branches
        );
        state.apply_instructions(&branches[0].instruction_list);
        state.reverse_instructions(&branches[0].instruction_list);
        assert_eq!(before, format!("{:?}", state));
    }
}

fn damage_side_one(damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideOne,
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

fn state_with_faster_side_one() -> State {
    let mut state = State::default();
    state.side_one.get_active().speed = 200;
    state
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
            let mut state = state_with_faster_side_one();
            state.side_one.get_active().hp = 5;
            afflict(&mut state.side_one);
            poison(&mut state.side_two);

            let branches = generate_with_round_trip(&mut state, Choices::SPLASH, slower_move);

            assert_eq!(single_branch(vec![damage_side_one(5)]), branches);
        }
    }
}

#[test]
fn test_knocking_out_the_foe_avoids_the_residuals() {
    for afflict in [burn, poison, toxic, leech_seed] {
        let mut state = state_with_faster_side_one();
        state.side_two.get_active().hp = 1;
        afflict(&mut state.side_one);
        poison(&mut state.side_two);

        let branches =
            generate_with_round_trip(&mut state, Choices::SEISMICTOSS, Choices::SWORDSDANCE);

        assert_eq!(single_branch(vec![damage_side_two(1)]), branches);
    }
}

#[test]
fn test_residuals_follow_each_action_and_keep_their_total() {
    let mut state = state_with_faster_side_one();
    for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
        let side = state.get_side(&side_ref);
        side.get_active().hp = 50;
        poison(side);
        leech_seed(side);
    }

    let branches = generate_with_round_trip(&mut state, Choices::SPLASH, Choices::SEISMICTOSS);

    assert_eq!(
        single_branch(vec![
            damage_side_one(6),
            damage_side_one(6),
            Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideTwo,
                heal_amount: 6,
            }),
            damage_side_one(38),
        ]),
        branches
    );

    let branches = generate_with_round_trip(&mut state, Choices::SPLASH, Choices::SPLASH);

    assert_eq!(1, branches.len());
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(44, state.side_one.get_active().hp);
    assert_eq!(44, state.side_two.get_active().hp);
}

#[test]
fn test_toxic_and_leech_seed_follow_the_action_in_that_order() {
    let mut state = state_with_faster_side_one();
    toxic(&mut state.side_one);
    leech_seed(&mut state.side_one);
    state.side_one.side_conditions.toxic_count = 1;

    let branches = generate_with_round_trip(&mut state, Choices::SPLASH, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            damage_side_one(12),
            Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                side_ref: SideReference::SideOne,
                side_condition: PokemonSideCondition::ToxicCount,
                amount: 1,
            }),
            damage_side_one(6),
        ]),
        branches
    );
}

#[test]
fn test_residuals_reach_a_pokemon_that_cannot_act() {
    let mut frozen = state_with_faster_side_one();
    frozen.side_one.get_active().status = PokemonStatus::FREEZE;
    leech_seed(&mut frozen.side_one);

    let branches =
        generate_with_round_trip(&mut frozen, Choices::SWORDSDANCE, Choices::SWORDSDANCE);

    assert_eq!(
        single_branch(vec![damage_side_one(6), boost_side_two_attack()]),
        branches
    );

    let mut flinched = state_with_faster_side_one();
    poison(&mut flinched.side_one);
    flinched
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::FLINCH);

    let branches =
        generate_with_round_trip(&mut flinched, Choices::SWORDSDANCE, Choices::SWORDSDANCE);

    assert_eq!(
        single_branch(vec![
            damage_side_one(6),
            boost_side_two_attack(),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::FLINCH,
            }),
        ]),
        branches
    );
}

fn boost_side_two_attack() -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref: SideReference::SideTwo,
        stat: PokemonBoostableStat::Attack,
        amount: 2,
    })
}

#[test]
fn test_residuals_after_hurting_itself_cancel_the_slower_action() {
    let mut state = state_with_faster_side_one();
    state.side_one.get_active().hp = 40;
    poison(&mut state.side_one);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::CONFUSION);

    let branches = generate_with_round_trip(&mut state, Choices::SPLASH, Choices::SWORDSDANCE);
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
                    damage_side_one(35),
                    damage_side_one(5)
                ],
            },
            StateInstructions {
                percentage: 50.0,
                instruction_list: vec![
                    one_more_attempt,
                    damage_side_one(6),
                    boost_side_two_attack()
                ],
            },
        ],
        branches
    );
}

#[test]
fn test_explosion_ends_the_turn_without_residuals() {
    let mut state = state_with_faster_side_one();
    state.side_two.get_active().hp = 700;
    state.side_two.get_active().maxhp = 700;
    burn(&mut state.side_one);
    poison(&mut state.side_two);

    let branches = generate_with_round_trip(&mut state, Choices::EXPLOSION, Choices::SWORDSDANCE);

    for branch in branches {
        assert_eq!(2, branch.instruction_list.len(), "{:?}", branch);
        assert_eq!(damage_side_one(100), branch.instruction_list[0]);
        assert!(matches!(
            branch.instruction_list[1],
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                ..
            })
        ));
    }
}

#[test]
fn test_explosion_cancels_the_slower_status_move() {
    for slower_move in [
        Choices::SWORDSDANCE,
        Choices::REST,
        Choices::RECOVER,
        Choices::SUBSTITUTE,
    ] {
        let mut state = state_with_faster_side_one();
        state.side_two.get_active().hp = 700;
        state.side_two.get_active().maxhp = 800;

        let branches = generate_with_round_trip(&mut state, Choices::EXPLOSION, slower_move);

        for branch in branches {
            assert_eq!(2, branch.instruction_list.len(), "{:?}", slower_move);
            assert!(branch
                .instruction_list
                .iter()
                .all(|instruction| matches!(instruction, Instruction::Damage(_))));
        }
    }
}

#[test]
fn test_status_from_the_slower_side_waits_until_the_next_action() {
    for (speed, residual) in [(50, None), (200, Some(damage_side_two(6)))] {
        let mut state = State::default();
        state.side_one.get_active().speed = speed;

        let branches = generate_with_round_trip(&mut state, Choices::LEECHSEED, Choices::SPLASH);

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
fn test_two_turn_move_takes_the_residual_on_both_turns() {
    let mut state = state_with_faster_side_one();
    burn(&mut state.side_one);

    let charge = generate_with_round_trip(&mut state, Choices::SOLARBEAM, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::SOLARBEAM,
            }),
            damage_side_one(6),
        ]),
        charge
    );

    state.side_two.get_active().hp = 700;
    state.side_two.get_active().maxhp = 700;
    state.apply_instructions(&charge[0].instruction_list);
    let release = generate_with_round_trip(&mut state, Choices::SOLARBEAM, Choices::SPLASH);

    for branch in release {
        assert_eq!(Some(&damage_side_one(6)), branch.instruction_list.last());
    }
}

#[test]
fn test_switching_in_takes_the_status_damage_before_the_foe_acts() {
    let mut state = State::default();
    leech_seed(&mut state.side_one);
    state.side_one.pokemon[PokemonIndex::P1].status = PokemonStatus::BURN;
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SWORDSDANCE);
    let own_switch = MoveChoice::Switch(PokemonIndex::P1);
    let leave_and_burn = |damage_amount| {
        vec![
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::LEECHSEED,
            }),
            switch_to_first_reserve(SideReference::SideOne),
            damage_side_one(damage_amount),
        ]
    };

    let branches = generate_with_choices(
        &mut state,
        &own_switch,
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    let mut expected = leave_and_burn(6);
    expected.push(boost_side_two_attack());
    assert_eq!(single_branch(expected), branches);

    state.side_one.pokemon[PokemonIndex::P1].hp = 5;
    let branches = generate_with_choices(
        &mut state,
        &own_switch,
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    assert_eq!(single_branch(leave_and_burn(5)), branches);
}

#[test]
fn test_fainting_on_entry_cancels_the_slower_switch() {
    let mut state = state_with_faster_side_one();
    state.side_one.pokemon[PokemonIndex::P1].status = PokemonStatus::POISON;
    state.side_one.pokemon[PokemonIndex::P1].hp = 5;
    let switch = MoveChoice::Switch(PokemonIndex::P1);

    let branches = generate_with_choices(&mut state, &switch, &switch);

    assert_eq!(
        single_branch(vec![
            switch_to_first_reserve(SideReference::SideOne),
            damage_side_one(5),
        ]),
        branches
    );
}

#[test]
fn test_replacing_both_fainted_pokemon_takes_no_residual() {
    let mut state = state_with_faster_side_one();
    for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
        let side = state.get_side(&side_ref);
        side.get_active().hp = 0;
        side.pokemon[PokemonIndex::P1].status = PokemonStatus::POISON;
    }
    let switch = MoveChoice::Switch(PokemonIndex::P1);

    let branches = generate_with_choices(&mut state, &switch, &switch);

    assert_eq!(
        single_branch(vec![
            switch_to_first_reserve(SideReference::SideOne),
            switch_to_first_reserve(SideReference::SideTwo),
        ]),
        branches
    );
}

fn recharge_side_one() -> Instruction {
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref: SideReference::SideOne,
        volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
    })
}

fn state_recharging_against_a_dying_poisoned_foe() -> State {
    let mut state = State::default();
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::MUSTRECHARGE);
    state.side_one.get_active().speed = 50;
    poison(&mut state.side_two);
    state.side_two.get_active().hp = 3;
    state
}

#[test]
fn test_recharge_waits_when_the_foe_faints_before_it() {
    let mut state = state_recharging_against_a_dying_poisoned_foe();
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);

    let knockout = generate_with_choices(
        &mut state,
        &MoveChoice::None,
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );
    assert_eq!(
        single_branch(vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount: 3,
        })]),
        knockout
    );
    state.apply_instructions(&knockout[0].instruction_list);

    let replacement = generate_with_choices(
        &mut state,
        &MoveChoice::None,
        &MoveChoice::Switch(PokemonIndex::P1),
    );
    assert_eq!(
        single_branch(vec![switch_to_first_reserve(SideReference::SideTwo)]),
        replacement
    );
    state.apply_instructions(&replacement[0].instruction_list);

    assert_eq!(
        single_branch(vec![recharge_side_one()]),
        generate_with_choices(&mut state, &MoveChoice::None, &MoveChoice::None)
    );
}

#[test]
fn test_flinch_cancels_the_recharge_even_if_the_foe_faints_afterwards() {
    let mut state = state_recharging_against_a_dying_poisoned_foe();
    state.side_one.get_active().hp = 500;
    state.side_one.get_active().maxhp = 500;
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::HEADBUTT);
    let flinch = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref: SideReference::SideOne,
        volatile_status: PokemonVolatileStatus::FLINCH,
    });

    let branches = generate_with_choices(
        &mut state,
        &MoveChoice::None,
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );
    assert!(branches
        .iter()
        .any(|branch| branch.instruction_list.contains(&flinch)));
    for branch in &branches {
        assert_eq!(
            branch.instruction_list.contains(&flinch),
            branch.instruction_list.contains(&recharge_side_one()),
            "{:?}",
            branch
        );
    }
}

fn record_damage(side_ref: SideReference, damage_change: i16) -> Instruction {
    Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
        side_ref,
        damage_change,
    })
}

fn record_uncounterable_move(side_ref: SideReference) -> Instruction {
    Instruction::ChangeDamageDealtMoveCatagory(ChangeDamageDealtMoveCategoryInstruction {
        side_ref,
        move_category: MoveCategory::Status,
        previous_move_category: MoveCategory::Physical,
    })
}

fn damage_side_one_substitute(damage_amount: i16) -> Instruction {
    Instruction::DamageSubstitute(DamageInstruction {
        side_ref: SideReference::SideOne,
        damage_amount,
    })
}

fn remove_side_one_substitute() -> Instruction {
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref: SideReference::SideOne,
        volatile_status: PokemonVolatileStatus::SUBSTITUTE,
    })
}

fn side_one_confusion_attempt() -> Instruction {
    Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
        side_ref: SideReference::SideOne,
        volatile_status: PokemonVolatileStatus::CONFUSION,
        amount: 1,
    })
}

fn accuracy_branches(
    miss_chance: f32,
    miss: Vec<Instruction>,
    hit_chance: f32,
    hit: Vec<Instruction>,
) -> Vec<StateInstructions> {
    vec![
        StateInstructions {
            percentage: miss_chance,
            instruction_list: miss,
        },
        StateInstructions {
            percentage: hit_chance,
            instruction_list: hit,
        },
    ]
}

fn break_side_two_substitute(substitute_health: i16) -> Vec<Instruction> {
    vec![
        damage_side_two_substitute(substitute_health),
        remove_side_two_substitute(),
    ]
}

fn state_attacking_a_substitute(substitute_health: i16) -> State {
    let mut state = state_with_substituted_target(substitute_health);
    state.side_one.get_active().speed = 200;
    state.side_one.get_active().hp = 50;
    state
}

#[test]
fn test_confusion_damage_behind_a_substitute_goes_to_the_foes_substitute() {
    for (foe_substitute, self_hit) in [
        (0, vec![]),
        (500, vec![damage_side_two_substitute(35)]),
        (20, break_side_two_substitute(20)),
    ] {
        let mut state = state_with_faster_side_one();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_one.substitute_health = 60;
        if foe_substitute > 0 {
            state
                .side_two
                .volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
            state.side_two.substitute_health = foe_substitute;
        }

        let branches = generate_with_round_trip(&mut state, Choices::SWORDSDANCE, Choices::SPLASH);

        assert_eq!(
            vec![
                StateInstructions {
                    percentage: 50.0,
                    instruction_list: [vec![side_one_confusion_attempt()], self_hit].concat(),
                },
                StateInstructions {
                    percentage: 50.0,
                    instruction_list: vec![
                        side_one_confusion_attempt(),
                        Instruction::Boost(BoostInstruction {
                            side_ref: SideReference::SideOne,
                            stat: PokemonBoostableStat::Attack,
                            amount: 2,
                        }),
                    ],
                },
            ],
            branches
        );
    }
}

#[test]
fn test_explosion_breaking_a_substitute_leaves_the_user_standing() {
    for choice in [Choices::EXPLOSION, Choices::SELFDESTRUCT] {
        let mut state = state_attacking_a_substitute(20);

        let branches = generate_with_round_trip(&mut state, choice, Choices::SPLASH);

        assert_eq!(single_branch(break_side_two_substitute(20)), branches);
    }
}

#[test]
fn test_explosion_faints_the_user_unless_it_breaks_a_substitute() {
    let mut surviving = state_attacking_a_substitute(1000);
    let mut absent = state_with_bulky_target();
    absent.side_one.get_active().speed = 200;
    absent.side_one.get_active().hp = 50;
    let mut immune = state_attacking_a_substitute(20);
    immune.side_two.get_active().types.0 = PokemonType::GHOST;

    for (state, expected) in [
        (
            &mut surviving,
            vec![damage_side_two_substitute(397), damage_side_one(50)],
        ),
        (&mut absent, vec![damage_side_one(50), damage_side_two(397)]),
        (&mut immune, vec![damage_side_one(50)]),
    ] {
        let branches = generate_with_round_trip(state, Choices::EXPLOSION, Choices::SPLASH);

        assert_eq!(single_branch(expected), branches);
    }
}

#[test]
fn test_missed_explosion_faints_the_user() {
    let mut state = state_attacking_a_substitute(20);
    state.side_two.evasion_boost = 6;

    let branches = generate_with_round_trip(&mut state, Choices::EXPLOSION, Choices::SPLASH);

    assert_eq!(
        accuracy_branches(
            75.390625,
            vec![damage_side_one(50)],
            24.609375,
            break_side_two_substitute(20),
        ),
        branches
    );
}

#[test]
fn test_hyper_beam_breaking_a_substitute_does_not_recharge() {
    for (substitute_health, hit) in [
        (20, break_side_two_substitute(20)),
        (
            1000,
            vec![
                damage_side_two_substitute(177),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
                }),
            ],
        ),
    ] {
        let mut state = state_attacking_a_substitute(substitute_health);

        let branches = generate_with_round_trip(&mut state, Choices::HYPERBEAM, Choices::SPLASH);

        assert_eq!(accuracy_branches(10.000002, vec![], 90.0, hit), branches);
    }
}

#[test]
fn test_multi_hit_move_stops_once_the_substitute_breaks() {
    for (substitute_health, hit) in [
        (1, break_side_two_substitute(1)),
        (
            20,
            vec![
                damage_side_two_substitute(12),
                damage_side_two_substitute(8),
                remove_side_two_substitute(),
            ],
        ),
        (1000, vec![damage_side_two_substitute(12); 3]),
    ] {
        let mut state = state_attacking_a_substitute(substitute_health);

        let branches = generate_with_round_trip(&mut state, Choices::PINMISSILE, Choices::SPLASH);

        assert_eq!(accuracy_branches(14.999998, vec![], 85.0, hit), branches);
    }
}

#[test]
fn test_recoil_is_skipped_when_the_substitute_breaks() {
    for (substitute_health, expected) in [
        (20, break_side_two_substitute(20)),
        (
            1000,
            vec![damage_side_two_substitute(119), damage_side_one(29)],
        ),
    ] {
        let mut state = state_attacking_a_substitute(substitute_health);

        let branches = generate_with_round_trip(&mut state, Choices::DOUBLEEDGE, Choices::SPLASH);

        assert_eq!(single_branch(expected), branches);
    }
}

#[test]
fn test_drain_is_skipped_when_the_substitute_breaks() {
    for (substitute_health, expected) in [
        (20, break_side_two_substitute(20)),
        (
            1000,
            vec![
                damage_side_two_substitute(32),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 16,
                }),
            ],
        ),
    ] {
        let mut state = state_attacking_a_substitute(substitute_health);

        let branches = generate_with_round_trip(&mut state, Choices::MEGADRAIN, Choices::SPLASH);

        assert_eq!(single_branch(expected), branches);
    }
}

#[test]
fn test_confusion_secondary_passes_only_a_surviving_substitute() {
    for (choice, damage_dealt) in [(Choices::PSYBEAM, 51), (Choices::CONFUSION, 40)] {
        let mut broken = state_attacking_a_substitute(20);
        let branches = generate_with_round_trip(&mut broken, choice, Choices::SPLASH);
        assert_eq!(single_branch(break_side_two_substitute(20)), branches);

        let mut surviving = state_attacking_a_substitute(1000);
        let branches = generate_with_round_trip(&mut surviving, choice, Choices::SPLASH);
        assert_eq!(
            vec![
                StateInstructions {
                    percentage: 90.0,
                    instruction_list: vec![damage_side_two_substitute(damage_dealt)],
                },
                StateInstructions {
                    percentage: 10.0,
                    instruction_list: vec![
                        damage_side_two_substitute(damage_dealt),
                        Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                            side_ref: SideReference::SideTwo,
                            volatile_status: PokemonVolatileStatus::CONFUSION,
                        }),
                        Instruction::ChangeVolatileStatusDuration(
                            ChangeVolatileStatusDurationInstruction {
                                side_ref: SideReference::SideTwo,
                                volatile_status: PokemonVolatileStatus::CONFUSION,
                                amount: 1,
                            }
                        ),
                    ],
                },
            ],
            branches
        );
    }
}

#[test]
fn test_counter_damages_the_substitute_of_the_foe() {
    for (substitute_health, removal) in [(500, vec![]), (20, vec![remove_side_one_substitute()])] {
        let mut state = state_with_bulky_target();
        state.use_damage_dealt = true;
        state.side_one.get_active().speed = 200;
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_one.substitute_health = substitute_health;

        let branches = generate_with_round_trip(&mut state, Choices::POUND, Choices::COUNTER);

        let mut expected = vec![
            damage_side_two(48),
            record_damage(SideReference::SideOne, 48),
            record_uncounterable_move(SideReference::SideTwo),
            damage_side_one_substitute(substitute_health.min(96)),
        ];
        expected.extend(removal);
        expected.push(record_damage(SideReference::SideTwo, 96));
        expected.push(record_damage(SideReference::SideOne, -48));
        assert_eq!(single_branch(expected), branches);
    }
}

fn counter_state_after_pound() -> State {
    let mut state = state_with_bulky_target();
    state.use_damage_dealt = true;
    state.side_one.get_active().speed = 200;
    state.side_one.get_active().hp = 400;
    state.side_one.get_active().maxhp = 400;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::POUND);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M1, Choices::SPLASH);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M1, Choices::COUNTER);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M2, Choices::SWORDSDANCE);

    let first_turn = generate_with_choices(&mut state, &use_move_one(), &use_move_one());
    state.apply_instructions(&first_turn[0].instruction_list);
    state
}

fn use_move_one() -> MoveChoice {
    MoveChoice::Move(PokemonMoveIndex::M0)
}

#[test]
fn test_counter_uses_the_damage_of_an_earlier_turn_until_another_move_is_used() {
    let switch_back = Instruction::Switch(SwitchInstruction {
        side_ref: SideReference::SideOne,
        previous_index: PokemonIndex::P1,
        next_index: PokemonIndex::P0,
    });
    for (filler, expected) in [
        (
            PokemonMoveIndex::M0,
            vec![
                switch_back.clone(),
                damage_side_one(96),
                record_damage(SideReference::SideTwo, 96),
                record_damage(SideReference::SideOne, -48),
            ],
        ),
        (PokemonMoveIndex::M2, vec![switch_back.clone()]),
    ] {
        let mut state = counter_state_after_pound();
        let second_turn = generate_with_choices(
            &mut state,
            &MoveChoice::Switch(PokemonIndex::P1),
            &MoveChoice::Move(filler),
        );
        state.apply_instructions(&second_turn[0].instruction_list);

        let branches = generate_with_choices(
            &mut state,
            &MoveChoice::Switch(PokemonIndex::P0),
            &MoveChoice::Move(PokemonMoveIndex::M1),
        );

        assert_eq!(single_branch(expected), branches);
    }
}

#[test]
fn test_multi_hit_knockout_keeps_the_last_damage() {
    let mut state = counter_state_after_pound();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::FURYSWIPES);
    state.side_two.get_active().hp = 20;

    let branches = generate_with_choices(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M2),
    );

    let mut knockouts = 0;
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        if state.side_two.get_active().hp == 0 {
            knockouts += 1;
            assert_ne!(
                0,
                state.side_one.damage_dealt.damage + state.side_two.damage_dealt.damage
            );
        }
        state.reverse_instructions(&branch.instruction_list);
    }
    assert_ne!(0, knockouts);
}

#[test]
fn test_counter_doubles_the_confusion_damage_after_a_counterable_move() {
    let mut state = counter_state_after_pound();
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::CONFUSION);

    let branches = generate_with_choices(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M1),
        &MoveChoice::Move(PokemonMoveIndex::M1),
    );

    assert_eq!(
        vec![
            StateInstructions {
                percentage: 50.0,
                instruction_list: vec![
                    side_one_confusion_attempt(),
                    damage_side_one(35),
                    record_damage(SideReference::SideOne, -13),
                    damage_side_one(70),
                    record_damage(SideReference::SideTwo, 70),
                    record_damage(SideReference::SideOne, -35),
                ],
            },
            StateInstructions {
                percentage: 50.0,
                instruction_list: vec![
                    side_one_confusion_attempt(),
                    record_uncounterable_move(SideReference::SideOne),
                ],
            },
        ],
        branches
    );
}

#[test]
fn test_counter_fails_against_a_foe_that_has_not_moved_since_the_state_was_built() {
    let mut state = State::default();
    state.side_one.get_active().speed = 200;
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::COUNTER);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M1, Choices::POUND);
    state.set_conditional_mechanics();
    let first_turn = generate_with_choices(
        &mut state,
        &MoveChoice::Switch(PokemonIndex::P1),
        &MoveChoice::Move(PokemonMoveIndex::M1),
    );
    state.apply_instructions(&first_turn[0].instruction_list);

    let branches = generate_with_choices(
        &mut state,
        &MoveChoice::Switch(PokemonIndex::P0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    assert_eq!(
        single_branch(vec![
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P1,
                next_index: PokemonIndex::P0,
            }),
            record_uncounterable_move(SideReference::SideTwo),
        ]),
        branches
    );
}
