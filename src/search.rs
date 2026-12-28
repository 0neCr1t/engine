use crate::decision::{generate_instructions_from_side_actions, get_all_side_options, SideAction};
use crate::engine::evaluate::evaluate;
use crate::state::State;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

enum IterativeDeependingThreadMessage {
    Stop((Vec<SideAction>, Vec<SideAction>, Vec<f32>, i8)),
}

fn next_search_depth(depth: i8) -> Option<i8> {
    depth.checked_add(1)
}

pub fn expectiminimax_search(
    state: &mut State,
    mut depth: i8,
    side_one_options: Vec<SideAction>,
    side_two_options: Vec<SideAction>,
    ab_prune: bool,
    mtx: &Arc<Mutex<bool>>,
) -> Vec<f32> {
    depth -= 1;
    let num_s1_moves = side_one_options.len();
    let num_s2_moves = side_two_options.len();
    let mut score_lookup: Vec<f32> = Vec::with_capacity(num_s1_moves * num_s2_moves);

    if *mtx.lock().unwrap() == false {
        for _ in 0..(num_s1_moves * num_s2_moves) {
            score_lookup.push(0.0);
        }
        return score_lookup;
    }

    let battle_is_over = state.battle_is_over();
    if battle_is_over != 0.0 {
        for _ in 0..(num_s1_moves * num_s2_moves) {
            score_lookup.push(((100.0 * depth as f32) * battle_is_over) + evaluate(state));
        }
        return score_lookup;
    }

    let mut skip;
    let mut alpha = f32::MIN;
    for side_one_move in side_one_options.iter().as_ref() {
        let mut beta = f32::MAX;
        skip = false;

        for side_two_move in side_two_options.iter().as_ref() {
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
            if depth == 0 {
                for instruction in instructions.iter() {
                    state.apply_instructions(&instruction.instruction_list);
                    score += instruction.percentage * evaluate(state) / 100.0;
                    state.reverse_instructions(&instruction.instruction_list);
                }
            } else {
                for instruction in instructions.iter() {
                    state.apply_instructions(&instruction.instruction_list);
                    let (next_turn_side_one_options, next_turn_side_two_options) =
                        get_all_side_options(state);

                    let next_turn_side_one_options_len = next_turn_side_one_options.len();
                    let next_turn_side_two_options_len = next_turn_side_two_options.len();
                    let (_, safest) = pick_safest(
                        &expectiminimax_search(
                            state,
                            depth,
                            next_turn_side_one_options,
                            next_turn_side_two_options,
                            true, // until there is something better than `pick_safest` for evaluating a sub-game, there is no point in this being anything other than `true`
                            &mtx,
                        ),
                        next_turn_side_one_options_len,
                        next_turn_side_two_options_len,
                    );
                    score += instruction.percentage * safest / 100.0;

                    state.reverse_instructions(&instruction.instruction_list);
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
    score_lookup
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
    let result = expectiminimax_search(
        state,
        1,
        side_one_options.clone(),
        side_two_options.clone(),
        true,
        &Arc::new(Mutex::new(true)),
    );
    if state.battle_is_over() != 0.0 {
        return (side_one_options, side_two_options, result, 1);
    }
    let mut state_clone = state.clone();
    let running = Arc::new(Mutex::new(true));
    let running_clone = Arc::clone(&running);

    let (sender, receiver): (
        Sender<IterativeDeependingThreadMessage>,
        Receiver<IterativeDeependingThreadMessage>,
    ) = channel();

    let handle = thread::spawn(move || {
        let mut completed = (side_one_options, side_two_options, result, 1i8);
        while let Some(depth) = next_search_depth(completed.3) {
            let (options_one, options_two) = re_order_moves_for_iterative_deepening(
                &completed.2,
                completed.0.clone(),
                completed.1.clone(),
            );
            let result = expectiminimax_search(
                &mut state_clone,
                depth,
                options_one.clone(),
                options_two.clone(),
                true,
                &running_clone,
            );
            if !*running_clone.lock().unwrap() {
                break;
            }
            completed = (options_one, options_two, result, depth);
        }
        let _ = sender.send(IterativeDeependingThreadMessage::Stop(completed));
    });

    let start = Instant::now();
    let message = loop {
        let remaining = max_time.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            *running.lock().unwrap() = false;
            break receiver.recv();
        }
        match receiver.recv_timeout(remaining.min(Duration::from_millis(100))) {
            Err(RecvTimeoutError::Timeout) => continue,
            Ok(message) => break Ok(message),
            Err(RecvTimeoutError::Disconnected) => break receiver.recv(),
        }
    };
    match message {
        Ok(IterativeDeependingThreadMessage::Stop(result)) => {
            handle.join().unwrap();
            result
        }
        _ => panic!("Failed to receive stop message"),
    }
}

#[cfg(test)]
mod iterative_tests {
    use super::*;

    #[test]
    fn depth_advancement_stops_at_representable_limit() {
        assert_eq!(next_search_depth(1), Some(2));
        assert_eq!(next_search_depth(i8::MAX - 1), Some(i8::MAX));
        assert_eq!(next_search_depth(i8::MAX), None);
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
