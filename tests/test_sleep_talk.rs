#![cfg(not(feature = "gen1"))]

use poke_engine::choices::Choices;
use poke_engine::decision::root_get_all_side_options;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::instruction::{
    BoostInstruction, ChangeStatusInstruction, DecrementPPInstruction,
    DecrementRestTurnsInstruction, Instruction, SetSleepTurnsInstruction, StateInstructions,
};
use poke_engine::mcts::perform_mcts;
use poke_engine::mcts_threaded::perform_mcts_shared_tree;
use poke_engine::state::{
    PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonStatus, SideReference, State,
};
use std::time::Duration;

#[cfg(feature = "gen2")]
const WAKE_UP_PERCENTAGE: f32 = 100.0 / 6.0;
#[cfg(any(feature = "gen3", feature = "gen4"))]
const WAKE_UP_PERCENTAGE: f32 = 25.0;
#[cfg(not(any(feature = "gen2", feature = "gen3", feature = "gen4")))]
const WAKE_UP_PERCENTAGE: f32 = 100.0 / 3.0;

fn sleeping_state(rest_turns: i8, sleep_turns: i8) -> State {
    let mut state = State::default();
    let sleeper = state.side_one.get_active();
    sleeper.speed = 300;
    sleeper.status = PokemonStatus::SLEEP;
    sleeper.rest_turns = rest_turns;
    sleeper.sleep_turns = sleep_turns;
    sleeper.replace_move(PokemonMoveIndex::M0, Choices::SLEEPTALK);
    sleeper.moves[&PokemonMoveIndex::M0].pp = 5;
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SWORDSDANCE);
    state
}

fn run_turn(state: &mut State) -> Vec<StateInstructions> {
    let before = format!("{state:?}");
    let action = MoveChoice::Move(PokemonMoveIndex::M0);

    let branches = generate_instructions_from_move_pair(state, &action, &action, true);

    assert_eq!(format!("{state:?}"), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
    branches
}

fn assert_branches(actual: &[StateInstructions], expected: &[(f32, Vec<Instruction>)]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?}");
    for (branch, (percentage, instructions)) in actual.iter().zip(expected) {
        assert!(
            (branch.percentage - percentage).abs() < 0.05,
            "{} is not {}",
            branch.percentage,
            percentage
        );
        assert_eq!(&branch.instruction_list, instructions);
    }
    let total: f32 = actual.iter().map(|branch| branch.percentage).sum();
    assert!((total - 100.0).abs() < 0.001, "{} is not 100", total);
}

fn spend_sleep_talk_pp() -> Instruction {
    Instruction::DecrementPP(DecrementPPInstruction {
        side_ref: SideReference::SideOne,
        move_index: PokemonMoveIndex::M0,
        amount: 1,
    })
}

fn set_sleep_turns(previous_turns: i8, new_turns: i8) -> Instruction {
    Instruction::SetSleepTurns(SetSleepTurnsInstruction {
        side_ref: SideReference::SideOne,
        pokemon_index: PokemonIndex::P0,
        new_turns,
        previous_turns,
    })
}

fn wake_up() -> Instruction {
    Instruction::ChangeStatus(ChangeStatusInstruction {
        side_ref: SideReference::SideOne,
        pokemon_index: PokemonIndex::P0,
        old_status: PokemonStatus::SLEEP,
        new_status: PokemonStatus::NONE,
    })
}

fn decrement_rest_turns() -> Instruction {
    Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
        side_ref: SideReference::SideOne,
    })
}

fn swords_dance(side_ref: SideReference) -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref,
        stat: PokemonBoostableStat::Attack,
        amount: 2,
    })
}

#[test]
fn sleep_talk_without_another_move_fails_during_rest() {
    for rest_turns in [2, 3] {
        let mut state = sleeping_state(rest_turns, 0);

        let branches = run_turn(&mut state);

        assert_branches(
            &branches,
            &[(
                100.0,
                vec![
                    spend_sleep_talk_pp(),
                    decrement_rest_turns(),
                    swords_dance(SideReference::SideTwo),
                ],
            )],
        );
    }
}

#[test]
fn sleep_talk_without_another_move_fails_during_normal_sleep() {
    let mut state = sleeping_state(0, 0);

    let branches = run_turn(&mut state);

    assert_branches(
        &branches,
        &[(
            100.0,
            vec![
                spend_sleep_talk_pp(),
                set_sleep_turns(0, 1),
                swords_dance(SideReference::SideTwo),
            ],
        )],
    );
}

#[test]
fn sleep_talk_without_another_move_keeps_the_chance_to_stay_asleep() {
    let mut state = sleeping_state(0, 1);

    let branches = run_turn(&mut state);

    assert_branches(
        &branches,
        &[
            (
                WAKE_UP_PERCENTAGE,
                vec![
                    spend_sleep_talk_pp(),
                    wake_up(),
                    set_sleep_turns(1, 0),
                    swords_dance(SideReference::SideTwo),
                ],
            ),
            (
                100.0 - WAKE_UP_PERCENTAGE,
                vec![
                    spend_sleep_talk_pp(),
                    set_sleep_turns(1, 2),
                    swords_dance(SideReference::SideTwo),
                ],
            ),
        ],
    );
}

#[test]
fn sleep_talk_with_other_moves_only_calls_them() {
    let mut state = sleeping_state(2, 0);
    let sleeper = state.side_one.get_active();
    sleeper.moves[&PokemonMoveIndex::M0].pp = 16;
    sleeper.replace_move(PokemonMoveIndex::M1, Choices::SWORDSDANCE);
    sleeper.replace_move(PokemonMoveIndex::M2, Choices::SPLASH);

    let branches = run_turn(&mut state);

    assert_branches(
        &branches,
        &[
            (
                50.0,
                vec![
                    decrement_rest_turns(),
                    swords_dance(SideReference::SideOne),
                    swords_dance(SideReference::SideTwo),
                ],
            ),
            (
                50.0,
                vec![decrement_rest_turns(), swords_dance(SideReference::SideTwo)],
            ),
        ],
    );
}

#[test]
fn mcts_searches_sleep_talk_without_another_move() {
    let iterations = 200;
    for (rest_turns, sleep_turns) in [(2, 0), (0, 0), (0, 1)] {
        let mut state = sleeping_state(rest_turns, sleep_turns);
        let before = format!("{state:?}");
        let (mut one, two) = root_get_all_side_options(&state);
        one.truncate(1);

        let single = perform_mcts(
            &mut state,
            one.clone(),
            two.clone(),
            Duration::ZERO,
            iterations,
        );
        let shared = perform_mcts_shared_tree(&mut state, one, two, Duration::ZERO, iterations, 2);

        for result in [single, shared] {
            assert_eq!(result.iteration_count, iterations);
            assert_eq!(result.s1[0].visits, iterations);
        }
        assert_eq!(format!("{state:?}"), before);
    }
}
