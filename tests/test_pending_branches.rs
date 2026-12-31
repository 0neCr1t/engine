use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::instruction::{Instruction, StateInstructions};
use poke_engine::state::{PokemonMoveIndex, PokemonStatus, PokemonType, SideReference, State};

#[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3", feature = "gen4")))]
use poke_engine::engine::abilities::Abilities;
#[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
use poke_engine::engine::generate_instructions::FULLY_PARALYZED_CHANCE;
#[cfg(any(feature = "gen1", feature = "gen2", feature = "gen3"))]
use poke_engine::engine::generate_instructions::MAX_SLEEP_TURNS;
#[cfg(feature = "gen1")]
use poke_engine::engine::state::PokemonVolatileStatus;
#[cfg(feature = "gen1")]
use poke_engine::instruction::{ChangeVolatileStatusDurationInstruction, DamageInstruction};
#[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
use poke_engine::instruction::ToggleTrickRoomInstruction;

#[cfg(any(feature = "gen1", feature = "gen2", feature = "gen3"))]
const FULLY_PARALYZED_CHANCE: f32 = 0.25;

fn state_where_side_two_moves_first(side_one_move: Choices, side_two_move: Choices) -> State {
    let mut state = State::default();
    for (side, choice, speed) in [
        (&mut state.side_one, side_one_move, 100),
        (&mut state.side_two, side_two_move, 300),
    ] {
        let active = side.get_active();
        active.hp = 400;
        active.maxhp = 400;
        active.speed = speed;
        active.replace_move(PokemonMoveIndex::M0, choice);
    }
    state
}

fn run_turn(state: &mut State) -> Vec<StateInstructions> {
    let before = format!("{state:?}");
    let action = MoveChoice::Move(PokemonMoveIndex::M0);

    let branches = generate_instructions_from_move_pair(state, &action, &action, false);

    assert_eq!(format!("{state:?}"), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
    assert_percentage(branches.iter().map(|branch| branch.percentage).sum(), 100.0);
    branches
}

fn assert_percentage(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 0.001,
        "{} is not {}",
        actual,
        expected
    );
}

fn percentage_without_damage_to(branches: &[StateInstructions], side_ref: SideReference) -> f32 {
    branches
        .iter()
        .filter(|branch| {
            !branch.instruction_list.iter().any(|instruction| {
                matches!(instruction, Instruction::Damage(damage) if damage.side_ref == side_ref)
            })
        })
        .map(|branch| branch.percentage)
        .sum()
}

#[test]
fn full_paralysis_keeps_its_chance_after_a_paralyzed_foe_without_effect() {
    let mut state = state_where_side_two_moves_first(Choices::BODYSLAM, Choices::THUNDERBOLT);
    state.side_one.get_active().types.0 = PokemonType::GROUND;
    state.side_one.get_active().status = PokemonStatus::PARALYZE;
    state.side_two.get_active().status = PokemonStatus::PARALYZE;

    let branches = run_turn(&mut state);

    assert_percentage(
        percentage_without_damage_to(&branches, SideReference::SideTwo),
        FULLY_PARALYZED_CHANCE * 100.0,
    );
}

#[test]
#[cfg(any(feature = "gen1", feature = "gen2", feature = "gen3"))]
fn full_paralysis_keeps_its_chance_after_a_sleeping_foe() {
    for sleep_turns in 0..=MAX_SLEEP_TURNS {
        let mut state = state_where_side_two_moves_first(Choices::BODYSLAM, Choices::BLIZZARD);
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        state.side_two.get_active().status = PokemonStatus::SLEEP;
        state.side_two.get_active().sleep_turns = sleep_turns;

        let branches = run_turn(&mut state);

        assert_percentage(
            percentage_without_damage_to(&branches, SideReference::SideTwo),
            25.0,
        );
    }
}

#[test]
#[cfg(feature = "gen1")]
fn full_paralysis_keeps_its_chance_after_a_frozen_foe() {
    let mut state = state_where_side_two_moves_first(Choices::BODYSLAM, Choices::BLIZZARD);
    state.side_one.get_active().status = PokemonStatus::PARALYZE;
    state.side_two.get_active().status = PokemonStatus::FREEZE;

    let branches = run_turn(&mut state);

    assert_percentage(
        percentage_without_damage_to(&branches, SideReference::SideTwo),
        25.0,
    );
}

#[test]
#[cfg(feature = "gen1")]
fn seismic_toss_equal_to_the_confusion_damage_hits_once_per_turn() {
    let mut state = state_where_side_two_moves_first(Choices::SPLASH, Choices::SEISMICTOSS);
    state.side_one.get_active().status = PokemonStatus::PARALYZE;
    state.side_one.get_active().speed = 2000;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::CONFUSION);
    state.side_two.get_active().level = 35;

    let branches = run_turn(&mut state);

    let damage = Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideOne,
        damage_amount: 35,
    });
    let attempt =
        Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
            side_ref: SideReference::SideOne,
            volatile_status: PokemonVolatileStatus::CONFUSION,
            amount: 1,
        });
    assert_eq!(
        branches,
        vec![
            StateInstructions {
                percentage: 25.0,
                instruction_list: vec![damage.clone()],
            },
            StateInstructions {
                percentage: 37.5,
                instruction_list: vec![attempt.clone(), damage.clone(), damage.clone()],
            },
            StateInstructions {
                percentage: 37.5,
                instruction_list: vec![attempt, damage],
            },
        ]
    );
}

#[test]
#[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
fn trick_room_from_both_sides_stays_active_when_the_first_is_fully_paralyzed() {
    let mut state = state_where_side_two_moves_first(Choices::TRICKROOM, Choices::TRICKROOM);
    state.side_two.get_active().speed = 1000;
    state.side_two.get_active().status = PokemonStatus::PARALYZE;

    let branches = run_turn(&mut state);

    let start = Instruction::ToggleTrickRoom(ToggleTrickRoomInstruction {
        currently_active: false,
        new_trickroom_turns_remaining: 5,
        previous_trickroom_turns_remaining: 0,
    });
    let end = Instruction::ToggleTrickRoom(ToggleTrickRoomInstruction {
        currently_active: true,
        new_trickroom_turns_remaining: 0,
        previous_trickroom_turns_remaining: 5,
    });
    let fully_paralyzed = FULLY_PARALYZED_CHANCE * 100.0;
    assert_eq!(
        branches,
        vec![
            StateInstructions {
                percentage: fully_paralyzed,
                instruction_list: vec![
                    start.clone(),
                    Instruction::DecrementTrickRoomTurnsRemaining,
                ],
            },
            StateInstructions {
                percentage: 100.0 - fully_paralyzed,
                instruction_list: vec![start, end],
            },
        ]
    );
}

#[test]
#[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3", feature = "gen4")))]
fn charge_beam_keeps_its_boost_chance_when_the_foe_triggers_the_ability_of_its_user() {
    for (ability, foe_move) in [
        (Abilities::LIGHTNINGROD, Choices::THUNDERBOLT),
        (Abilities::STORMDRAIN, Choices::SURF),
    ] {
        let mut state = state_where_side_two_moves_first(foe_move, Choices::CHARGEBEAM);
        state.side_two.get_active().ability = ability;

        let branches = run_turn(&mut state);

        let mut percentages = [0.0; 3];
        for branch in &branches {
            state.apply_instructions(&branch.instruction_list);
            percentages[state.side_two.special_attack_boost as usize] += branch.percentage;
            state.reverse_instructions(&branch.instruction_list);
        }
        assert_percentage(percentages[1], 37.0);
        assert_percentage(percentages[2], 63.0);
    }
}
