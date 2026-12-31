use crate::decision::{generate_instructions_from_side_actions, get_all_side_options, SideAction};
#[cfg(feature = "doubles")]
use crate::engine::doubles::options::fainted_slots_needing_replacement;
use crate::engine::evaluate::evaluate;
use crate::state::{Side, State};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const BATTLE_OVER: f32 = 10_000.0;
const BATTLE_OVER_PER_REMAINING_TURN: f32 = 100.0;
const BATTLE_OVER_EVALUATION_WEIGHT: f32 = 0.01;

#[derive(Clone, Copy)]
struct SearchBudget {
    start: Instant,
    duration: Duration,
}

impl SearchBudget {
    fn expired(self) -> bool {
        self.start.elapsed() >= self.duration
    }
}

fn score_state(state: &State, remaining_turns: i8) -> f32 {
    let battle_is_over = state.battle_is_over();
    if battle_is_over == 0.0 {
        return evaluate(state);
    }
    battle_is_over * (BATTLE_OVER + BATTLE_OVER_PER_REMAINING_TURN * remaining_turns as f32)
        + BATTLE_OVER_EVALUATION_WEIGHT * evaluate(state)
}

fn is_paused_for_switch(state: &State) -> bool {
    #[cfg(any(feature = "gen2", feature = "gen3"))]
    if state.end_of_turn_pending && state.battle_is_over() == 0.0 {
        return true;
    }

    let requested = [&state.side_one, &state.side_two].iter().any(|side| {
        let pivoting = side.force_switch && side.get_active_immutable().hp > 0;
        #[cfg(feature = "doubles")]
        let pivoting = pivoting
            || side.slot_alive(1) && side.slot_b.as_ref().is_some_and(|slot| slot.force_switch);
        pivoting && side.has_alive_reserve()
    });
    requested && state.battle_is_over() == 0.0
}

#[cfg(not(feature = "doubles"))]
fn needs_replacement(side: &Side) -> bool {
    side.get_active_immutable().hp <= 0
}

#[cfg(feature = "doubles")]
fn needs_replacement(side: &Side) -> bool {
    fainted_slots_needing_replacement(side).contains(&true)
}

fn is_replacing_fainted(state: &State) -> bool {
    !is_paused_for_switch(state)
        && (needs_replacement(&state.side_one) || needs_replacement(&state.side_two))
}

pub fn expectiminimax_search(
    state: &mut State,
    depth: i8,
    side_one_options: Vec<SideAction>,
    side_two_options: Vec<SideAction>,
    ab_prune: bool,
    mtx: &Arc<Mutex<bool>>,
) -> Vec<f32> {
    search(
        state,
        depth,
        0,
        side_one_options,
        side_two_options,
        ab_prune,
        mtx,
        None,
    )
    .unwrap()
}

fn search(
    state: &mut State,
    depth: i8,
    replacements: i8,
    side_one_options: Vec<SideAction>,
    side_two_options: Vec<SideAction>,
    ab_prune: bool,
    mtx: &Arc<Mutex<bool>>,
    budget: Option<SearchBudget>,
) -> Option<Vec<f32>> {
    if budget.is_some_and(SearchBudget::expired) {
        return None;
    }
    let num_s1_moves = side_one_options.len();
    let num_s2_moves = side_two_options.len();
    let mut score_lookup: Vec<f32> = Vec::with_capacity(num_s1_moves * num_s2_moves);

    if *mtx.lock().unwrap() == false {
        for _ in 0..(num_s1_moves * num_s2_moves) {
            score_lookup.push(0.0);
        }
        return Some(score_lookup);
    }

    if state.battle_is_over() != 0.0 {
        return Some(vec![
            score_state(state, depth + replacements);
            num_s1_moves * num_s2_moves
        ]);
    }
    let replacements = replacements + i8::from(is_replacing_fainted(state));

    let mut skip;
    let mut alpha = f32::MIN;
    for side_one_move in side_one_options.iter().as_ref() {
        let mut beta = f32::MAX;
        skip = false;
        for side_two_move in side_two_options.iter().as_ref() {
            if budget.is_some_and(SearchBudget::expired) {
                return None;
            }
            if skip {
                score_lookup.push(f32::NAN);
                continue;
            }
            let mut score = 0.0;
            let instructions = generate_instructions_from_side_actions(
                state,
                &side_one_move,
                &side_two_move,
                false,
            );
            for instruction in instructions.iter() {
                if budget.is_some_and(SearchBudget::expired) {
                    return None;
                }
                state.apply_instructions(&instruction.instruction_list);
                let next_depth = if is_paused_for_switch(state) {
                    depth
                } else {
                    depth - 1
                };
                if next_depth == 0 {
                    score += instruction.percentage * score_state(state, replacements) / 100.0;
                    state.reverse_instructions(&instruction.instruction_list);
                } else {
                    let (next_one, next_two) = get_all_side_options(state);
                    let lengths = (next_one.len(), next_two.len());
                    let result = search(
                        state,
                        next_depth,
                        replacements,
                        next_one,
                        next_two,
                        true,
                        mtx,
                        budget,
                    );
                    state.reverse_instructions(&instruction.instruction_list);
                    let safest = pick_safest(&result?, lengths.0, lengths.1).1;
                    score += instruction.percentage * safest / 100.0;
                }
            }
            score_lookup.push(score);
            if ab_prune {
                if score < beta {
                    beta = score;
                }
                if score <= alpha {
                    skip = true;
                }
            }
        }
        if beta > alpha {
            alpha = beta;
        }
    }
    Some(score_lookup)
}

pub fn pick_safest(
    score_lookup: &Vec<f32>,
    num_s1_moves: usize,
    num_s2_moves: usize,
) -> (usize, f32) {
    let mut best_worst_case = f32::MIN;
    let mut best_worst_case_s1_index = 0;
    let mut vec_index = 0;

    for s1_index in 0..num_s1_moves {
        let mut worst_case_this_row = f32::MAX;
        for _ in 0..num_s2_moves {
            let score = score_lookup[vec_index];
            vec_index += 1;
            if score < worst_case_this_row {
                worst_case_this_row = score;
            }
        }
        if worst_case_this_row > best_worst_case {
            best_worst_case_s1_index = s1_index;
            best_worst_case = worst_case_this_row;
        }
    }

    (best_worst_case_s1_index, best_worst_case)
}

fn re_order_moves_for_iterative_deepening(
    last_search_result: &Vec<f32>,
    side_one_options: Vec<SideAction>,
    side_two_options: Vec<SideAction>,
) -> (Vec<SideAction>, Vec<SideAction>) {
    let num_s1_moves = side_one_options.len();
    let num_s2_moves = side_two_options.len();
    let mut worst_case_s1_scores: Vec<(SideAction, f32)> = vec![];
    let mut vec_index = 0;

    for s1_index in 0..num_s1_moves {
        let mut worst_case_this_row = f32::MAX;
        for _ in 0..num_s2_moves {
            let score = last_search_result[vec_index];
            vec_index += 1;
            if score < worst_case_this_row {
                worst_case_this_row = score;
            }
        }
        worst_case_s1_scores.push((side_one_options[s1_index].clone(), worst_case_this_row));
    }

    worst_case_s1_scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let new_s1_vec = worst_case_s1_scores.iter().map(|x| x.0.clone()).collect();

    (new_s1_vec, side_two_options)
}

pub fn iterative_deepen_expectiminimax(
    state: &mut State,
    side_one_options: Vec<SideAction>,
    side_two_options: Vec<SideAction>,
    max_time: Duration,
) -> (Vec<SideAction>, Vec<SideAction>, Vec<f32>, i8) {
    let budget = SearchBudget {
        start: Instant::now(),
        duration: max_time,
    };
    if state.battle_is_over() != 0.0 {
        let scores = vec![score_state(state, 1); side_one_options.len() * side_two_options.len()];
        return (side_one_options, side_two_options, scores, 1);
    }
    let running = Arc::new(Mutex::new(true));
    let initial = search(
        state,
        1,
        0,
        side_one_options.clone(),
        side_two_options.clone(),
        true,
        &running,
        Some(budget),
    );
    let result = match initial {
        Some(result) => result,
        None => {
            let scores = vec![evaluate(state); side_one_options.len() * side_two_options.len()];
            return (side_one_options, side_two_options, scores, 0);
        }
    };
    let mut completed = (side_one_options, side_two_options, result, 1i8);
    while let Some(depth) = completed.3.checked_add(1) {
        if budget.expired() {
            break;
        }
        let (one, two) = re_order_moves_for_iterative_deepening(
            &completed.2,
            completed.0.clone(),
            completed.1.clone(),
        );
        match search(
            state,
            depth,
            0,
            one.clone(),
            two.clone(),
            true,
            &running,
            Some(budget),
        ) {
            Some(scores) => completed = (one, two, scores, depth),
            None => break,
        }
    }
    completed
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    use crate::mcts::perform_mcts;
    use crate::mcts_threaded::perform_mcts_shared_tree;

    #[test]
    fn zero_budget_returns_full_fallback_without_mutation() {
        let mut state = State::default();
        let before = state.serialize();
        let (one, two) = get_all_side_options(&mut state);
        let (returned_one, returned_two, scores, depth) =
            iterative_deepen_expectiminimax(&mut state, one.clone(), two.clone(), Duration::ZERO);
        assert_eq!(returned_one, one);
        assert_eq!(returned_two, two);
        assert_eq!(scores, vec![evaluate(&state); one.len() * two.len()]);
        assert_eq!(depth, 0);
        assert_eq!(state.serialize(), before);
    }

    #[test]
    fn terminal_score_is_available_with_zero_budget() {
        let mut state = State::default();
        let (one, two) = get_all_side_options(&state);
        for pokemon in &mut state.side_two.pokemon.pkmn {
            pokemon.hp = 0;
        }
        let before = state.serialize();
        let size = one.len() * two.len();
        let (_, _, scores, depth) =
            iterative_deepen_expectiminimax(&mut state, one, two, Duration::ZERO);
        assert_eq!(scores, vec![score_state(&state, 1); size]);
        assert_eq!(depth, 1);
        assert_eq!(state.serialize(), before);
    }

    #[test]
    fn timed_scoring_matches_fixed_scoring_and_restores_state() {
        let mut state = State::default();
        let before = state.serialize();
        let (mut one, mut two) = get_all_side_options(&mut state);
        one.truncate(1);
        two.truncate(1);
        let running = Arc::new(Mutex::new(true));
        let fixed = expectiminimax_search(&mut state, 1, one.clone(), two.clone(), true, &running);
        let timed = search(
            &mut state,
            1,
            0,
            one,
            two,
            true,
            &running,
            Some(SearchBudget {
                start: Instant::now(),
                duration: Duration::from_secs(5),
            }),
        )
        .unwrap();
        assert_eq!(fixed, timed);
        assert_eq!(state.serialize(), before);
    }

    #[test]
    fn any_cutoff_restores_state_and_returns_a_full_matrix() {
        let mut state = State::default();
        let before = format!("{:?}", state);
        let (one, two) = get_all_side_options(&state);
        for exponent in 0..17 {
            let budget = Duration::from_micros(1 << exponent);
            let (returned_one, returned_two, scores, depth) =
                iterative_deepen_expectiminimax(&mut state, one.clone(), two.clone(), budget);
            assert_eq!(format!("{:?}", state), before);
            assert_eq!(returned_one.len(), one.len());
            assert!(one.iter().all(|action| returned_one.contains(action)));
            assert_eq!(returned_two, two);
            assert_eq!(scores.len(), one.len() * two.len());
            assert!(depth >= 0);

            perform_mcts(&mut state, one.clone(), two.clone(), budget, 0);
            assert_eq!(format!("{:?}", state), before);
        }
    }

    #[test]
    fn single_option_timed_mcts_stops_after_a_short_batch() {
        let mut state = State::default();
        let before = state.serialize();
        let (mut one, mut two) = get_all_side_options(&state);
        one.truncate(1);
        two.truncate(1);
        let budget = Duration::from_secs(60);
        let single = perform_mcts(&mut state, one.clone(), two.clone(), budget, 0);
        let shared = perform_mcts_shared_tree(&mut state, one, two, budget, 0, 2);
        assert_eq!(single.iteration_count, 1000);
        assert!((1000..=1001).contains(&shared.iteration_count));
        assert_eq!(state.serialize(), before);
    }

    #[test]
    fn timed_mcts_keeps_its_budget_while_one_side_chooses() {
        let mut state = State::default();
        let before = state.serialize();
        let budget = Duration::from_millis(500);
        for (side_one_count, side_two_count) in [(1, 5), (5, 1)] {
            let (mut one, mut two) = get_all_side_options(&state);
            one.truncate(side_one_count);
            two.truncate(side_two_count);
            let single = perform_mcts(&mut state, one.clone(), two.clone(), budget, 0);
            let shared = perform_mcts_shared_tree(&mut state, one, two, budget, 0, 2);
            assert!(single.iteration_count > 1001, "{}", single.iteration_count);
            assert!(shared.iteration_count > 1001, "{}", shared.iteration_count);
        }
        assert_eq!(state.serialize(), before);
    }

    #[test]
    fn fixed_iterations_run_exactly_with_any_number_of_threads() {
        let mut state = State::default();
        let before = state.serialize();
        let (one, two) = get_all_side_options(&state);
        for iterations in [1, 128, 1000, 1001] {
            let mut results = vec![perform_mcts(
                &mut state,
                one.clone(),
                two.clone(),
                Duration::ZERO,
                iterations,
            )];
            for threads in [1, 2, 4] {
                results.push(perform_mcts_shared_tree(
                    &mut state,
                    one.clone(),
                    two.clone(),
                    Duration::ZERO,
                    iterations,
                    threads,
                ));
            }
            for result in results {
                assert_eq!(result.iteration_count, iterations);
                assert_eq!(result.s1.iter().map(|r| r.visits).sum::<u32>(), iterations);
                assert_eq!(result.s2.iter().map(|r| r.visits).sum::<u32>(), iterations);
            }
            assert_eq!(state.serialize(), before);
        }
    }

    #[test]
    fn zero_time_mcts_preserves_options_and_state() {
        let mut state = State::default();
        let before = state.serialize();
        let (one, two) = get_all_side_options(&mut state);
        assert!(!one.is_empty() && !two.is_empty());
        let single = perform_mcts(&mut state, one.clone(), two.clone(), Duration::ZERO, 0);
        let shared =
            perform_mcts_shared_tree(&mut state, one.clone(), two.clone(), Duration::ZERO, 0, 2);
        for result in [single, shared] {
            assert_eq!(result.iteration_count, 0);
            assert_eq!(result.s1.len(), one.len());
            assert_eq!(result.s2.len(), two.len());
        }
        assert_eq!(state.serialize(), before);
    }
}

#[cfg(test)]
mod iterative_tests {
    use super::*;
    use crate::choices::Choices;
    use crate::mcts::perform_mcts;
    use crate::state::PokemonMoveIndex;
    use std::thread;

    fn single_option_state() -> State {
        let mut state = State::default();
        for side in [&mut state.side_one, &mut state.side_two] {
            for pokemon in side.pokemon.pkmn.iter_mut().skip(1) {
                pokemon.hp = 0;
            }
            let active = side.get_active();
            active.terastallized = true;
            active.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
            for index in [
                PokemonMoveIndex::M1,
                PokemonMoveIndex::M2,
                PokemonMoveIndex::M3,
            ] {
                active.moves[&index].disabled = true;
            }
        }
        state
    }

    #[test]
    fn deepening_reaches_the_representable_limit_before_the_budget() {
        let mut state = single_option_state();
        let before = state.serialize();
        let (one, two) = get_all_side_options(&state);
        assert_eq!((one.len(), two.len()), (1, 1));
        let budget = Duration::from_secs(60);
        let start = Instant::now();
        let (returned_one, returned_two, scores, depth) =
            iterative_deepen_expectiminimax(&mut state, one.clone(), two.clone(), budget);
        assert!(start.elapsed() < budget);
        assert_eq!(returned_one, one);
        assert_eq!(returned_two, two);
        assert_eq!(scores, vec![evaluate(&state)]);
        assert_eq!(depth, i8::MAX);
        assert_eq!(state.serialize(), before);
    }

    #[test]
    fn mcts_depth_does_not_consume_the_stack() {
        let mut state = single_option_state();
        let before = state.serialize();
        let (one, two) = get_all_side_options(&state);

        let state = thread::Builder::new()
            .stack_size(512 * 1024)
            .spawn(move || {
                let result = perform_mcts(&mut state, one, two, Duration::ZERO, 1500);
                assert_eq!(result.iteration_count, 1500);
                state
            })
            .unwrap()
            .join()
            .unwrap();

        assert_eq!(state.serialize(), before);
    }

    #[test]
    fn terminal_root_returns_depth_one_without_changing_state() {
        let mut state = State::default();
        let (one, two) = get_all_side_options(&mut state);
        for pokemon in state.side_two.pokemon.pkmn.iter_mut() {
            pokemon.hp = 0;
        }
        let before = state.serialize();
        let expected = expectiminimax_search(
            &mut state,
            1,
            one.clone(),
            two.clone(),
            true,
            &Arc::new(Mutex::new(true)),
        );
        let (returned_one, returned_two, scores, depth) = iterative_deepen_expectiminimax(
            &mut state,
            one.clone(),
            two.clone(),
            Duration::from_secs(1),
        );
        assert_eq!(returned_one, one);
        assert_eq!(returned_two, two);
        assert_eq!(scores, expected);
        assert_eq!(depth, 1);
        assert_eq!(state.serialize(), before);
    }
}
