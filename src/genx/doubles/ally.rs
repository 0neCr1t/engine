use crate::choices::Choice;
use crate::instruction::StateInstructions;
use crate::state::{BattlePosition, State};

pub fn generate_instructions_against_ally(
    _state: &mut State,
    _attacker: &BattlePosition,
    _choice: &mut Choice,
    _branch_on_damage: bool,
) -> Vec<StateInstructions> {
    vec![]
}
