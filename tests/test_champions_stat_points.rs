#![cfg(feature = "champions")]

use poke_engine::state::Pokemon;
#[cfg(feature = "doubles")]
use poke_engine::state::State;

#[test]
fn champions_checked_pokemon_rejects_stat_points_above_32() {
    let mut pokemon = Pokemon::default();
    pokemon.evs = (32, 32, 0, 0, 2, 0);
    assert!(Pokemon::try_deserialize(&pokemon.serialize()).is_ok());

    for evs in [
        (33, 0, 0, 0, 0, 0),
        (0, 33, 0, 0, 0, 0),
        (0, 0, 33, 0, 0, 0),
        (0, 0, 0, 33, 0, 0),
        (0, 0, 0, 0, 33, 0),
        (0, 0, 0, 0, 0, 252),
    ] {
        pokemon.evs = evs;
        let error = Pokemon::try_deserialize(&pokemon.serialize()).unwrap_err();
        assert!(error.contains("Champions stat points"), "{}", error);
    }
}

#[cfg(feature = "doubles")]
#[test]
fn champions_checked_states_reject_out_of_range_stat_points() {
    let mut state = State::default();
    state.side_one.get_active().evs = (0, 32, 0, 0, 0, 0);
    assert!(state.validate().is_ok());
    assert!(State::try_deserialize(&state.serialize()).is_ok());

    for evs in [(33, 0, 0, 0, 0, 0), (0, 0, 0, 252, 0, 0)] {
        state.side_one.get_active().evs = evs;
        let validate_error = state.validate().unwrap_err();
        assert!(
            validate_error.contains("Champions stat points"),
            "{}",
            validate_error
        );
        let serialized = state.serialize();
        let deserialize_error = State::try_deserialize(&serialized).unwrap_err();
        assert!(
            deserialize_error.contains("Champions stat points"),
            "{}",
            deserialize_error
        );
        assert_eq!(
            State::deserialize(&serialized).side_one.get_active().evs,
            evs
        );
    }
}

#[cfg(feature = "doubles")]
#[test]
fn champions_fixtures_still_load_with_stat_point_validation() {
    for line in include_str!("../data/doubles_champions_vgc.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        State::try_deserialize(line).unwrap();
    }

    let perish_fixture = include_str!("fixtures/doubles_bugfix_perish.txt")
        .trim_end()
        .replace("PERISH2:PERISH1:", "PERISH2:");
    State::try_deserialize(&perish_fixture).unwrap();
}
