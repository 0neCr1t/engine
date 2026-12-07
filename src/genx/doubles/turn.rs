use crate::decision::SideAction;
use crate::instruction::StateInstructions;
use crate::state::State;

pub fn generate_instructions_from_side_actions(
    _state: &mut State,
    _s1: &SideAction,
    _s2: &SideAction,
    _branch_on_damage: bool,
) -> Vec<StateInstructions> {
    vec![]
}
