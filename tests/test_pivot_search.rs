#![cfg(not(feature = "gen1"))]

use poke_engine::choices::Choices;
use poke_engine::decision::{
    generate_instructions_from_side_actions, get_all_side_options, root_get_all_side_options,
    side_action_to_string,
};
use poke_engine::engine::evaluate::evaluate;
use poke_engine::mcts::perform_mcts;
use poke_engine::pokemon::PokemonName;
use poke_engine::search::{expectiminimax_search, iterative_deepen_expectiminimax, pick_safest};
use poke_engine::state::{PokemonMoveIndex, PokemonStatus, Side, State};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn set_team(side: &mut Side, alive: usize, speed: i16, moves: &[Choices]) {
    let names = [
        PokemonName::PIKACHU,
        PokemonName::SNORLAX,
        PokemonName::CHARIZARD,
        PokemonName::BLASTOISE,
        PokemonName::VENUSAUR,
        PokemonName::GENGAR,
    ];
    for (index, pokemon) in side.pokemon.pkmn.iter_mut().enumerate() {
        pokemon.id = names[index];
        pokemon.hp = if index < alive { 100 } else { 0 };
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
            pokemon.replace_move(
                *move_index,
                moves.get(slot).copied().unwrap_or(Choices::NONE),
            );
            pokemon.moves[move_index].disabled = slot >= moves.len();
        }
    }
}

fn pivot_state(pivot: Choices, foe_moves: &[Choices]) -> State {
    let mut state = State::default();
    set_team(&mut state.side_one, 3, 200, &[pivot]);
    set_team(&mut state.side_two, 1, 50, foe_moves);
    state
}

fn swap_sides(mut state: State) -> State {
    std::mem::swap(&mut state.side_one, &mut state.side_two);
    state
}

fn search(state: &mut State, depth: i8) -> (Vec<Vec<f32>>, Vec<String>) {
    let before = state.serialize();
    let (one, two) = root_get_all_side_options(state);
    let scores = expectiminimax_search(
        state,
        depth,
        one.clone(),
        two.clone(),
        false,
        &Arc::new(Mutex::new(true)),
    );
    assert_eq!(before, state.serialize());
    let rows = scores.chunks(two.len()).map(<[f32]>::to_vec).collect();
    let names = one
        .iter()
        .map(|action| side_action_to_string(action, &state.side_one))
        .collect();
    (rows, names)
}

fn finished_turn_score(state: &mut State, one: usize, two: usize) -> f32 {
    let (s1, s2) = get_all_side_options(state);
    let mut score = 0.0;
    for branch in generate_instructions_from_side_actions(state, &s1[one], &s2[two], false) {
        state.apply_instructions(&branch.instruction_list);
        let value = if state.side_one.force_switch || state.side_two.force_switch {
            let (next_one, next_two) = get_all_side_options(state);
            let scores = (0..next_one.len())
                .flat_map(|i| (0..next_two.len()).map(move |j| (i, j)))
                .map(|(i, j)| finished_turn_score(state, i, j))
                .collect();
            pick_safest(&scores, next_one.len(), next_two.len()).1
        } else {
            evaluate(state)
        };
        state.reverse_instructions(&branch.instruction_list);
        score += branch.percentage * value / 100.0;
    }
    score
}

#[test]
fn a_pivot_at_the_horizon_includes_the_pending_foe_action() {
    for pivot in [Choices::BATONPASS, Choices::UTURN] {
        let mut state = pivot_state(pivot, &[Choices::TACKLE, Choices::SPLASH]);
        let expected = [0, 1].map(|foe| finished_turn_score(&mut state, 0, foe));

        let (rows, _) = search(&mut state, 1);

        assert_eq!(expected.as_slice(), rows[0]);
        assert!(rows[0][0] < rows[0][1], "{:?}: {:?}", pivot, rows[0]);

        let mut mirrored = swap_sides(state);
        let expected = [0, 1].map(|own| finished_turn_score(&mut mirrored, own, 0));

        let (rows, _) = search(&mut mirrored, 1);

        assert_eq!(expected, [rows[0][0], rows[1][0]]);
        assert!(rows[0][0] > rows[1][0], "{:?}: {:?}", pivot, rows);
    }
}

#[test]
fn a_baton_pass_finishes_its_turn_with_the_residuals() {
    for speed in [10, 100] {
        let mut state = State::default();
        set_team(&mut state.side_one, 3, speed, &[Choices::BATONPASS]);
        set_team(&mut state.side_two, 1, 50, &[Choices::SPLASH]);
        let foe = state.side_two.get_active();
        foe.hp = 1;
        foe.status = PokemonStatus::POISON;

        let (rows, names) = search(&mut state, 1);

        assert_eq!("batonpass", names[0]);
        assert!(rows[0][0] > 9_000.0, "{:?}", rows);

        let before = state.serialize();
        let (one, two) = root_get_all_side_options(&state);
        let result = perform_mcts(&mut state, one, two, Duration::ZERO, 2_000);

        assert!(result.s1[0].average_score() > 0.9);
        assert_eq!(before, state.serialize());
    }
}

#[test]
fn two_pivots_in_one_turn_finish_it_at_the_horizon() {
    let mut state = pivot_state(Choices::UTURN, &[Choices::UTURN]);
    for pokemon in state.side_two.pokemon.pkmn.iter_mut().skip(1).take(2) {
        pokemon.hp = 100;
    }
    state.side_two.get_active().status = PokemonStatus::POISON;
    let expected = finished_turn_score(&mut state, 0, 0);

    let (rows, _) = search(&mut state, 1);

    assert_eq!(expected, rows[0][0]);
}

#[test]
fn a_pivot_that_ends_the_battle_scores_as_a_win_of_that_turn() {
    let mut state = pivot_state(Choices::UTURN, &[Choices::SPLASH]);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M1, Choices::TACKLE);
    state.side_one.get_active().moves[&PokemonMoveIndex::M1].disabled = false;
    state.side_two.get_active().hp = 1;

    for depth in 1..=3 {
        let (rows, _) = search(&mut state, depth);

        assert_eq!(rows[1], rows[0], "depth {depth}");
        assert!(rows[0][0] > 9_000.0, "depth {}: {:?}", depth, rows);
    }
}

#[test]
fn a_pivot_that_forces_a_replacement_still_counts_its_turn() {
    let mut state = pivot_state(Choices::UTURN, &[Choices::SPLASH]);
    set_team(
        &mut state.side_one,
        2,
        200,
        &[Choices::UTURN, Choices::TACKLE],
    );
    set_team(&mut state.side_two, 2, 50, &[Choices::SPLASH]);
    for pokemon in state.side_two.pokemon.pkmn.iter_mut().take(2) {
        pokemon.hp = 1;
    }

    for depth in [3, 4] {
        let (rows, _) = search(&mut state, depth);

        assert!(rows[1][0] > 9_000.0, "depth {}: {:?}", depth, rows);
        assert!(
            (rows[0][0] - rows[1][0]).abs() < 1.0,
            "depth {}: {:?}",
            depth,
            rows
        );
    }
}

#[test]
fn a_replacement_after_an_end_of_turn_faint_uses_up_a_level() {
    let mut state = pivot_state(Choices::SPLASH, &[Choices::SPLASH]);
    let active = state.side_one.get_active();
    active.hp = 1;
    active.status = PokemonStatus::POISON;
    let (one, two) = get_all_side_options(&state);
    let branches = generate_instructions_from_side_actions(&mut state, &one[0], &two[0], false);
    assert_eq!(1, branches.len());
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(0, state.side_one.get_active_immutable().hp);
    assert!(!state.side_one.force_switch);
    let fainted = evaluate(&state);
    let replaced = [0, 1].map(|index| finished_turn_score(&mut state, index, 0));
    state.reverse_instructions(&branches[0].instruction_list);

    let (depth_one, _) = search(&mut state, 1);
    let (depth_two, _) = search(&mut state, 2);

    assert_eq!(fainted, depth_one[0][0]);
    assert_eq!(replaced[0].max(replaced[1]), depth_two[0][0]);
}

#[test]
fn a_pivot_user_that_faints_to_pursuit_does_not_stall_the_search() {
    let mut state = pivot_state(Choices::UTURN, &[Choices::PURSUIT]);
    state.side_one.get_active().hp = 1;

    for depth in 1..=3 {
        let (rows, _) = search(&mut state, depth);

        assert!(rows[0][0].is_finite());
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn a_pivot_user_that_faints_to_rocky_helmet_finishes_the_turn_without_switching() {
    use poke_engine::engine::items::Items;

    let mut state = pivot_state(Choices::UTURN, &[Choices::TACKLE, Choices::SPLASH]);
    state.side_one.get_active().hp = 1;
    let foe = state.side_two.get_active();
    foe.item = Items::ROCKYHELMET;
    foe.status = PokemonStatus::POISON;
    let (one, two) = root_get_all_side_options(&state);
    let branches = generate_instructions_from_side_actions(&mut state, &one[0], &two[0], false);
    assert_eq!(1, branches.len());
    state.apply_instructions(&branches[0].instruction_list);
    assert!(state.side_two.get_active_immutable().hp < 45);
    let finished_turn = evaluate(&state);
    state.reverse_instructions(&branches[0].instruction_list);

    let (rows, _) = search(&mut state, 1);

    assert_eq!(vec![finished_turn, finished_turn], rows[0]);

    let before = state.serialize();
    let result = perform_mcts(&mut state, one, two, Duration::ZERO, 2_000);

    assert_eq!(2_000, result.iteration_count);
    assert_eq!(before, state.serialize());
}

#[test]
fn a_switch_request_without_reserves_does_not_stall_the_search() {
    let mut state = pivot_state(Choices::UTURN, &[Choices::SPLASH]);
    set_team(&mut state.side_one, 1, 200, &[Choices::UTURN]);
    state.side_one.force_switch = true;

    for depth in 1..=3 {
        let (rows, _) = search(&mut state, depth);

        assert!(rows[0][0].is_finite());
    }
}

#[test]
fn any_cutoff_inside_a_pivot_restores_the_state() {
    let mut state = pivot_state(Choices::UTURN, &[Choices::TACKLE, Choices::UTURN]);
    set_team(
        &mut state.side_one,
        6,
        200,
        &[Choices::UTURN, Choices::TACKLE],
    );
    for pokemon in state.side_two.pokemon.pkmn.iter_mut() {
        pokemon.hp = 100;
    }
    let before = format!("{state:?}");
    let (one, two) = root_get_all_side_options(&state);
    let fallback = vec![evaluate(&state); one.len() * two.len()];

    for exponent in 0..17 {
        let budget = Duration::from_micros(1 << exponent);
        let (_, returned_two, scores, depth) =
            iterative_deepen_expectiminimax(&mut state, one.clone(), two.clone(), budget);

        assert_eq!(before, format!("{state:?}"));
        assert_eq!(two, returned_two);
        assert_eq!(one.len() * two.len(), scores.len());
        assert!(depth > 0 || scores == fallback);
    }
}

#[cfg(not(any(feature = "gen2", feature = "gen3")))]
#[test]
fn a_win_after_a_pivot_beats_the_same_win_one_turn_later() {
    use poke_engine::engine::abilities::Abilities;
    use poke_engine::engine::items::Items;
    use poke_engine::state::PokemonIndex;

    let mut state = pivot_state(Choices::PARTINGSHOT, &[Choices::SPLASH]);
    set_team(
        &mut state.side_one,
        2,
        200,
        &[Choices::PARTINGSHOT, Choices::PROTECT],
    );
    let user = state.side_one.get_active();
    user.id = PokemonName::INCINEROAR;
    user.hp = 94;
    user.item = Items::LEFTOVERS;
    let reserve = &mut state.side_one.pokemon[PokemonIndex::P1];
    reserve.id = PokemonName::TYRANITAR;
    reserve.ability = Abilities::SANDSTREAM;
    let foe = state.side_two.get_active();
    foe.id = PokemonName::MAGIKARP;
    foe.hp = 1;

    for depth in [2, 3] {
        let (rows, names) = search(&mut state, depth);
        let row = |name: &str| rows[names.iter().position(|n| n == name).unwrap()][0];

        assert!(
            row("partingshot") > row("protect") + 90.0,
            "depth {}: {:?}",
            depth,
            rows
        );
        assert!(row("protect") > 9_000.0, "depth {}: {:?}", depth, rows);
    }
}
