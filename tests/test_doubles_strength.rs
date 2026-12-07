#![cfg(feature = "doubles")]

mod doubles_common;

use doubles_common::{game_rng, generate_vgc_state, pick_branch, MAX_DECISIONS, VGC_SEED_BASE};
use poke_engine::decision::{
    generate_instructions_from_side_actions, root_get_all_side_options, SideAction,
};
use poke_engine::mcts::{perform_mcts, MctsSideResult};
use rand::Rng;
use std::time::{Duration, Instant};

const DEFAULT_GAMES: usize = 100;
const DEFAULT_THINK_MS: u64 = 100;
const MIN_WIN_RATE: f64 = 0.80;

fn best_mcts_action(results: &[MctsSideResult]) -> SideAction {
    results
        .iter()
        .max_by(|a, b| {
            a.visits.cmp(&b.visits).then_with(|| {
                a.average_score()
                    .partial_cmp(&b.average_score())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        })
        .expect("MCTS side results must not be empty")
        .move_choice
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[derive(PartialEq, Eq)]
enum Outcome {
    MctsWin,
    RandomWin,
    Draw,
}

fn play_game(seed: u64, mcts_is_side_one: bool, think_time: Duration) -> (Outcome, usize) {
    let mut state = generate_vgc_state(seed);
    let mut rng = game_rng(seed);

    for decision in 0..MAX_DECISIONS {
        let over = state.battle_is_over();
        if over != 0.0 {
            let outcome = if (over > 0.0) == mcts_is_side_one {
                Outcome::MctsWin
            } else {
                Outcome::RandomWin
            };
            return (outcome, decision);
        }

        let (s1_opts, s2_opts) = root_get_all_side_options(&state);
        let (a1, a2) = if mcts_is_side_one {
            let a2 = s2_opts[rng.random_range(0..s2_opts.len())];
            let a1 = if s1_opts.len() == 1 {
                s1_opts[0]
            } else {
                let res = perform_mcts(&mut state, s1_opts, s2_opts, think_time, 0);
                best_mcts_action(&res.s1)
            };
            (a1, a2)
        } else {
            let a1 = s1_opts[rng.random_range(0..s1_opts.len())];
            let a2 = if s2_opts.len() == 1 {
                s2_opts[0]
            } else {
                let res = perform_mcts(&mut state, s1_opts, s2_opts, think_time, 0);
                best_mcts_action(&res.s2)
            };
            (a1, a2)
        };

        let branches = generate_instructions_from_side_actions(&mut state, &a1, &a2, false);
        let chosen = pick_branch(&mut rng, &branches);
        state.apply_instructions(&chosen.instruction_list);
    }

    let over = state.battle_is_over();
    let outcome = if over == 0.0 {
        Outcome::Draw
    } else if (over > 0.0) == mcts_is_side_one {
        Outcome::MctsWin
    } else {
        Outcome::RandomWin
    };
    (outcome, MAX_DECISIONS)
}

// MCTS uses its internal RNG and a wall-clock budget. Matches use branch_on_damage=false.
// Run explicitly in release:
// cargo test --release --no-default-features --features champions,doubles --test test_doubles_strength -- --ignored --nocapture
#[test]
#[ignore]
fn test_doubles_mcts_vs_random_strength() {
    let games = env_usize("POKE_STRENGTH_GAMES", DEFAULT_GAMES);
    let think_ms = env_usize("POKE_STRENGTH_MS", DEFAULT_THINK_MS as usize) as u64;
    let think_time = Duration::from_millis(think_ms);

    let start = Instant::now();
    let mut wins = 0usize;
    let mut losses = 0usize;
    let mut draws = 0usize;
    let mut total_decisions = 0usize;

    for game in 0..games {
        let mcts_is_side_one = game % 2 == 0;
        let (outcome, decisions) =
            play_game(VGC_SEED_BASE + game as u64, mcts_is_side_one, think_time);
        total_decisions += decisions;
        match outcome {
            Outcome::MctsWin => wins += 1,
            Outcome::RandomWin => losses += 1,
            Outcome::Draw => draws += 1,
        }
    }

    let win_rate = wins as f64 / games as f64;
    println!(
        "MCTS ({}ms) vs Random over {} Champions VGC games: wins={} losses={} draws={} win_rate={:.1}% avg_decisions={:.1} elapsed={:.1}s",
        think_ms,
        games,
        wins,
        losses,
        draws,
        win_rate * 100.0,
        total_decisions as f64 / games as f64,
        start.elapsed().as_secs_f64()
    );

    assert!(
        win_rate >= MIN_WIN_RATE,
        "MCTS win rate {:.1}% below required {:.0}% (wins={}, losses={}, draws={})",
        win_rate * 100.0,
        MIN_WIN_RATE * 100.0,
        wins,
        losses,
        draws
    );
}
