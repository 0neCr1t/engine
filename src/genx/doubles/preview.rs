use super::focus::focused;
use crate::engine::generate_instructions::{
    combine_duplicate_instructions, generate_doubles_switch_in, team_preview_faint_unselected,
    team_preview_switch_in,
};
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
    state.reverse_instructions(&switches.instruction_list);
    let start = switches.instruction_list.len();
    for (side_ref, selection) in [(SideReference::SideOne, s1), (SideReference::SideTwo, s2)] {
        team_preview_faint_unselected(state, side_ref, &selection, &mut switches);
    }
    for instruction in &mut switches.instruction_list[start..] {
        if let Instruction::TeamPreviewFaintIndex(side_ref, index) = *instruction {
            let pokemon = &state.get_side_immutable(&side_ref).pokemon[index];
            if pokemon.hp != pokemon.maxhp {
                *instruction = Instruction::TeamPreviewFaintHp(side_ref, index, pokemon.hp);
            }
        }
    }
    let mut branches = generate_doubles_switch_in(state, switches, &leads, false);
    for branch in &mut branches {
        branch.instruction_list.push(Instruction::ToggleTeamPreview);
    }
    combine_duplicate_instructions(&mut branches);
    branches
}
