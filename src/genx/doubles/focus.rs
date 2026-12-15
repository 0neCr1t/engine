use crate::engine::generate_instructions::push_and_apply;
use crate::instruction::{Instruction, StateInstructions};
use crate::state::{BattlePosition, State};

// Runs `f` with `position` in focus, then restores the previous focus
pub(crate) fn with_focus<T>(
    state: &mut State,
    position: &BattlePosition,
    f: impl FnOnce(&mut State) -> T,
) -> T {
    if position.slot != 1 || state.get_side_immutable(&position.side).slot_b.is_none() {
        return f(state);
    }
    state.get_side(&position.side).swap_slots();
    let value = f(state);
    state.get_side(&position.side).swap_slots();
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
    if position.slot != 1 || state.get_side_immutable(&position.side).slot_b.is_none() {
        f(state, ins);
        return;
    }
    let swap = Instruction::SwapSlots(position.side);
    let start = ins.instruction_list.len();
    push_and_apply(state, ins, swap.clone());
    f(state, ins);
    if ins.instruction_list.len() == start + 1 {
        ins.instruction_list.truncate(start);
        state.reverse_one_instruction(&swap);
    } else {
        push_and_apply(state, ins, swap);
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

pub(super) fn with_move_pair<T>(
    state: &mut State,
    actor: BattlePosition,
    target: BattlePosition,
    f: impl FnOnce(&mut State) -> T,
) -> T {
    if actor.side == target.side {
        super::ally::with_ally_pair(state, actor, target, f)
    } else {
        with_focus(state, &actor, |state| with_focus(state, &target, f))
    }
}

pub(super) fn wrap_move_pair(
    actor: BattlePosition,
    target: BattlePosition,
    ins: &mut StateInstructions,
) {
    if ins.instruction_list.is_empty() {
        return;
    }
    if actor.side == target.side {
        super::ally::remap_ally_pair(actor, target, ins);
    } else {
        let swaps = IntoIterator::into_iter([actor, target])
            .filter(|position| position.slot == 1)
            .map(|position| Instruction::SwapSlots(position.side));
        ins.instruction_list.splice(..0, swaps.clone());
        ins.instruction_list.extend(swaps.rev());
    }
}

pub(crate) fn wrap_actor(actor: BattlePosition, ins: &mut StateInstructions) {
    if actor.slot == 1 && !ins.instruction_list.is_empty() {
        ins.instruction_list
            .insert(0, Instruction::SwapSlots(actor.side));
        ins.instruction_list
            .push(Instruction::SwapSlots(actor.side));
    }
}
