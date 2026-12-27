#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
use poke_engine::engine::abilities::transform_focused;
use poke_engine::instruction::StateInstructions;
use poke_engine::state::{Move, SideReference, State};

#[test]
fn transform_restores_and_serializes_original_moves() {
    let mut state = State::default();
    state.side_one.get_active().moves.m0 = Move::deserialize("TACKLE;true;2");
    state.side_two.get_active().moves.m0 = Move::deserialize("THUNDERBOLT;true;0");
    let original = state.serialize();
    let mut instructions = StateInstructions::default();
    transform_focused(&mut state, &SideReference::SideOne, &mut instructions);
    assert_eq!(state.side_one.get_active_immutable().moves.m0.pp, 5);
    assert!(!state.side_one.get_active_immutable().moves.m0.disabled);
    let transformed = state.serialize();
    let resumed = State::deserialize(&transformed);
    assert_eq!(resumed.serialize(), transformed);
    state.reverse_instructions(&instructions.instruction_list);
    assert_eq!(state.serialize(), original);
    state.apply_instructions(&instructions.instruction_list);
    assert_eq!(state.serialize(), transformed);
}
