#![cfg(not(any(feature = "gen1", feature = "gen2")))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, DamageInstruction, Instruction,
    RemoveVolatileStatusInstruction, SetLastUsedMoveInstruction, StateInstructions,
};
use poke_engine::state::{
    LastUsedMove, PokemonIndex, PokemonMoveIndex, PokemonStatus, SideReference, State,
};

const MOVE: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);
const FLINCH: PokemonVolatileStatus = PokemonVolatileStatus::FLINCH;
const ONE: SideReference = SideReference::SideOne;
const TWO: SideReference = SideReference::SideTwo;

fn turn(state: &mut State, one: MoveChoice, two: MoveChoice) -> Vec<StateInstructions> {
    let before = (state.serialize(), format!("{state:?}"));
    let branches = generate_instructions_from_move_pair(state, &one, &two, false);
    assert_eq!((state.serialize(), format!("{state:?}")), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!((state.serialize(), format!("{state:?}")), before);
    }
    branches
}

fn fake_out_state() -> State {
    let mut state = State::default();
    state.side_one.get_active().speed = 150;
    for side in [&mut state.side_one, &mut state.side_two] {
        side.get_active()
            .replace_move(PokemonMoveIndex::M0, Choices::FAKEOUT);
        side.last_used_move = LastUsedMove::Switch(PokemonIndex::P0);
    }
    state.set_conditional_mechanics();
    state
}

fn record(side_ref: SideReference, old: LastUsedMove, new: LastUsedMove) -> Instruction {
    Instruction::SetLastUsedMove(SetLastUsedMoveInstruction {
        side_ref,
        last_used_move: new,
        previous_last_used_move: old,
    })
}

#[test]
fn flinch_consumes_the_singles_first_action_without_recording_a_move() {
    let mut first_action_moves = vec![Choices::FAKEOUT];
    if !cfg!(any(
        feature = "gen3",
        feature = "gen4",
        feature = "gen5",
        feature = "gen6"
    )) {
        first_action_moves.push(Choices::FIRSTIMPRESSION);
    }
    let used = LastUsedMove::Move(PokemonMoveIndex::M0);
    let switched = LastUsedMove::Switch(PokemonIndex::P0);

    for move_id in first_action_moves {
        for initial in [switched, LastUsedMove::None] {
            let mut state = fake_out_state();
            state.side_two.last_used_move = initial;
            state
                .side_two
                .get_active()
                .replace_move(PokemonMoveIndex::M0, move_id);

            let branches = turn(&mut state, MOVE, MOVE);
            assert_eq!(branches.len(), 1);
            assert_eq!(branches[0].percentage, 100.0);
            assert_eq!(
                branches[0].instruction_list,
                vec![
                    record(ONE, switched, used),
                    Instruction::Damage(DamageInstruction {
                        side_ref: TWO,
                        damage_amount: 48
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: TWO,
                        volatile_status: FLINCH,
                    }),
                    record(TWO, initial, LastUsedMove::Attempted),
                    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                        side_ref: TWO,
                        volatile_status: FLINCH,
                    }),
                ]
            );
            state.apply_instructions(&branches[0].instruction_list);

            let text = state.serialize();
            assert!(text.contains("move:none;attempted"));
            assert_eq!(State::deserialize(&text).serialize(), text);
            assert_eq!(State::try_deserialize(&text).unwrap().serialize(), text);
            if cfg!(feature = "champions") {
                assert!(!state.get_all_options().1.contains(&MOVE));
                assert!(!state.root_get_all_options().1.contains(&MOVE));
            } else {
                assert!(state.get_all_options().1.contains(&MOVE));
            }
            assert_eq!(
                turn(&mut state, MoveChoice::None, MOVE),
                vec![StateInstructions {
                    percentage: 100.0,
                    instruction_list: vec![record(TWO, LastUsedMove::Attempted, used)],
                }]
            );

            for control in [Choices::ENCORE, Choices::DISABLE] {
                state
                    .side_one
                    .get_active()
                    .replace_move(PokemonMoveIndex::M0, control);
                assert_eq!(
                    turn(&mut state, MOVE, MoveChoice::None),
                    vec![StateInstructions::default()],
                    "{control:?}"
                );
            }
        }
    }
}

#[test]
fn switching_out_restores_the_first_action_on_reentry() {
    let mut state = fake_out_state();
    let first = turn(&mut state, MOVE, MOVE);
    state.apply_instructions(&first[0].instruction_list);
    for index in [PokemonIndex::P1, PokemonIndex::P0] {
        let branches = turn(&mut state, MoveChoice::None, MoveChoice::Switch(index));
        assert_eq!(branches.len(), 1);
        state.apply_instructions(&branches[0].instruction_list);
        assert_eq!(state.side_two.last_used_move, LastUsedMove::Switch(index));
    }
    assert!(state.get_all_options().1.contains(&MOVE));
    state.side_one.get_active().ability = Abilities::INNERFOCUS;
    let branches = turn(&mut state, MoveChoice::None, MOVE);
    assert_eq!(
        branches[0].instruction_list,
        vec![
            record(
                TWO,
                LastUsedMove::Switch(PokemonIndex::P0),
                LastUsedMove::Move(PokemonMoveIndex::M0)
            ),
            Instruction::Damage(DamageInstruction {
                side_ref: ONE,
                damage_amount: 48
            }),
        ]
    );
}

#[test]
fn other_first_turn_interruptions_still_prevent_fake_out() {
    for status in [
        PokemonStatus::SLEEP,
        PokemonStatus::FREEZE,
        PokemonStatus::PARALYZE,
        PokemonStatus::NONE,
    ] {
        let mut state = fake_out_state();
        state.side_two.get_active().status = status;
        if status == PokemonStatus::NONE {
            state
                .side_two
                .volatile_statuses
                .insert(PokemonVolatileStatus::CONFUSION);
        }
        let branches = turn(&mut state, MoveChoice::None, MOVE);
        let blocked = branches
            .iter()
            .find(|branch| {
                !branch.instruction_list.iter().any(|instruction| {
                matches!(instruction, Instruction::Damage(damage) if damage.side_ref == ONE)
            })
            })
            .unwrap();
        state.apply_instructions(&blocked.instruction_list);
        state.side_two.get_active().status = PokemonStatus::NONE;
        state.side_two.get_active().sleep_turns = 0;
        state
            .side_two
            .volatile_statuses
            .remove(&PokemonVolatileStatus::CONFUSION);
        assert_eq!(
            turn(&mut state, MoveChoice::None, MOVE),
            vec![StateInstructions::default()]
        );
    }
}
