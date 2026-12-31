#![cfg(any(feature = "gen1", feature = "gen2"))]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, DamageInstruction, Instruction,
    RemoveVolatileStatusInstruction, StateInstructions,
};
use poke_engine::state::{PokemonBoostableStat, PokemonMoveIndex, SideReference, State};

const TWO_TURN_MOVES: &[(Choices, PokemonVolatileStatus, i16)] = &[
    (Choices::FLY, PokemonVolatileStatus::FLY, 79),
    (Choices::DIG, PokemonVolatileStatus::DIG, 79),
    (Choices::SOLARBEAM, PokemonVolatileStatus::SOLARBEAM, 79),
    (Choices::RAZORWIND, PokemonVolatileStatus::RAZORWIND, 119),
    (Choices::SKULLBASH, PokemonVolatileStatus::SKULLBASH, 119),
    (Choices::SKYATTACK, PokemonVolatileStatus::SKYATTACK, 79),
];

const CHARGE_SLOT: PokemonMoveIndex = PokemonMoveIndex::M1;

fn charging_state(move_id: Choices, charging_side: SideReference) -> State {
    let mut state = State::default();
    let (attacking_side, defending_side) = state.get_both_sides(&charging_side);

    let attacker = attacking_side.get_active();
    attacker.replace_move(CHARGE_SLOT, move_id);
    let choice = &mut attacker.moves[&CHARGE_SLOT].choice;
    choice.accuracy = 100.0;
    choice.base_power = 100.0;
    choice.secondaries = None;

    let defender = defending_side.get_active();
    defender.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    defender.hp = 400;
    defender.maxhp = 400;

    state
}

fn run_turn(state: &mut State, charging_side: SideReference) -> Vec<StateInstructions> {
    let charge = MoveChoice::Move(CHARGE_SLOT);
    let reply = MoveChoice::Move(PokemonMoveIndex::M0);
    let (side_one_move, side_two_move) = match charging_side {
        SideReference::SideOne => (charge, reply),
        SideReference::SideTwo => (reply, charge),
    };
    let before = format!("{state:?}");

    let branches =
        generate_instructions_from_move_pair(state, &side_one_move, &side_two_move, false);

    assert_eq!(format!("{state:?}"), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
    branches
}

fn locked_options(
    options: (Vec<MoveChoice>, Vec<MoveChoice>),
    charging_side: SideReference,
) -> (Vec<MoveChoice>, Vec<MoveChoice>) {
    let locked = vec![MoveChoice::Move(CHARGE_SLOT)];
    match charging_side {
        SideReference::SideOne => (locked, options.1),
        SideReference::SideTwo => (options.0, locked),
    }
}

#[test]
fn two_turn_moves_lock_the_user_until_they_hit() {
    for charging_side in [SideReference::SideOne, SideReference::SideTwo] {
        for &(move_id, volatile_status, damage_amount) in TWO_TURN_MOVES {
            let mut state = charging_state(move_id, charging_side);
            let initial_state = format!("{state:?}");
            let free_options = state.get_all_options();

            let first_turn = run_turn(&mut state, charging_side);

            let mut charge_instructions = vec![Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: charging_side,
                    volatile_status,
                },
            )];
            if cfg!(feature = "gen2") && move_id == Choices::SKULLBASH {
                charge_instructions.push(Instruction::Boost(BoostInstruction {
                    side_ref: charging_side,
                    stat: PokemonBoostableStat::Defense,
                    amount: 1,
                }));
            }
            assert_eq!(
                first_turn,
                vec![StateInstructions {
                    percentage: 100.0,
                    instruction_list: charge_instructions,
                }],
                "{move_id:?}"
            );
            state.apply_instructions(&first_turn[0].instruction_list);

            let expected_options = locked_options(free_options.clone(), charging_side);
            assert_eq!(state.get_all_options(), expected_options, "{move_id:?}");
            assert_eq!(
                state.root_get_all_options(),
                expected_options,
                "{move_id:?}"
            );

            let second_turn = run_turn(&mut state, charging_side);

            assert_eq!(
                second_turn,
                vec![StateInstructions {
                    percentage: 100.0,
                    instruction_list: vec![
                        Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                            side_ref: charging_side,
                            volatile_status,
                        }),
                        Instruction::Damage(DamageInstruction {
                            side_ref: charging_side.get_other_side(),
                            damage_amount,
                        }),
                    ],
                }],
                "{move_id:?}"
            );
            state.apply_instructions(&second_turn[0].instruction_list);
            assert_eq!(state.get_all_options(), free_options, "{move_id:?}");

            state.reverse_instructions(&second_turn[0].instruction_list);
            state.reverse_instructions(&first_turn[0].instruction_list);
            assert_eq!(format!("{state:?}"), initial_state, "{move_id:?}");
        }
    }
}
