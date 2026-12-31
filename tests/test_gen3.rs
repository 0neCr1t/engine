#![cfg(feature = "gen3")]

use poke_engine::choices::{Choices, MOVES};
use poke_engine::engine::abilities::{Abilities, WEATHER_ABILITY_TURNS};
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Weather};
use poke_engine::instruction::ChangeSideConditionInstruction;
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeItemInstruction,
    ChangeStatusInstruction, ChangeVolatileStatusDurationInstruction, ChangeWeather,
    DamageInstruction, DecrementFutureSightInstruction, DecrementRestTurnsInstruction,
    DecrementWishInstruction, DisableMoveInstruction, EnableMoveInstruction, HealInstruction,
    Instruction, RemoveVolatileStatusInstruction, SetSecondMoveSwitchOutMoveInstruction,
    SetSleepTurnsInstruction, StateInstructions, SwitchInstruction, ToggleBatonPassingInstruction,
};
use poke_engine::state::PokemonSideCondition;
use poke_engine::state::{
    Move, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonStatus, PokemonType, Side,
    SideReference, State,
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
    for branch in &instructions {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before_state_string, format!("{:?}", state));
    }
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
fn test_gen3_endure_changes_only_lethal_damage_and_sturdy_does_not_save() {
    for (endure, level, expected_damage) in [(true, 32, 32), (true, 100, 99), (false, 100, 100)] {
        let mut state = State::default();
        state.side_one.get_active().level = level;
        state.side_two.get_active().ability = Abilities::STURDY;
        if endure {
            state
                .side_two
                .volatile_statuses
                .insert(PokemonVolatileStatus::ENDURE);
        }
        let branches = set_moves_on_pkmn_and_call_generate_instructions(
            &mut state,
            Choices::SEISMICTOSS,
            Choices::SPLASH,
        );
        assert_eq!(branches.len(), 1);
        let damage = Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount: expected_damage,
        });
        let hits: Vec<_> = branches[0]
            .instruction_list
            .iter()
            .filter(|i| matches!(i, Instruction::Damage(_)))
            .collect();
        assert_eq!(hits, [&damage]);
        let before = format!("{state:?}");
        state.apply_instructions(&branches[0].instruction_list);
        assert_eq!(
            state.side_two.get_active_immutable().hp,
            100 - expected_damage
        );
        state.reverse_instructions(&branches[0].instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
}

#[test]
fn test_regular_move_with_protect_side_condition() {
    let mut state = State::default();
    state.side_one.side_conditions.protect = 1;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::POUND,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 48,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 48,
            }),
            Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                side_ref: SideReference::SideOne,
                side_condition: PokemonSideCondition::Protect,
                amount: -1,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_sleep_clause_prevents_sleep_from_effectspore() {
    let mut state = State::default();
    state.side_one.pokemon[PokemonIndex::P1].status = PokemonStatus::SLEEP;
    state.side_two.get_active().ability = Abilities::EFFECTSPORE;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::POUND,
        Choices::SPLASH,
    );

    let damage = Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideTwo,
        damage_amount: 48,
    });
    let expected_instructions = vec![
        StateInstructions {
            percentage: 93.508896,
            instruction_list: vec![damage.clone()],
        },
        StateInstructions {
            percentage: 3.1911,
            instruction_list: vec![
                damage.clone(),
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::PARALYZE,
                }),
            ],
        },
        StateInstructions {
            percentage: 3.3,
            instruction_list: vec![
                damage.clone(),
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::POISON,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 12,
                }),
            ],
        },
    ];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_chestoberry_activates_when_being_put_to_sleep() {
    let mut state = State::default();
    state.side_one.get_active().item = Items::CHESTOBERRY;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::SPORE,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: SideReference::SideOne,
            current_item: Items::CHESTOBERRY,
            new_item: Items::NONE,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_chestoberry_activates_when_using_rest() {
    let mut state = State::default();
    state.side_one.get_active().item = Items::CHESTOBERRY;

    let vec_of_instructions =
        set_moves_on_pkmn_and_call_generate_instructions(&mut state, Choices::REST, Choices::POUND);

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 48,
            }),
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
                heal_amount: 48,
            }),
            Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideReference::SideOne,
                current_item: Items::CHESTOBERRY,
                new_item: Items::NONE,
            }),
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::SLEEP,
                new_status: PokemonStatus::NONE,
            }),
            Instruction::SetRestTurns(SetSleepTurnsInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                new_turns: 0,
                previous_turns: 3,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_taunt_gets_applied_and_duration_increments_end_of_turn() {
    let mut state = State::default();
    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::TAUNT,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::TAUNT,
            }),
            Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::TAUNT,
                amount: 1,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_taunt_volatile_is_removed_end_of_turn_when_it_would_reach_2() {
    let mut state = State::default();
    state.side_one.volatile_status_durations.taunt = 1;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TAUNT);
    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::TAUNT,
            }),
            Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::TAUNT,
                amount: -1,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_taunt_re_enables_disabled_moves_when_being_removed() {
    let mut state = State::default();
    state.side_one.volatile_status_durations.taunt = 1;
    state.side_one.get_active().moves.m1.disabled = true;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TAUNT);
    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::TAUNT,
            }),
            Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::TAUNT,
                amount: -1,
            }),
            Instruction::EnableMove(EnableMoveInstruction {
                side_ref: SideReference::SideOne,
                move_index: PokemonMoveIndex::M1,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_switching_out_with_taunt_resets_duration_to_0() {
    let mut state = State::default();
    state.side_one.volatile_status_durations.taunt = 1;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TAUNT);
    let vec_of_instructions = generate_instructions_with_state_assertion(
        &mut state,
        &MoveChoice::Switch(PokemonIndex::P1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::TAUNT,
                amount: -1,
            }),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::TAUNT,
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
fn test_taunt_prevents_status_move() {
    let mut state = State::default();
    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    state.side_one.pokemon[PokemonIndex::P2].hp = 0;
    state.side_one.pokemon[PokemonIndex::P3].hp = 0;
    state.side_one.pokemon[PokemonIndex::P4].hp = 0;
    state.side_one.pokemon[PokemonIndex::P5].hp = 0;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TAUNT);

    state.side_one.get_active().moves[&PokemonMoveIndex::M0] = Move {
        id: Choices::TOXIC,
        disabled: false,
        pp: 35,
        choice: MOVES.get(&Choices::TOXIC).unwrap().clone(),
    };

    state.side_one.get_active().moves[&PokemonMoveIndex::M1] = Move {
        id: Choices::TACKLE,
        disabled: false,
        pp: 35,
        choice: MOVES.get(&Choices::TACKLE).unwrap().clone(),
    };

    state.side_one.get_active().moves[&PokemonMoveIndex::M2] = Move {
        id: Choices::WATERGUN,
        disabled: false,
        pp: 35,
        choice: MOVES.get(&Choices::TACKLE).unwrap().clone(),
    };

    state.side_one.get_active().moves[&PokemonMoveIndex::M3] = Move {
        id: Choices::EMBER,
        disabled: false,
        pp: 35,
        choice: MOVES.get(&Choices::TACKLE).unwrap().clone(),
    };

    let (side_one_moves, _) = state.get_all_options();
    assert_eq!(
        vec![
            MoveChoice::Move(PokemonMoveIndex::M1),
            MoveChoice::Move(PokemonMoveIndex::M2),
            MoveChoice::Move(PokemonMoveIndex::M3),
        ],
        side_one_moves
    );
}

#[test]
fn test_rest_does_not_activate_when_fainted() {
    let mut state = State::default();
    state.side_one.get_active().item = Items::CHESTOBERRY;
    state.side_one.get_active().hp = 1;

    let vec_of_instructions =
        set_moves_on_pkmn_and_call_generate_instructions(&mut state, Choices::REST, Choices::POUND);

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 1,
            }),
            Instruction::ToggleEndOfTurnPending,
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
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
            percentage: 70.3125,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 46,
            })],
        },
        StateInstructions {
            percentage: 29.6875,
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
fn test_fast_explosion_makes_other_side_unable_to_move() {
    let mut state = State::default();
    state.side_one.get_active().hp = 500;
    state.side_one.get_active().maxhp = 500;
    state.side_one.get_active().types = (PokemonType::STEEL, PokemonType::FLYING);
    state.side_one.get_active().speed = 45;
    state.side_two.get_active().speed = 50;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPIKES,
        Choices::EXPLOSION,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 100,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 292,
            }),
            Instruction::ToggleEndOfTurnPending,
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_end_of_turn_sand_kos_before_leftovers() {
    let mut state = State::default();
    state.weather.weather_type = Weather::SAND;
    state.weather.turns_remaining = -1;

    state.side_one.get_active().hp = 5;
    state.side_one.get_active().maxhp = 100;
    state.side_one.get_active().item = Items::LEFTOVERS;

    state.side_two.get_active().hp = 7;
    state.side_two.get_active().maxhp = 100;
    state.side_two.get_active().item = Items::LEFTOVERS;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 6,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 5,
            }),
            Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideTwo,
                heal_amount: 6,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_intimidate_blocked_by_clearbody() {
    let mut state = State::default();
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
    state.side_two.get_active().ability = Abilities::CLEARBODY;

    let vec_of_instructions = generate_instructions_with_state_assertion(
        &mut state,
        &MoveChoice::Switch(PokemonIndex::P1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Switch(SwitchInstruction {
            side_ref: SideReference::SideOne,
            previous_index: PokemonIndex::P0,
            next_index: PokemonIndex::P1,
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
fn test_gen3_branch_when_a_roll_can_kill() {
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
            percentage: 70.3125,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 46,
            })],
        },
        StateInstructions {
            percentage: 29.6875,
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

fn assert_gen3_status_cure_berry(berry: Items, status: PokemonStatus) {
    let mut state = State::default();
    state.side_one.get_active().item = berry;
    state.side_one.get_active().status = status;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::SPLASH,
    );

    assert!(!vec_of_instructions.is_empty());
    for si in &vec_of_instructions {
        let mut branch = state.clone();
        branch.apply_instructions(&si.instruction_list);
        let active = branch.side_one.get_active_immutable();
        assert_eq!(
            PokemonStatus::NONE,
            active.status,
            "{:?} should have cured {:?} by end of turn",
            berry,
            status
        );
        assert_eq!(
            Items::NONE,
            active.item,
            "{:?} should have been consumed",
            berry
        );
    }
}

#[test]
fn test_rawstberry_cures_burn() {
    assert_gen3_status_cure_berry(Items::RAWSTBERRY, PokemonStatus::BURN);
}

#[test]
fn test_cheriberry_cures_paralysis() {
    assert_gen3_status_cure_berry(Items::CHERIBERRY, PokemonStatus::PARALYZE);
}

#[test]
fn test_pechaberry_cures_poison() {
    assert_gen3_status_cure_berry(Items::PECHABERRY, PokemonStatus::POISON);
}

#[test]
fn test_pechaberry_cures_toxic() {
    assert_gen3_status_cure_berry(Items::PECHABERRY, PokemonStatus::TOXIC);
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

#[test]
fn test_endeavor() {
    let mut state = State::default();
    state.side_one.get_active().hp = 30;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::ENDEAVOR,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount: 70,
        })],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_endeavor_when_attacker_hp_is_higher() {
    let mut state = State::default();
    state.side_two.get_active().hp = 30;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::ENDEAVOR,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_ingrain_blocks_drag_and_holder_still_acts() {
    for (drag_move, reply) in [
        (Choices::ROAR, Choices::SPLASH),
        (Choices::WHIRLWIND, Choices::SPLASH),
        (Choices::ROAR, Choices::WHIRLWIND),
        (Choices::WHIRLWIND, Choices::ROAR),
    ] {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::INGRAIN);

        let branches =
            set_moves_on_pkmn_and_call_generate_instructions(&mut state, reply, drag_move);

        let expected = if reply == Choices::SPLASH {
            vec![StateInstructions::default()]
        } else {
            [
                PokemonIndex::P1,
                PokemonIndex::P2,
                PokemonIndex::P3,
                PokemonIndex::P4,
                PokemonIndex::P5,
            ]
            .iter()
            .map(|next_index| StateInstructions {
                percentage: 20.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: *next_index,
                })],
            })
            .collect()
        };
        assert_eq!(branches, expected, "{drag_move:?} into {reply:?}");

        let before = (state.serialize(), format!("{state:?}"));
        for branch in branches {
            state.apply_instructions(&branch.instruction_list);
            assert_eq!(state.side_one.active_index, PokemonIndex::P0);
            state.reverse_instructions(&branch.instruction_list);
            assert_eq!((state.serialize(), format!("{state:?}")), before);
        }
    }
}

fn switch_in_against_spikes(state: &mut State) -> Vec<StateInstructions> {
    generate_instructions_with_state_assertion(
        state,
        &MoveChoice::Switch(PokemonIndex::P1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    )
}

#[test]
fn test_spikes_damage_by_layers() {
    for (layers, hp, damage_amount) in [(1, 240, 30), (2, 240, 40), (3, 240, 60), (3, 20, 20)] {
        let mut state = State::default();
        state.side_one.side_conditions.spikes = layers;
        state.side_one.pokemon[PokemonIndex::P1].hp = hp;
        state.side_one.pokemon[PokemonIndex::P1].maxhp = 240;

        let vec_of_instructions = switch_in_against_spikes(&mut state);

        let mut expected = vec![
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            }),
            damage_side(SideReference::SideOne, damage_amount),
        ];
        if damage_amount == hp {
            expected.push(Instruction::ToggleEndOfTurnPending);
        }
        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: expected,
        }];
        assert_eq!(expected_instructions, vec_of_instructions);
        let before = (state.serialize(), format!("{state:?}"));
        state.apply_instructions(&vec_of_instructions[0].instruction_list);
        assert_eq!(state.side_one.get_active().hp, hp - damage_amount);
        state.reverse_instructions(&vec_of_instructions[0].instruction_list);
        assert_eq!((state.serialize(), format!("{state:?}")), before);
    }
}

#[test]
fn test_spikes_spare_flying_and_levitate_pokemon() {
    for (types, ability) in [
        (
            (PokemonType::FLYING, PokemonType::TYPELESS),
            Abilities::NONE,
        ),
        (
            (PokemonType::NORMAL, PokemonType::TYPELESS),
            Abilities::LEVITATE,
        ),
    ] {
        let mut state = State::default();
        state.side_one.side_conditions.spikes = 3;
        state.side_one.pokemon[PokemonIndex::P1].types = types;
        state.side_one.pokemon[PokemonIndex::P1].ability = ability;

        let vec_of_instructions = switch_in_against_spikes(&mut state);

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
        }];
        assert_eq!(expected_instructions, vec_of_instructions);
    }
}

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

#[test]
fn test_entry_abilities_need_the_entrant_to_survive_spikes() {
    let weather = |new_weather| {
        Instruction::ChangeWeather(ChangeWeather {
            new_weather,
            new_weather_turns_remaining: WEATHER_ABILITY_TURNS,
            previous_weather: Weather::NONE,
            previous_weather_turns_remaining: -1,
        })
    };
    let intimidate = Instruction::Boost(BoostInstruction {
        side_ref: SideReference::SideTwo,
        stat: PokemonBoostableStat::Attack,
        amount: -1,
    });
    for (ability, effect) in [
        (Abilities::DRIZZLE, weather(Weather::RAIN)),
        (Abilities::DROUGHT, weather(Weather::SUN)),
        (Abilities::INTIMIDATE, intimidate),
    ]
    .iter()
    {
        for &(hp, survives) in [(30, false), (31, true)].iter() {
            let mut state = State::default();
            state.side_one.side_conditions.spikes = 1;
            state.side_one.pokemon[PokemonIndex::P1].ability = *ability;
            state.side_one.pokemon[PokemonIndex::P1].hp = hp;
            state.side_one.pokemon[PokemonIndex::P1].maxhp = 240;

            let vec_of_instructions = switch_in_against_spikes(&mut state);

            let expected = vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                damage_side(SideReference::SideOne, 30),
                if survives {
                    effect.clone()
                } else {
                    Instruction::ToggleEndOfTurnPending
                },
            ];
            assert_eq!(vec_of_instructions, single_branch(expected));
        }
    }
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
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 12,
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
        state.side_one.side_conditions.reflect = 3;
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

fn heal_side(side_ref: SideReference, heal_amount: i16) -> Instruction {
    Instruction::Heal(HealInstruction {
        side_ref,
        heal_amount,
    })
}

fn single_branch(instruction_list: Vec<Instruction>) -> Vec<StateInstructions> {
    vec![StateInstructions {
        percentage: 100.0,
        instruction_list,
    }]
}

fn state_with_speeds(side_one_speed: i16, side_two_speed: i16) -> State {
    let mut state = State::default();
    state.side_one.get_active().speed = side_one_speed;
    state.side_two.get_active().speed = side_two_speed;
    state
}

fn set_hp(side: &mut Side, hp: i16, maxhp: i16) {
    side.get_active().hp = hp;
    side.get_active().maxhp = maxhp;
}

fn generate_with_moves(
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
    generate_reversible_instructions(
        state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::Move(PokemonMoveIndex::M0),
    )
}

#[test]
fn test_leftovers_heals_before_poison_damage() {
    let mut state = state_with_speeds(100, 50);
    set_hp(&mut state.side_one, 30, 320);
    state.side_one.get_active().item = Items::LEFTOVERS;
    state.side_one.get_active().status = PokemonStatus::POISON;

    let branches = generate_with_moves(&mut state, Choices::SPLASH, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            heal_side(SideReference::SideOne, 20),
            damage_side(SideReference::SideOne, 40),
        ]),
        branches
    );
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(10, state.side_one.get_active().hp);
}

#[test]
fn test_leech_seed_drains_before_poison_damage() {
    let mut state = state_with_speeds(100, 50);
    set_hp(&mut state.side_one, 50, 320);
    set_hp(&mut state.side_two, 100, 700);
    state.side_one.get_active().status = PokemonStatus::POISON;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::LEECHSEED);

    let branches = generate_with_moves(&mut state, Choices::SPLASH, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            damage_side(SideReference::SideOne, 40),
            heal_side(SideReference::SideTwo, 40),
            damage_side(SideReference::SideOne, 10),
        ]),
        branches
    );
}

#[test]
fn test_wish_heals_before_sand_damage() {
    let mut state = state_with_speeds(100, 50);
    set_hp(&mut state.side_one, 10, 300);
    state.side_one.wish = (1, 0);
    state.side_two.get_active().types.0 = PokemonType::ROCK;
    state.weather.weather_type = Weather::SAND;
    state.weather.turns_remaining = -1;

    let branches = generate_with_moves(&mut state, Choices::SPLASH, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            heal_side(SideReference::SideOne, 150),
            Instruction::DecrementWish(DecrementWishInstruction {
                side_ref: SideReference::SideOne,
            }),
            damage_side(SideReference::SideOne, 18),
        ]),
        branches
    );
}

#[test]
fn test_residuals_start_with_the_faster_side_after_a_priority_move() {
    let mut state = state_with_speeds(50, 200);
    for side in [&mut state.side_one, &mut state.side_two] {
        set_hp(side, 300, 400);
        side.volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
    }

    let branches = generate_with_moves(&mut state, Choices::QUICKATTACK, Choices::SPLASH);

    assert_eq!(1, branches.len());
    assert_eq!(
        vec![
            damage_side(SideReference::SideTwo, 50),
            heal_side(SideReference::SideOne, 50),
            damage_side(SideReference::SideOne, 50),
            heal_side(SideReference::SideTwo, 50),
        ],
        branches[0].instruction_list[1..]
    );
}

#[test]
fn test_residuals_follow_the_speed_reached_during_the_turn() {
    let mut state = state_with_speeds(100, 150);
    for side in [&mut state.side_one, &mut state.side_two] {
        side.get_active().status = PokemonStatus::POISON;
    }

    let branches = generate_with_moves(&mut state, Choices::AGILITY, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Speed,
                amount: 2,
            }),
            damage_side(SideReference::SideOne, 12),
            damage_side(SideReference::SideTwo, 12),
        ]),
        branches
    );
}

#[test]
fn test_faster_pokemon_takes_all_its_residuals_before_the_slower_one() {
    let mut state = state_with_speeds(50, 100);
    for side in [&mut state.side_one, &mut state.side_two] {
        set_hp(side, 80, 160);
        side.get_active().item = Items::LEFTOVERS;
        side.get_active().status = PokemonStatus::BURN;
    }

    let branches = generate_with_moves(&mut state, Choices::SPLASH, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            heal_side(SideReference::SideTwo, 10),
            damage_side(SideReference::SideTwo, 20),
            heal_side(SideReference::SideOne, 10),
            damage_side(SideReference::SideOne, 20),
        ]),
        branches
    );
}

#[test]
fn test_tied_pokemon_take_their_residuals_effect_by_effect() {
    let mut state = state_with_speeds(100, 100);
    for side in [&mut state.side_one, &mut state.side_two] {
        set_hp(side, 80, 160);
        side.get_active().item = Items::LEFTOVERS;
        side.get_active().status = PokemonStatus::BURN;
    }

    let branches = generate_with_moves(&mut state, Choices::SPLASH, Choices::SPLASH);

    let expected_branch = |first: SideReference, second: SideReference| StateInstructions {
        percentage: 50.0,
        instruction_list: vec![
            heal_side(first, 10),
            heal_side(second, 10),
            damage_side(first, 20),
            damage_side(second, 20),
        ],
    };
    assert_eq!(
        vec![
            expected_branch(SideReference::SideOne, SideReference::SideTwo),
            expected_branch(SideReference::SideTwo, SideReference::SideOne),
        ],
        branches
    );
}

#[test]
fn test_leftovers_heals_before_partial_trap_and_perish_song() {
    let mut state = state_with_speeds(100, 50);
    set_hp(&mut state.side_one, 10, 400);
    state.side_one.get_active().item = Items::LEFTOVERS;
    for volatile_status in [
        PokemonVolatileStatus::PARTIALLYTRAPPED,
        PokemonVolatileStatus::PERISH1,
    ] {
        state.side_one.volatile_statuses.insert(volatile_status);
    }

    let branches = generate_with_moves(&mut state, Choices::SPLASH, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            heal_side(SideReference::SideOne, 25),
            damage_side(SideReference::SideOne, 25),
            damage_side(SideReference::SideOne, 10),
        ]),
        branches
    );
}

#[test]
fn test_rain_dish_acts_before_poison_damage_and_shed_skin_after_it() {
    let mut state = state_with_speeds(100, 50);
    state.weather.weather_type = Weather::RAIN;
    state.weather.turns_remaining = -1;
    set_hp(&mut state.side_one, 16, 160);
    state.side_one.get_active().ability = Abilities::RAINDISH;
    state.side_one.get_active().status = PokemonStatus::POISON;
    state.side_two.get_active().ability = Abilities::SHEDSKIN;
    state.side_two.get_active().status = PokemonStatus::POISON;

    let branches = generate_with_moves(&mut state, Choices::SPLASH, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            heal_side(SideReference::SideOne, 10),
            damage_side(SideReference::SideOne, 20),
            damage_side(SideReference::SideTwo, 12),
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideTwo,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::POISON,
                new_status: PokemonStatus::NONE,
            }),
        ]),
        branches
    );
}

#[test]
fn test_future_sight_hits_after_the_residuals_of_each_pokemon() {
    let mut state = state_with_speeds(100, 50);
    set_hp(&mut state.side_two, 13, 100);
    state.side_one.future_sight = (1, PokemonIndex::P0);
    state.side_two.get_active().status = PokemonStatus::POISON;

    let branches = generate_with_moves(&mut state, Choices::SPLASH, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![
            damage_side(SideReference::SideTwo, 12),
            damage_side(SideReference::SideTwo, 1),
            Instruction::DecrementFutureSight(DecrementFutureSightInstruction {
                side_ref: SideReference::SideOne,
            }),
        ]),
        branches
    );
}

fn state_with_four_moves() -> State {
    let mut state = state_with_speeds(200, 100);
    for side in [&mut state.side_one, &mut state.side_two] {
        set_hp(side, 500, 500);
        for (slot, id) in [
            (PokemonMoveIndex::M0, Choices::SPLASH),
            (PokemonMoveIndex::M1, Choices::TACKLE),
            (PokemonMoveIndex::M2, Choices::POUND),
            (PokemonMoveIndex::M3, Choices::WATERGUN),
        ] {
            side.get_active().replace_move(slot, id);
        }
    }
    state
}

const LOCKABLE_MOVES: [PokemonMoveIndex; 3] = [
    PokemonMoveIndex::M1,
    PokemonMoveIndex::M2,
    PokemonMoveIndex::M3,
];

fn disable_lockable_moves(side_ref: SideReference) -> [Instruction; 3] {
    LOCKABLE_MOVES.map(|move_index| {
        Instruction::DisableMove(DisableMoveInstruction {
            side_ref,
            move_index,
        })
    })
}

fn enable_lockable_moves(side_ref: SideReference) -> [Instruction; 3] {
    LOCKABLE_MOVES.map(|move_index| {
        Instruction::EnableMove(EnableMoveInstruction {
            side_ref,
            move_index,
        })
    })
}

fn move_changes(state: &mut State, branches: &[StateInstructions]) -> Vec<Instruction> {
    assert_eq!(branches.len(), 1);
    let before = format!("{:?}", state);
    state.apply_instructions(&branches[0].instruction_list);
    state.reverse_instructions(&branches[0].instruction_list);
    assert_eq!(format!("{:?}", state), before);
    state.apply_instructions(&branches[0].instruction_list);
    branches[0]
        .instruction_list
        .iter()
        .filter(|instruction| {
            matches!(
                instruction,
                Instruction::ChangeItem(_)
                    | Instruction::DisableMove(_)
                    | Instruction::EnableMove(_)
            )
        })
        .cloned()
        .collect()
}

fn usable_moves(state: &State) -> [usize; 2] {
    let (one, two) = state.get_all_options();
    [one, two].map(|options| {
        options
            .iter()
            .filter(|option| matches!(option, MoveChoice::Move(_)))
            .count()
    })
}

#[test]
fn test_gen3_choice_band_lock_follows_the_item() {
    let change = |side_ref, current_item, new_item| {
        Instruction::ChangeItem(ChangeItemInstruction {
            side_ref,
            current_item,
            new_item,
        })
    };
    let (band, none) = (Items::CHOICEBAND, Items::NONE);
    let (one, two) = (SideReference::SideOne, SideReference::SideTwo);
    for taker in [Choices::KNOCKOFF, Choices::THIEF, Choices::TRICK] {
        let mut state = state_with_four_moves();
        state.side_one.get_active().item = band;
        for slot in LOCKABLE_MOVES {
            state.side_one.get_active().moves[&slot].disabled = true;
        }

        let branches = generate_with_moves(&mut state, Choices::SPLASH, taker);

        let mut expected = match taker {
            Choices::KNOCKOFF => vec![change(one, band, none)],
            Choices::THIEF => vec![change(one, band, none), change(two, none, band)],
            _ => vec![change(two, none, band), change(one, band, none)],
        };
        expected.extend(enable_lockable_moves(one));
        let receiver_locks = taker != Choices::KNOCKOFF;
        if receiver_locks {
            expected.extend(disable_lockable_moves(two));
        }
        assert_eq!(move_changes(&mut state, &branches), expected, "{taker:?}");
        let receiver = if receiver_locks { 1 } else { 4 };
        assert_eq!(usable_moves(&state), [4, receiver], "{taker:?}");
    }

    let mut state = state_with_four_moves();
    state.side_one.get_active().item = band;

    let branches = generate_with_moves(&mut state, Choices::TRICK, Choices::SPLASH);

    let mut expected = disable_lockable_moves(one).to_vec();
    expected.extend([change(one, band, none), change(two, none, band)]);
    expected.extend(enable_lockable_moves(one));
    expected.extend(disable_lockable_moves(two));
    assert_eq!(move_changes(&mut state, &branches), expected);
    assert_eq!(usable_moves(&state), [4, 1]);

    let mut state = state_with_four_moves();
    state.side_two.get_active().item = band;
    let sleeper = state.side_one.get_active();
    sleeper.status = PokemonStatus::SLEEP;
    sleeper.rest_turns = 2;
    for (slot, id) in [
        (PokemonMoveIndex::M1, Choices::TRICK),
        (PokemonMoveIndex::M2, Choices::NONE),
        (PokemonMoveIndex::M3, Choices::NONE),
    ] {
        sleeper.replace_move(slot, id);
    }

    let branches = generate_with_moves(&mut state, Choices::SLEEPTALK, Choices::SPLASH);

    let mut expected = vec![change(one, none, band), change(two, band, none)];
    expected.extend(disable_lockable_moves(one));
    assert_eq!(move_changes(&mut state, &branches), expected);
    assert_eq!(usable_moves(&state), [1, 4]);
}

#[test]
fn test_skull_bash_raises_defense_while_charging() {
    let charge = vec![
        Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: SideReference::SideOne,
            volatile_status: PokemonVolatileStatus::SKULLBASH,
        }),
        boost(SideReference::SideOne, PokemonBoostableStat::Defense, 1),
    ];
    let mut state = state_with_speeds(100, 50);
    let branches = generate_with_moves(&mut state, Choices::SKULLBASH, Choices::SPLASH);
    assert_eq!(single_branch(charge.clone()), branches);

    state.apply_instructions(&branches[0].instruction_list);
    let release = generate_reversible_instructions(
        &mut state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::Move(PokemonMoveIndex::M0),
    );
    assert!(release.iter().all(|branch| !branch
        .instruction_list
        .iter()
        .any(|instruction| matches!(instruction, Instruction::Boost(_)))));

    let mut state = state_with_speeds(100, 50);
    state.side_one.get_active().status = PokemonStatus::PARALYZE;
    let branches = generate_with_moves(&mut state, Choices::SKULLBASH, Choices::SPLASH);
    assert_eq!(
        vec![
            StateInstructions {
                percentage: 25.0,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 75.0,
                instruction_list: charge,
            },
        ],
        branches
    );
}

#[test]
fn test_swagger_and_flatter_raise_stats_despite_stat_drop_immunity() {
    for (move_id, stat, amount, ability) in [
        (
            Choices::SWAGGER,
            PokemonBoostableStat::Attack,
            2,
            Abilities::CLEARBODY,
        ),
        (
            Choices::SWAGGER,
            PokemonBoostableStat::Attack,
            2,
            Abilities::WHITESMOKE,
        ),
        (
            Choices::SWAGGER,
            PokemonBoostableStat::Attack,
            2,
            Abilities::HYPERCUTTER,
        ),
        (
            Choices::FLATTER,
            PokemonBoostableStat::SpecialAttack,
            1,
            Abilities::CLEARBODY,
        ),
        (
            Choices::FLATTER,
            PokemonBoostableStat::SpecialAttack,
            1,
            Abilities::WHITESMOKE,
        ),
    ] {
        let mut state = state_with_speeds(50, 100);
        state.side_two.get_active().ability = ability;

        let branches = generate_with_moves(&mut state, move_id, Choices::SPLASH);

        assert_eq!(
            vec![
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::CONFUSION,
                }),
                boost(SideReference::SideTwo, stat, amount),
            ],
            branches.last().unwrap().instruction_list,
            "{move_id:?} into {ability:?}"
        );
    }
}

#[test]
fn test_stat_drops_from_the_opponent_are_blocked_by_abilities_and_substitute() {
    let drop = |stat| boost(SideReference::SideTwo, stat, -1);
    for (move_id, ability, substitute, expected) in [
        (Choices::GROWL, Abilities::CLEARBODY, false, vec![]),
        (Choices::GROWL, Abilities::WHITESMOKE, false, vec![]),
        (Choices::GROWL, Abilities::HYPERCUTTER, false, vec![]),
        (Choices::GROWL, Abilities::NONE, true, vec![]),
        (Choices::TICKLE, Abilities::CLEARBODY, true, vec![]),
        (
            Choices::TICKLE,
            Abilities::HYPERCUTTER,
            false,
            vec![drop(PokemonBoostableStat::Defense)],
        ),
        (
            Choices::TICKLE,
            Abilities::NONE,
            true,
            vec![
                drop(PokemonBoostableStat::Attack),
                drop(PokemonBoostableStat::Defense),
            ],
        ),
    ] {
        let mut state = state_with_speeds(100, 50);
        state.side_two.get_active().ability = ability;
        if substitute {
            add_substitute(&mut state.side_two);
        }

        let branches = generate_with_moves(&mut state, move_id, Choices::SPLASH);

        assert_eq!(
            single_branch(expected),
            branches,
            "{move_id:?} into {ability:?}, substitute {substitute}"
        );
    }
}

#[test]
fn test_substitute_blocks_swagger_and_flatter() {
    for move_id in [Choices::SWAGGER, Choices::FLATTER] {
        let mut state = state_with_speeds(100, 50);
        add_substitute(&mut state.side_two);

        let branches = generate_with_moves(&mut state, move_id, Choices::SPLASH);

        assert!(
            branches
                .iter()
                .all(|branch| branch.instruction_list.is_empty()),
            "{:?}: {:?}",
            move_id,
            branches
        );
    }
}

#[test]
fn test_howl_raises_the_users_attack_against_soundproof() {
    let mut state = state_with_speeds(100, 50);
    state.side_two.get_active().ability = Abilities::SOUNDPROOF;

    let branches = generate_with_moves(&mut state, Choices::HOWL, Choices::SPLASH);

    assert_eq!(
        single_branch(vec![boost(
            SideReference::SideOne,
            PokemonBoostableStat::Attack,
            1
        )]),
        branches
    );
}

#[test]
fn test_knockout_on_switch_in_cancels_the_pending_switch() {
    for fainting_side in [SideReference::SideOne, SideReference::SideTwo] {
        for fainting_side_is_faster in [true, false] {
            let other_side = fainting_side.get_other_side();
            let mut state = State::default();
            let side = state.get_side(&fainting_side);
            side.get_active().speed = if fainting_side_is_faster { 200 } else { 50 };
            side.side_conditions.spikes = 1;
            side.pokemon[PokemonIndex::P1].hp = 1;
            let other = state.get_side(&other_side);
            other.get_active().status = PokemonStatus::POISON;
            other.pokemon[PokemonIndex::P1].status = PokemonStatus::POISON;

            let switches = generate_reversible_instructions(
                &mut state,
                MoveChoice::Switch(PokemonIndex::P1),
                MoveChoice::Switch(PokemonIndex::P1),
            );

            let mut expected = vec![
                switch(fainting_side, PokemonIndex::P0, PokemonIndex::P1),
                damage_side(fainting_side, 1),
                Instruction::ToggleEndOfTurnPending,
            ];
            if !fainting_side_is_faster {
                expected.insert(0, switch(other_side, PokemonIndex::P0, PokemonIndex::P1));
            }
            assert_eq!(single_branch(expected), switches);
            state.apply_instructions(&switches[0].instruction_list);

            let replacement = MoveChoice::Switch(PokemonIndex::P2);
            let (side_one_move, side_two_move) = match fainting_side {
                SideReference::SideOne => (replacement, MoveChoice::None),
                SideReference::SideTwo => (MoveChoice::None, replacement),
            };
            let replaced =
                generate_reversible_instructions(&mut state, side_one_move, side_two_move);

            assert_eq!(
                single_branch(vec![
                    switch(fainting_side, PokemonIndex::P1, PokemonIndex::P2),
                    damage_side(fainting_side, 12),
                    Instruction::ToggleEndOfTurnPending,
                    damage_side(other_side, 12),
                ]),
                replaced
            );
        }
    }
}

fn boost(side_ref: SideReference, stat: PokemonBoostableStat, amount: i8) -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref,
        stat,
        amount,
    })
}

fn switch(
    side_ref: SideReference,
    previous_index: PokemonIndex,
    next_index: PokemonIndex,
) -> Instruction {
    Instruction::Switch(SwitchInstruction {
        side_ref,
        previous_index,
        next_index,
    })
}

fn add_substitute(side: &mut Side) {
    side.volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    side.substitute_health = 25;
}

#[test]
fn test_gen3_partial_trapping_does_not_reach_a_substituted_target() {
    for attack in [
        Choices::WRAP,
        Choices::BIND,
        Choices::CLAMP,
        Choices::WHIRLPOOL,
        Choices::FIRESPIN,
        Choices::SANDTOMB,
    ] {
        for substitute_health in [1, 1000] {
            let mut state = State::default();
            state
                .side_two
                .volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
            state.side_two.substitute_health = substitute_health;

            let branches = set_moves_on_pkmn_and_call_generate_instructions(
                &mut state,
                attack,
                Choices::SPLASH,
            );

            let hits: Vec<_> = branches
                .iter()
                .filter(|branch| !branch.instruction_list.is_empty())
                .collect();
            assert!(!hits.is_empty(), "{:?}", attack);
            for branch in hits {
                match substitute_health {
                    1 => assert_eq!(
                        branch.instruction_list,
                        [
                            Instruction::DamageSubstitute(DamageInstruction {
                                side_ref: SideReference::SideTwo,
                                damage_amount: 1,
                            }),
                            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                                side_ref: SideReference::SideTwo,
                                volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                            }),
                        ],
                        "{attack:?}"
                    ),
                    _ => assert!(
                        matches!(
                            branch.instruction_list[..],
                            [Instruction::DamageSubstitute(_)]
                        ),
                        "{:?} {:?}",
                        attack,
                        branch
                    ),
                }
            }
        }
    }
}

#[test]
fn test_gen3_nightmare_fails_against_a_substitute() {
    let mut state = State::default();
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 25;

    let branches = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::NIGHTMARE,
        Choices::SPLASH,
    );

    assert_eq!(
        branches,
        [StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }]
    );
}

#[test]
fn test_fainted_air_lock_no_longer_suppresses_the_weather() {
    for suppressor in [Abilities::CLOUDNINE, Abilities::AIRLOCK] {
        let mut state = State::default();
        state.weather.weather_type = Weather::SAND;
        state.weather.turns_remaining = 5;
        state.side_two.get_active().ability = suppressor;
        state.side_two.get_active().hp = 1;
        for index in [
            PokemonIndex::P1,
            PokemonIndex::P2,
            PokemonIndex::P3,
            PokemonIndex::P4,
            PokemonIndex::P5,
        ] {
            state.side_two.pokemon[index].hp = 0;
        }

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
                    damage_amount: 1,
                }),
                Instruction::DecrementWeatherTurnsRemaining,
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 6,
                }),
            ],
        }];
        assert_eq!(expected_instructions, vec_of_instructions, "{suppressor:?}");
    }
}

#[test]
fn test_rain_dish_heals_once_air_lock_faints_to_poison() {
    let mut state = State::default();
    state.weather.weather_type = Weather::RAIN;
    state.weather.turns_remaining = 5;
    state.side_one.get_active().ability = Abilities::RAINDISH;
    state.side_one.get_active().hp = 50;
    state.side_two.get_active().ability = Abilities::AIRLOCK;
    state.side_two.get_active().status = PokemonStatus::POISON;
    state.side_two.get_active().hp = 1;

    let vec_of_instructions = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::SPLASH,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::DecrementWeatherTurnsRemaining,
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 1,
            }),
            Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 6,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

fn speed_boost(side_ref: SideReference) -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref,
        stat: PokemonBoostableStat::Speed,
        amount: 1,
    })
}

fn state_with_speed_boost_in_reserve() -> State {
    let mut state = State::default();
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::SPEEDBOOST;
    for index in [
        PokemonIndex::P2,
        PokemonIndex::P3,
        PokemonIndex::P4,
        PokemonIndex::P5,
    ] {
        state.side_one.pokemon[index].hp = 0;
    }
    state
}

fn switch_in_the_holder(state: &mut State) -> Vec<StateInstructions> {
    generate_instructions_with_state_assertion(
        state,
        &MoveChoice::Switch(PokemonIndex::P1),
        &MoveChoice::None,
    )
}

#[test]
fn test_gen3_speed_boost_skips_the_turn_the_holder_switches_or_is_dragged_in() {
    let entry = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            }),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::NEWLYSWITCHED,
            }),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::NEWLYSWITCHED,
            }),
        ],
    }];
    assert_eq!(
        entry,
        switch_in_the_holder(&mut state_with_speed_boost_in_reserve())
    );
    let mut state = state_with_speed_boost_in_reserve();
    let dragged = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::ROAR,
    );
    assert_eq!(entry, dragged);

    state.apply_instructions(&dragged[0].instruction_list);
    let next_turn = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::SPLASH,
    );
    assert_eq!(
        vec![speed_boost(SideReference::SideOne)],
        next_turn[0].instruction_list
    );
}

#[test]
fn test_gen3_speed_boost_skips_the_turn_the_holder_replaces_a_pursued_pokemon() {
    let mut state = state_with_speed_boost_in_reserve();
    state.side_one.get_active().hp = 1;
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::PURSUIT);

    let pursued = generate_instructions_with_state_assertion(
        &mut state,
        &MoveChoice::Switch(PokemonIndex::P1),
        &MoveChoice::Move(PokemonMoveIndex::M0),
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 1,
            }),
            Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            }),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::NEWLYSWITCHED,
            }),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::NEWLYSWITCHED,
            }),
        ],
    }];
    assert_eq!(expected_instructions, pursued);
}

#[test]
fn test_gen3_speed_boost_skips_a_replacement_that_enters_before_the_end_of_turn() {
    let mut state = state_with_speed_boost_in_reserve();
    state.side_one.get_active().hp = 1;
    state.side_two.get_active().speed = 200;
    let fainting = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::POUND,
    );
    state.apply_instructions(&fainting[0].instruction_list);
    assert!(state.end_of_turn_pending);

    let replacement = switch_in_the_holder(&mut state);

    assert!(!replacement[0]
        .instruction_list
        .contains(&speed_boost(SideReference::SideOne)));
    state.apply_instructions(&replacement[0].instruction_list);
    assert!(!state.end_of_turn_pending);
    assert_eq!(0, state.side_one.speed_boost);
    assert!(!state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::NEWLYSWITCHED));
}

#[test]
fn test_gen3_speed_boost_acts_on_a_replacement_that_enters_after_the_end_of_turn() {
    let mut state = state_with_speed_boost_in_reserve();
    state.side_one.get_active().hp = 1;
    state.side_one.get_active().status = PokemonStatus::POISON;
    let fainting = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::SPLASH,
    );
    state.apply_instructions(&fainting[0].instruction_list);
    assert!(!state.end_of_turn_pending);

    let replacement = switch_in_the_holder(&mut state);
    state.apply_instructions(&replacement[0].instruction_list);
    let next_turn = set_moves_on_pkmn_and_call_generate_instructions(
        &mut state,
        Choices::SPLASH,
        Choices::SPLASH,
    );

    assert_eq!(
        vec![speed_boost(SideReference::SideOne)],
        next_turn[0].instruction_list
    );
}

const FIRST_MOVE: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);
const FIRST_RESERVE: MoveChoice = MoveChoice::Switch(PokemonIndex::P1);

fn state_with_first_moves(move_one: Choices, move_two: Choices) -> State {
    let mut state = State::default();
    for (side, choice) in [
        (&mut state.side_one, move_one),
        (&mut state.side_two, move_two),
    ] {
        for index in [PokemonIndex::P0, PokemonIndex::P1] {
            side.pokemon[index].replace_move(PokemonMoveIndex::M0, choice);
        }
    }
    state
}

fn truant_state(move_one: Choices, move_two: Choices) -> State {
    let mut state = state_with_first_moves(move_one, move_two);
    state.side_one.get_active().ability = Abilities::TRUANT;
    state
}

fn play_turn(
    state: &mut State,
    side_one_move: MoveChoice,
    side_two_move: MoveChoice,
) -> Vec<Instruction> {
    let mut branches = generate_reversible_instructions(state, side_one_move, side_two_move);
    assert_eq!(1, branches.len());
    let instructions = branches.remove(0).instruction_list;
    state.apply_instructions(&instructions);
    instructions
}

fn apply_volatile(side_ref: SideReference, volatile_status: PokemonVolatileStatus) -> Instruction {
    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref,
        volatile_status,
    })
}

fn remove_volatile(side_ref: SideReference, volatile_status: PokemonVolatileStatus) -> Instruction {
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref,
        volatile_status,
    })
}

fn switch_to_first_reserve(side_ref: SideReference) -> Instruction {
    Instruction::Switch(SwitchInstruction {
        side_ref,
        previous_index: PokemonIndex::P0,
        next_index: PokemonIndex::P1,
    })
}

fn bulk_up_then_loaf_next_turn() -> Vec<Instruction> {
    let boost = |stat| {
        Instruction::Boost(BoostInstruction {
            side_ref: SideReference::SideOne,
            stat,
            amount: 1,
        })
    };
    vec![
        boost(PokemonBoostableStat::Attack),
        boost(PokemonBoostableStat::Defense),
        apply_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT),
    ]
}

#[test]
fn test_recharge_waits_while_the_knocked_out_target_is_replaced() {
    let mut state = state_with_first_moves(Choices::HYPERBEAM, Choices::SPLASH);
    state.side_one.get_active().speed = 200;

    let branches = generate_reversible_instructions(&mut state, FIRST_MOVE, FIRST_MOVE);
    assert_eq!(
        vec![
            damage_side(SideReference::SideTwo, 100),
            apply_volatile(SideReference::SideOne, PokemonVolatileStatus::MUSTRECHARGE),
            Instruction::ToggleEndOfTurnPending,
        ],
        branches[1].instruction_list
    );
    state.apply_instructions(&branches[1].instruction_list);

    assert_eq!(
        vec![
            switch_to_first_reserve(SideReference::SideTwo),
            Instruction::ToggleEndOfTurnPending,
        ],
        play_turn(&mut state, MoveChoice::None, FIRST_RESERVE)
    );
    assert_eq!(
        vec![remove_volatile(
            SideReference::SideOne,
            PokemonVolatileStatus::MUSTRECHARGE
        )],
        play_turn(&mut state, MoveChoice::None, FIRST_MOVE)
    );
}

#[test]
fn test_recharge_waits_for_the_recipient_of_a_slower_baton_pass() {
    let mut state = state_with_first_moves(Choices::HYPERBEAM, Choices::BATONPASS);
    state.side_one.get_active().speed = 200;
    set_hp(&mut state.side_two, 500, 500);

    let branches = generate_reversible_instructions(&mut state, FIRST_MOVE, FIRST_MOVE);
    state.apply_instructions(&branches[1].instruction_list);
    assert!(state.side_two.force_switch);

    assert!(
        !play_turn(&mut state, MoveChoice::None, FIRST_RESERVE).contains(&remove_volatile(
            SideReference::SideOne,
            PokemonVolatileStatus::MUSTRECHARGE
        ))
    );
    assert_eq!(
        vec![remove_volatile(
            SideReference::SideOne,
            PokemonVolatileStatus::MUSTRECHARGE
        )],
        play_turn(&mut state, MoveChoice::None, MoveChoice::None)
    );
}

#[test]
fn test_truant_alternates_after_a_move_without_damage() {
    for (move_one, foe_type, mut expected) in [
        (
            Choices::BULKUP,
            PokemonType::NORMAL,
            bulk_up_then_loaf_next_turn(),
        ),
        (
            Choices::TACKLE,
            PokemonType::GHOST,
            vec![apply_volatile(
                SideReference::SideOne,
                PokemonVolatileStatus::TRUANT,
            )],
        ),
    ] {
        let mut state = truant_state(move_one, Choices::SPLASH);
        state.side_two.get_active().types.0 = foe_type;

        assert_eq!(expected, play_turn(&mut state, FIRST_MOVE, FIRST_MOVE));
        assert_eq!(
            vec![remove_volatile(
                SideReference::SideOne,
                PokemonVolatileStatus::TRUANT
            )],
            play_turn(&mut state, FIRST_MOVE, FIRST_MOVE),
            "{move_one:?}"
        );
        assert_eq!(
            std::mem::take(&mut expected),
            play_turn(&mut state, FIRST_MOVE, FIRST_MOVE),
            "{move_one:?}"
        );
    }
}

#[test]
fn test_truant_holder_that_switches_in_acts_before_it_loafs() {
    for replaces_mid_turn_knockout in [false, true] {
        let mut state = state_with_first_moves(Choices::BULKUP, Choices::SPLASH);
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRUANT;
        let mut expected = vec![
            switch_to_first_reserve(SideReference::SideOne),
            apply_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT),
        ];
        let foe_move = if replaces_mid_turn_knockout {
            state.side_one.get_active().hp = 0;
            state.end_of_turn_pending = true;
            expected.push(Instruction::ToggleEndOfTurnPending);
            MoveChoice::None
        } else {
            FIRST_MOVE
        };
        expected.push(remove_volatile(
            SideReference::SideOne,
            PokemonVolatileStatus::TRUANT,
        ));

        assert_eq!(expected, play_turn(&mut state, FIRST_RESERVE, foe_move));
        assert_eq!(
            bulk_up_then_loaf_next_turn(),
            play_turn(&mut state, FIRST_MOVE, FIRST_MOVE)
        );
    }
}

#[test]
fn test_truant_holder_replacing_after_the_end_of_turn_loafs_first() {
    let mut state = state_with_first_moves(Choices::BULKUP, Choices::SPLASH);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRUANT;
    state.side_one.get_active().hp = 0;

    assert_eq!(
        vec![
            switch_to_first_reserve(SideReference::SideOne),
            apply_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT),
        ],
        play_turn(&mut state, FIRST_RESERVE, MoveChoice::None)
    );
    assert_eq!(
        vec![remove_volatile(
            SideReference::SideOne,
            PokemonVolatileStatus::TRUANT
        )],
        play_turn(&mut state, FIRST_MOVE, FIRST_MOVE)
    );
    assert_eq!(
        bulk_up_then_loaf_next_turn(),
        play_turn(&mut state, FIRST_MOVE, FIRST_MOVE)
    );
}

#[test]
fn test_truant_still_loafs_after_waiting_for_a_faster_baton_pass() {
    let mut state = truant_state(Choices::TACKLE, Choices::BATONPASS);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TRUANT);
    let loaf = remove_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT);

    assert!(!play_turn(&mut state, FIRST_MOVE, FIRST_MOVE).contains(&loaf));
    assert_eq!(
        vec![
            Instruction::ToggleSideTwoForceSwitch,
            Instruction::ToggleBatonPassing(ToggleBatonPassingInstruction {
                side_ref: SideReference::SideTwo,
            }),
            switch_to_first_reserve(SideReference::SideTwo),
            loaf,
        ],
        play_turn(&mut state, FIRST_MOVE, FIRST_RESERVE)
    );
}

#[test]
fn test_truant_rest_turn_aborts_a_two_turn_move() {
    let mut state = truant_state(Choices::DIG, Choices::SPLASH);
    let charge = vec![
        apply_volatile(SideReference::SideOne, PokemonVolatileStatus::DIG),
        apply_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT),
    ];

    assert_eq!(charge, play_turn(&mut state, FIRST_MOVE, FIRST_MOVE));
    assert_eq!(
        vec![
            remove_volatile(SideReference::SideOne, PokemonVolatileStatus::DIG),
            remove_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT),
        ],
        play_turn(&mut state, FIRST_MOVE, FIRST_MOVE)
    );
    assert_eq!(charge, play_turn(&mut state, FIRST_MOVE, FIRST_MOVE));
}

fn rest_turn_passes() -> Instruction {
    Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
        side_ref: SideReference::SideOne,
    })
}

fn status_ends(old_status: PokemonStatus) -> Instruction {
    Instruction::ChangeStatus(ChangeStatusInstruction {
        side_ref: SideReference::SideOne,
        pokemon_index: PokemonIndex::P0,
        old_status,
        new_status: PokemonStatus::NONE,
    })
}

#[test]
fn test_truant_keeps_alternating_while_the_holder_sleeps() {
    let mut state = state_with_first_moves(Choices::SPLASH, Choices::SPLASH);
    state.side_one.get_active().hp = 0;
    let holder = &mut state.side_one.pokemon[PokemonIndex::P1];
    holder.ability = Abilities::TRUANT;
    holder.status = PokemonStatus::SLEEP;
    holder.rest_turns = 3;

    assert_eq!(
        vec![
            switch_to_first_reserve(SideReference::SideOne),
            apply_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT),
        ],
        play_turn(&mut state, FIRST_RESERVE, MoveChoice::None)
    );
    assert_eq!(
        vec![
            rest_turn_passes(),
            remove_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT),
        ],
        play_turn(&mut state, FIRST_MOVE, FIRST_MOVE)
    );
    assert_eq!(
        vec![
            rest_turn_passes(),
            apply_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT),
        ],
        play_turn(&mut state, FIRST_MOVE, FIRST_MOVE)
    );
}

#[test]
fn test_truant_alternates_while_the_holder_keeps_using_sleep_talk() {
    let mut state = truant_state(Choices::SLEEPTALK, Choices::SPLASH);
    let holder = state.side_one.get_active();
    holder.status = PokemonStatus::SLEEP;
    holder.replace_move(PokemonMoveIndex::M1, Choices::BULKUP);

    let mut acted = vec![rest_turn_passes()];
    acted.extend(bulk_up_then_loaf_next_turn());
    let rested = vec![
        rest_turn_passes(),
        remove_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT),
    ];
    for expected in [&acted, &rested, &acted] {
        state.side_one.get_active().rest_turns = 3;
        assert_eq!(*expected, play_turn(&mut state, FIRST_MOVE, FIRST_MOVE));
    }
}

#[test]
fn test_truant_rest_turn_lets_a_sleeping_holder_wake_up() {
    let mut state = truant_state(Choices::BULKUP, Choices::SPLASH);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TRUANT);
    let holder = state.side_one.get_active();
    holder.status = PokemonStatus::SLEEP;
    holder.rest_turns = 1;

    assert_eq!(
        vec![
            status_ends(PokemonStatus::SLEEP),
            rest_turn_passes(),
            remove_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT),
        ],
        play_turn(&mut state, FIRST_MOVE, FIRST_MOVE)
    );
}

#[test]
fn test_truant_rest_turn_still_rolls_to_thaw_a_frozen_holder() {
    for move_one in [Choices::BULKUP, Choices::FLAMEWHEEL] {
        let mut state = truant_state(move_one, Choices::SPLASH);
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::TRUANT);
        state.side_one.get_active().status = PokemonStatus::FREEZE;
        let rested = remove_volatile(SideReference::SideOne, PokemonVolatileStatus::TRUANT);

        assert_eq!(
            vec![
                StateInstructions {
                    percentage: 80.0,
                    instruction_list: vec![rested.clone()],
                },
                StateInstructions {
                    percentage: 20.0,
                    instruction_list: vec![status_ends(PokemonStatus::FREEZE), rested],
                },
            ],
            generate_reversible_instructions(&mut state, FIRST_MOVE, FIRST_MOVE),
            "{move_one:?}"
        );
    }
}

#[test]
fn test_fainted_truant_holder_does_not_roll_to_thaw() {
    let mut state = truant_state(Choices::BULKUP, Choices::POUND);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TRUANT);
    let holder = state.side_one.get_active();
    holder.status = PokemonStatus::FREEZE;
    holder.hp = 1;
    state.side_two.get_active().speed = 200;

    assert_eq!(
        vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::ToggleEndOfTurnPending,
            ],
        }],
        generate_reversible_instructions(&mut state, FIRST_MOVE, FIRST_MOVE)
    );
}

#[test]
fn test_pokemon_dragged_in_before_a_truant_rest_does_not_roll_to_thaw() {
    let mut state = truant_state(Choices::ROAR, Choices::ROAR);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TRUANT);
    state.side_one.pokemon[PokemonIndex::P1].status = PokemonStatus::FREEZE;
    state.side_two.get_active().speed = 200;

    let branches = generate_reversible_instructions(&mut state, FIRST_MOVE, FIRST_MOVE);

    assert!(branches
        .iter()
        .all(|branch| branch.instruction_list.contains(&remove_volatile(
            SideReference::SideOne,
            PokemonVolatileStatus::TRUANT
        ))));
    assert!(!branches.iter().any(|branch| branch
        .instruction_list
        .contains(&status_ends(PokemonStatus::FREEZE))));
}

fn inflict_status(side_ref: SideReference, new_status: PokemonStatus) -> Instruction {
    Instruction::ChangeStatus(ChangeStatusInstruction {
        side_ref,
        pokemon_index: PokemonIndex::P0,
        old_status: PokemonStatus::NONE,
        new_status,
    })
}

#[test]
fn test_gen3_lightning_rod_has_no_effect_in_singles() {
    let mut state = state_with_speeds(100, 50);
    state.side_two.get_active().ability = Abilities::LIGHTNINGROD;
    let damage = damage_side(SideReference::SideTwo, 74);
    let paralysis = inflict_status(SideReference::SideTwo, PokemonStatus::PARALYZE);

    assert_eq!(
        generate_with_moves(&mut state, Choices::THUNDERBOLT, Choices::SPLASH),
        [
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![damage.clone()],
            },
            StateInstructions {
                percentage: 10.0,
                instruction_list: vec![damage, paralysis.clone()],
            },
        ]
    );
    assert_eq!(
        generate_with_moves(&mut state, Choices::THUNDERWAVE, Choices::SPLASH),
        single_branch(vec![paralysis])
    );
}

#[test]
fn test_gen3_stench_has_no_battle_effect() {
    let mut state = state_with_speeds(100, 50);
    state.side_one.get_active().ability = Abilities::STENCH;

    assert_eq!(
        generate_with_moves(&mut state, Choices::POUND, Choices::SPLASH),
        single_branch(vec![damage_side(SideReference::SideTwo, 48)])
    );
}

#[test]
fn test_gen3_growth_raises_only_special_attack_with_and_without_sun() {
    for weather in [Weather::NONE, Weather::SUN] {
        let mut state = State::default();
        state.weather.weather_type = weather;
        state.weather.turns_remaining = -1;

        assert_eq!(
            generate_with_moves(&mut state, Choices::GROWTH, Choices::SPLASH),
            single_branch(vec![boost(
                SideReference::SideOne,
                PokemonBoostableStat::SpecialAttack,
                1,
            )]),
            "{weather:?}"
        );
    }
}

#[test]
fn test_gen3_blizzard_can_miss_in_hail() {
    let mut state = state_with_speeds(100, 50);
    state.weather.weather_type = Weather::HAIL;
    state.weather.turns_remaining = -1;
    for side in [&mut state.side_one, &mut state.side_two] {
        side.get_active().types = (PokemonType::ICE, PokemonType::TYPELESS);
    }

    assert_eq!(
        generate_with_moves(&mut state, Choices::BLIZZARD, Choices::SPLASH),
        [
            StateInstructions {
                percentage: 100.0 * (1.0 - 0.7),
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 70.0,
                instruction_list: vec![damage_side(SideReference::SideTwo, 70)],
            },
        ]
    );
}

#[test]
fn test_gen3_toxic_can_miss_when_the_user_is_poison_type() {
    let mut state = state_with_speeds(100, 50);
    state.side_one.get_active().types = (PokemonType::POISON, PokemonType::TYPELESS);

    assert_eq!(
        generate_with_moves(&mut state, Choices::TOXIC, Choices::SPLASH),
        [
            StateInstructions {
                percentage: 100.0 * (1.0 - 0.85),
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 85.0,
                instruction_list: vec![
                    inflict_status(SideReference::SideTwo, PokemonStatus::TOXIC),
                    damage_side(SideReference::SideTwo, 6),
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref: SideReference::SideTwo,
                        side_condition: PokemonSideCondition::ToxicCount,
                        amount: 1,
                    }),
                ],
            },
        ]
    );
}

#[test]
fn test_gen3_sitrus_berry_heals_30_hp() {
    for (hp, maxhp, heal_amount) in [(100, 300, 30), (20, 40, 20)] {
        let mut state = State::default();
        set_hp(&mut state.side_one, hp, maxhp);
        state.side_one.get_active().item = Items::SITRUSBERRY;

        assert_eq!(
            generate_with_moves(&mut state, Choices::SPLASH, Choices::SPLASH),
            single_branch(vec![
                heal_side(SideReference::SideOne, heal_amount),
                Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideOne,
                    current_item: Items::SITRUSBERRY,
                    new_item: Items::NONE,
                }),
            ]),
            "{hp}/{maxhp}"
        );
    }
}

#[test]
fn test_gen3_guts_boosts_only_physical_moves() {
    for (move_id, damage_amount) in [(Choices::SURF, 74), (Choices::POUND, 70)] {
        let mut state = state_with_speeds(100, 50);
        let attacker = state.side_one.get_active();
        attacker.ability = Abilities::GUTS;
        attacker.status = PokemonStatus::BURN;

        assert_eq!(
            generate_with_moves(&mut state, move_id, Choices::SPLASH),
            single_branch(vec![
                damage_side(SideReference::SideTwo, damage_amount),
                damage_side(SideReference::SideOne, 12),
            ]),
            "{move_id:?}"
        );
    }
}

#[test]
fn test_gen3_choice_specs_has_no_effect() {
    let mut state = state_with_speeds(100, 50);
    state.side_one.get_active().item = Items::CHOICESPECS;

    assert_eq!(
        generate_with_moves(&mut state, Choices::SURF, Choices::SPLASH),
        single_branch(vec![damage_side(SideReference::SideTwo, 74)])
    );
}

#[test]
fn test_gen3_focus_sash_has_no_effect() {
    let mut state = state_with_speeds(100, 50);
    state.side_one.get_active().attack = 400;
    state.side_two.get_active().item = Items::FOCUSSASH;

    assert_eq!(
        generate_with_moves(&mut state, Choices::POUND, Choices::SPLASH),
        single_branch(vec![
            damage_side(SideReference::SideTwo, 100),
            Instruction::ToggleEndOfTurnPending,
        ])
    );
}

#[test]
fn test_gen3_dry_skin_has_no_effect() {
    for (weather, move_id, damage_amount) in [
        (Weather::RAIN, Choices::SPLASH, None),
        (Weather::RAIN, Choices::SURF, Some(111)),
        (Weather::NONE, Choices::ERUPTION, Some(118)),
    ] {
        let mut state = state_with_speeds(100, 50);
        state.weather.weather_type = weather;
        state.weather.turns_remaining = -1;
        state.side_two.get_active().ability = Abilities::DRYSKIN;
        set_hp(&mut state.side_two, 200, 300);

        assert_eq!(
            generate_with_moves(&mut state, move_id, Choices::SPLASH),
            single_branch(
                damage_amount
                    .map(|amount| damage_side(SideReference::SideTwo, amount))
                    .into_iter()
                    .collect()
            ),
            "{move_id:?}"
        );
    }
}

#[test]
fn test_gen3_wide_lens_has_no_effect() {
    let mut state = state_with_speeds(100, 50);
    state.side_one.get_active().item = Items::WIDELENS;
    set_hp(&mut state.side_two, 500, 500);

    assert_eq!(
        generate_with_moves(&mut state, Choices::POPULATIONBOMB, Choices::SPLASH),
        [
            StateInstructions {
                percentage: 100.0 * (1.0 - 0.9),
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![damage_side(SideReference::SideTwo, 24); 6],
            },
        ]
    );
}

#[test]
fn test_gen3_weather_ball_uses_the_category_of_its_type() {
    for (weather, damages) in [
        (Weather::SUN, [177, 177, 61]),
        (Weather::RAIN, [177, 177, 61]),
        (Weather::HAIL, [118, 118, 40]),
        (Weather::SAND, [79, 234, 79]),
        (Weather::NONE, [61, 177, 61]),
    ] {
        for ((attack, special_attack), damage_amount) in [(100, 300), (300, 300), (100, 100)]
            .iter()
            .copied()
            .zip(damages)
        {
            let mut state = state_with_speeds(100, 50);
            state.weather.weather_type = weather;
            state.weather.turns_remaining = -1;
            state.side_one.get_active().attack = attack;
            state.side_one.get_active().special_attack = special_attack;
            state.side_two.get_active().special_defense = 200;
            set_hp(&mut state.side_two, 1000, 1000);

            let branches = generate_with_moves(&mut state, Choices::WEATHERBALL, Choices::SPLASH);

            assert_eq!(branches.len(), 1);
            assert_eq!(
                branches[0].instruction_list[0],
                damage_side(SideReference::SideTwo, damage_amount),
                "{weather:?} {attack}/{special_attack}"
            );
        }
    }
}

#[test]
fn test_gen3_weather_ball_in_sun_is_reduced_by_light_screen() {
    for (reflect, light_screen, damage_amount) in [(5, 0, 177), (0, 5, 88)] {
        let mut state = state_with_speeds(100, 50);
        state.weather.weather_type = Weather::SUN;
        state.weather.turns_remaining = -1;
        state.side_one.get_active().special_attack = 300;
        state.side_two.get_active().special_defense = 200;
        state.side_two.side_conditions.reflect = reflect;
        state.side_two.side_conditions.light_screen = light_screen;
        set_hp(&mut state.side_two, 1000, 1000);

        let branches = generate_with_moves(&mut state, Choices::WEATHERBALL, Choices::SPLASH);

        assert_eq!(
            branches[0].instruction_list[0],
            damage_side(SideReference::SideTwo, damage_amount),
            "reflect {reflect}, light screen {light_screen}"
        );
    }
}

#[test]
fn test_gen3_contact_abilities_trigger_one_time_in_three() {
    for (ability, status, residual) in [
        (Abilities::STATIC, PokemonStatus::PARALYZE, None),
        (Abilities::FLAMEBODY, PokemonStatus::BURN, Some(12)),
        (Abilities::POISONPOINT, PokemonStatus::POISON, Some(12)),
    ] {
        let mut state = state_with_speeds(100, 50);
        state.side_two.get_active().ability = ability;
        let hit = damage_side(SideReference::SideTwo, 48);
        let mut afflicted = vec![hit.clone(), inflict_status(SideReference::SideOne, status)];
        afflicted.extend(residual.map(|amount| damage_side(SideReference::SideOne, amount)));

        let branches = generate_with_moves(&mut state, Choices::POUND, Choices::SPLASH);

        assert_eq!(branches.len(), 2, "{ability:?}");
        assert_eq!(branches[0].instruction_list, [hit]);
        assert_eq!(branches[1].instruction_list, afflicted);
        assert!(
            (branches[1].percentage - 100.0 / 3.0).abs() < 0.001,
            "{ability:?}: {}",
            branches[1].percentage
        );
    }
}

#[test]
fn test_gen3_charge_moves_charge_on_their_first_turn() {
    for (move_id, volatile_status) in [
        (Choices::BOUNCE, PokemonVolatileStatus::BOUNCE),
        (Choices::DIG, PokemonVolatileStatus::DIG),
        (Choices::DIVE, PokemonVolatileStatus::DIVE),
        (Choices::FLY, PokemonVolatileStatus::FLY),
        (Choices::RAZORWIND, PokemonVolatileStatus::RAZORWIND),
        (Choices::SKULLBASH, PokemonVolatileStatus::SKULLBASH),
        (Choices::SKYATTACK, PokemonVolatileStatus::SKYATTACK),
        (Choices::SOLARBEAM, PokemonVolatileStatus::SOLARBEAM),
    ] {
        let mut state = state_with_speeds(100, 50);

        let branches = generate_with_moves(&mut state, move_id, Choices::SPLASH);

        assert!(State::try_load(&state.serialize()).is_ok(), "{:?}", move_id);
        assert!(
            branches[0]
                .instruction_list
                .contains(&apply_volatile(SideReference::SideOne, volatile_status)),
            "{:?}",
            move_id
        );
    }
}
