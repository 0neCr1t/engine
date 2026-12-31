use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{
    BoostInstruction, ChangeVolatileStatusDurationInstruction, DamageInstruction,
    DecrementRestTurnsInstruction, Instruction, RemoveVolatileStatusInstruction, StateInstructions,
};
#[cfg(not(feature = "gen1"))]
use poke_engine::instruction::{ChangeStatusInstruction, SetSleepTurnsInstruction};
use poke_engine::state::{
    PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonStatus, SideReference, State,
};

#[cfg(any(feature = "gen1", feature = "gen2"))]
const HIT_SELF_IN_CONFUSION_CHANCE: f32 = 0.5;
#[cfg(not(any(feature = "gen1", feature = "gen2")))]
use poke_engine::engine::generate_instructions::HIT_SELF_IN_CONFUSION_CHANCE;

#[cfg(any(feature = "gen1", feature = "gen2"))]
const SELF_HIT_DAMAGE: i16 = 35;
#[cfg(not(any(feature = "gen1", feature = "gen2")))]
const SELF_HIT_DAMAGE: i16 = 32;

#[cfg(feature = "gen1")]
const BURNED_SELF_HIT_DAMAGE: i16 = 17;
#[cfg(feature = "gen2")]
const BURNED_SELF_HIT_DAMAGE: i16 = 18;
#[cfg(any(feature = "gen3", feature = "gen4"))]
const BURNED_SELF_HIT_DAMAGE: i16 = 16;
#[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3", feature = "gen4")))]
const BURNED_SELF_HIT_DAMAGE: i16 = SELF_HIT_DAMAGE;

#[cfg(feature = "champions")]
const FULLY_PARALYZED_CHANCE: f32 = 0.125;
#[cfg(not(feature = "champions"))]
const FULLY_PARALYZED_CHANCE: f32 = 0.25;

#[cfg(feature = "gen2")]
const CHANCE_TO_WAKE: f32 = 1.0 / 6.0;
#[cfg(any(feature = "gen3", feature = "gen4"))]
const CHANCE_TO_WAKE: f32 = 0.25;
#[cfg(feature = "champions")]
const CHANCE_TO_WAKE: f32 = 0.333;
#[cfg(not(any(
    feature = "gen1",
    feature = "gen2",
    feature = "gen3",
    feature = "gen4",
    feature = "champions"
)))]
const CHANCE_TO_WAKE: f32 = 1.0 / 3.0;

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

fn self_hit(damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideOne,
        damage_amount,
    })
}

fn assert_attempt(attempts: i8, branches: &[StateInstructions]) {
    let chance_to_end = CHANCE_TO_END[attempts as usize];
    assert_branches(
        vec![
            (
                (1.0 - chance_to_end) * HIT_SELF_IN_CONFUSION_CHANCE,
                vec![change_attempts(1), self_hit(SELF_HIT_DAMAGE)],
            ),
            (
                (1.0 - chance_to_end) * (1.0 - HIT_SELF_IN_CONFUSION_CHANCE),
                vec![change_attempts(1)],
            ),
            (
                chance_to_end,
                vec![change_attempts(-attempts), remove_confusion()],
            ),
        ],
        branches,
    );
}

fn assert_branches(mut expected: Vec<(f32, Vec<Instruction>)>, branches: &[StateInstructions]) {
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

fn paralyzed_state(attempts: i8) -> State {
    let mut state = confused_state(attempts, Choices::SWORDSDANCE);
    state.side_one.get_active().status = PokemonStatus::PARALYZE;
    state
}

fn assert_confusion_before_paralysis(attempts: i8, branches: &[StateInstructions]) {
    let ends = CHANCE_TO_END[attempts as usize];
    let goes_on = 1.0 - ends;
    let acts = 1.0 - HIT_SELF_IN_CONFUSION_CHANCE;
    let boost = Instruction::Boost(BoostInstruction {
        side_ref: SideReference::SideOne,
        stat: PokemonBoostableStat::Attack,
        amount: 2,
    });
    let ended = vec![change_attempts(-attempts), remove_confusion()];
    let counted = vec![change_attempts(1)];
    assert_branches(
        vec![
            (
                goes_on * HIT_SELF_IN_CONFUSION_CHANCE,
                vec![change_attempts(1), self_hit(SELF_HIT_DAMAGE)],
            ),
            (goes_on * acts * FULLY_PARALYZED_CHANCE, counted.clone()),
            (
                goes_on * acts * (1.0 - FULLY_PARALYZED_CHANCE),
                [counted, vec![boost.clone()]].concat(),
            ),
            (ends * FULLY_PARALYZED_CHANCE, ended.clone()),
            (
                ends * (1.0 - FULLY_PARALYZED_CHANCE),
                [ended, vec![boost]].concat(),
            ),
        ],
        branches,
    );
}

#[test]
fn confusion_is_checked_before_paralysis() {
    for attempts in [0, 2] {
        let mut state = paralyzed_state(attempts);

        let branches = run_turn(&mut state, MOVE);

        assert_confusion_before_paralysis(attempts, &branches);
    }
}

fn burned_states() -> Vec<(State, i16)> {
    let mut burned = confused_state(0, Choices::SPLASH);
    burned.side_one.get_active().status = PokemonStatus::BURN;
    #[cfg(not(any(feature = "gen1", feature = "gen2")))]
    {
        let mut guts = burned.clone();
        guts.side_one.get_active().ability = poke_engine::engine::abilities::Abilities::GUTS;
        vec![(burned, BURNED_SELF_HIT_DAMAGE), (guts, SELF_HIT_DAMAGE)]
    }
    #[cfg(any(feature = "gen1", feature = "gen2"))]
    vec![(burned, BURNED_SELF_HIT_DAMAGE)]
}

fn assert_self_hit(damage: i16, prefix: &[Instruction], branches: &[StateInstructions]) {
    let expected = [prefix, &[change_attempts(1), self_hit(damage)]].concat();
    let branch = branches
        .iter()
        .find(|branch| branch.instruction_list.starts_with(&expected))
        .unwrap_or_else(|| panic!("{:?} not in {:?}", expected, branches));
    assert!((branch.percentage - 100.0 * HIT_SELF_IN_CONFUSION_CHANCE).abs() < 0.001);
}

#[test]
fn burn_halves_the_confusion_damage_only_up_to_gen4() {
    for (mut state, damage) in burned_states() {
        let branches = run_turn(&mut state, MOVE);

        assert_self_hit(damage, &[], &branches);
    }
}

fn resting_state(rest_turns: i8, choice: Choices) -> State {
    let mut state = confused_state(0, choice);
    let sleeper = state.side_one.get_active();
    sleeper.status = PokemonStatus::SLEEP;
    sleeper.rest_turns = rest_turns;
    state
}

fn count_down_rest() -> Instruction {
    Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
        side_ref: SideReference::SideOne,
    })
}

#[test]
fn rest_sleepers_do_not_hit_themselves_without_a_sleep_usable_move() {
    for rest_turns in [2, 3] {
        let mut state = resting_state(rest_turns, Choices::TACKLE);

        let branches = run_turn(&mut state, MOVE);

        assert_branches(vec![(1.0, vec![count_down_rest()])], &branches);
    }
}

#[cfg(not(feature = "gen1"))]
#[test]
fn rest_sleepers_can_hit_themselves_on_the_waking_turn() {
    let mut state = resting_state(1, Choices::TACKLE);

    let branches = run_turn(&mut state, MOVE);

    let wake_up = Instruction::ChangeStatus(ChangeStatusInstruction {
        side_ref: SideReference::SideOne,
        pokemon_index: PokemonIndex::P0,
        old_status: PokemonStatus::SLEEP,
        new_status: PokemonStatus::NONE,
    });
    assert_self_hit(SELF_HIT_DAMAGE, &[wake_up, count_down_rest()], &branches);
}

#[cfg(not(feature = "gen1"))]
#[test]
fn rest_sleepers_can_hit_themselves_with_sleep_talk_and_snore() {
    for choice in [Choices::SLEEPTALK, Choices::SNORE] {
        for rest_turns in [2, 3] {
            let mut state = resting_state(rest_turns, choice);

            let branches = run_turn(&mut state, MOVE);

            assert_self_hit(SELF_HIT_DAMAGE, &[count_down_rest()], &branches);
        }
    }
}

#[cfg(not(feature = "gen1"))]
fn waking_sleep_talk_state(attempts: i8) -> State {
    let mut state = confused_state(attempts, Choices::SLEEPTALK);
    let sleeper = state.side_one.get_active();
    sleeper.status = PokemonStatus::SLEEP;
    sleeper.sleep_turns = 1;
    state
}

#[cfg(not(feature = "gen1"))]
fn assert_confusion_on_the_waking_turn(attempts: i8, branches: &[StateInstructions]) {
    let wake_up = vec![
        Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: SideReference::SideOne,
            pokemon_index: PokemonIndex::P0,
            old_status: PokemonStatus::SLEEP,
            new_status: PokemonStatus::NONE,
        }),
        Instruction::SetSleepTurns(SetSleepTurnsInstruction {
            side_ref: SideReference::SideOne,
            pokemon_index: PokemonIndex::P0,
            new_turns: 0,
            previous_turns: 1,
        }),
    ];
    let stay_asleep = vec![Instruction::SetSleepTurns(SetSleepTurnsInstruction {
        side_ref: SideReference::SideOne,
        pokemon_index: PokemonIndex::P0,
        new_turns: 2,
        previous_turns: 1,
    })];
    let ends = CHANCE_TO_END[attempts as usize];
    let mut expected = Vec::new();
    for (chance, prefix) in [
        (CHANCE_TO_WAKE, wake_up),
        (1.0 - CHANCE_TO_WAKE, stay_asleep),
    ] {
        let attempt = |chance: f32, instructions: Vec<Instruction>| {
            (chance, [prefix.clone(), instructions].concat())
        };
        expected.push(attempt(
            chance * (1.0 - ends) * HIT_SELF_IN_CONFUSION_CHANCE,
            vec![change_attempts(1), self_hit(SELF_HIT_DAMAGE)],
        ));
        expected.push(attempt(
            chance * (1.0 - ends) * (1.0 - HIT_SELF_IN_CONFUSION_CHANCE),
            vec![change_attempts(1)],
        ));
        expected.push(attempt(
            chance * ends,
            vec![change_attempts(-attempts), remove_confusion()],
        ));
    }
    assert_branches(expected, branches);
}

#[cfg(not(feature = "gen1"))]
#[test]
fn sleep_talk_checks_confusion_on_the_waking_turn() {
    for attempts in [0, 2] {
        let mut state = waking_sleep_talk_state(attempts);

        let branches = run_turn(&mut state, MOVE);

        assert_confusion_on_the_waking_turn(attempts, &branches);
    }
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

    fn run_doubles_turn_without_slot_bookkeeping(
        state: &mut State,
        slot: usize,
    ) -> Vec<StateInstructions> {
        let mut branches = run_doubles_turn(state, slot, MOVE);
        for branch in &mut branches {
            branch.instruction_list.retain(|instruction| {
                !matches!(
                    instruction,
                    Instruction::SwapSlots(_) | Instruction::DecrementPP(_)
                )
            });
        }
        branches
    }

    #[test]
    fn confusion_is_checked_before_paralysis_in_either_slot() {
        for slot in 0..2 {
            for attempts in [0, 2] {
                let mut state = doubles_state(paralyzed_state(attempts), slot);

                let branches = run_doubles_turn_without_slot_bookkeeping(&mut state, slot);

                assert_confusion_before_paralysis(attempts, &branches);
            }
        }
    }

    #[test]
    fn burn_halves_the_confusion_damage_only_up_to_gen4_in_either_slot() {
        for slot in 0..2 {
            for (state, damage) in burned_states() {
                let mut state = doubles_state(state, slot);

                let branches = run_doubles_turn_without_slot_bookkeeping(&mut state, slot);

                assert_self_hit(damage, &[], &branches);
            }
        }
    }

    #[test]
    fn rest_sleepers_can_hit_themselves_with_sleep_talk_and_snore_in_either_slot() {
        for slot in 0..2 {
            for choice in [Choices::SLEEPTALK, Choices::SNORE] {
                let mut state = doubles_state(resting_state(2, choice), slot);

                let branches = run_doubles_turn_without_slot_bookkeeping(&mut state, slot);

                assert_self_hit(SELF_HIT_DAMAGE, &[count_down_rest()], &branches);
            }
        }
    }

    #[test]
    fn sleep_talk_checks_confusion_on_the_waking_turn_in_either_slot() {
        for slot in 0..2 {
            for attempts in [0, 2] {
                let mut state = doubles_state(waking_sleep_talk_state(attempts), slot);

                let branches = run_doubles_turn_without_slot_bookkeeping(&mut state, slot);

                assert_confusion_on_the_waking_turn(attempts, &branches);
            }
        }
    }

    #[test]
    fn confusion_ends_on_the_second_to_fifth_attempt_in_either_slot() {
        for slot in 0..2 {
            for attempts in 0..5 {
                let mut state = doubles_state(confused_state(attempts, Choices::SPLASH), slot);

                let branches = run_doubles_turn_without_slot_bookkeeping(&mut state, slot);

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
