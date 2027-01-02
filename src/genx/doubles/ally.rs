pub(crate) use super::focus::{focused, with_focus};
use super::turn::execute_ally_move;
use crate::choices::{Choice, Choices, MoveCategory};
use crate::engine::abilities::{effective_ability_at, neutralizing_gas_on_end, Abilities};
use crate::engine::choice_effects::trigger_ability_start_focused;
use crate::engine::generate_instructions::retry_trace;
use crate::instruction::{Instruction, StateInstructions};
use crate::state::{BattlePosition, PokemonSideCondition, SideReference, State};

pub(super) fn start_skill_swap_trace(
    state: &mut State,
    actor: BattlePosition,
    target: BattlePosition,
    ins: StateInstructions,
) -> Vec<StateInstructions> {
    let mut branches = vec![ins];
    for pos in [target, actor] {
        branches = branches
            .into_iter()
            .flat_map(|mut branch| {
                state.apply_instructions(&branch.instruction_list);
                focused(state, &mut branch, &pos, |state, ins| {
                    trigger_ability_start_focused(state, &pos.side, ins);
                });
                let starts_trace = effective_ability_at(state, &pos) == Abilities::TRACE;
                state.reverse_instructions(&branch.instruction_list);
                if starts_trace {
                    retry_trace(state, &[pos], vec![branch], None)
                } else {
                    vec![branch]
                }
            })
            .collect();
    }
    branches
}

pub fn run_ally_ability_start_hooks(
    state: &mut State,
    attacker: &BattlePosition,
    ally: &BattlePosition,
    move_id: Choices,
    ins: &mut StateInstructions,
) {
    if move_id == Choices::TRANSFORM {
        if ins
            .instruction_list
            .iter()
            .any(|i| matches!(i, Instruction::Transform(transform) if transform.starts_ability()))
        {
            state.apply_instructions(&ins.instruction_list);
            focused(state, ins, attacker, |state, ins| {
                trigger_ability_start_focused(state, &attacker.side, ins);
            });
            state.reverse_instructions(&ins.instruction_list);
        }
        return;
    }
    if !matches!(
        move_id,
        Choices::SKILLSWAP
            | Choices::ROLEPLAY
            | Choices::ENTRAINMENT
            | Choices::SIMPLEBEAM
            | Choices::WORRYSEED
    ) || !ins
        .instruction_list
        .iter()
        .any(|i| matches!(i, Instruction::ChangeAbility(_)))
    {
        return;
    }
    let ally_ability = state.active_at(ally).map(|pkmn| pkmn.ability);
    state.apply_instructions(&ins.instruction_list);
    if matches!(
        move_id,
        Choices::ENTRAINMENT | Choices::SIMPLEBEAM | Choices::WORRYSEED
    ) && ally_ability == Some(Abilities::NEUTRALIZINGGAS)
    {
        neutralizing_gas_on_end(state, ally, ins);
    }
    let positions: &[BattlePosition] = match move_id {
        Choices::SKILLSWAP => &[*ally, *attacker],
        Choices::ROLEPLAY => &[*attacker],
        Choices::ENTRAINMENT | Choices::SIMPLEBEAM | Choices::WORRYSEED => &[*ally],
        _ => &[],
    };
    for pos in positions {
        if state.active_at(pos).is_some() {
            focused(state, ins, pos, |state, ins| {
                trigger_ability_start_focused(state, &pos.side, ins);
            });
        }
    }
    state.reverse_instructions(&ins.instruction_list);
}

pub fn generate_instructions_against_ally(
    state: &mut State,
    attacker: &BattlePosition,
    choice: &mut Choice,
    branch_on_damage: bool,
) -> Vec<StateInstructions> {
    if attacker.slot >= 2
        || choice.move_id == Choices::NONE
        || choice.category == MoveCategory::Switch
        || state.active_at(attacker).is_none()
    {
        return vec![StateInstructions::default()];
    }
    let ally = BattlePosition {
        slot: 1 - attacker.slot,
        ..*attacker
    };
    if state.active_at(&ally).is_none() {
        return vec![StateInstructions::default()];
    }
    execute_ally_move(state, *attacker, ally, choice, branch_on_damage)
}

pub(crate) fn with_ally_pair<T>(
    state: &mut State,
    attacker: BattlePosition,
    defender: BattlePosition,
    f: impl FnOnce(&mut State) -> T,
) -> T {
    let other = attacker.side.get_other_side();
    let foes =
        [0, 1].map(|slot| effective_ability_at(state, &BattlePosition { side: other, slot }));
    let saved_foes = state.ally_view_foes.replace(foes);
    let source = state.get_side_immutable(&attacker.side);
    let mut target = source.clone();
    if defender.slot == 1 {
        target.swap_slots();
    }
    if attacker.slot == 1 {
        state.get_side(&attacker.side).swap_slots();
    }
    let original = std::mem::replace(state.get_side(&other), target);
    let result = f(state);
    *state.get_side(&other) = original;
    if attacker.slot == 1 {
        state.get_side(&attacker.side).swap_slots();
    }
    state.ally_view_foes = saved_foes;
    result
}

pub(super) fn remap_ally_pair(
    state: &State,
    attacker: BattlePosition,
    defender: BattlePosition,
    ins: &mut StateInstructions,
) {
    use Instruction::*;

    let side = attacker.side;
    let other = side.get_other_side();
    let foes = &state.get_side_immutable(&other).side_conditions;
    let mut rocks = foes.stealth_rock;
    let mut spikes = foes.spikes;
    let mut toxic_spikes = foes.toxic_spikes;
    let mut focus = 0;
    let mut attacker_slot = attacker.slot;
    let mut defender_slot = defender.slot;
    let mut mapped = Vec::with_capacity(ins.instruction_list.len() + 2);
    for mut instruction in ins.instruction_list.drain(..) {
        let local = match &mut instruction {
            SwapSlots(s) => {
                if *s == side {
                    attacker_slot ^= 1;
                } else {
                    defender_slot ^= 1;
                }
                continue;
            }
            Switch(i) => &mut i.side_ref,
            ApplyVolatileStatus(i) => &mut i.side_ref,
            RemoveVolatileStatus(i) => &mut i.side_ref,
            ChangeStatus(i) => &mut i.side_ref,
            Heal(i) => &mut i.side_ref,
            Damage(i) | DamageSubstitute(i) => &mut i.side_ref,
            Boost(i) | SetBoost(i) => &mut i.side_ref,
            ChangeSideCondition(i) if i.side_ref == other && i.amount > 0 => {
                let layers = match i.side_condition {
                    PokemonSideCondition::Stealthrock => Some((&mut rocks, 1)),
                    PokemonSideCondition::Spikes => Some((&mut spikes, 3)),
                    PokemonSideCondition::ToxicSpikes => Some((&mut toxic_spikes, 2)),
                    _ => None,
                };
                if let Some((current, max)) = layers {
                    if *current < max {
                        *current += i.amount;
                        mapped.push(instruction);
                    }
                    continue;
                }
                &mut i.side_ref
            }
            ChangeSideCondition(i) => &mut i.side_ref,
            ChangeVolatileStatusDuration(i) => &mut i.side_ref,
            Transform(i) => &mut i.side_ref,
            ChangeType(i) => &mut i.side_ref,
            ChangeAbility(i) | ChangeBaseAbility(i) => &mut i.side_ref,
            ChangeItem(i) => &mut i.side_ref,
            ChangeAttack(i)
            | ChangeDefense(i)
            | ChangeSpecialAttack(i)
            | ChangeSpecialDefense(i)
            | ChangeSpeed(i) => &mut i.side_ref,
            DisableMove(i) => &mut i.side_ref,
            EnableMove(i) => &mut i.side_ref,
            ChangeWish(i) => &mut i.side_ref,
            DecrementWish(i) => &mut i.side_ref,
            SetFutureSight(i) => &mut i.side_ref,
            DecrementFutureSight(i) => &mut i.side_ref,
            DecrementRestTurns(i) => &mut i.side_ref,
            SetRestTurns(i) | SetSleepTurns(i) => &mut i.side_ref,
            ChangeSubstituteHealth(i) => &mut i.side_ref,
            FormeChange(i) => &mut i.side_ref,
            ToggleBatonPassing(i) => &mut i.side_ref,
            ToggleShedTailing(i) => &mut i.side_ref,
            SetLastUsedMove(i) => &mut i.side_ref,
            ChangeDamageDealtDamage(i) => &mut i.side_ref,
            ChangeDamageDealtMoveCatagory(i) => &mut i.side_ref,
            ToggleDamageDealtHitSubstitute(i) => &mut i.side_ref,
            DecrementPP(i) => &mut i.side_ref,
            ToggleTerastallized(i) => &mut i.side_ref,
            ToggleMegaEvolved(i) => &mut i.side_ref,
            TeamPreviewFaintIndex(s, ..) => s,
            SetSavedMoveTarget(i) => &mut i.side_ref,
            ToggleSideOneForceSwitch | ToggleSideTwoForceSwitch => {
                let slot = if (instruction == ToggleSideOneForceSwitch)
                    == (side == SideReference::SideOne)
                {
                    attacker_slot
                } else {
                    defender_slot
                };
                if slot != focus {
                    mapped.push(SwapSlots(side));
                    focus = slot;
                }
                mapped.push(match side {
                    SideReference::SideOne => ToggleSideOneForceSwitch,
                    SideReference::SideTwo => ToggleSideTwoForceSwitch,
                });
                continue;
            }
            SetSideOneMoveSecondSwitchOutMove(_) | SetSideTwoMoveSecondSwitchOutMove(_) => continue,
            ChangeSideOneDamageReceived(_) | ChangeSideTwoDamageReceived(_) => continue,
            ChangeWeather(_)
            | DecrementWeatherTurnsRemaining
            | ChangeTerrain(_)
            | DecrementTerrainTurnsRemaining
            | ToggleTrickRoom(_)
            | DecrementTrickRoomTurnsRemaining
            | ToggleTeamPreview => {
                mapped.push(instruction);
                continue;
            }
        };
        let slot = if *local == other {
            defender_slot
        } else {
            attacker_slot
        };
        *local = side;
        if slot != focus {
            mapped.push(SwapSlots(side));
            focus = slot;
        }
        mapped.push(instruction);
    }
    if focus != 0 {
        mapped.push(SwapSlots(side));
    }
    ins.instruction_list = mapped;
}
