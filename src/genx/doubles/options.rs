use crate::decision::SideAction;
use crate::state::State;

pub fn get_all_side_options(_state: &State) -> (Vec<SideAction>, Vec<SideAction>) {
    (vec![], vec![])
}

pub fn root_get_all_side_options(_state: &State) -> (Vec<SideAction>, Vec<SideAction>) {
    (vec![], vec![])
}
