#![cfg(not(any(feature = "gen1", feature = "gen2")))]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::Instruction;
use poke_engine::state::{PokemonIndex, PokemonMoveIndex, PokemonStatus, State};

fn play(state: &mut State, first: MoveChoice) -> Vec<Instruction> {
    let second = MoveChoice::Move(PokemonMoveIndex::M0);
    let branches = generate_instructions_from_move_pair(state, &first, &second, false);
    assert_eq!(branches.len(), 1);
    let instructions = branches.into_iter().next().unwrap().instruction_list;
    let before = format!("{:?}", state);
    state.apply_instructions(&instructions);
    let after = format!("{:?}", state);
    state.reverse_instructions(&instructions);
    assert_eq!(format!("{:?}", state), before);
    state.apply_instructions(&instructions);
    assert_eq!(format!("{:?}", state), after);
    instructions
}

fn start() -> State {
    let mut state = State::default();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::YAWN);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    let first = MoveChoice::Move(PokemonMoveIndex::M0);
    play(&mut state, first);
    assert!(state
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::YAWN));
    assert_eq!(state.side_two.volatile_status_durations.yawn, 1);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    state
}

#[test]
fn yawn_expires_and_reverses() {
    let mut state = start();
    play(&mut state, MoveChoice::Move(PokemonMoveIndex::M0));
    assert!(!state
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::YAWN));
    assert_eq!(state.side_two.volatile_status_durations.yawn, 0);
    assert_eq!(state.side_two.get_active().status, PokemonStatus::SLEEP);
}

#[test]
fn yawn_does_not_replace_existing_status() {
    let mut state = start();
    state.side_two.get_active().status = PokemonStatus::BURN;
    play(&mut state, MoveChoice::Move(PokemonMoveIndex::M0));
    assert_eq!(state.side_two.get_active().status, PokemonStatus::BURN);
    assert_eq!(state.side_two.volatile_status_durations.yawn, 0);
}

#[test]
fn switching_cancels_yawn() {
    let mut state = start();
    // Put the Yawn recipient on the switching side by using the opponent's action.
    let first = MoveChoice::Move(PokemonMoveIndex::M0);
    let second = MoveChoice::Switch(PokemonIndex::P1);
    let branches = generate_instructions_from_move_pair(&mut state, &first, &second, false);
    assert_eq!(branches.len(), 1);
    let instructions = &branches[0].instruction_list;
    let before = format!("{:?}", state);
    state.apply_instructions(instructions);
    assert!(!state
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::YAWN));
    assert_eq!(state.side_two.volatile_status_durations.yawn, 0);
    state.reverse_instructions(instructions);
    assert_eq!(format!("{:?}", state), before);
}
