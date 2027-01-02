#![cfg(feature = "doubles")]

use std::time::Duration;

use poke_engine::choices::Choices;
use poke_engine::decision::{
    generate_instructions_from_side_actions, side_action_from_string, SideAction,
};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::doubles::ally::generate_instructions_against_ally;
use poke_engine::engine::state::PokemonVolatileStatus;
use poke_engine::instruction::{ChangeSideConditionInstruction, Instruction};
use poke_engine::mcts::perform_mcts;
use poke_engine::state::{
    BattlePosition, PokemonIndex, PokemonMoveIndex, PokemonSideCondition, SideReference, State,
};

fn audit_fixture() -> State {
    let text = include_str!("../data/doubles_champions_vgc.txt")
        .lines()
        .nth(2)
        .unwrap();
    State::try_deserialize(text).unwrap()
}

fn action_pair(state: &State, first: &str, second: &str) -> (SideAction, SideAction) {
    (
        side_action_from_string(first, &state.side_one).unwrap(),
        side_action_from_string(second, &state.side_two).unwrap(),
    )
}

fn speed_stages(state: &State) -> [i8; 4] {
    [
        state.side_one.speed_boost,
        state.side_one.slot_b.as_ref().unwrap().speed_boost,
        state.side_two.speed_boost,
        state.side_two.slot_b.as_ref().unwrap().speed_boost,
    ]
}

#[test]
fn cotton_down_audit_turn_and_mcts_respect_the_speed_floor() {
    let mut state = audit_fixture();
    let scizor = &mut state.side_one.pokemon[PokemonIndex::P1];
    scizor.ability = Abilities::COTTONDOWN;
    scizor.base_ability = Abilities::COTTONDOWN;
    state.side_one.speed_boost = -5;
    let mut state = State::try_deserialize(&state.serialize()).unwrap();
    let (a1, a2) = action_pair(&state, "crunch,1;bulletpunch,0", "airslash,1;shadowball,1");
    let before = format!("{state:?}");
    let branches = generate_instructions_from_side_actions(&mut state, &a1, &a2, false);
    assert_eq!(format!("{state:?}"), before);

    let mut reached_floor = false;
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        state.validate().unwrap();
        let speeds = speed_stages(&state);
        assert!(speeds.iter().all(|&speed| speed >= -6));
        reached_floor |= speeds[0] == -6;
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
    assert!(reached_floor);

    let result = perform_mcts(&mut state, vec![a1], vec![a2], Duration::ZERO, 12);
    assert!(result.iteration_count >= 12);
    assert_eq!(format!("{state:?}"), before);
}

#[test]
fn cotton_down_on_ally_hits_lowers_each_other_slot_once_per_hit() {
    for (move_id, foe_stage) in [
        (Choices::CRUNCH, -1),
        (Choices::DOUBLEKICK, -2),
        (Choices::BEATUP, -4),
    ] {
        let mut state = audit_fixture();
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::COTTONDOWN;
        state.side_one.speed_boost = -5;
        state.validate().unwrap();
        let before = format!("{state:?}");
        let attacker = BattlePosition {
            side: SideReference::SideOne,
            slot: 0,
        };
        let mut choice = poke_engine::choices::MOVES[&move_id].clone();
        let branches =
            generate_instructions_against_ally(&mut state, &attacker, &mut choice, false);
        assert_eq!(format!("{state:?}"), before);
        assert!(!branches.is_empty());
        for branch in branches {
            state.apply_instructions(&branch.instruction_list);
            assert_eq!(speed_stages(&state), [-6, 0, foe_stage, foe_stage]);
            state.validate().unwrap();
            state.reverse_instructions(&branch.instruction_list);
            assert_eq!(format!("{state:?}"), before);
        }
    }
}

#[test]
fn defog_against_ally_clears_reflect_once() {
    let mut state = audit_fixture();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::DEFOG);
    state.side_one.side_conditions.reflect = 5;
    let mut state = State::try_deserialize(&state.serialize()).unwrap();
    let (a1, a2) = action_pair(&state, "defog,-2;bulletpunch,0", "airslash,1;shadowball,1");
    let before = format!("{state:?}");
    let branches = generate_instructions_from_side_actions(&mut state, &a1, &a2, false);
    assert_eq!(format!("{state:?}"), before);
    assert!(!branches.is_empty());
    let clear = Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
        side_ref: SideReference::SideOne,
        side_condition: PokemonSideCondition::Reflect,
        amount: -5,
    });
    let user_evasion = state.side_one.evasion_boost;
    let ally_evasion = state.side_one.slot_b.as_ref().unwrap().evasion_boost;
    for branch in branches {
        assert_eq!(
            branch
                .instruction_list
                .iter()
                .filter(|i| **i == clear)
                .count(),
            1
        );
        state.apply_instructions(&branch.instruction_list);
        assert_eq!(state.side_one.side_conditions.reflect, 0);
        assert_eq!(state.side_one.evasion_boost, user_evasion);
        assert_eq!(
            state.side_one.slot_b.as_ref().unwrap().evasion_boost,
            ally_evasion - 1
        );
        state.validate().unwrap();
        state.reverse_instructions(&branch.instruction_list);
        state.validate().unwrap();
        assert_eq!(format!("{state:?}"), before);
    }
}

#[test]
fn validation_rejects_multiple_perish_stages_in_either_slot() {
    let malformed = include_str!("fixtures/doubles_bugfix_perish.txt").trim_end();
    assert!(State::try_deserialize(malformed)
        .unwrap_err()
        .contains("Perish Song counter"));

    let mut state =
        State::try_deserialize(&malformed.replace("PERISH2:PERISH1:", "PERISH2:")).unwrap();
    let slot_b = state.side_one.slot_b.as_mut().unwrap();
    slot_b
        .volatile_statuses
        .insert(PokemonVolatileStatus::PERISH3);
    slot_b
        .volatile_statuses
        .insert(PokemonVolatileStatus::PERISH4);
    assert!(state
        .validate()
        .unwrap_err()
        .contains("Perish Song counter"));
    assert!(State::try_deserialize(&state.serialize())
        .unwrap_err()
        .contains("Perish Song counter"));

    state.side_one.slot_b = None;
    state.side_two.slot_b = None;
    let singles = state.serialize();
    assert!(State::deserialize(&singles)
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PERISH2));
    assert_eq!(
        State::try_deserialize(&singles).unwrap().serialize(),
        singles
    );
}
