use std::borrow::Cow;

use super::targets::{move_target_category, MoveTargetCategory};
use crate::choices::Choices;
use crate::decision::SideAction;
use crate::engine::generate_instructions::active_trap_source;
use crate::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
use crate::state::{
    pokemon_index_iter, LastUsedMove, Pokemon, PokemonIndex, PokemonType, Side, SideReference,
    State, TRAP_SOURCE,
};

pub(super) const STRUGGLE: SlotChoice = SlotChoice {
    choice: MoveChoice::Struggle,
    target: SlotTarget::None,
};

pub(crate) fn effective_target_category(move_id: Choices, user: &Pokemon) -> MoveTargetCategory {
    if move_id == Choices::CURSE && !user.has_type(&PokemonType::GHOST) {
        return MoveTargetCategory::SelfTarget;
    }
    move_target_category(move_id)
}

pub(crate) fn choice_target_category(move_id: Choices, focused: &Side) -> MoveTargetCategory {
    if move_id == Choices::POLLENPUFF
        && focused
            .volatile_statuses
            .contains(&PokemonVolatileStatus::HEALBLOCK)
    {
        return MoveTargetCategory::AdjacentFoe;
    }
    effective_target_category(move_id, focused.get_active_immutable())
}

pub(crate) fn candidate_targets(
    category: MoveTargetCategory,
    slot: usize,
) -> &'static [SlotTarget] {
    match (category, slot) {
        (MoveTargetCategory::Normal | MoveTargetCategory::Any, 0) => {
            &[SlotTarget::Foe(0), SlotTarget::Foe(1), SlotTarget::Own(1)]
        }
        (MoveTargetCategory::Normal | MoveTargetCategory::Any, 1) => {
            &[SlotTarget::Foe(0), SlotTarget::Foe(1), SlotTarget::Own(0)]
        }
        (MoveTargetCategory::AdjacentFoe, _) => &[SlotTarget::Foe(0), SlotTarget::Foe(1)],
        (MoveTargetCategory::AdjacentAlly, 0) => &[SlotTarget::Own(1)],
        (MoveTargetCategory::AdjacentAlly, 1) => &[SlotTarget::Own(0)],
        (MoveTargetCategory::AdjacentAllyOrSelf, _) => &[SlotTarget::Own(0), SlotTarget::Own(1)],
        _ => &[],
    }
}

pub(crate) fn category_requires_target(category: MoveTargetCategory) -> bool {
    !candidate_targets(category, 0).is_empty()
}

pub(crate) fn focused_side(side: &Side, slot: usize) -> Cow<'_, Side> {
    if slot == 1 {
        let mut focused = side.clone();
        focused.swap_slots();
        Cow::Owned(focused)
    } else {
        Cow::Borrowed(side)
    }
}

macro_rules! slot_flags {
    ($side:expr, $field:ident) => {{
        let side: &Side = $side;
        [
            side.$field,
            side.slot_b.as_ref().map_or(false, |b| b.$field),
        ]
    }};
}

pub(crate) fn is_joint_conflict(a: MoveChoice, b: MoveChoice) -> bool {
    match (a, b) {
        (MoveChoice::Switch(i), MoveChoice::Switch(j)) => i == j,
        (MoveChoice::MoveMega(_), MoveChoice::MoveMega(_)) => true,
        (MoveChoice::MoveTera(_), MoveChoice::MoveTera(_)) => true,
        _ => false,
    }
}

pub fn get_all_side_options(state: &State) -> (Vec<SideAction>, Vec<SideAction>) {
    get_side_options(state, false)
}

pub fn root_get_all_side_options(state: &State) -> (Vec<SideAction>, Vec<SideAction>) {
    get_side_options(state, true)
}

fn get_side_options(state: &State, is_root: bool) -> (Vec<SideAction>, Vec<SideAction>) {
    if state.team_preview {
        return (
            team_preview_options(&state.side_one),
            team_preview_options(&state.side_two),
        );
    }

    let s1_fs = slot_flags!(&state.side_one, force_switch);
    let s2_fs = slot_flags!(&state.side_two, force_switch);
    if s1_fs[0] || s1_fs[1] || s2_fs[0] || s2_fs[1] {
        return (
            switch_phase_side_options(&state.side_one, &state.side_two, s1_fs, is_root),
            switch_phase_side_options(&state.side_two, &state.side_one, s2_fs, is_root),
        );
    }

    let s1_rep = fainted_slots_needing_replacement(&state.side_one);
    let s2_rep = fainted_slots_needing_replacement(&state.side_two);
    if s1_rep[0] || s1_rep[1] || s2_rep[0] || s2_rep[1] {
        return (
            switch_phase_side_options(&state.side_one, &state.side_two, s1_rep, is_root),
            switch_phase_side_options(&state.side_two, &state.side_one, s2_rep, is_root),
        );
    }

    (
        normal_side_options(state, SideReference::SideOne, is_root),
        normal_side_options(state, SideReference::SideTwo, is_root),
    )
}

pub(crate) fn fainted_slots_needing_replacement(side: &Side) -> [bool; 2] {
    if side.bench_indices().is_empty() {
        return [false, false];
    }
    let first = side.slot_present(0) && !side.slot_alive(0);
    let second = side.slot_present(1) && !side.slot_alive(1);
    [first, second && !(cfg!(feature = "gen4") && first)]
}

fn switch_phase_side_options(
    side: &Side,
    opp: &Side,
    needs: [bool; 2],
    is_root: bool,
) -> Vec<SideAction> {
    let slow_uturn = slot_flags!(side, slow_uturn_move);
    if is_root && (slow_uturn[0] || slow_uturn[1]) && !needs[0] && !needs[1] {
        let s0 = if side.slot_alive(0) && slow_uturn[0] {
            slow_uturn_slot_options(&focused_side(side, 0), side, opp, 0)
        } else {
            vec![SlotChoice::NONE]
        };
        let s1 = if side.slot_alive(1) && slow_uturn[1] {
            slow_uturn_slot_options(&focused_side(side, 1), side, opp, 1)
        } else {
            vec![SlotChoice::NONE]
        };
        return combine_slot_options(&s0, &s1);
    }

    let mut opts = phase_switch_or_none(side, needs);
    if is_root {
        let force_trapped = slot_flags!(side, force_trapped);
        for slot in 0..2 {
            if force_trapped[slot] {
                opts.retain(|a| !matches!(a[slot].choice, MoveChoice::Switch(_)));
            }
        }
        if opts.is_empty() {
            opts.push([SlotChoice::NONE, SlotChoice::NONE]);
        }
    }
    opts
}

fn phase_switch_or_none(side: &Side, needs: [bool; 2]) -> Vec<SideAction> {
    let bench = side.bench_indices();
    if bench.is_empty() {
        return vec![[SlotChoice::NONE, SlotChoice::NONE]];
    }
    let sw = |idx| SlotChoice {
        choice: MoveChoice::Switch(idx),
        target: SlotTarget::None,
    };
    match needs {
        [false, false] => vec![[SlotChoice::NONE, SlotChoice::NONE]],
        [true, false] => bench
            .into_iter()
            .map(|i| [sw(i), SlotChoice::NONE])
            .collect(),
        [false, true] => bench
            .into_iter()
            .map(|i| [SlotChoice::NONE, sw(i)])
            .collect(),
        [true, true] => {
            if bench.len() == 1 {
                vec![
                    [sw(bench[0]), SlotChoice::NONE],
                    [SlotChoice::NONE, sw(bench[0])],
                ]
            } else {
                let mut out = Vec::with_capacity(bench.len() * (bench.len() - 1));
                for &i in &bench {
                    for &j in &bench {
                        if i != j {
                            out.push([sw(i), sw(j)]);
                        }
                    }
                }
                out
            }
        }
    }
}

pub(crate) fn team_preview_options(side: &Side) -> Vec<SideAction> {
    if side.slot_b.is_none() {
        #[cfg(feature = "bss")]
        return side
            .bss_team_preview_get_all_options()
            .into_iter()
            .map(wrap_single)
            .collect();
        #[cfg(not(feature = "bss"))]
        {
            let opts: Vec<SideAction> = pokemon_index_iter()
                .filter(|&i| side.pokemon[i].hp > 0)
                .map(|i| wrap_single(MoveChoice::Switch(i)))
                .collect();
            return if opts.is_empty() {
                vec![[SlotChoice::NONE, SlotChoice::NONE]]
            } else {
                opts
            };
        }
    }

    let mut alive = Vec::with_capacity(6);
    let mut fainted = Vec::with_capacity(6);
    for idx in pokemon_index_iter() {
        if side.pokemon[idx].hp > 0 {
            alive.push(idx);
        } else {
            fainted.push(idx);
        }
    }

    let mut out = Vec::new();
    match alive.len() {
        0 => out.push([SlotChoice::NONE, SlotChoice::NONE]),
        1 => out.push(wrap_single(MoveChoice::TeamPreviewDoubles([
            alive[0], fainted[0], fainted[1], fainted[2],
        ]))),
        2 => out.push(wrap_single(MoveChoice::TeamPreviewDoubles([
            alive[0], alive[1], fainted[0], fainted[1],
        ]))),
        3 => {
            for a in 0..3 {
                for b in (a + 1)..3 {
                    let r0 = alive[3 - a - b];
                    out.push(wrap_single(MoveChoice::TeamPreviewDoubles([
                        alive[a], alive[b], r0, fainted[0],
                    ])));
                }
            }
        }
        n => {
            for a in 0..n {
                for b in (a + 1)..n {
                    let rem: Vec<PokemonIndex> = alive
                        .iter()
                        .enumerate()
                        .filter(|&(k, _)| k != a && k != b)
                        .map(|(_, &idx)| idx)
                        .collect();
                    for c in 0..rem.len() {
                        for d in (c + 1)..rem.len() {
                            out.push(wrap_single(MoveChoice::TeamPreviewDoubles([
                                alive[a], alive[b], rem[c], rem[d],
                            ])));
                        }
                    }
                }
            }
        }
    }
    out
}

fn wrap_single(choice: MoveChoice) -> SideAction {
    [
        SlotChoice {
            choice,
            target: SlotTarget::None,
        },
        SlotChoice::NONE,
    ]
}

fn normal_side_options(state: &State, side_ref: SideReference, is_root: bool) -> Vec<SideAction> {
    let (s0, fallback0) = normal_slot_options(state, side_ref, 0, is_root);
    let (s1, fallback1) = normal_slot_options(state, side_ref, 1, is_root);
    if let ([a], [b]) = (s0.as_slice(), s1.as_slice()) {
        if matches!(a.choice, MoveChoice::Switch(_)) && a.choice == b.choice {
            return vec![[*a, fallback1], [fallback0, *b]];
        }
    }
    combine_slot_options(&s0, &s1)
}

fn slow_uturn_slot_options(
    focused: &Side,
    side: &Side,
    opp: &Side,
    slot: usize,
) -> Vec<SlotChoice> {
    let mut out = match focused.rampage_move_index() {
        Some(mv_index) => {
            let mut out = Vec::with_capacity(3);
            expand_move_choice(
                &mut out,
                MoveChoice::Move(mv_index),
                focused,
                side,
                opp,
                slot,
            );
            out
        }
        None => available_move_slot_options(focused, side, opp, slot).0,
    };
    if out.is_empty() {
        out.push(SlotChoice::NONE);
    }
    out
}

fn normal_slot_options(
    state: &State,
    side_ref: SideReference,
    slot: usize,
    is_root: bool,
) -> (Vec<SlotChoice>, SlotChoice) {
    let (side, opp) = state.get_both_sides_immutable(&side_ref);
    if !targetable_slot(side, slot) {
        return (vec![SlotChoice::NONE], SlotChoice::NONE);
    }

    let focused = focused_side(side, slot);
    if focused
        .volatile_statuses
        .contains(&PokemonVolatileStatus::MUSTRECHARGE)
    {
        return (vec![SlotChoice::NONE], SlotChoice::NONE);
    }

    if let Some(mv_index) = focused
        .active_is_charging_move()
        .or_else(|| focused.rampage_move_index())
    {
        let mut out = Vec::with_capacity(3);
        expand_move_choice(
            &mut out,
            MoveChoice::Move(mv_index),
            &focused,
            side,
            opp,
            slot,
        );
        if out.is_empty() {
            out.push(SlotChoice::NONE);
        }
        return (out, SlotChoice::NONE);
    }

    let (mut out, fallback) = available_move_slot_options(&focused, side, opp, slot);
    let source = focused.volatile_status_durations.timed[TRAP_SOURCE];
    let partial_trap_active = source == 0 || active_trap_source(state, source).is_some();
    let trapped = is_slot_trapped(&focused, opp, partial_trap_active)
        || (is_root && (focused.force_trapped || focused.slow_uturn_move));
    if !trapped
        && !focused
            .volatile_statuses
            .contains(&PokemonVolatileStatus::COMMANDED)
    {
        for idx in side.bench_indices() {
            out.push(SlotChoice {
                choice: MoveChoice::Switch(idx),
                target: SlotTarget::None,
            });
        }
    }

    if out.is_empty() {
        out.push(fallback);
    }
    (out, fallback)
}

fn available_move_slot_options(
    focused: &Side,
    side: &Side,
    opp: &Side,
    slot: usize,
) -> (Vec<SlotChoice>, SlotChoice) {
    let encored = focused
        .volatile_statuses
        .contains(&PokemonVolatileStatus::ENCORE);
    let taunted = focused
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TAUNT);
    let mut raw_moves = Vec::with_capacity(12);
    focused.get_active_immutable().add_available_moves(
        &mut raw_moves,
        &focused.last_used_move,
        encored,
        taunted,
        focused.can_use_tera(),
        focused.can_use_mega(),
        focused.choice_lock_suspended(),
    );
    focused.retain_unblocked_moves(&mut raw_moves);
    if cfg!(feature = "champions") && matches!(focused.last_used_move, LastUsedMove::Move(_)) {
        let moves = &focused.get_active_immutable().moves;
        raw_moves.retain(|choice| match choice {
            MoveChoice::Move(index) | MoveChoice::MoveTera(index) | MoveChoice::MoveMega(index) => {
                !matches!(moves[index].id, Choices::FAKEOUT | Choices::FIRSTIMPRESSION)
            }
            _ => true,
        });
    }
    let mut out = Vec::with_capacity(28);
    let mut fallback = STRUGGLE;
    for choice in raw_moves {
        if expand_move_choice(&mut out, choice, focused, side, opp, slot) {
            fallback = SlotChoice::NONE;
        }
    }
    (out, fallback)
}

fn expand_move_choice(
    out: &mut Vec<SlotChoice>,
    choice: MoveChoice,
    focused: &Side,
    side: &Side,
    opp: &Side,
    slot: usize,
) -> bool {
    let mv_index = match choice {
        MoveChoice::Move(i) | MoveChoice::MoveMega(i) | MoveChoice::MoveTera(i) => i,
        _ => unreachable!(),
    };
    let active = focused.get_active_immutable();
    let move_id = active.moves[&mv_index].id;
    if move_id == Choices::NONE {
        return false;
    }
    if move_id == Choices::STRUGGLE {
        if !out.contains(&STRUGGLE) {
            out.push(STRUGGLE);
        }
        return true;
    }
    let cat = choice_target_category(move_id, focused);
    let candidates = candidate_targets(cat, slot);
    if candidates.is_empty() {
        out.push(SlotChoice {
            choice,
            target: SlotTarget::None,
        });
        return true;
    }
    for &target in candidates {
        let allowed = match target {
            SlotTarget::Foe(s) => targetable_slot(opp, s),
            SlotTarget::Own(s) => {
                (cat == MoveTargetCategory::AdjacentAlly && side.slot_present(s))
                    || targetable_slot(side, s)
            }
            SlotTarget::None => false,
        };
        if allowed {
            out.push(SlotChoice { choice, target });
        }
    }
    true
}

fn targetable_slot(side: &Side, slot: usize) -> bool {
    side.slot_alive(slot)
        && !crate::engine::abilities::slot_volatiles(side, slot)
            .is_some_and(|volatiles| volatiles.contains(&PokemonVolatileStatus::COMMANDING))
}

fn is_slot_trapped(focused: &Side, opp: &Side, partial_trap_active: bool) -> bool {
    let mut any_live_foe = false;
    for foe_slot in 0..2 {
        if let Some(foe_idx) = opp.active_index_of(foe_slot) {
            let foe = &opp.pokemon[foe_idx];
            if foe.hp > 0 {
                any_live_foe = true;
                if focused.trapped_with_partial_trap(foe, partial_trap_active) {
                    return true;
                }
            }
        }
    }
    if !any_live_foe {
        return focused.trapped_with_partial_trap(&Pokemon::default(), partial_trap_active);
    }
    false
}

fn combine_slot_options(slot0: &[SlotChoice], slot1: &[SlotChoice]) -> Vec<SideAction> {
    let mut out = Vec::with_capacity(slot0.len() * slot1.len());
    for &a in slot0 {
        for &b in slot1 {
            if is_joint_conflict(a.choice, b.choice) {
                continue;
            }
            out.push([a, b]);
        }
    }
    if out.is_empty() {
        out.push([SlotChoice::NONE, SlotChoice::NONE]);
    }
    out
}
