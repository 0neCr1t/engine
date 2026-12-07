use super::focus::{focused, focused_with_live_foe, with_focus};
use crate::engine::abilities::ability_on_switch_in;
use crate::engine::generate_instructions::{
    combine_duplicate_instructions, get_effective_speed, team_preview_faint_unselected,
    team_preview_switch_in,
};
use crate::engine::items::item_on_switch_in;
use crate::instruction::{Instruction, StateInstructions};
use crate::state::{BattlePosition, PokemonIndex, SideReference, State};

pub fn generate_instructions_for_vgc_team_preview(
    state: &mut State,
    s1: [PokemonIndex; 4],
    s2: [PokemonIndex; 4],
) -> Vec<StateInstructions> {
    let distinct = |sel: &[PokemonIndex; 4]| (0..4).all(|i| !sel[..i].contains(&sel[i]));
    if !distinct(&s1) || !distinct(&s2) || state.validate().is_err() {
        return vec![StateInstructions::default()];
    }
    let mut switches = StateInstructions::default();
    let mut leads = Vec::with_capacity(4);
    for (side_ref, selection) in [(SideReference::SideOne, s1), (SideReference::SideTwo, s2)] {
        team_preview_switch_in(state, side_ref, selection[0], &mut switches);
        leads.push(BattlePosition {
            side: side_ref,
            slot: 0,
        });
        if state.get_side_immutable(&side_ref).slot_b.is_some() {
            let lead = BattlePosition {
                side: side_ref,
                slot: 1,
            };
            focused(state, &mut switches, &lead, |state, ins| {
                team_preview_switch_in(state, side_ref, selection[1], ins)
            });
            leads.push(lead);
        }
    }
    leads.retain(|lead| state.get_side_immutable(&lead.side).slot_alive(lead.slot));
    let speeds: Vec<i16> = leads
        .iter()
        .map(|lead| with_focus(state, lead, |state| get_effective_speed(state, &lead.side)))
        .collect();
    state.reverse_instructions(&switches.instruction_list);

    let orders = speed_orders(&speeds, (0..leads.len()).collect());
    let percentage = 100.0 / orders.len() as f32;
    let mut branches = Vec::with_capacity(orders.len());
    for order in orders {
        let mut branch = StateInstructions {
            percentage,
            instruction_list: switches.instruction_list.clone(),
        };
        state.apply_instructions(&branch.instruction_list);
        for lead in order.iter().map(|&i| &leads[i]) {
            focused_with_live_foe(state, &mut branch, lead, |state, ins| {
                ability_on_switch_in(state, &lead.side, ins);
                item_on_switch_in(state, &lead.side, ins);
            });
        }
        state.reverse_instructions(&branch.instruction_list);

        for (side_ref, selection) in [(SideReference::SideOne, s1), (SideReference::SideTwo, s2)] {
            team_preview_faint_unselected(state, side_ref, &selection, &mut branch);
        }
        branch.instruction_list.push(Instruction::ToggleTeamPreview);
        branches.push(branch);
    }
    combine_duplicate_instructions(&mut branches);
    branches
}

// Every Speed-sorted order; ties are equally likely.
fn speed_orders(speeds: &[i16], remaining: Vec<usize>) -> Vec<Vec<usize>> {
    let fastest = match remaining.iter().map(|&i| speeds[i]).max() {
        Some(speed) => speed,
        None => return vec![vec![]],
    };
    let mut orders = vec![];
    for &first in remaining.iter().filter(|&&i| speeds[i] == fastest) {
        let rest = remaining.iter().copied().filter(|&i| i != first).collect();
        for mut order in speed_orders(speeds, rest) {
            order.insert(0, first);
            orders.push(order);
        }
    }
    orders
}
