#![cfg(not(any(feature = "gen1", feature = "gen2")))]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, ChangeStatusInstruction,
    ChangeVolatileStatusDurationInstruction, Instruction, RemoveVolatileStatusInstruction,
    SwitchInstruction,
};
#[cfg(feature = "doubles")]
use poke_engine::state::ActiveSlot;
use poke_engine::state::{PokemonIndex, PokemonMoveIndex, PokemonStatus, SideReference, State};

const OUT_OF_RANGE_TIMERS: [(i8, &[i8]); 4] =
    [(2, &[-2]), (-1, &[1]), (127, &[-127]), (-128, &[127, 1])];

const REMOVE_YAWN: Instruction =
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref: SideReference::SideTwo,
        volatile_status: PokemonVolatileStatus::YAWN,
    });

fn change_yawn_timer(amounts: &[i8]) -> Vec<Instruction> {
    amounts
        .iter()
        .map(|amount| {
            Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
                side_ref: SideReference::SideTwo,
                volatile_status: PokemonVolatileStatus::YAWN,
                amount: *amount,
            })
        })
        .collect()
}

fn play(state: &mut State, second: MoveChoice) -> Vec<Instruction> {
    let first = MoveChoice::Move(PokemonMoveIndex::M0);
    let before = format!("{:?}", state);
    let branches = generate_instructions_from_move_pair(state, &first, &second, false);
    assert_eq!(format!("{:?}", state), before);
    assert_eq!(branches.len(), 1);
    assert_eq!(branches[0].percentage, 100.0);
    let instructions = branches.into_iter().next().unwrap().instruction_list;
    state.apply_instructions(&instructions);
    let after = format!("{:?}", state);
    state.reverse_instructions(&instructions);
    assert_eq!(format!("{:?}", state), before);
    state.apply_instructions(&instructions);
    assert_eq!(format!("{:?}", state), after);
    instructions
}

fn state_with_yawn_timer(yawn: i8) -> State {
    let mut state = State::default();
    for side in [&mut state.side_one, &mut state.side_two] {
        side.get_active()
            .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    }
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::YAWN);
    state.side_two.volatile_status_durations.yawn = yawn;
    state
}

fn assert_yawn_cleared(state: &State) {
    assert!(!state
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::YAWN));
    assert_eq!(state.side_two.volatile_status_durations.yawn, 0);
}

#[cfg(feature = "gen3")]
fn start() -> State {
    let mut state = State::default();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::YAWN);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    play(&mut state, MoveChoice::Move(PokemonMoveIndex::M0));
    assert!(state
        .side_two
        .volatile_statuses
        .contains(&PokemonVolatileStatus::YAWN));
    assert_eq!(state.side_two.volatile_status_durations.yawn, 1);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    state
}

#[test]
#[cfg(feature = "gen3")]
fn yawn_expires_and_reverses() {
    let mut state = start();
    play(&mut state, MoveChoice::Move(PokemonMoveIndex::M0));
    assert_yawn_cleared(&state);
    assert_eq!(state.side_two.get_active().status, PokemonStatus::SLEEP);
}

#[test]
#[cfg(feature = "gen3")]
fn yawn_does_not_replace_existing_status() {
    let mut state = start();
    state.side_two.get_active().status = PokemonStatus::BURN;
    play(&mut state, MoveChoice::Move(PokemonMoveIndex::M0));
    assert_eq!(state.side_two.get_active().status, PokemonStatus::BURN);
    assert_yawn_cleared(&state);
}

#[test]
#[cfg(feature = "gen3")]
fn switching_cancels_yawn() {
    let mut state = start();
    play(&mut state, MoveChoice::Switch(PokemonIndex::P1));
    assert_yawn_cleared(&state);
}

#[test]
fn sleep_clause_acts_when_yawn_ends() {
    for rest_turns in [0, 2] {
        let mut state = state_with_yawn_timer(1);
        let reserve = &mut state.side_two.pokemon[PokemonIndex::P1];
        reserve.status = PokemonStatus::SLEEP;
        reserve.rest_turns = rest_turns;

        let instructions = play(&mut state, MoveChoice::Move(PokemonMoveIndex::M0));

        let mut expected_instructions = vec![REMOVE_YAWN];
        expected_instructions.extend(change_yawn_timer(&[-1]));
        if cfg!(feature = "champions") || rest_turns > 0 {
            expected_instructions.push(Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideTwo,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::SLEEP,
            }));
        }
        assert_eq!(expected_instructions, instructions);
        assert_yawn_cleared(&state);
    }
}

#[test]
fn sleep_clause_does_not_stop_yawn_from_being_applied() {
    let mut state = State::default();
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    state.side_two.pokemon[PokemonIndex::P1].status = PokemonStatus::SLEEP;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::YAWN);

    let instructions = play(&mut state, MoveChoice::Move(PokemonMoveIndex::M0));

    let mut expected_instructions = vec![Instruction::ApplyVolatileStatus(
        ApplyVolatileStatusInstruction {
            side_ref: SideReference::SideTwo,
            volatile_status: PokemonVolatileStatus::YAWN,
        },
    )];
    expected_instructions.extend(change_yawn_timer(&[1]));
    assert_eq!(expected_instructions, instructions);
}

#[test]
fn out_of_range_yawn_timer_is_cancelled_without_sleep() {
    for (yawn, amounts) in OUT_OF_RANGE_TIMERS {
        let mut state = State::deserialize(&state_with_yawn_timer(yawn).serialize());
        assert_eq!(state.side_two.volatile_status_durations.yawn, yawn);
        let instructions = play(&mut state, MoveChoice::Move(PokemonMoveIndex::M0));

        let mut expected_instructions = vec![REMOVE_YAWN];
        expected_instructions.extend(change_yawn_timer(amounts));
        assert_eq!(expected_instructions, instructions);
        assert_yawn_cleared(&state);
        assert_eq!(state.side_two.get_active().status, PokemonStatus::NONE);
    }
}

#[test]
fn switching_cancels_out_of_range_yawn_timer() {
    for (yawn, amounts) in OUT_OF_RANGE_TIMERS {
        let mut state = state_with_yawn_timer(yawn);
        let instructions = play(&mut state, MoveChoice::Switch(PokemonIndex::P1));

        let mut expected_instructions = change_yawn_timer(amounts);
        expected_instructions.push(REMOVE_YAWN);
        expected_instructions.push(Instruction::Switch(SwitchInstruction {
            side_ref: SideReference::SideTwo,
            previous_index: PokemonIndex::P0,
            next_index: PokemonIndex::P1,
        }));
        assert_eq!(expected_instructions, instructions);
        assert_yawn_cleared(&state);
    }
}

#[test]
#[cfg(feature = "doubles")]
fn try_deserialize_rejects_out_of_range_yawn_timers_in_either_slot() {
    let load = |focused: i8, partner: i8| {
        let mut state = state_with_yawn_timer(focused);
        let mut slot_b = ActiveSlot {
            active_index: PokemonIndex::P1,
            ..ActiveSlot::default()
        };
        slot_b.volatile_statuses.insert(PokemonVolatileStatus::YAWN);
        slot_b.volatile_status_durations.yawn = partner;
        state.side_two.slot_b = Some(slot_b);
        State::try_deserialize(&state.serialize())
    };

    for yawn in 0..=1 {
        assert!(load(yawn, yawn).is_ok());
    }
    for (yawn, _) in OUT_OF_RANGE_TIMERS {
        for rejected in [
            State::try_deserialize(&state_with_yawn_timer(yawn).serialize()),
            load(yawn, 0),
            load(0, yawn),
        ] {
            assert!(rejected.unwrap_err().contains("volatile durations"));
        }
    }
}
