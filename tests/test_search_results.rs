use poke_engine::choices::Choices;
use poke_engine::decision::{root_get_all_side_options, side_action_to_string, SideAction};
use poke_engine::engine::evaluate::evaluate;
use poke_engine::mcts::{perform_mcts_with_seed, MctsResult};
use poke_engine::mcts_threaded::perform_mcts_shared_tree_with_seed;
use poke_engine::search::{expectiminimax_search, iterative_deepen_expectiminimax, pick_safest};
#[cfg(feature = "doubles")]
use poke_engine::state::{ActiveSlot, PokemonIndex};
use poke_engine::state::{Pokemon, PokemonMoveIndex, Side, SideReference, State};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SEED: u64 = 1;
const KNOCKOUT_ITERATIONS: u32 = 200;
const REPEATED_ITERATIONS: u32 = 1000;
const EVALUATION_BOUND: f32 = 5000.0;
const SAMPLED_OPTIONS: usize = 5;

fn set_last_moves(pokemon: &mut Pokemon, speed: i16, moves: &[Choices]) {
    pokemon.hp = 1;
    pokemon.speed = speed;
    pokemon.terastallized = true;
    for (slot, move_index) in [
        PokemonMoveIndex::M0,
        PokemonMoveIndex::M1,
        PokemonMoveIndex::M2,
        PokemonMoveIndex::M3,
    ]
    .iter()
    .enumerate()
    {
        if let Some(&choice) = moves.get(slot) {
            pokemon.replace_move(*move_index, choice);
        }
        pokemon.moves[move_index].disabled = slot >= moves.len();
    }
}

fn knockout_state() -> State {
    let mut state = State::default();
    for side in [&mut state.side_one, &mut state.side_two] {
        for pokemon in side.pokemon.pkmn.iter_mut().skip(1) {
            pokemon.hp = 0;
        }
    }
    let finisher = [Choices::SWIFT, Choices::SPLASH];
    set_last_moves(state.side_one.get_active(), 200, &finisher);
    set_last_moves(state.side_two.get_active(), 50, &[Choices::SWIFT]);
    state
}

#[cfg(feature = "doubles")]
fn doubles_knockout_state() -> State {
    let mut state = knockout_state();
    let partner = &mut state.side_one.pokemon[PokemonIndex::P1];
    set_last_moves(partner, 150, &[Choices::SPLASH]);
    for side in [&mut state.side_one, &mut state.side_two] {
        side.slot_b = Some(ActiveSlot {
            active_index: PokemonIndex::P1,
            ..ActiveSlot::default()
        });
    }
    state.validate().unwrap();
    state
}

fn knocks_out(action: &SideAction, side: &Side) -> bool {
    side_action_to_string(action, side).starts_with("swift")
}

fn assert_winning_matrix(
    state: &State,
    winner: SideReference,
    one: &[SideAction],
    two: &[SideAction],
    scores: &Vec<f32>,
) {
    let (row, value) = pick_safest(scores, one.len(), two.len());
    match winner {
        SideReference::SideOne => {
            assert!(value > EVALUATION_BOUND, "{:?}", scores);
            assert!(knocks_out(&one[row], &state.side_one), "{:?}", scores);
        }
        SideReference::SideTwo => assert!(value < -EVALUATION_BOUND, "{:?}", scores),
    }
}

fn assert_every_search_knocks_out(mut state: State, winner: SideReference) {
    if let SideReference::SideTwo = winner {
        std::mem::swap(&mut state.side_one, &mut state.side_two);
    }
    let (one, two) = root_get_all_side_options(&state);

    let scores = expectiminimax_search(
        &mut state,
        3,
        one.clone(),
        two.clone(),
        true,
        &Arc::new(Mutex::new(true)),
    );
    assert_winning_matrix(&state, winner, &one, &two, &scores);

    let (deep_one, deep_two, scores, depth) = iterative_deepen_expectiminimax(
        &mut state,
        one.clone(),
        two.clone(),
        Duration::from_secs(60),
    );
    assert_eq!(i8::MAX, depth);
    assert_winning_matrix(&state, winner, &deep_one, &deep_two, &scores);

    let single = perform_mcts_with_seed(
        &mut state,
        one.clone(),
        two.clone(),
        Duration::ZERO,
        KNOCKOUT_ITERATIONS,
        Some(SEED),
    );
    let shared = perform_mcts_shared_tree_with_seed(
        &mut state,
        one,
        two,
        Duration::ZERO,
        KNOCKOUT_ITERATIONS,
        2,
        Some(SEED),
    );
    for result in [single, shared] {
        let options = match winner {
            SideReference::SideOne => result.s1,
            SideReference::SideTwo => result.s2,
        };
        let preferred = options.iter().max_by_key(|option| option.visits).unwrap();
        assert!(knocks_out(
            &preferred.move_choice,
            state.get_side_immutable(&winner)
        ));
    }
}

fn data_states() -> Vec<State> {
    let states = include_str!("../data/gen9randombattle.txt")
        .lines()
        .filter(|line| {
            !cfg!(feature = "gen3") || !line.contains("SNOW;") && !line.contains("TERRAIN;")
        })
        .map(State::deserialize);
    #[cfg(feature = "doubles")]
    let states = states.chain(
        include_str!("../data/doubles_champions_vgc.txt")
            .lines()
            .map(|line| State::try_deserialize(line).unwrap()),
    );
    states.collect()
}

fn sampled(options: Vec<SideAction>) -> Vec<SideAction> {
    let step = options.len().div_ceil(SAMPLED_OPTIONS);
    options.into_iter().step_by(step).collect()
}

fn visits_and_scores(result: &MctsResult) -> Vec<(u32, f32)> {
    result
        .s1
        .iter()
        .chain(&result.s2)
        .map(|option| (option.visits, option.total_score))
        .collect()
}

#[test]
fn every_search_takes_the_winning_knockout_on_either_side() {
    assert_every_search_knocks_out(knockout_state(), SideReference::SideOne);
    assert_every_search_knocks_out(knockout_state(), SideReference::SideTwo);
}

#[cfg(feature = "doubles")]
#[test]
fn every_search_takes_the_winning_knockout_on_either_side_in_doubles() {
    assert_every_search_knocks_out(doubles_knockout_state(), SideReference::SideOne);
    assert_every_search_knocks_out(doubles_knockout_state(), SideReference::SideTwo);
}

#[test]
fn pick_safest_returns_the_row_with_the_best_worst_case() {
    let scores = vec![9.0, 1.0, 4.0, 5.0, 3.0, f32::NAN];

    assert_eq!((1, 4.0), pick_safest(&scores, 3, 2));
}

#[cfg(not(feature = "gen1"))]
#[test]
fn pruning_does_not_change_the_chosen_action_or_its_value() {
    for mut state in data_states() {
        let (one, two) = root_get_all_side_options(&state);
        let (one, two) = (sampled(one), sampled(two));

        let [pruned, full] = [true, false].map(|ab_prune| {
            let scores = expectiminimax_search(
                &mut state,
                1,
                one.clone(),
                two.clone(),
                ab_prune,
                &Arc::new(Mutex::new(true)),
            );
            pick_safest(&scores, one.len(), two.len())
        });

        assert_eq!(full, pruned, "{}", state.serialize());
    }
}

#[test]
fn evaluation_is_antisymmetric_when_the_sides_are_swapped() {
    for state in data_states() {
        let mut swapped = state.clone();
        std::mem::swap(&mut swapped.side_one, &mut swapped.side_two);

        let sum = evaluate(&state) + evaluate(&swapped);

        assert!(sum.abs() < 1e-3, "{}: {}", sum, state.serialize());
    }
}

#[test]
fn a_seed_repeats_a_single_threaded_search() {
    let mut state = State::default();
    for side in [&mut state.side_one, &mut state.side_two] {
        side.get_active()
            .replace_move(PokemonMoveIndex::M0, Choices::THUNDER);
        side.get_active()
            .replace_move(PokemonMoveIndex::M1, Choices::HYPNOSIS);
    }
    let (one, two) = root_get_all_side_options(&state);
    let mut search = || {
        let single = perform_mcts_with_seed(
            &mut state,
            one.clone(),
            two.clone(),
            Duration::ZERO,
            REPEATED_ITERATIONS,
            Some(SEED),
        );
        let shared = perform_mcts_shared_tree_with_seed(
            &mut state,
            one.clone(),
            two.clone(),
            Duration::ZERO,
            REPEATED_ITERATIONS,
            1,
            Some(SEED),
        );
        [visits_and_scores(&single), visits_and_scores(&shared)]
    };

    assert_eq!(search(), search());
}
