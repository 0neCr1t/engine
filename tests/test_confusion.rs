use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{
    ChangeVolatileStatusDurationInstruction, DamageInstruction, Instruction,
    RemoveVolatileStatusInstruction, StateInstructions,
};
use poke_engine::state::{PokemonIndex, PokemonMoveIndex, PokemonStatus, SideReference, State};

#[cfg(any(feature = "gen1", feature = "gen2"))]
const HIT_SELF_IN_CONFUSION_CHANCE: f32 = 0.5;
#[cfg(not(any(feature = "gen1", feature = "gen2")))]
use poke_engine::engine::generate_instructions::HIT_SELF_IN_CONFUSION_CHANCE;

const CHANCE_TO_END: [f32; 5] = [0.0, 0.25, 1.0 / 3.0, 0.5, 1.0];
const MOVE: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);

fn confused_state(attempts: i8, choice: Choices) -> State {
    let mut state = State::default();
    let side = &mut state.side_one;
    side.volatile_statuses
        .insert(PokemonVolatileStatus::CONFUSION);
    side.volatile_status_durations.confusion = attempts;
    side.get_active().speed = 200;
    side.get_active().replace_move(PokemonMoveIndex::M0, choice);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    state
}

fn assert_reversible(state: &mut State, branches: &[StateInstructions]) {
    let before = format!("{state:?}");
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(before, format!("{state:?}"));
    }
    let mass: f32 = branches.iter().map(|branch| branch.percentage).sum();
    assert!((mass - 100.0).abs() < 0.001, "{}", mass);
}

fn run_turn(state: &mut State, action: MoveChoice) -> Vec<StateInstructions> {
    let before = format!("{state:?}");
    let branches = generate_instructions_from_move_pair(state, &action, &MOVE, false);
    assert_eq!(before, format!("{state:?}"));
    assert_reversible(state, &branches);
    branches
}

fn change_attempts(amount: i8) -> Instruction {
    Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
        side_ref: SideReference::SideOne,
        volatile_status: PokemonVolatileStatus::CONFUSION,
        amount,
    })
}

fn remove_confusion() -> Instruction {
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref: SideReference::SideOne,
        volatile_status: PokemonVolatileStatus::CONFUSION,
    })
}

fn assert_attempt(attempts: i8, branches: &[StateInstructions]) {
    let chance_to_end = CHANCE_TO_END[attempts as usize];
    let hit_itself = Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideOne,
        damage_amount: 35,
    });
    let mut expected = vec![
        (
            (1.0 - chance_to_end) * HIT_SELF_IN_CONFUSION_CHANCE,
            vec![change_attempts(1), hit_itself],
        ),
        (
            (1.0 - chance_to_end) * (1.0 - HIT_SELF_IN_CONFUSION_CHANCE),
            vec![change_attempts(1)],
        ),
        (
            chance_to_end,
            vec![change_attempts(-attempts), remove_confusion()],
        ),
    ];
    expected.retain(|(chance, _)| *chance > 0.0);

    assert_eq!(expected.len(), branches.len(), "{branches:?}");
    for (chance, instructions) in expected {
        let branch = branches
            .iter()
            .find(|branch| branch.instruction_list == instructions)
            .unwrap_or_else(|| panic!("{:?} not in {:?}", instructions, branches));
        assert!((branch.percentage - 100.0 * chance).abs() < 0.001);
    }
}

#[test]
fn confusion_ends_on_the_second_to_fifth_attempt() {
    for attempts in 0..5 {
        let mut state = confused_state(attempts, Choices::SPLASH);

        let branches = run_turn(&mut state, MOVE);

        assert_attempt(attempts, &branches);
    }
}

#[test]
fn fifth_attempt_always_acts_and_clears_the_counter() {
    let mut state = confused_state(4, Choices::TACKLE);

    let branches = run_turn(&mut state, MOVE);

    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        let side = &state.side_one;
        assert!(!side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::CONFUSION));
        assert_eq!(0, side.volatile_status_durations.confusion);
        assert_eq!(100, side.get_active_immutable().hp);
        state.reverse_instructions(&branch.instruction_list);
    }
}

fn states_without_an_attempt() -> [(State, MoveChoice); 4] {
    let mut asleep = confused_state(2, Choices::TACKLE);
    asleep.side_one.get_active().status = PokemonStatus::SLEEP;
    let mut resting = asleep.clone();
    resting.side_one.get_active().rest_turns = 2;
    let mut frozen = asleep.clone();
    frozen.side_one.get_active().status = PokemonStatus::FREEZE;
    let mut recharging = confused_state(2, Choices::TACKLE);
    recharging
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::MUSTRECHARGE);
    [
        (asleep, MOVE),
        (resting, MOVE),
        (frozen, MOVE),
        (recharging, MoveChoice::None),
    ]
}

fn assert_attempt_not_counted(state: &mut State, branches: &[StateInstructions]) {
    let status = state.side_one.get_active().status;
    let mut unable_to_move = false;
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        let side = &state.side_one;
        if side.get_active_immutable().status == status {
            unable_to_move = true;
            assert!(side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::CONFUSION));
            assert_eq!(2, side.volatile_status_durations.confusion);
            assert_eq!(100, side.get_active_immutable().hp);
        }
        state.reverse_instructions(&branch.instruction_list);
    }
    assert!(unable_to_move);
}

#[test]
fn turns_without_an_attempt_do_not_count() {
    for (mut state, action) in states_without_an_attempt() {
        let branches = run_turn(&mut state, action);

        assert_attempt_not_counted(&mut state, &branches);
    }
}

#[test]
fn out_of_range_counters_are_normalized() {
    for (attempts, expected) in [(i8::MIN, 1), (-1, 1), (5, 0), (i8::MAX, 0)] {
        for (action, expected) in [(MOVE, expected), (MoveChoice::Switch(PokemonIndex::P1), 0)] {
            let mut state = confused_state(attempts, Choices::SPLASH);

            let branches = run_turn(&mut state, action);

            for branch in &branches {
                state.apply_instructions(&branch.instruction_list);
                let side = &state.side_one;
                assert_eq!(expected, side.volatile_status_durations.confusion);
                assert_eq!(
                    expected > 0,
                    side.volatile_statuses
                        .contains(&PokemonVolatileStatus::CONFUSION)
                );
                state.reverse_instructions(&branch.instruction_list);
            }
        }
    }
}

#[test]
fn switching_out_clears_the_counter() {
    let mut state = confused_state(3, Choices::SPLASH);

    let branches = run_turn(&mut state, MoveChoice::Switch(PokemonIndex::P1));

    assert_eq!(1, branches.len());
    assert_eq!(
        [change_attempts(-3), remove_confusion()],
        branches[0].instruction_list[..2]
    );
}

#[cfg(not(any(feature = "gen1", feature = "gen2")))]
#[test]
fn consecutive_protect_can_fail_on_the_attempt_that_ends_confusion() {
    let mut state = confused_state(4, Choices::PROTECT);
    state.side_one.side_conditions.protect = 1;

    let branches = run_turn(&mut state, MOVE);

    assert_eq!(2, branches.len());
    let protected = branches
        .iter()
        .filter(|branch| {
            branch.instruction_list.iter().any(|instruction| {
                matches!(instruction, Instruction::ApplyVolatileStatus(applied)
                    if applied.volatile_status == PokemonVolatileStatus::PROTECT)
            })
        })
        .count();
    assert_eq!(1, protected);
}

#[cfg(feature = "doubles")]
mod doubles {
    use super::*;
    use poke_engine::decision::generate_instructions_from_side_actions;
    use poke_engine::engine::items::Items;
    use poke_engine::engine::state::SlotChoice;
    use poke_engine::state::ActiveSlot;

    fn doubles_state(mut state: State, slot: usize) -> State {
        for side in [&mut state.side_one, &mut state.side_two] {
            side.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
            side.slot_b = Some(ActiveSlot {
                active_index: PokemonIndex::P1,
                ..ActiveSlot::default()
            });
        }
        if slot == 1 {
            state.side_one.swap_slots();
        }
        state.validate().unwrap();
        state
    }

    fn run_doubles_turn(
        state: &mut State,
        slot: usize,
        choice: MoveChoice,
    ) -> Vec<StateInstructions> {
        let mut actions = [SlotChoice::NONE; 2];
        actions[slot].choice = choice;
        let before = format!("{state:?}");
        let branches =
            generate_instructions_from_side_actions(state, &actions, &[SlotChoice::NONE; 2], false);
        assert_eq!(before, format!("{state:?}"));
        assert_reversible(state, &branches);
        branches
    }

    #[test]
    fn confusion_ends_on_the_second_to_fifth_attempt_in_either_slot() {
        for slot in 0..2 {
            for attempts in 0..5 {
                let mut state = doubles_state(confused_state(attempts, Choices::SPLASH), slot);

                let mut branches = run_doubles_turn(&mut state, slot, MOVE);

                for branch in &mut branches {
                    branch.instruction_list.retain(|instruction| {
                        !matches!(
                            instruction,
                            Instruction::SwapSlots(_) | Instruction::DecrementPP(_)
                        )
                    });
                }
                assert_attempt(attempts, &branches);
            }
        }
    }

    #[test]
    fn turns_without_an_attempt_do_not_count_in_doubles() {
        for (state, action) in states_without_an_attempt() {
            let mut state = doubles_state(state, 0);

            let branches = run_doubles_turn(&mut state, 0, action);

            assert_attempt_not_counted(&mut state, &branches);
        }
    }

    #[test]
    fn lum_berry_cures_confusion_before_the_attempt() {
        for slot in 0..2 {
            for attempts in 0..5 {
                let mut state = confused_state(attempts, Choices::SPLASH);
                state.side_one.get_active().item = Items::LUMBERRY;
                let mut state = doubles_state(state, slot);

                let branches = run_doubles_turn(&mut state, slot, MOVE);

                assert_eq!(1, branches.len());
                state.apply_instructions(&branches[0].instruction_list);
                state.validate().unwrap();
                if slot == 1 {
                    state.side_one.swap_slots();
                }
                let side = &state.side_one;
                assert!(!side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::CONFUSION));
                assert_eq!(0, side.volatile_status_durations.confusion);
                assert_eq!(100, side.get_active_immutable().hp);
                assert_eq!(Items::NONE, side.get_active_immutable().item);
            }
        }
    }
}
