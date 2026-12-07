use crate::engine::generate_instructions::push_and_apply;
use crate::instruction::StateInstructions;
use crate::state::{BattlePosition, State};

// Runs `f` with `position` in focus, then restores the previous focus
pub(crate) fn with_focus<T>(
    state: &mut State,
    position: &BattlePosition,
    f: impl FnOnce(&mut State) -> T,
) -> T {
    let swaps = state.focus_instructions(position);
    state.apply_instructions(&swaps);
    let value = f(state);
    state.reverse_instructions(&swaps);
    value
}

// `state` must have `ins` applied. Records what `f` pushes with `position` in focus,
// wrapped in the focus swaps unless `f` pushes nothing
pub(crate) fn focused(
    state: &mut State,
    ins: &mut StateInstructions,
    position: &BattlePosition,
    f: impl FnOnce(&mut State, &mut StateInstructions),
) {
    let swaps = state.focus_instructions(position);
    let start = ins.instruction_list.len();
    for swap in swaps.iter() {
        push_and_apply(state, ins, swap.clone());
    }
    let focused_len = ins.instruction_list.len();
    f(state, ins);
    if ins.instruction_list.len() == focused_len {
        ins.instruction_list.truncate(start);
        state.reverse_instructions(&swaps);
    } else {
        for swap in swaps {
            push_and_apply(state, ins, swap);
        }
    }
}

pub(crate) fn focused_with_live_foe(
    state: &mut State,
    ins: &mut StateInstructions,
    position: &BattlePosition,
    f: impl FnOnce(&mut State, &mut StateInstructions),
) {
    let foe_side = position.side.get_other_side();
    let foes = state.get_side_immutable(&foe_side);
    if !foes.slot_alive(0) && foes.slot_alive(1) {
        let foe = BattlePosition {
            side: foe_side,
            slot: 1,
        };
        focused(state, ins, &foe, |state, ins| {
            focused(state, ins, position, f)
        });
    } else {
        focused(state, ins, position, f);
    }
}
