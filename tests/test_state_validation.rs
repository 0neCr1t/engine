use poke_engine::choices::Choices;
use poke_engine::decision::root_get_all_side_options;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Terrain};
use poke_engine::mcts::perform_mcts;
use poke_engine::pokemon::PokemonName;
use poke_engine::search::{expectiminimax_search, iterative_deepen_expectiminimax};
use poke_engine::state::{LastUsedMove, PokemonMoveIndex, State};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn assert_rejected(state: &State, field: &str) {
    for error in [
        state.validate().unwrap_err(),
        State::try_load(&state.serialize()).unwrap_err(),
    ] {
        assert!(error.contains(field), "{}: {}", field, error);
    }
}

fn assert_loads_like_the_trusted_reader(text: &str) {
    let state = State::try_load(text).unwrap();
    assert_eq!(state.serialize(), State::deserialize(text).serialize());
}

#[test]
fn malformed_text_is_an_error() {
    let valid = State::default().serialize();
    let malformed = [
        String::new(),
        "x".to_string(),
        "/".to_string(),
        valid[..valid.len() / 2].to_string(),
        valid.replacen("/false", "", 1),
        valid.replacen("/", "=x/", 1),
        valid.replacen("NONE,100,", "NONE,x,", 1),
        valid.replacen("NONE,100,", "NOTAPOKEMON,100,", 1),
        format!("{}/", valid),
    ];

    for text in malformed {
        assert!(State::try_deserialize(&text).is_err(), "{}", text);
        assert!(State::try_load(&text).is_err(), "{}", text);
    }
}

#[cfg(not(feature = "doubles"))]
#[test]
fn doubles_duration_fields_are_errors_without_doubles() {
    let valid = State::default().serialize();
    for extra in [";0", ";0;1"] {
        let text = valid.replacen("=0;0;0;0;0;0=", &format!("=0;0;0;0;0;0{}=", extra), 1);
        assert_ne!(text, valid);
        assert!(State::try_deserialize(&text).is_err(), "{}", text);
    }
}

#[test]
fn out_of_range_values_are_errors() {
    let cases: [(&str, fn(&mut State)); 9] = [
        ("boosts", |state| state.side_one.attack_boost = 7),
        ("rest_turns", |state| {
            state.side_one.get_active().rest_turns = 7
        }),
        ("sleep_turns", |state| {
            state.side_one.get_active().sleep_turns = 9
        }),
        ("level", |state| state.side_one.get_active().level = 101),
        ("hp", |state| state.side_one.get_active().maxhp = 3000),
        ("volatile durations", |state| {
            state
                .side_one
                .volatile_statuses
                .insert(PokemonVolatileStatus::TAUNT);
            state.side_one.volatile_status_durations.taunt = 5;
        }),
        ("last used move with encore", |state| {
            state
                .side_one
                .volatile_statuses
                .insert(PokemonVolatileStatus::ENCORE);
            state.side_one.last_used_move = LastUsedMove::None;
        }),
        ("side conditions", |state| {
            state.side_one.side_conditions.toxic_count = 101
        }),
        ("terrain turns_remaining", |state| {
            state.terrain.turns_remaining = -2
        }),
    ];

    for (field, change) in cases {
        let mut state = State::default();
        change(&mut state);
        assert_rejected(&state, field);
    }
}

#[test]
fn legacy_singles_forms_load_like_the_trusted_reader() {
    let mut state = State::default();
    state.side_one.side_conditions.toxic_count = 100;
    state.side_one.pokemon.pkmn[1].hp = 0;
    state.side_one.pokemon.pkmn[1].maxhp = 0;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::LEECHSEED);
    state.terrain.terrain_type = Terrain::NONE;
    state.terrain.turns_remaining = -1;
    state.trick_room.turns_remaining = -1;
    let serialized = state.serialize();
    let conditions = state.side_one.side_conditions.serialize();
    let trailing_separator = serialized.replacen(&conditions, &format!("{};", conditions), 1);
    assert_ne!(serialized, trailing_separator);

    assert!(state.validate().is_ok());
    assert_loads_like_the_trusted_reader(&serialized);
    assert_loads_like_the_trusted_reader(&trailing_separator);
}

#[cfg(not(feature = "doubles"))]
#[test]
fn a_doubles_position_is_an_error_without_doubles() {
    let line = include_str!("../data/doubles_champions_vgc.txt")
        .lines()
        .next()
        .unwrap();

    assert_eq!(
        State::try_load(line).unwrap_err(),
        "side has 55 fields, expected 29"
    );
}

#[cfg(feature = "gen3")]
#[test]
fn a_taunt_duration_gen3_cannot_reach_is_an_error() {
    let mut state = State::default();
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TAUNT);
    state.side_one.volatile_status_durations.taunt = 1;
    assert!(State::try_load(&state.serialize()).is_ok());

    state.side_one.volatile_status_durations.taunt = 2;
    assert_rejected(&state, "volatile durations");
}

#[cfg(any(feature = "gen2", feature = "gen3"))]
#[test]
fn pending_end_of_turn_text_is_validated_and_kept() {
    let mut state = State::default();
    state.end_of_turn_pending = true;
    let serialized = state.serialize();

    assert!(serialized.ends_with("/eot"));
    assert!(State::try_load(&serialized).unwrap().end_of_turn_pending);
    assert!(State::try_load(&serialized.replace("/eot", "/x")).is_err());
}

#[cfg(feature = "gen1")]
#[test]
fn partial_trap_lock_text_is_validated() {
    let serialized = State::default().serialize();
    let locked = serialized.replacen("=0;0;0;0;0;0=", "=0;0;0;0;0;0;p:0:1:14=", 1);
    assert_ne!(serialized, locked);

    assert_loads_like_the_trusted_reader(&locked);
    assert!(State::try_load(&locked.replace(";p:0:1:14=", ";p:0:5:14=")).is_err());
}

fn state_with_a_pending_move(saved: Choices) -> State {
    let mut state = State::default();
    for side in [&mut state.side_one, &mut state.side_two] {
        for pokemon in side.pokemon.pkmn.iter_mut() {
            pokemon.id = PokemonName::CHANSEY;
            pokemon.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
        }
    }
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    state.side_one.get_active().hp = 0;
    state.side_one.force_switch = true;
    state.side_one.switch_out_move_second_saved_move = saved;
    state.side_two.force_switch = true;
    state
}

#[test]
fn a_pending_move_the_active_lacks_is_an_error() {
    assert_rejected(
        &state_with_a_pending_move(Choices::SURF),
        "switch_out_move_second_saved_move",
    );
    for saved in [Choices::NONE, Choices::TACKLE] {
        assert!(State::try_load(&state_with_a_pending_move(saved).serialize()).is_ok());
    }

    let mut stale = state_with_a_pending_move(Choices::SURF);
    stale.side_two.force_switch = false;
    assert!(State::try_load(&stale.serialize()).is_ok());
}

#[test]
fn a_pending_move_the_active_lacks_still_leaves_an_option() {
    let mut state = state_with_a_pending_move(Choices::SURF);
    state.side_one.force_switch = false;
    assert_eq!(state.get_all_options().0, vec![MoveChoice::None]);

    let mut mirrored = State::default();
    mirrored.side_one.force_switch = true;
    mirrored.side_two.switch_out_move_second_saved_move = Choices::SURF;
    assert_eq!(mirrored.get_all_options().1, vec![MoveChoice::None]);

    for saved in [Choices::SURF, Choices::TACKLE] {
        let mut state = state_with_a_pending_move(saved);
        let (side_one, side_two) = root_get_all_side_options(&state);
        let searched = perform_mcts(
            &mut state,
            side_one.clone(),
            side_two.clone(),
            Duration::ZERO,
            1000,
        );
        assert_eq!(searched.iteration_count, 1000);

        let matrix = expectiminimax_search(
            &mut state,
            3,
            side_one.clone(),
            side_two.clone(),
            false,
            &Arc::new(Mutex::new(true)),
        );
        assert!(matrix.iter().all(|score| score.is_finite()), "{:?}", matrix);

        let (_, _, deepened, _) = iterative_deepen_expectiminimax(
            &mut state,
            side_one,
            side_two,
            Duration::from_millis(50),
        );
        assert!(
            deepened.iter().all(|score| score.is_finite()),
            "{:?}",
            deepened
        );
    }
}
