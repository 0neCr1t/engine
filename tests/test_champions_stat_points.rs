#![cfg(all(feature = "champions", feature = "doubles"))]

use poke_engine::state::State;

#[test]
fn champions_checked_states_reject_out_of_range_stat_points() {
    let mut state = State::default();
    state.side_one.get_active().evs = (0, 32, 0, 0, 0, 0);
    assert!(State::try_deserialize(&state.serialize()).is_ok());

    state.side_one.get_active().evs = (0, 0, 0, 252, 0, 0);
    let error = State::try_deserialize(&state.serialize()).unwrap_err();
    assert!(error.contains("Champions stat points"), "{}", error);
}
