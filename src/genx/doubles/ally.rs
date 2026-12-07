use super::focus::with_focus;
use crate::choices::{
    Boost, Choice, Choices, Heal, MoveCategory, MoveTarget, Status, VolatileStatus,
};
use crate::engine::damage_calc::{
    calculate_damage_between_sides, type_effectiveness_modifier, DamageRolls,
};
use crate::engine::generate_instructions::{
    actor_cannot_move, check_move_hit_or_miss, combine_duplicate_instructions, damage_outcomes,
    decrement_pp, encore_and_taunt_before_move,
    generate_instructions_from_existing_status_conditions, get_instructions_from_boosts,
    get_instructions_from_heal, get_instructions_from_status_effects,
    get_instructions_from_volatile_statuses, push_and_apply, set_last_used_move_as_move,
};
use crate::engine::items::{get_choice_move_disable_instructions, Items};
use crate::instruction::{DamageInstruction, Instruction, StateInstructions};
use crate::state::{
    BattlePosition, LastUsedMove, PokemonStatus, PokemonType, Side, SideReference, State,
};

pub fn generate_instructions_against_ally(
    state: &mut State,
    attacker: &BattlePosition,
    choice: &mut Choice,
    branch_on_damage: bool,
) -> Vec<StateInstructions> {
    if attacker.slot > 1
        || choice.move_id == Choices::NONE
        || choice.category == MoveCategory::Switch
    {
        return vec![StateInstructions::default()];
    }
    let side_ref = attacker.side;
    let side = state.get_side_immutable(&side_ref);
    if !side.slot_alive(attacker.slot) || !side.slot_alive(1 - attacker.slot) {
        return vec![StateInstructions::default()];
    }

    let focus = state.focus_instructions(attacker);
    let mut final_instructions = with_focus(state, attacker, |state| {
        let mut incoming = StateInstructions::default();
        let mut final_instructions = vec![];
        let hits = use_move_on_ally(
            state,
            choice,
            &side_ref,
            &mut incoming,
            &mut final_instructions,
            branch_on_damage,
        );
        state.reverse_instructions(&incoming.instruction_list);
        match hits {
            None if incoming.percentage > 0.0 => final_instructions.push(incoming),
            None => {}
            Some(hits) => {
                for (fraction, damage) in hits.into_iter().filter(|(f, _)| *f > 0.0) {
                    let mut branch = incoming.clone();
                    branch.update_percentage(fraction);
                    state.apply_instructions(&branch.instruction_list);
                    apply_hit_to_ally(state, choice, &side_ref, damage, &mut branch);
                    state.reverse_instructions(&branch.instruction_list);
                    final_instructions.push(branch);
                }
            }
        }
        final_instructions
    });
    for branch in final_instructions.iter_mut() {
        branch.instruction_list.splice(0..0, focus.iter().cloned());
        branch.instruction_list.extend(focus.iter().rev().cloned());
    }
    combine_duplicate_instructions(&mut final_instructions);
    final_instructions
}

// Actor bookkeeping, failure, accuracy and damage rolls with the actor in focus.
// Returns the hit branches as (fraction of `incoming`, damage), or None if the move stops.
// Not shared with singles yet: see the ally row of docs/doubles.md.
fn use_move_on_ally(
    state: &mut State,
    choice: &mut Choice,
    side_ref: &SideReference,
    incoming: &mut StateInstructions,
    final_instructions: &mut Vec<StateInstructions>,
    branch_on_damage: bool,
) -> Option<Vec<(f32, Option<i16>)>> {
    encore_and_taunt_before_move::<false>(state, choice, *side_ref, incoming);
    let active = state.get_side_immutable(side_ref).get_active_immutable();
    if matches!(
        active.item,
        Items::CHOICEBAND | Items::CHOICESPECS | Items::CHOICESCARF
    ) {
        for ins in get_choice_move_disable_instructions(active, side_ref, &choice.move_id) {
            push_and_apply(state, incoming, ins);
        }
    }
    if state.use_last_used_move {
        set_last_used_move_as_move(
            state.get_side(side_ref),
            choice.move_index,
            *side_ref,
            incoming,
        );
    }
    let side = state.get_side(side_ref);
    if actor_cannot_move(side, choice) {
        return None;
    }
    // Pressure ignores moves aimed at an ally
    decrement_pp(side, *side_ref, choice, false, incoming);

    generate_instructions_from_existing_status_conditions(
        state,
        side_ref,
        choice,
        incoming,
        final_instructions,
    );
    let side = state.get_side_immutable(side_ref);
    if incoming.percentage == 0.0 || side.get_active_immutable().status == PokemonStatus::SLEEP {
        return None;
    }

    let mut ally_side = side.clone();
    ally_side.swap_slots();
    let attacker = side.get_active_immutable();
    let ally = ally_side.get_active_immutable();
    if ally_immune(choice, &ally_side) {
        return None;
    }
    let fixed_damage = choice.move_id.fixed_damage(attacker, ally);
    let damage = match fixed_damage {
        Some(_) if type_effectiveness_modifier(&choice.move_type, ally) == 0.0 => Some((0, 0)),
        Some(fixed) => Some((fixed, fixed)),
        None => calculate_damage_between_sides(
            side,
            &ally_side,
            state.get_weather(),
            &state.terrain.terrain_type,
            choice,
            DamageRolls::Max,
        ),
    };
    check_move_hit_or_miss(
        state,
        choice,
        side_ref,
        damage,
        incoming,
        final_instructions,
    );
    if incoming.percentage == 0.0 {
        return None;
    }
    Some(match damage {
        None => vec![(1.0, None)],
        Some((max_damage, max_crit_damage)) => {
            let (regular, branch) = damage_outcomes(
                choice,
                ally,
                max_damage,
                max_crit_damage,
                fixed_damage.is_some(),
                branch_on_damage,
            );
            Some(regular)
                .into_iter()
                .chain(branch)
                .map(|(chance, damage)| (chance, Some(damage)))
                .collect()
        }
    })
}

fn ally_immune(choice: &Choice, ally_side: &Side) -> bool {
    let ally = ally_side.get_active_immutable();
    (choice.move_type == PokemonType::ELECTRIC && ally.has_type(&PokemonType::GROUND))
        || (cfg!(not(any(feature = "gen4", feature = "gen5")))
            && choice.flags.powder
            && ally.has_type(&PokemonType::GRASS))
        || (choice.move_id == Choices::ENCORE
            && !matches!(ally_side.last_used_move, LastUsedMove::Move(_)))
}

// Damage and target-directed effects land on the ally through a real slot swap;
// user-directed effects stay on the actor.
fn apply_hit_to_ally(
    state: &mut State,
    choice: &Choice,
    side_ref: &SideReference,
    damage: Option<i16>,
    instructions: &mut StateInstructions,
) {
    let swap = Instruction::SwapSlots(*side_ref);
    push_and_apply(state, instructions, swap.clone());
    if let Some(damage) = damage {
        let hp = state.get_side_immutable(side_ref).get_active_immutable().hp;
        if damage.min(hp) > 0 {
            push_and_apply(
                state,
                instructions,
                Instruction::Damage(DamageInstruction {
                    side_ref: *side_ref,
                    damage_amount: damage.min(hp),
                }),
            );
        }
    }
    apply_effects(state, choice, MoveTarget::Opponent, side_ref, instructions);
    push_and_apply(state, instructions, swap);
    apply_effects(state, choice, MoveTarget::User, side_ref, instructions);
}

// Runs the effects aimed at `target` on the focused slot of `side_ref`.
fn apply_effects(
    state: &mut State,
    choice: &Choice,
    target: MoveTarget,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    if let Some(v) = choice
        .volatile_status
        .as_ref()
        .filter(|v| v.target == target)
    {
        let volatile_status = VolatileStatus {
            target: MoveTarget::User,
            volatile_status: v.volatile_status,
        };
        get_instructions_from_volatile_statuses(
            state,
            choice,
            &volatile_status,
            side_ref,
            instructions,
        );
    }
    if let Some(s) = choice.status.as_ref().filter(|s| s.target == target) {
        let status = Status {
            target: MoveTarget::User,
            status: s.status,
        };
        get_instructions_from_status_effects(state, &status, side_ref, instructions, false);
    }
    if let Some(h) = choice.heal.as_ref().filter(|h| h.target == target) {
        let heal = Heal {
            target: MoveTarget::User,
            amount: h.amount,
        };
        get_instructions_from_heal(state, &heal, side_ref, instructions);
    }
    if let Some(b) = choice.boost.as_ref().filter(|b| b.target == target) {
        let boost = Boost {
            target: MoveTarget::User,
            boosts: b.boosts.clone(),
        };
        get_instructions_from_boosts(state, &boost, side_ref, instructions);
    }
}
