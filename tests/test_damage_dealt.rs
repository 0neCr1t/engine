#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::{Choices, MoveCategory};
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Weather};
use poke_engine::instruction::{
    ChangeDamageDealtDamageInstruction, ChangeDamageDealtMoveCategoryInstruction,
    DamageInstruction, DecrementRestTurnsInstruction, Instruction, RemoveVolatileStatusInstruction,
    StateInstructions, SwitchInstruction, ToggleDamageDealtHitSubstituteInstruction,
    ToggleTrickRoomInstruction,
};
use poke_engine::state::{
    PokemonIndex, PokemonMoveIndex, PokemonStatus, PokemonType, SideReference, State,
};

const M0: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);
const M1: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M1);

fn apply_turn(state: &mut State, side_one: MoveChoice, side_two: MoveChoice) -> Vec<Instruction> {
    let before = format!("{:?}", state);
    let mut branches = generate_instructions_from_move_pair(state, &side_one, &side_two, false);
    assert_eq!(1, branches.len());
    let instructions = branches.remove(0).instruction_list;
    state.apply_instructions(&instructions);
    state.reverse_instructions(&instructions);
    assert_eq!(before, format!("{:?}", state));
    state.apply_instructions(&instructions);
    instructions
}

fn retaliation_state(side_one: [Choices; 2], side_two: [Choices; 2]) -> State {
    let mut state = State::default();
    state.use_damage_dealt = true;
    for (side, moves) in [
        (&mut state.side_one, side_one),
        (&mut state.side_two, side_two),
    ] {
        side.get_active()
            .replace_move(PokemonMoveIndex::M0, moves[0]);
        side.get_active()
            .replace_move(PokemonMoveIndex::M1, moves[1]);
    }
    for index in [PokemonIndex::P0, PokemonIndex::P1] {
        state.side_two.pokemon[index].hp = 400;
        state.side_two.pokemon[index].maxhp = 400;
    }
    state
}

fn damage(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

fn damage_dealt(side_ref: SideReference, damage_change: i16) -> Instruction {
    Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
        side_ref,
        damage_change,
    })
}

fn switch(side_ref: SideReference) -> Instruction {
    Instruction::Switch(SwitchInstruction {
        side_ref,
        previous_index: PokemonIndex::P0,
        next_index: PokemonIndex::P1,
    })
}

#[test]
fn test_previous_damage_dealt_resets_and_then_goes_to_a_new_value() {
    let mut state = State::default();
    state.use_damage_dealt = true;
    state.side_two.damage_dealt.damage = 10;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::COUNTER);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: -10,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 48,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 48,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 96,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_counter_after_physical_hit() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::COUNTER);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);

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
                damage_amount: 48,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 48,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 96,
            }),
        ],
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
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);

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
#[cfg(feature = "gen3")]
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
            Instruction::SetDamageDealtSideTwo(SetDamageDealtSideTwoInstruction {
                damage_change: 55,
                move_category: MoveCategory::Special,
                previous_move_category: MoveCategory::Physical,
                toggle_hit_substitute: false,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 100,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
#[cfg(feature = "gen3")]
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
            Instruction::SetDamageDealtSideTwo(SetDamageDealtSideTwoInstruction {
                damage_change: 55,
                move_category: MoveCategory::Special,
                previous_move_category: MoveCategory::Physical,
                toggle_hit_substitute: false,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_metalburst_after_physical_move() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::METALBURST);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);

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
                damage_amount: 48,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 48,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 72,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_comeuppance_after_physical_move() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::COMEUPPANCE);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);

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
                damage_amount: 48,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 48,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 72,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_metalburst_after_special_move() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::METALBURST);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::WATERGUN);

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
            Instruction::ChangeDamageDealtMoveCatagory(ChangeDamageDealtMoveCategoryInstruction {
                side_ref: SideReference::SideTwo,
                move_category: MoveCategory::Special,
                previous_move_category: MoveCategory::Physical,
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
fn test_metalburst_after_substitute_being_hit() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::METALBURST);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_one.substitute_health = 5;

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::DamageSubstitute(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 5,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 5,
            }),
            Instruction::ToggleDamageDealtHitSubstitute(
                ToggleDamageDealtHitSubstituteInstruction {
                    side_ref: SideReference::SideTwo,
                },
            ),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::SUBSTITUTE,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_metalburst_fails_moving_first() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::METALBURST);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    state.side_one.get_active().speed = 100;
    state.side_two.get_active().speed = 50;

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
                damage_amount: 48,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 48,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_metalburst_after_status_move() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::METALBURST);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_counter_after_special_hit() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::COUNTER);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::WATERGUN);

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
fn test_mirrorcoat_after_special_hit() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::MIRRORCOAT);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::WATERGUN);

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
            Instruction::ChangeDamageDealtMoveCatagory(ChangeDamageDealtMoveCategoryInstruction {
                side_ref: SideReference::SideTwo,
                move_category: MoveCategory::Special,
                previous_move_category: MoveCategory::Physical,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 64,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_mirrorcoat_after_physical_hit() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::MIRRORCOAT);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);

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
                damage_amount: 48,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 48,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_focuspunch_after_getting_hit() {
    let mut state = State::default();
    state.use_damage_dealt = true;
    state.weather.weather_type = Weather::SUN;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::FOCUSPUNCH);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);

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
                damage_amount: 48,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 48,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_focuspunch_after_substitute_getting_hit() {
    let mut state = State::default();
    state.use_damage_dealt = true;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_one.substitute_health = 1;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::FOCUSPUNCH);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);

    let vec_of_instructions = generate_instructions_from_move_pair(
        &mut state,
        &MoveChoice::Move(PokemonMoveIndex::M0),
        &MoveChoice::Move(PokemonMoveIndex::M0),
        false,
    );

    let expected_instructions = vec![StateInstructions {
        percentage: 100.0,
        instruction_list: vec![
            Instruction::DamageSubstitute(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 1,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_change: 1,
            }),
            Instruction::ToggleDamageDealtHitSubstitute(
                ToggleDamageDealtHitSubstituteInstruction {
                    side_ref: SideReference::SideTwo,
                },
            ),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: PokemonVolatileStatus::SUBSTITUTE,
            }),
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 100,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideOne,
                damage_change: 100,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn test_focuspunch_after_status_move() {
    let mut state = State::default();
    state.use_damage_dealt = true;

    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::FOCUSPUNCH);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);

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
                side_ref: SideReference::SideTwo,
                damage_amount: 100,
            }),
            Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                side_ref: SideReference::SideOne,
                damage_change: 100,
            }),
        ],
    }];
    assert_eq!(expected_instructions, vec_of_instructions);
}

#[test]
fn damage_from_the_previous_turn_is_ignored_when_the_foe_switches_or_moves_later() {
    for (retaliation, hit, taken, reply) in [
        (Choices::COUNTER, Choices::TACKLE, 48, None),
        (Choices::MIRRORCOAT, Choices::WATERGUN, 32, None),
        (Choices::METALBURST, Choices::TACKLE, 48, None),
        (Choices::COMEUPPANCE, Choices::TACKLE, 48, None),
        (Choices::FOCUSPUNCH, Choices::TACKLE, 48, Some(236)),
        (Choices::AVALANCHE, Choices::TACKLE, 48, Some(48)),
    ] {
        for foe_action in [MoveChoice::Switch(PokemonIndex::P1), M1] {
            let mut state =
                retaliation_state([retaliation, Choices::SPLASH], [hit, Choices::TRICKROOM]);
            apply_turn(&mut state, M1, M0);

            let mut expected = vec![damage_dealt(SideReference::SideTwo, -taken)];
            if hit == Choices::WATERGUN {
                expected.push(Instruction::ChangeDamageDealtMoveCatagory(
                    ChangeDamageDealtMoveCategoryInstruction {
                        side_ref: SideReference::SideTwo,
                        move_category: MoveCategory::Physical,
                        previous_move_category: MoveCategory::Special,
                    },
                ));
            }
            if foe_action != M1 {
                expected.push(switch(SideReference::SideTwo));
            }
            if let Some(amount) = reply {
                expected.push(damage(SideReference::SideTwo, amount));
                expected.push(damage_dealt(SideReference::SideOne, amount));
            }
            if foe_action == M1 {
                expected.push(Instruction::ToggleTrickRoom(ToggleTrickRoomInstruction {
                    currently_active: false,
                    new_trickroom_turns_remaining: 5,
                    previous_trickroom_turns_remaining: 0,
                }));
                expected.push(Instruction::DecrementTrickRoomTurnsRemaining);
            }
            assert_eq!(
                expected,
                apply_turn(&mut state, M0, foe_action),
                "{:?} {:?}",
                retaliation,
                foe_action
            );
        }
    }
}

#[test]
fn a_pivot_pause_keeps_the_damage_but_avalanche_ignores_the_replacement() {
    for (retaliation, reply) in [
        (Choices::COUNTER, vec![damage(SideReference::SideTwo, 110)]),
        (Choices::FOCUSPUNCH, vec![]),
        (
            Choices::AVALANCHE,
            vec![
                damage(SideReference::SideTwo, 48),
                damage_dealt(SideReference::SideOne, 48),
            ],
        ),
    ] {
        let mut state = retaliation_state(
            [retaliation, Choices::SPLASH],
            [Choices::UTURN, Choices::SPLASH],
        );
        apply_turn(&mut state, M0, M0);
        assert!(state.side_two.force_switch);

        let mut expected = vec![
            Instruction::ToggleSideTwoForceSwitch,
            switch(SideReference::SideTwo),
        ];
        expected.extend(reply);
        assert_eq!(
            expected,
            apply_turn(&mut state, M0, MoveChoice::Switch(PokemonIndex::P1)),
            "{:?}",
            retaliation
        );
    }
}

#[test]
fn replacing_a_fainted_pokemon_does_not_clear_the_damage_record() {
    let mut state = State::default();
    state.use_damage_dealt = true;
    state.side_one.get_active().hp = 0;
    state.side_two.damage_dealt.damage = 48;

    assert_eq!(
        vec![switch(SideReference::SideOne)],
        apply_turn(
            &mut state,
            MoveChoice::Switch(PokemonIndex::P1),
            MoveChoice::None
        )
    );
}

#[test]
fn sleep_talk_clears_the_damage_record_once() {
    let mut state = retaliation_state(
        [Choices::SLEEPTALK, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    );
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    state.side_one.get_active().rest_turns = 3;
    state.side_one.damage_dealt.damage = 10;

    assert_eq!(
        vec![
            damage_dealt(SideReference::SideOne, -10),
            Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                side_ref: SideReference::SideOne,
            }),
        ],
        apply_turn(&mut state, M0, M0)
    );
}

#[test]
fn test_simultaneous_switches_reset_the_damage_dealt() {
    let mut state = State::default();
    state.use_damage_dealt = true;
    state.side_one.get_active().speed = 200;
    state.side_two.damage_dealt.damage = 48;
    let change = MoveChoice::Switch(PokemonIndex::P1);

    assert_eq!(
        apply_turn(&mut state, change, change),
        [
            damage_dealt(SideReference::SideTwo, -48),
            switch(SideReference::SideOne),
            switch(SideReference::SideTwo),
        ]
    );
}
