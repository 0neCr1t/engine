use crate::decision::SideAction;
use crate::state::Side;

pub fn side_action_to_string(_a: &SideAction, _side: &Side) -> String {
    String::new()
}

pub fn side_action_from_string(_s: &str, _side: &Side) -> Result<SideAction, String> {
    Err("not implemented".to_string())
}
