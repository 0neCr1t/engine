use crate::instruction::StateInstructions;
use crate::state::{PokemonIndex, State};

pub fn generate_instructions_for_vgc_team_preview(
    _state: &mut State,
    _s1: [PokemonIndex; 4],
    _s2: [PokemonIndex; 4],
) -> Vec<StateInstructions> {
    vec![]
}
