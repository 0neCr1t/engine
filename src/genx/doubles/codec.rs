use super::options::{
    candidate_targets, category_requires_target, choice_target_category, focused_side,
    is_joint_conflict, team_preview_options,
};
use super::targets::MoveTargetCategory;
use crate::choices::Choices;
use crate::decision::SideAction;
use crate::engine::state::{MoveChoice, SlotChoice, SlotTarget};
use crate::state::{pokemon_index_iter, Side};

pub fn side_action_to_string(action: &SideAction, side: &Side) -> String {
    match action[0].choice {
        MoveChoice::TeamPreviewDoubles(_) | MoveChoice::TeamPreview(_, _, _) => {
            action[0].choice.to_string(side)
        }
        _ => format!(
            "{};{}",
            slot_to_string(action[0], side, 0),
            slot_to_string(action[1], side, 1)
        ),
    }
}

fn slot_to_string(slot_choice: SlotChoice, side: &Side, slot: usize) -> String {
    match slot_choice.choice {
        MoveChoice::None => "none".to_string(),
        MoveChoice::Switch(_) => format!("switch {}", slot_choice.choice.to_string(side)),
        MoveChoice::Move(mv_index)
        | MoveChoice::MoveMega(mv_index)
        | MoveChoice::MoveTera(mv_index) => {
            let focused = focused_side(side, slot);
            let base = slot_choice.choice.to_string(&focused);
            let active = focused.get_active_immutable();
            let cat = choice_target_category(active.moves[&mv_index].id, &focused);
            if category_requires_target(cat)
                && matches!(
                    slot_choice.target,
                    SlotTarget::Foe(0 | 1) | SlotTarget::Own(0 | 1)
                )
            {
                format!("{},{}", base, slot_choice.target.serialize())
            } else {
                base
            }
        }
        MoveChoice::Struggle
        | MoveChoice::TeamPreview(_, _, _)
        | MoveChoice::TeamPreviewDoubles(_) => slot_choice.choice.to_string(side),
    }
}

pub fn side_action_from_string(s: &str, side: &Side) -> Result<SideAction, String> {
    if s.is_empty() {
        return Err("empty doubles action".to_string());
    }
    if !s.contains(';') {
        return parse_team_preview(s, side);
    }
    let mut parts = s.split(';');
    let s0 = parts
        .next()
        .ok_or_else(|| "empty doubles action".to_string())?;
    let s1 = parts
        .next()
        .ok_or_else(|| format!("missing ';' separator in doubles action: {}", s))?;
    if parts.next().is_some() {
        return Err(format!("too many ';' separators in doubles action: {}", s));
    }

    let c0 = parse_slot(s0, side, 0)?;
    let c1 = parse_slot(s1, side, 1)?;
    if is_joint_conflict(c0.choice, c1.choice) {
        return Err(format!("conflicting slot actions in: {}", s));
    }
    Ok([c0, c1])
}

fn parse_team_preview(s: &str, side: &Side) -> Result<SideAction, String> {
    let parts: Vec<String> = s.split(',').take(5).map(str::to_lowercase).collect();
    if parts.len() != 4 {
        return Err(format!("missing ';' separator in doubles action: {}", s));
    }
    if parts.iter().any(String::is_empty) {
        return Err(format!("empty team preview entry in: {}", s));
    }
    let names: Vec<String> = pokemon_index_iter()
        .map(|i| side.pokemon[i].id.to_string().to_lowercase())
        .collect();
    team_preview_options(side)
        .into_iter()
        .find(|opt| match opt[0].choice {
            MoveChoice::TeamPreviewDoubles(indices) => indices
                .iter()
                .zip(parts.iter())
                .all(|(&idx, part)| names[idx as usize] == *part),
            _ => false,
        })
        .ok_or_else(|| format!("invalid team preview action: {}", s))
}

fn parse_slot(raw: &str, side: &Side, slot: usize) -> Result<SlotChoice, String> {
    if raw.is_empty() {
        return Err(format!("empty action in slot {}", slot));
    }
    let lower = raw.to_lowercase();
    if lower == "none" {
        return Ok(SlotChoice::NONE);
    }

    if let Some(rest) = lower.strip_prefix("switch ") {
        if !side.slot_present(slot) || (!side.slot_alive(slot) && !side.has_alive_reserve()) {
            return Err(format!("empty slot {} cannot switch", slot));
        }
        if rest.is_empty() || rest.contains(',') || rest.contains(' ') {
            return Err(format!("invalid switch syntax in slot {}: {}", slot, raw));
        }
        for idx in side.bench_indices() {
            if side.pokemon[idx].id.to_string().to_lowercase() == rest {
                return Ok(SlotChoice {
                    choice: MoveChoice::Switch(idx),
                    target: SlotTarget::None,
                });
            }
        }
        return Err(format!("invalid switch target in slot {}: {}", slot, rest));
    }

    if !side.slot_alive(slot) {
        return Err(format!("empty or fainted slot {} cannot use a move", slot));
    }
    if lower == "struggle" {
        return Ok(super::options::STRUGGLE);
    }

    let mut parts = lower.split(',');
    let move_part = parts
        .next()
        .ok_or_else(|| format!("empty move in slot {}", slot))?;
    let target_part = parts.next();
    if parts.next().is_some() {
        return Err(format!("too many ',' tokens in slot {}: {}", slot, raw));
    }

    let focused = focused_side(side, slot);
    let active = focused.get_active_immutable();
    let choice = MoveChoice::move_choice_from_move_str(move_part, active)
        .ok_or_else(|| format!("unknown move in slot {}: {}", slot, move_part))?;

    let mv_index = match choice {
        MoveChoice::Move(i) => i,
        MoveChoice::MoveMega(i) => {
            if !focused.can_use_mega() || !active.can_mega_evolve() {
                return Err(format!("slot {} cannot mega evolve", slot));
            }
            i
        }
        MoveChoice::MoveTera(i) => {
            if !focused.can_use_tera() {
                return Err(format!("slot {} cannot terastallize", slot));
            }
            i
        }
        _ => return Err(format!("invalid move in slot {}: {}", slot, move_part)),
    };

    let move_id = active.moves[&mv_index].id;
    if move_id == Choices::NONE {
        return Err(format!("empty move slot in slot {}", slot));
    }
    if move_id == Choices::STRUGGLE {
        return Err(format!("invalid Struggle syntax in slot {}: {}", slot, raw));
    }
    let cat = choice_target_category(move_id, &focused);
    let target = parse_target(target_part, cat, side, slot)?;
    Ok(SlotChoice { choice, target })
}

fn parse_target(
    target_part: Option<&str>,
    cat: MoveTargetCategory,
    side: &Side,
    slot: usize,
) -> Result<SlotTarget, String> {
    let candidates = candidate_targets(cat, slot);
    if candidates.is_empty() {
        return match target_part {
            None => Ok(SlotTarget::None),
            Some(t) => Err(format!("move does not accept target: {}", t)),
        };
    }

    let raw = target_part.ok_or_else(|| format!("missing target for move in slot {}", slot))?;
    let target = SlotTarget::try_deserialize(raw)?;
    let own_ok = match target {
        SlotTarget::Own(s) => {
            if cat == MoveTargetCategory::AdjacentAlly {
                side.slot_present(s)
            } else {
                side.slot_alive(s)
            }
        }
        _ => true,
    };
    if candidates.contains(&target) && own_ok {
        Ok(target)
    } else {
        Err(format!(
            "invalid target '{}' for move in slot {}",
            raw, slot
        ))
    }
}
