use crate::engine::generate_instructions::generate_instructions_from_move_pair;
use crate::engine::state::MoveChoice;
use crate::instruction::StateInstructions;
use crate::state::{Side, State};

#[cfg(feature = "doubles")]
use crate::engine::doubles::{codec, options, turn};
#[cfg(feature = "doubles")]
use crate::engine::state::{SlotChoice, SlotTarget};

#[cfg(not(feature = "doubles"))]
pub type SideAction = MoveChoice;

#[cfg(feature = "doubles")]
pub type SideAction = [SlotChoice; 2];

fn parse_move_choice(s: &str, side: &Side) -> Result<MoveChoice, String> {
    MoveChoice::from_string(s, side).ok_or_else(|| format!("invalid action: {}", s))
}

#[cfg(not(feature = "doubles"))]
#[inline]
pub fn get_all_side_options(state: &State) -> (Vec<SideAction>, Vec<SideAction>) {
    state.get_all_options()
}

#[cfg(not(feature = "doubles"))]
#[inline]
pub fn root_get_all_side_options(state: &State) -> (Vec<SideAction>, Vec<SideAction>) {
    state.root_get_all_options()
}

#[cfg(not(feature = "doubles"))]
#[inline]
pub fn generate_instructions_from_side_actions(
    state: &mut State,
    s1: &SideAction,
    s2: &SideAction,
    branch_on_damage: bool,
) -> Vec<StateInstructions> {
    generate_instructions_from_move_pair(state, s1, s2, branch_on_damage)
}

#[cfg(not(feature = "doubles"))]
#[inline]
pub fn side_action_to_string(a: &SideAction, side: &Side) -> String {
    a.to_string(side)
}

#[cfg(not(feature = "doubles"))]
#[inline]
pub fn side_action_from_string(s: &str, side: &Side) -> Result<SideAction, String> {
    parse_move_choice(s, side)
}

#[cfg(not(feature = "doubles"))]
#[inline]
pub fn is_none_action(a: &SideAction) -> bool {
    *a == MoveChoice::None
}

#[cfg(feature = "doubles")]
fn is_legacy(state: &State) -> bool {
    state.side_one.slot_b.is_none() && state.side_two.slot_b.is_none()
}

#[cfg(feature = "doubles")]
fn wrap(choice: MoveChoice) -> SideAction {
    [
        SlotChoice {
            choice,
            target: SlotTarget::None,
        },
        SlotChoice::NONE,
    ]
}

#[cfg(feature = "doubles")]
fn wrap_all((s1, s2): (Vec<MoveChoice>, Vec<MoveChoice>)) -> (Vec<SideAction>, Vec<SideAction>) {
    (
        s1.into_iter().map(wrap).collect(),
        s2.into_iter().map(wrap).collect(),
    )
}

#[cfg(feature = "doubles")]
pub fn get_all_side_options(state: &State) -> (Vec<SideAction>, Vec<SideAction>) {
    if is_legacy(state) {
        return wrap_all(state.get_all_options());
    }
    options::get_all_side_options(state)
}

#[cfg(feature = "doubles")]
pub fn root_get_all_side_options(state: &State) -> (Vec<SideAction>, Vec<SideAction>) {
    if is_legacy(state) {
        return wrap_all(state.root_get_all_options());
    }
    options::root_get_all_side_options(state)
}

#[cfg(feature = "doubles")]
pub fn generate_instructions_from_side_actions(
    state: &mut State,
    s1: &SideAction,
    s2: &SideAction,
    branch_on_damage: bool,
) -> Vec<StateInstructions> {
    if is_legacy(state) {
        return generate_instructions_from_move_pair(
            state,
            &s1[0].choice,
            &s2[0].choice,
            branch_on_damage,
        );
    }
    turn::generate_instructions_from_side_actions(state, s1, s2, branch_on_damage)
}

#[cfg(feature = "doubles")]
pub fn side_action_to_string(a: &SideAction, side: &Side) -> String {
    if side.slot_b.is_none() {
        return a[0].choice.to_string(side);
    }
    codec::side_action_to_string(a, side)
}

#[cfg(feature = "doubles")]
pub fn side_action_from_string(s: &str, side: &Side) -> Result<SideAction, String> {
    if side.slot_b.is_none() {
        return parse_move_choice(s, side).map(wrap);
    }
    codec::side_action_from_string(s, side)
}

#[cfg(feature = "doubles")]
pub fn is_none_action(a: &SideAction) -> bool {
    a.iter().all(|slot| slot.choice == MoveChoice::None)
}
