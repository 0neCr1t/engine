use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem::discriminant;

use super::ally::{run_ally_ability_start_hooks, start_skill_swap_trace};
use super::focus::{
    focused, focused_with_live_foe, with_focus, with_move_pair, wrap_actor, wrap_move_pair,
};
use super::options::{candidate_targets, effective_target_category};
use super::targets::MoveTargetCategory;
use crate::choices::{Choice, Choices, Heal, MoveCategory, MoveTarget, VolatileStatus, MOVES};
use crate::decision::SideAction;
use crate::engine::abilities::{
    ability_on_ally_use_item, any_active_has_damp, apply_stance_change, collect_dancer_activations,
    cotton_down_on_foes, effective_ability_at, extra_pressure_pp, ignores_target_ability_with,
    is_commanded, is_commanding, is_dance_move, is_semi_invulnerable_for_bounce,
    record_supreme_overlord_fallen, reflected_move, resolve_foe_boosts, sheer_force_eligible,
    slot_volatiles, telepathy_blocks_ally_move, Abilities,
};
use crate::engine::choice_effects::{
    apply_custom_hit, boost_grass_target, cure_team_doubles, expanding_force_is_spread,
    guard_effect,
};
use crate::engine::damage_calc::is_semi_invulnerable;
use crate::engine::doubles::preview;
use crate::engine::generate_instructions::{
    add_doubles_end_of_turn_instructions, add_end_of_turn_instructions, after_move_finish,
    break_doubles_protection, charge_doubles_move, clear_linked_residuals,
    combine_duplicate_instructions, damage_doubles_user, doubles_active_is_grounded,
    doubles_after_action, doubles_after_hit, doubles_damaging_hit, doubles_drag,
    doubles_entry_hazards, doubles_hit_secondaries, doubles_item_active,
    doubles_magic_bounce_active, doubles_may_move_again, doubles_move_is_locked, doubles_move_type,
    end_interrupted_rampage, finish_doubles_move, finish_rampage_after_move, focused_action_speed,
    generate_doubles_hit, generate_doubles_switch_in, generate_instructions_from_move,
    generate_instructions_from_move_impl, generate_instructions_from_switch, has_stalling_shield,
    install_switch, mark_newly_switched, mark_post_turn_switch, mega_evolve,
    modify_choice_priority, move_priority, place_position_effect, place_trap_source,
    prepare_doubles_move, protection_volatile, push_and_apply, remove_doubles_guards,
    remove_residual_volatile, reset_damage_dealt, retry_trace, retry_trace_after_activation,
    roster_source_code, set_doubles_side_condition, settle_trace, spend_doubles_pp,
    white_herb_after_move, DoublesImpact, DoublesRecipient, DYNAMIC_ORDER,
    STANCE_CHANGE_BEFORE_STATUS,
};
use crate::engine::items::{
    activate_room_service, activate_terrain_seed, after_hit_switch_items, change_held_item,
    custap_can_activate, eject_pack_branches, quick_claw_probability, safety_goggles_applies,
    update_doubles_item, AfterHitItemBranch, Items,
};
use crate::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget, Terrain};
use crate::instruction::{
    ApplyVolatileStatusInstruction, ChangeSideConditionInstruction,
    ChangeSubsituteHealthInstruction, ChangeWishInstruction, DecrementFutureSightInstruction,
    DecrementWishInstruction, Instruction, RemoveVolatileStatusInstruction,
    SetFutureSightInstruction, SetSavedMoveTargetInstruction,
    SetSecondMoveSwitchOutMoveInstruction, StateInstructions, ToggleTerastallizedInstruction,
};
use crate::state::{
    is_doubles_state, pokemon_index_iter, BattlePosition, DamageReceived, LastUsedMove,
    PokemonIndex, PokemonMoveIndex, PokemonSideCondition, PokemonStatus, PokemonType, ReceivedHit,
    SideReference, State,
};

const PURSUIT_INTERCEPTS: bool = cfg!(any(
    feature = "gen4",
    feature = "gen5",
    feature = "gen6",
    feature = "gen7"
));

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Normal,
    Pivot,
    ResidualSwitch,
    Replacement,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Switches,
    Transformations,
    Moves,
}

#[derive(Clone, Copy, Default, PartialEq, PartialOrd)]
struct Key {
    priority: i8,
    advanced: bool,
    speed: i16,
}

struct Actor {
    choice: Choice,
    target: SlotTarget,
    target_occupant: Option<(SideReference, PokemonIndex)>,
    occupant: PokemonIndex,
    mega: bool,
    tera: bool,
}

struct Turn {
    kind: Kind,
    actors: [Option<Actor>; 4],
    branch_on_damage: bool,
    track_last_target: bool,
}

#[derive(Clone)]
struct Branch {
    ins: StateInstructions,
    phase: Phase,
    pending: u8,
    transformed: u8,
    keys: [Key; 4],
    switching: Option<usize>,
    entrants: u8,
    entry_start: usize,
    first: Option<SideReference>,
    swapped: u8,
    immediate: u8,
    round: u8,
    quashed: u8,
    quash_order: [u8; 4],
    quash_count: u8,
    refreshed_stall: u8,
    gen4_custap: u8,
    fractional_advanced: u8,
    prankster_boosted: u8,
    encored_move: [Option<PokemonMoveIndex>; 4],
    faints_first: Option<BattlePosition>,
}

impl Branch {
    fn actor_position(&self, index: usize) -> BattlePosition {
        position(index ^ usize::from((self.swapped & bit(index)) != 0))
    }

    fn actor_at(&self, position: BattlePosition) -> usize {
        let index = actor_index(&position);
        index ^ usize::from((self.swapped & bit(index)) != 0)
    }

    fn choice_for(&self, state: &State, index: usize, actor: &Actor) -> Choice {
        let Some(move_index) = self.encored_move[index] else {
            return actor.choice.clone();
        };
        let side = state.get_side_immutable(&self.actor_position(index).side);
        let mut choice = side.pokemon[actor.occupant].moves[&move_index]
            .choice
            .clone();
        choice.move_index = move_index;
        choice
    }

    fn target_for(&self, index: usize, actor: &Actor) -> SlotTarget {
        if self.encored_move[index].is_some() {
            SlotTarget::None
        } else {
            actor.target
        }
    }

    fn target_occupant_for(
        &self,
        index: usize,
        actor: &Actor,
    ) -> Option<(SideReference, PokemonIndex)> {
        if self.encored_move[index].is_some() {
            None
        } else {
            actor.target_occupant
        }
    }
}

#[derive(Clone, PartialEq)]
enum MoveEffect {
    AllySwitch,
    AfterYou(BattlePosition),
    Quash(BattlePosition),
    Encore(BattlePosition),
    Instruct(BattlePosition),
    Dance(Choices, BattlePosition),
    Round,
    Stall,
    FaintsFirst(BattlePosition),
}

struct MoveOutcome {
    ins: StateInstructions,
    effect: Option<MoveEffect>,
}

impl From<StateInstructions> for MoveOutcome {
    fn from(ins: StateInstructions) -> Self {
        Self { ins, effect: None }
    }
}

struct MoveTargets {
    category: MoveTargetCategory,
    apparent: Vec<BattlePosition>,
    fixed_damage: Option<i16>,
}

#[derive(Clone)]
struct MoveBranch {
    ins: StateInstructions,
    impacts: Vec<(BattlePosition, DoublesImpact)>,
}

fn position(index: usize) -> BattlePosition {
    let side = if index < 2 {
        SideReference::SideOne
    } else {
        SideReference::SideTwo
    };
    BattlePosition {
        side,
        slot: index % 2,
    }
}

fn actor_index(position: &BattlePosition) -> usize {
    match position.side {
        SideReference::SideOne => position.slot,
        SideReference::SideTwo => 2 + position.slot,
    }
}

fn bit(index: usize) -> u8 {
    1 << index
}

fn is_switch(actor: &Actor) -> bool {
    actor.choice.category == MoveCategory::Switch
}

fn mask(turn: &Turn, f: impl Fn(&Actor) -> bool) -> u8 {
    (0..4)
        .filter(|i| turn.actors[*i].as_ref().map_or(false, &f))
        .fold(0, |m, i| m | bit(i))
}

fn present(state: &State, position: &BattlePosition) -> bool {
    state
        .get_side_immutable(&position.side)
        .slot_present(position.slot)
}

pub(crate) fn force_switch_pending(state: &State) -> bool {
    [&state.side_one, &state.side_two]
        .iter()
        .any(|side| side.force_switch || side.slot_b.as_ref().is_some_and(|slot| slot.force_switch))
}

fn acts(state: &State, position: &BattlePosition, actor: &Actor) -> bool {
    let side = state.get_side_immutable(&position.side);
    side.active_index_of(position.slot) == Some(actor.occupant)
        && side.pokemon[actor.occupant].hp > 0
        && !is_commanding(state, position)
}

fn join(
    prefix: &[Instruction],
    percentage: f32,
    results: Vec<StateInstructions>,
    suffix: &[Instruction],
) -> Vec<StateInstructions> {
    results
        .into_iter()
        .map(|result| {
            let mut instruction_list = prefix.to_vec();
            instruction_list.extend(result.instruction_list);
            instruction_list.extend_from_slice(suffix);
            StateInstructions {
                percentage: percentage * result.percentage / 100.0,
                instruction_list,
            }
        })
        .collect()
}

fn combine_move_branches(branches: &mut Vec<StateInstructions>) {
    for branch in branches.iter_mut() {
        let instructions = &mut branch.instruction_list;
        let mut len = 0;
        for read in 0..instructions.len() {
            if len > 0
                && matches!(instructions[read], Instruction::SwapSlots(_))
                && instructions[read] == instructions[len - 1]
            {
                len -= 1;
            } else {
                instructions.swap(len, read);
                len += 1;
            }
        }
        instructions.truncate(len);
    }
    if branches.len() <= 32 {
        combine_duplicate_instructions(branches);
        return;
    }
    let inputs = std::mem::take(branches);
    branches.reserve(inputs.len());
    let mut buckets: HashMap<u64, Vec<usize>> = HashMap::new();
    for branch in inputs {
        let mut hasher = DefaultHasher::new();
        for instruction in &branch.instruction_list {
            discriminant(instruction).hash(&mut hasher);
            match instruction {
                Instruction::Damage(hit) | Instruction::DamageSubstitute(hit) => {
                    hit.damage_amount.hash(&mut hasher);
                }
                Instruction::SwapSlots(side) => (*side as u8).hash(&mut hasher),
                _ => {}
            }
        }
        let bucket = buckets.entry(hasher.finish()).or_default();
        if let Some(&index) = bucket
            .iter()
            .find(|index| branches[**index].instruction_list == branch.instruction_list)
        {
            branches[index].percentage += branch.percentage;
        } else {
            bucket.push(branches.len());
            branches.push(branch);
        }
    }
}

fn new_actor(state: &State, position: &BattlePosition, slot_choice: &SlotChoice) -> Option<Actor> {
    let side = state.get_side_immutable(&position.side);
    let occupant = side.active_index_of(position.slot)?;
    let move_choice = |move_index| {
        let mut choice = side.pokemon[occupant].moves[move_index].choice.clone();
        choice.move_index = *move_index;
        choice
    };
    let (mut choice, mega, tera) = match &slot_choice.choice {
        MoveChoice::Move(move_index) => (move_choice(move_index), false, false),
        MoveChoice::MoveMega(move_index) => (move_choice(move_index), true, false),
        MoveChoice::MoveTera(move_index) => (move_choice(move_index), false, true),
        MoveChoice::Struggle => (MOVES[&Choices::STRUGGLE].clone(), false, false),
        MoveChoice::Switch(switch_id) => {
            let mut choice = Choice::default();
            choice.switch_id = *switch_id;
            choice.category = MoveCategory::Switch;
            (choice, false, false)
        }
        _ => (Choice::default(), false, false),
    };
    if choice.move_id == Choices::STRUGGLE {
        choice.move_type = PokemonType::TYPELESS;
        choice.accuracy = f32::INFINITY;
    }
    let target = if matches!(choice.move_id, Choices::NONE | Choices::STRUGGLE) {
        SlotTarget::None
    } else {
        slot_choice.target
    };
    Some(Actor {
        choice,
        target,
        target_occupant: chosen_position(*position, target).and_then(|target| {
            state
                .get_side_immutable(&target.side)
                .active_index_of(target.slot)
                .map(|occupant| (target.side, occupant))
        }),
        occupant,
        mega,
        tera,
    })
}

fn set_saved_action(
    state: &mut State,
    ins: &mut StateInstructions,
    position: &BattlePosition,
    saved: Choices,
    target: SlotTarget,
) {
    focused(state, ins, position, |state, ins| {
        let side = state.get_side_immutable(&position.side);
        let previous_choice = side.switch_out_move_second_saved_move;
        let previous_target = side.saved_move_target;
        if previous_choice != saved {
            let instruction = SetSecondMoveSwitchOutMoveInstruction {
                new_choice: saved,
                previous_choice,
            };
            let instruction = match position.side {
                SideReference::SideOne => {
                    Instruction::SetSideOneMoveSecondSwitchOutMove(instruction)
                }
                SideReference::SideTwo => {
                    Instruction::SetSideTwoMoveSecondSwitchOutMove(instruction)
                }
            };
            push_and_apply(state, ins, instruction);
        }
        if previous_target != target {
            push_and_apply(
                state,
                ins,
                Instruction::SetSavedMoveTarget(SetSavedMoveTargetInstruction {
                    side_ref: position.side,
                    last_used: false,
                    new_target: target.code(),
                    previous_target: previous_target.code(),
                }),
            );
        }
    });
}

fn resume(
    state: &mut State,
    ins: &mut StateInstructions,
    position: &BattlePosition,
) -> Option<Actor> {
    let (saved, target) = with_focus(state, position, |state| {
        let side = state.get_side_immutable(&position.side);
        (
            side.switch_out_move_second_saved_move,
            side.saved_move_target,
        )
    });
    if saved == Choices::NONE && target == SlotTarget::None {
        return None;
    }
    set_saved_action(state, ins, position, Choices::NONE, SlotTarget::None);
    if !state
        .get_side_immutable(&position.side)
        .slot_alive(position.slot)
    {
        return None;
    }
    let choice = if saved == Choices::RECHARGE {
        MoveChoice::None
    } else if saved == Choices::STRUGGLE {
        MoveChoice::Struggle
    } else {
        let side = state.get_side_immutable(&position.side);
        let mut moves = side.pokemon[side.active_index_of(position.slot)?]
            .moves
            .into_iter();
        loop {
            if moves.next()?.id == saved {
                break MoveChoice::Move(moves.pokemon_move_index);
            }
        }
    };
    new_actor(state, position, &SlotChoice { choice, target })
}

fn key(state: &mut State, position: BattlePosition, choice: &Choice) -> (Key, bool) {
    let side_ref = position.side;
    with_focus(state, &position, |state| {
        let speed = focused_action_speed(state, &side_ref);
        let active = state.get_side_immutable(&side_ref).get_active_immutable();
        let (priority, prankster_boosted) = move_priority(state, &side_ref, choice);
        (
            Key {
                priority,
                advanced: !is_doubles_state(state)
                    && active.item == Items::CUSTAPBERRY
                    && active.hp < active.maxhp / 4,
                speed,
            },
            prankster_boosted,
        )
    })
}

fn compute_keys(turn: &Turn, state: &mut State, branch: &mut Branch) {
    state.apply_instructions(&branch.ins.instruction_list);
    compute_applied_keys(turn, state, branch);
    state.reverse_instructions(&branch.ins.instruction_list);
}

fn compute_applied_keys(turn: &Turn, state: &mut State, branch: &mut Branch) {
    for (index, actor) in turn.actors.iter().enumerate() {
        if let Some(actor) = actor {
            if branch.pending & bit(index) != 0 {
                let choice = branch.choice_for(state, index, actor);
                let (action_key, prankster) = key(state, branch.actor_position(index), &choice);
                branch.keys[index] = action_key;
                branch.keys[index].advanced |= branch.fractional_advanced & bit(index) != 0;
                if prankster {
                    branch.prankster_boosted |= bit(index);
                } else {
                    branch.prankster_boosted &= !bit(index);
                }
            }
        }
    }
}

fn split(
    branch: Branch,
    candidates: u8,
    speed_only: bool,
) -> impl Iterator<Item = (Branch, usize)> {
    let key = |index: usize| {
        if speed_only {
            Key {
                speed: branch.keys[index].speed,
                ..Key::default()
            }
        } else {
            branch.keys[index]
        }
    };
    let mut best = 0;
    let mut best_key = None;
    for index in (0..4).filter(|index| candidates & bit(*index) != 0) {
        let current = key(index);
        match best_key {
            Some(key) if current < key => {}
            Some(key) if current == key => best |= bit(index),
            _ => {
                best = bit(index);
                best_key = Some(current);
            }
        }
    }
    let share = 1.0 / best.count_ones() as f32;
    let mut branch = Some(branch);
    (0..4).filter_map(move |index| {
        if best & bit(index) == 0 {
            return None;
        }
        best &= !bit(index);
        let mut tied = if best == 0 {
            branch.take().unwrap()
        } else {
            branch.as_ref().unwrap().clone()
        };
        tied.ins.update_percentage(share);
        Some((tied, index))
    })
}

fn ready(turn: &Turn, state: &mut State, branch: &mut Branch) -> u8 {
    let mut candidates = 0;
    state.apply_instructions(&branch.ins.instruction_list);
    for (index, actor) in turn.actors.iter().enumerate() {
        if let Some(actor) = actor {
            if branch.pending & bit(index) != 0 && !is_switch(actor) {
                if acts(state, &branch.actor_position(index), actor) {
                    candidates |= bit(index);
                } else {
                    branch.pending &= !bit(index);
                }
            }
        }
    }
    if DYNAMIC_ORDER && candidates != 0 {
        compute_applied_keys(turn, state, branch);
    }
    state.reverse_instructions(&branch.ins.instruction_list);
    candidates
}

fn pursuers(turn: &Turn, state: &mut State, branch: &Branch, switching_side: SideReference) -> u8 {
    state.apply_instructions(&branch.ins.instruction_list);
    let pursuers = mask(turn, |actor| actor.choice.move_id == Choices::PURSUIT)
        & branch.pending
        & (0..4)
            .filter(|index| {
                let position = position(*index);
                position.side != switching_side
                    && turn.actors[*index]
                        .as_ref()
                        .map_or(false, |actor| acts(state, &position, actor))
            })
            .fold(0, |m, index| m | bit(index));
    state.reverse_instructions(&branch.ins.instruction_list);
    pursuers
}

fn can_mega(state: &State, side_ref: &SideReference) -> bool {
    let side = state.get_side_immutable(side_ref);
    side.can_use_mega() && side.get_active_immutable().can_mega_evolve()
}

fn transform(turn: &Turn, state: &mut State, mut branch: Branch, index: usize) -> Vec<Branch> {
    branch.transformed |= bit(index);
    let position = position(index);
    let Some(actor) = &turn.actors[index] else {
        return vec![branch];
    };
    let boost_start = branch.ins.instruction_list.len();
    state.apply_instructions(&branch.ins.instruction_list);
    let previous_terrain = state.terrain.terrain_type;
    let mut mega_evolved = false;
    if acts(state, &position, actor) {
        focused_with_live_foe(state, &mut branch.ins, &position, |state, ins| {
            if actor.mega && can_mega(state, &position.side) {
                mega_evolve(state, position.side, ins);
                mega_evolved = true;
            }
            if actor.tera && state.get_side_immutable(&position.side).can_use_tera() {
                push_and_apply(
                    state,
                    ins,
                    Instruction::ToggleTerastallized(ToggleTerastallizedInstruction {
                        side_ref: position.side,
                    }),
                );
            }
        });
    }
    if !mega_evolved {
        state.reverse_instructions(&branch.ins.instruction_list);
        if is_doubles_state(state) {
            resolve_foe_boosts(state, &mut branch.ins, boost_start);
        }
        return vec![branch];
    }
    let starts_trace =
        is_doubles_state(state) && effective_ability_at(state, &position) == Abilities::TRACE;
    state.reverse_instructions(&branch.ins.instruction_list);
    let mut outcomes = vec![std::mem::take(&mut branch.ins)];
    if starts_trace {
        outcomes = retry_trace(state, &[position], outcomes, None);
    }
    outcomes
        .into_iter()
        .map(|ins| {
            let mut branch = Branch {
                ins,
                ..branch.clone()
            };
            state.apply_instructions(&branch.ins.instruction_list);
            if state.terrain.terrain_type != previous_terrain {
                for holder in state.live_active_positions() {
                    activate_terrain_seed(state, &holder, &mut branch.ins);
                }
            }
            if cfg!(feature = "gen7") {
                let (updated, prankster) = key(state, position, &actor.choice);
                branch.keys[index].priority = updated.priority;
                branch.keys[index].speed = updated.speed;
                if prankster {
                    branch.prankster_boosted |= bit(index);
                } else {
                    branch.prankster_boosted &= !bit(index);
                }
            }
            state.reverse_instructions(&branch.ins.instruction_list);
            if is_doubles_state(state) {
                resolve_foe_boosts(state, &mut branch.ins, boost_start);
            }
            branch
        })
        .collect()
}

fn consume_custap(state: &mut State, branch: &mut Branch, index: usize) {
    let position = branch.actor_position(index);
    state.apply_instructions(&branch.ins.instruction_list);
    focused(state, &mut branch.ins, &position, |state, ins| {
        change_held_item(state, position.side, Items::NONE, ins);
    });
    if is_doubles_state(state) && !cfg!(any(feature = "gen4", feature = "gen5")) {
        ability_on_ally_use_item(state, &position, &mut branch.ins);
    }
    state.reverse_instructions(&branch.ins.instruction_list);
}

fn foe_position(actor: BattlePosition, slot: usize) -> BattlePosition {
    BattlePosition {
        side: actor.side.get_other_side(),
        slot,
    }
}

fn eligible_recipient(state: &State, position: BattlePosition) -> bool {
    state.active_at(&position).is_some()
        && !(cfg!(feature = "champions") && is_commanding(state, &position))
}

fn chosen_position(actor: BattlePosition, target: SlotTarget) -> Option<BattlePosition> {
    match target {
        SlotTarget::Foe(slot) if slot < 2 => Some(foe_position(actor, slot)),
        SlotTarget::Own(slot) if slot < 2 => Some(BattlePosition { slot, ..actor }),
        _ => None,
    }
}

fn target_slot(actor: BattlePosition, target: BattlePosition) -> SlotTarget {
    if actor.side == target.side {
        SlotTarget::Own(target.slot)
    } else {
        SlotTarget::Foe(target.slot)
    }
}

fn bypasses_redirection(state: &State, actor: BattlePosition, choice: &Choice) -> bool {
    choice.move_id == Choices::SNIPESHOT
        || matches!(
            effective_ability_at(state, &actor),
            Abilities::STALWART | Abilities::PROPELLERTAIL
        )
}

fn redirectors(
    state: &mut State,
    actor: BattlePosition,
    choice: &Choice,
    category: MoveTargetCategory,
) -> Vec<BattlePosition> {
    use MoveTargetCategory::*;
    use PokemonVolatileStatus::*;

    if !matches!(
        category,
        Normal | Any | AdjacentFoe | RandomNormal | Scripted
    ) || (category != Scripted && bypasses_redirection(state, actor, choice))
    {
        return Vec::new();
    }
    let ability = effective_ability_at(state, &actor);
    let ignores_powder = !cfg!(any(feature = "gen4", feature = "gen5"))
        && (ability == Abilities::OVERCOAT
            || safety_goggles_applies(state, &actor)
            || state
                .active_at(&actor)
                .is_some_and(|p| p.has_type(&PokemonType::GRASS)));
    let mut move_type = None;
    let mut best_key = None;
    let mut best = Vec::new();
    for position in (0..4).map(position) {
        let Some(pokemon) = state.active_at(&position) else {
            continue;
        };
        if actor == position || is_commanding(state, &position) {
            continue;
        }
        let target = target_slot(actor, position);
        let volatiles = slot_volatiles(state.get_side_immutable(&position.side), position.slot)
            .expect("live active slot");
        let natural_target = match category {
            RandomNormal | Scripted => position.side != actor.side,
            _ => candidate_targets(category, actor.slot).contains(&target),
        };
        let priority =
            if position.side != actor.side && natural_target && volatiles.contains(&SPOTLIGHT) {
                2
            } else if position.side != actor.side
                && natural_target
                && !volatiles.contains(&SKYDROP)
                && (volatiles.contains(&FOLLOWME)
                    || (!ignores_powder && volatiles.contains(&RAGEPOWDER)))
            {
                1
            } else {
                if !matches!(
                    pokemon.ability,
                    Abilities::LIGHTNINGROD | Abilities::STORMDRAIN
                ) {
                    continue;
                }
                let redirector = effective_ability_at(state, &position);
                let redirect_type = match redirector {
                    Abilities::LIGHTNINGROD => PokemonType::ELECTRIC,
                    Abilities::STORMDRAIN => PokemonType::WATER,
                    _ => continue,
                };
                if ignores_target_ability_with(ability, choice, &redirector) {
                    continue;
                }
                let move_type = move_type.get_or_insert_with(|| {
                    with_focus(state, &actor, |state| {
                        doubles_move_type(state, choice, actor.side)
                    })
                });
                if *move_type != redirect_type {
                    continue;
                }
                0
            };
        let speed = with_focus(state, &position, |state| {
            focused_action_speed(state, &position.side)
        });
        let key = (priority, speed);
        if best_key.is_none_or(|previous| key > previous) {
            best.clear();
            best_key = Some(key);
        }
        if best_key == Some(key) {
            best.push(position);
        }
    }
    best
}

fn smart_targets(state: &State, actor: BattlePosition, choice: &Choice, targets: &mut MoveTargets) {
    if let [target] = targets.apparent[..] {
        let partner = BattlePosition {
            slot: 1 - target.slot,
            ..target
        };
        if choice.move_id == Choices::DRAGONDARTS
            && partner != actor
            && eligible_recipient(state, partner)
        {
            targets.apparent.push(partner);
        }
    }
}

fn is_smart_target(choice: &Choice, targets: &MoveTargets) -> bool {
    choice.move_id == Choices::DRAGONDARTS && targets.apparent.len() > 1
}

fn retaliation(state: &State, actor: BattlePosition, move_id: Choices) -> Option<ReceivedHit> {
    let side = state.get_side_immutable(&actor.side);
    let received = if actor.slot == 1 {
        &side.slot_b.as_ref()?.damage_dealt.received
    } else {
        &side.damage_dealt.received
    };
    let category = match move_id {
        Choices::COUNTER => MoveCategory::Physical,
        Choices::MIRRORCOAT => MoveCategory::Special,
        _ => received.latest,
    };
    let hit = match category {
        MoveCategory::Physical => received.physical,
        MoveCategory::Special => received.special,
        _ => None,
    }?;
    (Some(hit.recipient_index) == side.active_index_of(actor.slot)).then_some(hit)
}

fn resolve_move_targets(
    state: &mut State,
    actor: BattlePosition,
    choice: &Choice,
    selected: SlotTarget,
    forced_target: Option<usize>,
) -> Vec<MoveTargets> {
    use MoveTargetCategory::*;

    let Some(user) = state.active_at(&actor) else {
        return Vec::new();
    };
    let mut category = effective_target_category(choice.move_id, user);
    if choice.move_id == Choices::EXPANDINGFORCE && expanding_force_is_spread(state, &actor) {
        category = AllAdjacentFoes;
    }
    let living = |side| {
        (0..2)
            .map(move |slot| BattlePosition { side, slot })
            .filter(|target| eligible_recipient(state, *target))
    };
    let foes = || living(actor.side.get_other_side());
    let allies = || living(actor.side);
    let set = |apparent| MoveTargets {
        category,
        apparent,
        fixed_damage: None,
    };
    let random = || {
        let mut targets: Vec<_> = foes().map(|foe| set(vec![foe])).collect();
        if targets.is_empty() {
            targets.push(set(Vec::new()));
        }
        targets
    };
    if let Some(slot) = forced_target {
        return vec![set(vec![foe_position(actor, slot)])];
    }
    let apparent = match category {
        SelfTarget => vec![actor],
        AllAdjacent => allies()
            .filter(|target| *target != actor)
            .chain(foes())
            .collect(),
        AllAdjacentFoes | FoeSide => foes().collect(),
        Allies if choice.move_id == Choices::HOWL && !DYNAMIC_ORDER => vec![actor],
        Allies | AllySide | AllyTeam => allies().collect(),
        All => allies().chain(foes()).collect(),
        Scripted => {
            let counter = matches!(choice.move_id, Choices::COUNTER | Choices::MIRRORCOAT);
            if counter && choice.sleep_talk_move {
                return vec![set(Vec::new())];
            }
            let Some(hit) = retaliation(state, actor, choice.move_id) else {
                return vec![set(Vec::new())];
            };
            let source = foe_position(actor, usize::from(hit.source_slot));
            let amount = i32::from(hit.amount);
            let damage = (if counter { amount * 2 } else { amount * 3 / 2 })
                .clamp(1, i32::from(i16::MAX)) as i16;
            let mut targets = if eligible_recipient(state, source) {
                vec![set(vec![source])]
            } else if counter {
                vec![set(Vec::new())]
            } else {
                random()
            };
            for target in &mut targets {
                target.fixed_damage = Some(damage);
            }
            return targets;
        }
        RandomNormal => return random(),
        _ => match selected {
            SlotTarget::Own(slot) if slot < 2 => {
                let target = BattlePosition {
                    side: actor.side,
                    slot,
                };
                if target == actor && matches!(category, Normal | Any | AdjacentAlly) {
                    return vec![set(Vec::new())];
                }
                if eligible_recipient(state, target) {
                    vec![target]
                } else if category == AdjacentAllyOrSelf && !cfg!(feature = "gen5") {
                    vec![actor]
                } else {
                    Vec::new()
                }
            }
            SlotTarget::Foe(slot) if slot < 2 => {
                let target = foe_position(actor, slot);
                if eligible_recipient(state, target) {
                    vec![target]
                } else {
                    return random();
                }
            }
            SlotTarget::None if category == AdjacentAlly => {
                allies().filter(|target| *target != actor).collect()
            }
            SlotTarget::None if category == AdjacentAllyOrSelf => vec![actor],
            SlotTarget::None => return random(),
            _ => Vec::new(),
        },
    };
    vec![set(apparent)]
}

fn pressure_cost(
    state: &State,
    actor: BattlePosition,
    choice: &Choice,
    targets: &MoveTargets,
) -> i8 {
    if targets.category == MoveTargetCategory::FoeSide
        && !matches!(
            choice.move_id,
            Choices::SPIKES | Choices::STEALTHROCK | Choices::TOXICSPIKES
        )
    {
        return 0;
    }
    extra_pressure_pp(state, &actor, &targets.apparent, choice)
}

fn prepare_curse(state: &State, side_ref: SideReference, choice: &mut Choice) {
    choice.accuracy = f32::INFINITY;
    if choice.target == MoveTarget::User {
        choice.volatile_status = None;
        return;
    }
    choice.boost = None;
    let foe = state.get_side_immutable(&side_ref.get_other_side());
    if foe
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CURSE)
        || (cfg!(feature = "gen4")
            && foe
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE))
    {
        choice.volatile_status = None;
    } else {
        choice.volatile_status = Some(VolatileStatus {
            target: MoveTarget::Opponent,
            volatile_status: PokemonVolatileStatus::CURSE,
        });
        choice.heal = Some(Heal {
            target: MoveTarget::User,
            amount: -0.5,
        });
    }
}

fn resolve_one_active_move(
    turn: &Turn,
    state: &mut State,
    branch: &Branch,
    index: usize,
    first_move: bool,
) -> Vec<StateInstructions> {
    let attacker = position(index);
    let defender_index = actor_index(&foe_position(attacker, 0));
    let mut defender_choice = match &turn.actors[defender_index] {
        Some(actor) => {
            let mut choice = actor.choice.clone();
            choice.priority = branch.keys[defender_index].priority;
            choice.prankster_boosted = branch.prankster_boosted & bit(defender_index) != 0;
            choice
        }
        None => Choice::default(),
    };
    defender_choice.flags.drag = false;
    let mut choice = match &turn.actors[index] {
        Some(actor) => actor.choice.clone(),
        None => return vec![branch.ins.clone()],
    };
    choice.priority = branch.keys[index].priority;
    choice.prankster_boosted = branch.prankster_boosted & bit(index) != 0;
    choice.first_move = first_move;

    let prefix = &branch.ins.instruction_list;
    state.apply_instructions(prefix);
    if choice.move_id == Choices::CURSE {
        prepare_curse(state, attacker.side, &mut choice);
    }
    let mut results = Vec::with_capacity(4);
    let generate = if choice.move_id == Choices::STRUGGLE {
        generate_instructions_from_move_impl::<true>
    } else {
        generate_instructions_from_move
    };
    generate(
        state,
        &mut choice,
        &defender_choice,
        attacker.side,
        StateInstructions::default(),
        &mut results,
        turn.branch_on_damage,
    );
    after_move_finish(state, &mut results);
    state.reverse_instructions(prefix);
    join(prefix, branch.ins.percentage, results, &[])
}

fn set_damage_received(
    state: &mut State,
    ins: &mut StateInstructions,
    target: BattlePosition,
    new: DamageReceived,
) {
    focused(state, ins, &target, |state, ins| {
        let previous = state.get_side_immutable(&target.side).damage_dealt.received;
        if new != previous {
            let change = previous.difference(new);
            let instruction = match target.side {
                SideReference::SideOne => Instruction::ChangeSideOneDamageReceived(change),
                SideReference::SideTwo => Instruction::ChangeSideTwoDamageReceived(change),
            };
            push_and_apply(state, ins, instruction);
        }
    });
}

fn remember_damage(
    state: &mut State,
    ins: &mut StateInstructions,
    actor: BattlePosition,
    target: BattlePosition,
    impact: &DoublesImpact,
) {
    let Some(amount) = impact.last_hp_damage else {
        return;
    };
    if actor.side == target.side {
        return;
    }
    let side = state.get_side_immutable(&target.side);
    let Some(recipient_index) = side.active_index_of(target.slot) else {
        return;
    };
    if !side.pokemon[recipient_index].moves.into_iter().any(|m| {
        matches!(
            m.id,
            Choices::COUNTER
                | Choices::MIRRORCOAT
                | Choices::METALBURST
                | Choices::COMEUPPANCE
                | Choices::SLEEPTALK
        )
    }) {
        return;
    }
    let entry = Some(ReceivedHit {
        source_slot: actor.slot as u8,
        recipient_index,
        amount,
    });
    let mut received = with_focus(state, &target, |state| {
        state.get_side_immutable(&target.side).damage_dealt.received
    });
    match impact.choice.category {
        MoveCategory::Physical => received.physical = entry,
        MoveCategory::Special => received.special = entry,
        _ => return,
    }
    received.latest = impact.choice.category;
    set_damage_received(state, ins, target, received);
}

fn finish_target_secondaries(
    state: &mut State,
    actor: BattlePosition,
    ins: StateInstructions,
    impacts: &[(BattlePosition, DoublesImpact)],
) -> Vec<StateInstructions> {
    let mut out = vec![ins];
    for (target, hit) in impacts {
        if !hit.deferred_secondaries || hit.choice.secondaries.as_ref().map_or(true, Vec::is_empty)
        {
            continue;
        }
        let mut next = Vec::new();
        for start in out {
            state.apply_instructions(&start.instruction_list);
            let mut effects = with_move_pair(state, actor, *target, |state| {
                doubles_hit_secondaries(state, actor.side, hit)
            });
            for effect in &mut effects {
                wrap_move_pair(state, actor, *target, effect);
            }
            state.reverse_instructions(&start.instruction_list);
            next.extend(join(
                &start.instruction_list,
                start.percentage,
                effects,
                &[],
            ));
        }
        out = next;
    }
    out
}

fn finalize_move_branch(
    state: &mut State,
    actor: BattlePosition,
    choice: &Choice,
    mut ins: StateInstructions,
    impacts: &[(BattlePosition, DoublesImpact)],
) -> Vec<StateInstructions> {
    let bonded_foes: Vec<_> = state
        .live_active_positions()
        .into_iter()
        .filter(|foe| {
            foe.side != actor.side
                && slot_volatiles(state.get_side_immutable(&foe.side), foe.slot).is_some_and(
                    |volatiles| volatiles.contains(&PokemonVolatileStatus::DESTINYBOND),
                )
        })
        .collect();
    state.apply_instructions(&ins.instruction_list);
    let destiny_bond = bonded_foes.iter().any(|foe| state.active_at(foe).is_none());
    if choice.move_id == Choices::TIDYUP && !impacts.is_empty() {
        for target in state.live_active_positions() {
            focused(state, &mut ins, &target, |state, ins| {
                let side = state.get_side_immutable(&target.side);
                if side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SUBSTITUTE)
                {
                    let health_change = -side.substitute_health;
                    push_and_apply(
                        state,
                        ins,
                        Instruction::ChangeSubstituteHealth(ChangeSubsituteHealthInstruction {
                            side_ref: target.side,
                            health_change,
                        }),
                    );
                    push_and_apply(
                        state,
                        ins,
                        Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                            side_ref: target.side,
                            volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                        }),
                    );
                }
            });
        }
    }
    for (target, hit) in impacts {
        if choice.move_id == Choices::FEINT {
            let break_guards =
                target.side != actor.side || !cfg!(any(feature = "gen4", feature = "gen5"));
            focused(state, &mut ins, target, |state, ins| {
                break_doubles_protection(state, target.side, break_guards, ins);
            });
        }
        remember_damage(state, &mut ins, actor, *target, hit);
        if hit.deferred_contact && hit.hp_damage > 0 {
            let (mut effects, ally_cotton_down) = with_move_pair(state, actor, *target, |state| {
                let mut effects = StateInstructions::default();
                let ally_cotton_down =
                    doubles_damaging_hit(state, actor.side, hit, destiny_bond, &mut effects);
                state.reverse_instructions(&effects.instruction_list);
                (effects, ally_cotton_down)
            });
            wrap_move_pair(state, actor, *target, &mut effects);
            state.apply_instructions(&effects.instruction_list);
            ins.instruction_list.extend(effects.instruction_list);
            if ally_cotton_down {
                cotton_down_on_foes(state, target.side, &mut ins);
            }
        }
    }
    if let Some((target, hit)) = impacts
        .iter()
        .find(|(_, hit)| hit.damage > 0 || hit.choice.blocked_by_forme)
    {
        let mut effects = with_move_pair(state, actor, *target, |state| {
            let mut effects = StateInstructions::default();
            doubles_after_hit(state, actor.side, hit, &mut effects);
            state.reverse_instructions(&effects.instruction_list);
            effects
        });
        wrap_move_pair(state, actor, *target, &mut effects);
        state.apply_instructions(&effects.instruction_list);
        ins.instruction_list.extend(effects.instruction_list);
    }

    let mut flung_life_orb = false;
    if choice.move_id == Choices::FLING
        && choice.base_power > 0.0
        && state.active_at(&actor).is_some()
    {
        focused(state, &mut ins, &actor, |state, ins| {
            let item = state
                .get_side_immutable(&actor.side)
                .get_active_immutable()
                .item;
            flung_life_orb = cfg!(feature = "gen4")
                && item == Items::LIFEORB
                && doubles_item_active(state, BattlePosition { slot: 0, ..actor });
            if item != Items::NONE {
                change_held_item(state, actor.side, Items::NONE, ins);
            }
        });
    }

    for recipient in (0..4).map(position) {
        update_doubles_item(state, &recipient, &mut ins);
    }
    focused(state, &mut ins, &actor, |state, ins| {
        if destiny_bond {
            let hp = state
                .get_side_immutable(&actor.side)
                .get_active_immutable()
                .hp;
            damage_doubles_user(state, actor.side, hp, ins);
        }
        finish_doubles_move(state, actor.side, choice, impacts, flung_life_orb, ins);
    });
    for recipient in (0..4).map(position) {
        if state
            .active_at(&recipient)
            .is_some_and(|p| p.item == Items::WHITEHERB)
        {
            focused(state, &mut ins, &recipient, |state, ins| {
                white_herb_after_move(state, recipient.side, ins);
            });
        }
    }
    if !impacts.iter().any(|(target, hit)| {
        hit.choice.flags.drag
            || (hit.damage > 0
                && !hit.hit_sub
                && *target != actor
                && state
                    .active_at(target)
                    .is_some_and(|p| matches!(p.item, Items::EJECTBUTTON | Items::REDCARD)))
    }) {
        state.reverse_instructions(&ins.instruction_list);
        return vec![ins];
    }
    let move_drags: Vec<_> = impacts
        .iter()
        .filter(|(_, hit)| hit.choice.flags.drag)
        .map(|(target, _)| *target)
        .collect();
    let hit_targets: Vec<_> = impacts
        .iter()
        .filter(|(_, hit)| hit.damage > 0 && !hit.hit_sub)
        .map(|(target, _)| *target)
        .collect();
    let sheer_force = !cfg!(feature = "champions")
        && effective_ability_at(state, &actor) == Abilities::SHEERFORCE
        && sheer_force_eligible(choice);
    let item_branches = if sheer_force {
        vec![AfterHitItemBranch {
            instructions: StateInstructions::default(),
            drag: None,
        }]
    } else {
        after_hit_switch_items(state, actor, &hit_targets, &move_drags, choice.flags.pivot)
    };
    let mut results = Vec::new();
    for item in item_branches {
        let mut base = ins.clone();
        base.update_percentage(item.instructions.percentage / 100.0);
        base.instruction_list
            .extend_from_slice(&item.instructions.instruction_list);
        state.apply_instructions(&item.instructions.instruction_list);
        let red_card = item.drag.and_then(|attacker| {
            state
                .live_active_positions()
                .into_iter()
                .find(|holder| holder.side != attacker.side)
                .map(|holder| (holder, attacker))
        });
        match move_drags
            .first()
            .map(|target| (actor, *target))
            .or(red_card)
        {
            Some((dragger, dragged)) => {
                let effects = if dragger.side == dragged.side {
                    let mut effects =
                        with_focus(state, &dragged, |state| doubles_drag(state, dragged));
                    for effect in &mut effects {
                        wrap_actor(dragged, effect);
                    }
                    effects
                } else {
                    let mut effects = with_move_pair(state, dragger, dragged, |state| {
                        doubles_drag(state, dragged)
                    });
                    for effect in &mut effects {
                        wrap_move_pair(state, dragger, dragged, effect);
                    }
                    effects
                };
                results.push((
                    Some(dragged),
                    join(&base.instruction_list, base.percentage, effects, &[]),
                ));
            }
            None => results.push((None, vec![base])),
        }
        state.reverse_instructions(&item.instructions.instruction_list);
    }
    state.reverse_instructions(&ins.instruction_list);
    let positions = state.live_active_positions();
    results
        .into_iter()
        .flat_map(|(dragged, branches)| {
            let branches = retry_trace(state, dragged.as_slice(), branches, None);
            settle_trace(state, &positions, branches, None)
        })
        .collect()
}

fn apply_field_move(
    state: &mut State,
    actor: BattlePosition,
    targets: &[BattlePosition],
    choice: &Choice,
    ins: &mut StateInstructions,
) {
    let actor_ability = effective_ability_at(state, &actor);
    for target in targets {
        let soundproof = *target != actor
            && !ignores_target_ability_with(actor_ability, choice, &Abilities::SOUNDPROOF)
            && effective_ability_at(state, target) == Abilities::SOUNDPROOF;
        focused(state, ins, target, |state, ins| {
            if matches!(choice.move_id, Choices::FLOWERSHIELD | Choices::ROTOTILLER) {
                boost_grass_target(state, choice.move_id, actor.side, target.side, ins);
            } else if matches!(choice.move_id, Choices::GEARUP | Choices::MAGNETICFLUX) {
                apply_custom_hit(state, choice, target.side, ins);
            } else if choice.move_id == Choices::HAZE {
                state.reset_boosts(&target.side, &mut ins.instruction_list);
            } else {
                let side = state.get_side_immutable(&target.side);
                if !soundproof
                    && !is_semi_invulnerable(&side.volatile_statuses)
                    && ![
                        PokemonVolatileStatus::PERISH1,
                        PokemonVolatileStatus::PERISH2,
                        PokemonVolatileStatus::PERISH3,
                        PokemonVolatileStatus::PERISH4,
                    ]
                    .iter()
                    .any(|status| side.volatile_statuses.contains(status))
                {
                    push_and_apply(
                        state,
                        ins,
                        Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                            side_ref: target.side,
                            volatile_status: PokemonVolatileStatus::PERISH4,
                        }),
                    );
                }
            }
        });
    }
}

struct QueueTarget {
    choice: Choice,
    pending: bool,
    newly_switched: bool,
}

impl Default for QueueTarget {
    fn default() -> Self {
        Self {
            choice: Choice::default(),
            pending: false,
            newly_switched: false,
        }
    }
}

fn run_protection(
    state: &mut State,
    actor: BattlePosition,
    choice: &Choice,
    ins: &mut StateInstructions,
    first_action: bool,
) -> Option<Vec<MoveOutcome>> {
    let guard = guard_effect(choice.move_id);
    let shield = protection_volatile(choice.move_id);
    if guard.is_none() && shield.is_none() {
        return None;
    }
    let side = state.get_side_immutable(&actor.side);
    let duplicate = guard.is_some_and(|guard| side.get_side_condition(guard) > 0);
    if !choice.first_move || duplicate || (choice.move_id == Choices::MATBLOCK && !first_action) {
        state.reverse_instructions(&ins.instruction_list);
        return Some(vec![ins.clone().into()]);
    }
    let streak = with_focus(state, &actor, |state| {
        state
            .get_side_immutable(&actor.side)
            .side_conditions
            .protect
    });
    let stalling_guard = matches!(
        guard,
        Some(PokemonSideCondition::WideGuard | PokemonSideCondition::QuickGuard)
    );
    let stalling = shield.is_some() || stalling_guard;
    let chance = if shield.is_some() || (stalling_guard && cfg!(feature = "gen5")) {
        match streak {
            _ if cfg!(feature = "gen4") => 0.5_f32.powi(i32::from(streak.min(3))),
            8.. if cfg!(feature = "gen5") => 0.5_f32.powi(32),
            _ if cfg!(feature = "gen5") => 0.5_f32.powi(i32::from(streak)),
            _ => (1.0_f32 / 3.0).powi(i32::from(streak.min(6))),
        }
    } else {
        1.0
    };
    let mut out = Vec::new();
    if chance < 1.0 {
        let reset = (!cfg!(any(feature = "gen4", feature = "gen5")))
            .then_some(PokemonSideCondition::Protect);
        out.push(roll_failure(state, actor, ins, chance, reset));
    }
    if let Some(guard) = guard {
        set_doubles_side_condition(state, actor.side, guard, 1, ins);
    }
    focused(state, ins, &actor, |state, ins| {
        if let Some(volatile_status) = shield {
            if !state
                .get_side_immutable(&actor.side)
                .volatile_statuses
                .contains(&volatile_status)
            {
                push_and_apply(
                    state,
                    ins,
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: actor.side,
                        volatile_status,
                    }),
                );
            }
        }
    });
    state.reverse_instructions(&ins.instruction_list);
    out.push(MoveOutcome {
        ins: ins.clone(),
        effect: stalling.then_some(MoveEffect::Stall),
    });
    Some(out)
}

fn roll_failure(
    state: &mut State,
    actor: BattlePosition,
    ins: &mut StateInstructions,
    chance: f32,
    reset: Option<PokemonSideCondition>,
) -> MoveOutcome {
    let mut failed = ins.clone();
    if let Some(condition) = reset {
        focused(state, &mut failed, &actor, |state, failed| {
            set_doubles_side_condition(state, actor.side, condition, 0, failed);
        });
        for instruction in failed.instruction_list[ins.instruction_list.len()..]
            .iter()
            .rev()
        {
            state.reverse_one_instruction(instruction);
        }
    }
    failed.update_percentage(1.0 - chance);
    ins.update_percentage(chance);
    failed.into()
}

fn run_ally_switch(
    state: &mut State,
    actor: BattlePosition,
    mut ins: StateInstructions,
    first_action: bool,
) -> Vec<MoveOutcome> {
    let partner = BattlePosition {
        slot: 1 - actor.slot,
        ..actor
    };
    let success = state.active_at(&partner).is_some()
        && !is_commanding(state, &partner)
        && !is_commanded(state, &actor);
    let mut outcomes = Vec::new();
    if cfg!(any(feature = "gen9", feature = "champions")) {
        let streak = if first_action {
            0
        } else {
            with_focus(state, &actor, |state| {
                state
                    .get_side_immutable(&actor.side)
                    .volatile_status_durations
                    .ally_switch_streak
                    .abs()
            })
        };
        let condition = PokemonSideCondition::AllySwitchStreak;
        if streak > 0 {
            let chance = 1.0 / 3.0_f32.powi(i32::from(streak));
            outcomes.push(roll_failure(
                state,
                actor,
                &mut ins,
                chance,
                Some(condition),
            ));
        }
        focused(state, &mut ins, &actor, |state, ins| {
            set_doubles_side_condition(state, actor.side, condition, -(streak + 1).min(6), ins);
        });
    }
    state.reverse_instructions(&ins.instruction_list);
    outcomes.push(MoveOutcome {
        ins,
        effect: success.then_some(MoveEffect::AllySwitch),
    });
    outcomes
}

fn psychic_terrain_blocks_target(
    state: &mut State,
    actor: BattlePosition,
    target: BattlePosition,
    choice: &Choice,
) -> bool {
    actor.side != target.side
        && choice.priority > 0
        && state.terrain_is_active(&Terrain::PSYCHICTERRAIN)
        && with_focus(state, &target, |state| {
            let volatiles = &state.get_side_immutable(&target.side).volatile_statuses;
            !is_semi_invulnerable(volatiles)
                && !volatiles.contains(&PokemonVolatileStatus::SKYDROP)
                && doubles_active_is_grounded(state, &target.side)
        })
}

fn magic_bounce_reflectors(
    state: &mut State,
    actor: BattlePosition,
    choice: &Choice,
    targets: &MoveTargets,
    field_or_side: bool,
) -> Vec<BattlePosition> {
    use MoveTargetCategory::FoeSide;

    let mut reflectors = Vec::new();
    let first_foe = state.get_side_immutable(&actor.side.get_other_side());
    let first_foe_blocks = targets.category == FoeSide
        && !cfg!(feature = "gen5")
        && first_foe.get_active_immutable().hp > 0
        && is_semi_invulnerable_for_bounce(&first_foe.volatile_statuses);
    if choice.flags.reflectable
        && !choice.has_bounced
        && !first_foe_blocks
        && (!field_or_side || targets.category == FoeSide)
    {
        for &target in &targets.apparent {
            if actor == target || !eligible_recipient(state, target) {
                continue;
            }
            let psychic_blocked =
                !field_or_side && psychic_terrain_blocks_target(state, actor, target, choice);
            let reflected = with_move_pair(state, actor, target, |state| {
                doubles_magic_bounce_active(
                    state,
                    actor.side,
                    choice,
                    targets.category,
                    actor.side == target.side,
                    psychic_blocked,
                )
            });
            if reflected {
                reflectors.push(target);
            }
        }
        reflectors.sort_by_key(|target| {
            std::cmp::Reverse(with_focus(state, target, |state| {
                focused_action_speed(state, &target.side)
            }))
        });
        if field_or_side {
            reflectors.truncate(1);
        }
    }
    reflectors
}

fn run_target_set(
    state: &mut State,
    actor: BattlePosition,
    mut choice: Choice,
    targets: MoveTargets,
    mut ins: StateInstructions,
    base_pp: Option<(PokemonMoveIndex, i8)>,
    branch_on_damage: bool,
    forced: bool,
    external: bool,
    first_action: bool,
    queued: &impl Fn(&State, BattlePosition) -> QueueTarget,
) -> Vec<MoveOutcome> {
    use MoveTargetCategory::*;

    let Some(user) = state.active_at(&actor) else {
        return vec![ins.into()];
    };
    let user_ability_before_hooks = user.ability;
    state.apply_instructions(&ins.instruction_list);
    if state.active_at(&actor).is_none() {
        state.reverse_instructions(&ins.instruction_list);
        return vec![ins.into()];
    }

    let pressure = pressure_cost(state, actor, &choice, &targets);
    let explosive = matches!(
        choice.move_id,
        Choices::EXPLOSION | Choices::SELFDESTRUCT | Choices::MISTYEXPLOSION | Choices::MINDBLOWN
    );
    let damp = explosive && any_active_has_damp(state, &actor, &choice);
    let mut charging = false;
    focused(state, &mut ins, &actor, |state, ins| {
        if let Some((index, base)) = base_pp {
            spend_doubles_pp(state, actor.side, index, base + pressure, ins);
        }
        if !STANCE_CHANGE_BEFORE_STATUS {
            apply_stance_change(state, &choice, &actor.side, ins);
        }
        charging = !damp && charge_doubles_move(state, &mut choice, actor.side, ins);
        let early_self_ko = explosive
            && !damp
            && !charging
            && (!cfg!(feature = "gen4") || !targets.apparent.is_empty());
        if early_self_ko {
            let user = state.get_side_immutable(&actor.side).get_active_immutable();
            let amount = if choice.move_id == Choices::MINDBLOWN {
                (user.maxhp + 1) / 2
            } else {
                user.hp
            };
            damage_doubles_user(state, actor.side, amount, ins);
        }
    });
    let blocked_call = choice.sleep_talk_move
        && with_focus(state, &actor, |state| {
            state
                .get_side_immutable(&actor.side)
                .move_blocked_by_volatile(&choice)
        });
    let fling_without_target = choice.move_id == Choices::FLING && targets.apparent.is_empty();
    if damp
        || charging
        || blocked_call
        || fling_without_target
        || choice.move_id == Choices::SLEEPTALK
    {
        state.reverse_instructions(&ins.instruction_list);
        return vec![ins.into()];
    }

    if let Some(result) = run_protection(state, actor, &choice, &mut ins, first_action) {
        return result;
    }
    if choice.move_id == Choices::ALLYSWITCH {
        return run_ally_switch(state, actor, ins, first_action);
    }

    if matches!(
        choice.move_id,
        Choices::FLOWERSHIELD | Choices::ROTOTILLER | Choices::GEARUP | Choices::MAGNETICFLUX
    ) || (targets.category == All
        && matches!(choice.move_id, Choices::HAZE | Choices::PERISHSONG))
    {
        apply_field_move(state, actor, &targets.apparent, &choice, &mut ins);
        state.reverse_instructions(&ins.instruction_list);
        return vec![ins.into()];
    }
    if targets.category == AllyTeam
        && matches!(choice.move_id, Choices::HEALBELL | Choices::AROMATHERAPY)
    {
        cure_team_doubles(state, actor, choice.move_id, &mut ins);
        state.reverse_instructions(&ins.instruction_list);
        return vec![ins.into()];
    }
    let field_or_side = matches!(targets.category, All | AllySide | FoeSide | AllyTeam);
    let auxiliary = || {
        if targets.category == FoeSide {
            return foe_position(actor, 0);
        }
        IntoIterator::into_iter([actor.slot, 1 - actor.slot])
            .map(|slot| foe_position(actor, slot))
            .find(|target| eligible_recipient(state, *target))
            .unwrap_or(foe_position(actor, 0))
    };
    let auxiliary = auxiliary();
    let reflectors = magic_bounce_reflectors(state, actor, &choice, &targets, field_or_side);
    let recipients = if field_or_side && reflectors.is_empty() {
        std::slice::from_ref(&actor)
    } else if field_or_side {
        &[]
    } else {
        targets.apparent.as_slice()
    };
    if !field_or_side
        && reflectors.is_empty()
        && recipients
            .iter()
            .all(|target| state.active_at(target).is_none() || is_commanding(state, target))
    {
        focused(state, &mut ins, &actor, |state, ins| {
            end_interrupted_rampage(state, actor.side, ins)
        });
    }
    state.reverse_instructions(&ins.instruction_list);
    let mut starts = vec![MoveBranch {
        ins,
        impacts: Vec::new(),
    }];
    for &reflector in &reflectors {
        starts = starts
            .into_iter()
            .flat_map(|branch| {
                execute_ready_move(
                    state,
                    reflector,
                    reflected_move(&choice),
                    target_slot(reflector, actor),
                    None,
                    None,
                    branch_on_damage,
                    true,
                    false,
                    false,
                    branch.ins,
                    queued,
                )
                .into_iter()
                .map(|outcome| MoveBranch {
                    ins: outcome.ins,
                    impacts: Vec::new(),
                })
            })
            .collect();
    }
    let smart = is_smart_target(&choice, &targets);
    choice.spread_hit = targets.apparent.len() > 1 && !smart;
    let hit_recipients = |state: &mut State,
                          mut branches: Vec<MoveBranch>,
                          recipients: &[BattlePosition],
                          choice: &Choice,
                          single_hit: bool| {
        for &target in recipients {
            if reflectors.contains(&target) {
                continue;
            }
            let pair_target = if actor == target { auxiliary } else { target };
            let mut next = Vec::new();
            for branch in branches {
                state.apply_instructions(&branch.ins.instruction_list);
                let aimed_at_pokemon = !field_or_side && actor != target;
                if aimed_at_pokemon
                    && (state.active_at(&target).is_none()
                        || is_commanding(state, &target)
                        || (actor.side == target.side
                            && choice.move_id != Choices::POLLENPUFF
                            && telepathy_blocks_ally_move(state, &actor, &target, choice)))
                {
                    state.reverse_instructions(&branch.ins.instruction_list);
                    next.push(branch);
                    continue;
                }

                let QueueTarget {
                    choice: target_choice,
                    pending,
                    newly_switched,
                } = queued(state, target);
                let mut hit_choice = choice.clone();
                if is_commanded(state, &target) {
                    hit_choice.flags.drag = false;
                }
                hit_choice.ally_target = pair_target.side == actor.side;
                hit_choice.allow_late_flinch =
                    hit_choice.ally_target && doubles_may_move_again(state);
                hit_choice.first_move = if aimed_at_pokemon {
                    pending
                        || (newly_switched
                            && matches!(
                                choice.move_id,
                                Choices::FISHIOUSREND | Choices::BOLTBEAK | Choices::HELPINGHAND
                            ))
                } else {
                    choice.first_move
                };
                if forced && hit_choice.move_id == Choices::PURSUIT {
                    hit_choice.accuracy = f32::INFINITY;
                }
                if aimed_at_pokemon {
                    if hit_choice.target == MoveTarget::User {
                        retarget_ally_effects(&mut hit_choice);
                    }
                    hit_choice.target = MoveTarget::Opponent;
                }
                let heals_replacement = matches!(
                    hit_choice.move_id,
                    Choices::HEALINGWISH | Choices::LUNARDANCE
                );
                if (heals_replacement && !state.get_side_immutable(&actor.side).has_alive_reserve())
                    || (hit_choice.move_id == Choices::UPPERHAND
                        && (!pending
                            || !matches!(
                                target_choice.category,
                                MoveCategory::Physical | MoveCategory::Special
                            )
                            || target_choice.priority <= 0))
                {
                    state.reverse_instructions(&branch.ins.instruction_list);
                    next.push(branch);
                    continue;
                }
                let psychic_blocked = aimed_at_pokemon
                    && psychic_terrain_blocks_target(state, actor, target, &hit_choice);
                let swaps_trace = choice.move_id == Choices::SKILLSWAP
                    && [actor, target].iter().any(|position| {
                        state
                            .active_at(position)
                            .is_some_and(|p| p.ability == Abilities::TRACE)
                    });
                let mut results = with_move_pair(state, actor, pair_target, |state| {
                    if hit_choice.move_id == Choices::CURSE {
                        if !aimed_at_pokemon {
                            hit_choice.target = MoveTarget::User;
                        }
                        prepare_curse(state, actor.side, &mut hit_choice);
                    }
                    generate_doubles_hit(
                        state,
                        hit_choice,
                        actor.side,
                        DoublesRecipient {
                            choice: &target_choice,
                            allied: target.side == actor.side,
                            targeted: aimed_at_pokemon,
                            target_category: targets.category,
                            psychic_blocked,
                            fixed_damage: targets.fixed_damage,
                            branch_on_damage,
                            user_ability_before_hooks,
                            single_hit,
                        },
                    )
                });
                for result in &mut results {
                    wrap_move_pair(state, actor, pair_target, &mut result.ins);
                }
                state.reverse_instructions(&branch.ins.instruction_list);
                let mut results = results.into_iter().peekable();
                let mut branch = Some(branch);
                while let Some(result) = results.next() {
                    let starts_trace = swaps_trace
                        && result.ins.instruction_list.iter().any(|instruction| {
                            matches!(instruction, Instruction::ChangeAbility(_))
                        });
                    let mut next_branch = if results.peek().is_none() {
                        branch.take().unwrap()
                    } else {
                        branch.as_ref().unwrap().clone()
                    };
                    next_branch
                        .ins
                        .update_percentage(result.ins.percentage / 100.0);
                    let traps = result.ins.instruction_list.iter().any(|instruction| {
                        matches!(
                            instruction,
                            Instruction::ApplyVolatileStatus(effect)
                                if effect.volatile_status
                                    == PokemonVolatileStatus::PARTIALLYTRAPPED
                        )
                    });
                    next_branch
                        .ins
                        .instruction_list
                        .extend(result.ins.instruction_list);
                    if result.ally_cotton_down_triggers > 0 {
                        state.apply_instructions(&next_branch.ins.instruction_list);
                        for _ in 0..result.ally_cotton_down_triggers {
                            cotton_down_on_foes(state, target.side, &mut next_branch.ins);
                        }
                        state.reverse_instructions(&next_branch.ins.instruction_list);
                    }
                    if !starts_trace
                        && aimed_at_pokemon
                        && (target.side == actor.side || choice.move_id == Choices::TRANSFORM)
                    {
                        run_ally_ability_start_hooks(
                            state,
                            &actor,
                            &target,
                            choice.move_id,
                            &mut next_branch.ins,
                        );
                    }
                    if traps {
                        state.apply_instructions(&next_branch.ins.instruction_list);
                        place_trap_source(state, actor, target, &mut next_branch.ins);
                        state.reverse_instructions(&next_branch.ins.instruction_list);
                    }
                    if let Some(impact) = result.impact {
                        if heals_replacement
                            || matches!(choice.move_id, Choices::FUTURESIGHT | Choices::DOOMDESIRE)
                        {
                            state.apply_instructions(&next_branch.ins.instruction_list);
                            place_position_effect(
                                state,
                                actor,
                                target,
                                choice.move_id,
                                &mut next_branch.ins,
                            );
                            state.reverse_instructions(&next_branch.ins.instruction_list);
                        }
                        next_branch.impacts.push((pair_target, impact));
                    }
                    if starts_trace {
                        let ins = std::mem::take(&mut next_branch.ins);
                        next.extend(
                            start_skill_swap_trace(state, actor, target, ins)
                                .into_iter()
                                .map(|ins| MoveBranch {
                                    ins,
                                    ..next_branch.clone()
                                }),
                        );
                    } else {
                        next.push(next_branch);
                    }
                }
            }
            branches = next;
        }
        branches
    };
    let retry_start = smart.then(|| starts[0].clone());
    let mut branches = hit_recipients(state, starts, recipients, &choice, smart);
    if let Some(start) = retry_start {
        let mut survivors: Vec<(BattlePosition, f32)> = Vec::new();
        branches.retain(|branch| {
            let [(target, _)] = &branch.impacts[..] else {
                return true;
            };
            match survivors
                .iter_mut()
                .find(|(survivor, _)| survivor == target)
            {
                Some((_, percentage)) => *percentage += branch.ins.percentage,
                None => survivors.push((*target, branch.ins.percentage)),
            }
            false
        });
        let mut sure_hit = choice.clone();
        sure_hit.accuracy = f32::INFINITY;
        for (target, percentage) in survivors {
            let mut start = start.clone();
            start.ins.percentage = percentage;
            branches.extend(hit_recipients(
                state,
                vec![start],
                &[target],
                &sure_hit,
                false,
            ));
        }
    }
    let mut out = Vec::new();
    for branch in branches {
        let round = (choice.move_id == Choices::ROUND).then_some(MoveEffect::Round);
        let effect = round.or_else(|| {
            branch.impacts.first().and_then(|(target, impact)| {
                Some(match choice.move_id {
                    Choices::AFTERYOU => MoveEffect::AfterYou(*target),
                    Choices::QUASH => MoveEffect::Quash(*target),
                    Choices::ENCORE
                        if cfg!(feature = "champions")
                            && branch.ins.instruction_list.iter().any(|instruction| {
                                matches!(
                                    instruction,
                                    Instruction::ApplyVolatileStatus(effect)
                                        if effect.volatile_status
                                            == PokemonVolatileStatus::ENCORE
                                )
                            }) =>
                    {
                        MoveEffect::Encore(if impact.choice.target == MoveTarget::User {
                            actor
                        } else {
                            *target
                        })
                    }
                    Choices::INSTRUCT => MoveEffect::Instruct(*target),
                    Choices::FINALGAMBIT => MoveEffect::FaintsFirst(actor),
                    _ if !external
                        && is_dance_move(choice.move_id)
                        && (choice.category != MoveCategory::Status
                            || branch.ins.instruction_list.iter().any(|instruction| {
                                matches!(
                                    instruction,
                                    Instruction::Boost(_)
                                        | Instruction::Heal(_)
                                        | Instruction::ApplyVolatileStatus(_)
                                )
                            })) =>
                    {
                        MoveEffect::Dance(
                            choice.move_id,
                            if targets.category == SelfTarget {
                                actor
                            } else {
                                *target
                            },
                        )
                    }
                    _ => return None,
                })
            })
        });
        for instructions in finish_target_secondaries(state, actor, branch.ins, &branch.impacts) {
            for mut ins in
                finalize_move_branch(state, actor, &choice, instructions, &branch.impacts)
            {
                if choice.move_id.is_rampage() {
                    state.apply_instructions(&ins.instruction_list);
                    focused(state, &mut ins, &actor, |state, ins| {
                        finish_rampage_after_move(state, actor.side, ins);
                    });
                    state.reverse_instructions(&ins.instruction_list);
                }
                out.push(MoveOutcome {
                    ins,
                    effect: effect.clone(),
                });
            }
        }
    }
    out
}

fn retarget_ally_effects(choice: &mut Choice) {
    if let Some(heal) = &mut choice.heal {
        heal.target = MoveTarget::Opponent;
    }
    if let Some(boost) = &mut choice.boost {
        boost.target = MoveTarget::Opponent;
    }
    if let Some(volatile) = &mut choice.volatile_status {
        volatile.target = MoveTarget::Opponent;
    }
    if let Some(status) = &mut choice.status {
        status.target = MoveTarget::Opponent;
    }
}

fn execute_move(
    state: &mut State,
    actor: BattlePosition,
    mut choice: Choice,
    selected: SlotTarget,
    original_target: Option<(SideReference, PokemonIndex)>,
    forced_target: Option<usize>,
    branch_on_damage: bool,
    external: bool,
    track_last_target: bool,
    queued: impl Fn(&State, BattlePosition) -> QueueTarget,
) -> Vec<MoveOutcome> {
    let first_action = with_focus(state, &actor, |state| {
        !matches!(
            state.get_side_immutable(&actor.side).last_used_move,
            LastUsedMove::Move(_)
        )
    });
    let mut attempt = with_focus(state, &actor, |state| {
        prepare_doubles_move(state, &mut choice, actor.side, external)
    });
    let (selected, original_target) = if attempt.encored {
        (SlotTarget::None, None)
    } else {
        (selected, original_target)
    };
    for stopped in &mut attempt.stopped {
        wrap_actor(actor, stopped);
    }
    let mut outcomes = attempt
        .stopped
        .into_iter()
        .map(MoveOutcome::from)
        .collect::<Vec<_>>();
    for mut ready in attempt.ready {
        wrap_actor(actor, &mut ready);
        outcomes.extend(execute_ready_move(
            state,
            actor,
            choice.clone(),
            selected,
            original_target,
            forced_target,
            branch_on_damage,
            external,
            track_last_target,
            first_action,
            ready,
            &queued,
        ));
    }
    for outcome in &mut outcomes {
        resolve_foe_boosts(state, &mut outcome.ins, 0);
    }
    outcomes
}

fn execute_ready_move(
    state: &mut State,
    actor: BattlePosition,
    choice: Choice,
    selected: SlotTarget,
    original_target: Option<(SideReference, PokemonIndex)>,
    forced_target: Option<usize>,
    branch_on_damage: bool,
    external: bool,
    track_last_target: bool,
    first_action: bool,
    mut ready: StateInstructions,
    queued: &impl Fn(&State, BattlePosition) -> QueueTarget,
) -> Vec<MoveOutcome> {
    state.apply_instructions(&ready.instruction_list);
    let locked = with_focus(state, &actor, |state| {
        doubles_move_is_locked(state, actor.side, &choice)
    });
    let Some(user) = state.active_at(&actor) else {
        state.reverse_instructions(&ready.instruction_list);
        return vec![MoveOutcome::from(ready)];
    };
    let struggle = choice.move_id == Choices::STRUGGLE;
    let sleeping = user.status == PokemonStatus::SLEEP;
    let base_pp = if struggle || locked || external {
        None
    } else {
        Some((choice.move_index, 1))
    };
    let called_by_sleep_talk = choice.move_id == Choices::SLEEPTALK && sleeping;
    let prankster_boosted = choice.prankster_boosted;
    let choices = if called_by_sleep_talk {
        let mut called = user.get_sleep_talk_choices();
        called.retain(|choice| {
            !choice.flags.charge
                && !matches!(
                    choice.move_id,
                    Choices::ASSIST
                        | Choices::COPYCAT
                        | Choices::MEFIRST
                        | Choices::METRONOME
                        | Choices::MIMIC
                        | Choices::MIRRORMOVE
                        | Choices::NATUREPOWER
                        | Choices::SKETCH
                        | Choices::UPROAR
                )
        });
        if called.is_empty() {
            vec![choice]
        } else {
            called
        }
    } else {
        vec![choice]
    };
    if !struggle && !external && track_last_target {
        focused(state, &mut ready, &actor, |state, ins| {
            let previous_target = state
                .get_side_immutable(&actor.side)
                .volatile_status_durations
                .last_move_target;
            if selected != previous_target {
                push_and_apply(
                    state,
                    ins,
                    Instruction::SetSavedMoveTarget(SetSavedMoveTargetInstruction {
                        side_ref: actor.side,
                        last_used: true,
                        new_target: selected.code(),
                        previous_target: previous_target.code(),
                    }),
                );
            }
        });
    }
    let move_chance = 1.0 / choices.len() as f32;
    let mut executions = Vec::new();
    let mut outcomes = Vec::new();
    for mut choice in choices {
        if external && !locked && choice.move_id.is_rampage() {
            choice.volatile_status = None;
        }
        if called_by_sleep_talk && choice.move_id != Choices::SLEEPTALK {
            choice.sleep_talk_move = true;
            choice.prankster_boosted = prankster_boosted;
        }
        let selected = if bypasses_redirection(state, actor, &choice) {
            original_target
                .and_then(|(side, occupant)| {
                    state.live_active_positions().into_iter().find(|pos| {
                        pos.side == side
                            && state.get_side_immutable(&side).active_index_of(pos.slot)
                                == Some(occupant)
                    })
                })
                .map_or(selected, |target| target_slot(actor, target))
        } else {
            selected
        };
        let mut targets = resolve_move_targets(state, actor, &choice, selected, forced_target);
        if choice.move_id == Choices::SLEEPTALK {
            targets.clear();
            targets.push(MoveTargets {
                category: MoveTargetCategory::SelfTarget,
                apparent: Vec::new(),
                fixed_damage: None,
            });
        }
        if targets.is_empty() {
            let mut stopped = ready.clone();
            stopped.update_percentage(move_chance);
            outcomes.push(MoveOutcome::from(stopped));
            continue;
        }
        let category = targets[0].category;
        let fixed_damage = targets[0].fixed_damage;
        let redirected =
            if forced_target.is_none() && chosen_position(actor, selected) != Some(actor) {
                redirectors(state, actor, &choice, category)
            } else {
                Vec::new()
            };
        if redirected.is_empty() {
            let chance = move_chance / targets.len() as f32;
            for mut targets in targets {
                smart_targets(state, actor, &choice, &mut targets);
                executions.push((choice.clone(), targets, chance));
            }
        } else {
            let chance = move_chance / redirected.len() as f32;
            for position in redirected {
                let mut targets = MoveTargets {
                    apparent: vec![position],
                    category,
                    fixed_damage,
                };
                if slot_volatiles(state.get_side_immutable(&position.side), position.slot)
                    .is_some_and(|volatiles| volatiles.contains(&PokemonVolatileStatus::SPOTLIGHT))
                {
                    smart_targets(state, actor, &choice, &mut targets);
                }
                executions.push((choice.clone(), targets, chance));
            }
        }
    }
    state.reverse_instructions(&ready.instruction_list);
    for (choice, targets, chance) in executions {
        let mut start = ready.clone();
        start.update_percentage(chance);
        outcomes.extend(run_target_set(
            state,
            actor,
            choice,
            targets,
            start,
            base_pp,
            branch_on_damage,
            forced_target.is_some(),
            external,
            first_action,
            queued,
        ));
    }
    outcomes
}

pub(super) fn execute_ally_move(
    state: &mut State,
    attacker: BattlePosition,
    ally: BattlePosition,
    choice: &Choice,
    branch_on_damage: bool,
) -> Vec<StateInstructions> {
    execute_move(
        state,
        attacker,
        choice.clone(),
        SlotTarget::Own(ally.slot),
        None,
        None,
        branch_on_damage,
        false,
        false,
        |_, _| QueueTarget {
            pending: choice.first_move,
            ..QueueTarget::default()
        },
    )
    .into_iter()
    .map(|outcome| outcome.ins)
    .collect()
}

fn stop_after_move(turn: &Turn, state: &mut State, branch: &mut Branch) -> bool {
    state.apply_instructions(&branch.ins.instruction_list);
    if state.battle_is_over() != 0.0 {
        state.reverse_instructions(&branch.ins.instruction_list);
        return true;
    }
    let pivoting = force_switch_pending(state);
    if pivoting {
        for (index, actor) in turn.actors.iter().enumerate() {
            let position = branch.actor_position(index);
            let actor = match actor {
                Some(actor)
                    if branch.pending & bit(index) != 0
                        && !is_switch(actor)
                        && acts(state, &position, actor) =>
                {
                    actor
                }
                _ => continue,
            };
            let choice = branch.choice_for(state, index, actor);
            let target = branch.target_for(index, actor);
            let saved = if choice.move_id != Choices::NONE {
                choice.move_id
            } else if with_focus(state, &position, |state| {
                state
                    .get_side_immutable(&position.side)
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::MUSTRECHARGE)
            }) {
                Choices::RECHARGE
            } else {
                continue;
            };
            set_saved_action(state, &mut branch.ins, &position, saved, target);
            if is_doubles_state(state) && branch.quashed & bit(index) != 0 {
                focused(state, &mut branch.ins, &position, |state, ins| {
                    push_and_apply(
                        state,
                        ins,
                        Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                            side_ref: position.side,
                            volatile_status: PokemonVolatileStatus::SAVEDQUASH,
                        }),
                    );
                });
            }
        }
    }
    state.reverse_instructions(&branch.ins.instruction_list);
    pivoting
}

fn queued_target(
    turn: &Turn,
    branch: &Branch,
    state: &State,
    target: BattlePosition,
) -> QueueTarget {
    let index = branch.actor_at(target);
    let mut context = QueueTarget::default();
    if let Some(actor) = &turn.actors[index] {
        context.newly_switched = is_switch(actor) || !acts(state, &target, actor);
        if !context.newly_switched || is_switch(actor) {
            context.choice = branch.choice_for(state, index, actor);
            context.choice.flags.drag = false;
            context.choice.priority = branch.keys[index].priority;
            context.choice.prankster_boosted = branch.prankster_boosted & bit(index) != 0;
        }
        context.pending = !context.newly_switched && branch.pending & bit(index) != 0;
    }
    context
}

fn swap_occupants(state: &mut State, branch: &mut Branch, side: SideReference) {
    let affected = actor_index(&BattlePosition { side, slot: 0 });
    let slots = state.get_side_immutable(&side);
    let other = slots
        .slot_b
        .as_ref()
        .expect("Ally Switch requires two active slots");
    let wishes = [slots.wish, other.wish];
    let future_sights = [slots.future_sight, other.future_sight];
    push_and_apply(state, &mut branch.ins, Instruction::SwapSlots(side));
    branch.swapped ^= bit(affected) | bit(affected + 1);

    for slot in 0..2 {
        focused(
            state,
            &mut branch.ins,
            &BattlePosition { side, slot },
            |state, ins| {
                let (turns, amount) = wishes[slot];
                let (old_turns, old_amount) = wishes[1 - slot];
                if (turns, amount) != (old_turns, old_amount) {
                    for _ in 0..old_turns {
                        push_and_apply(
                            state,
                            ins,
                            Instruction::DecrementWish(DecrementWishInstruction { side_ref: side }),
                        );
                    }
                    push_and_apply(
                        state,
                        ins,
                        Instruction::ChangeWish(ChangeWishInstruction {
                            side_ref: side,
                            wish_amount_change: amount - old_amount,
                        }),
                    );
                    for _ in turns..2 {
                        push_and_apply(
                            state,
                            ins,
                            Instruction::DecrementWish(DecrementWishInstruction { side_ref: side }),
                        );
                    }
                }
                let (turns, source) = future_sights[slot];
                let (old_turns, old_source) = future_sights[1 - slot];
                if (turns, source) != (old_turns, old_source) {
                    for _ in 0..old_turns {
                        push_and_apply(
                            state,
                            ins,
                            Instruction::DecrementFutureSight(DecrementFutureSightInstruction {
                                side_ref: side,
                            }),
                        );
                    }
                    push_and_apply(
                        state,
                        ins,
                        Instruction::SetFutureSight(SetFutureSightInstruction {
                            side_ref: side,
                            pokemon_index: source,
                            previous_pokemon_index: old_source,
                        }),
                    );
                    for _ in turns..3 {
                        push_and_apply(
                            state,
                            ins,
                            Instruction::DecrementFutureSight(DecrementFutureSightInstruction {
                                side_ref: side,
                            }),
                        );
                    }
                }
            },
        );
    }
}

fn can_instruct(choice: &Choice) -> bool {
    use Choices::*;
    !choice.flags.charge
        && !choice.flags.recharge
        && !matches!(
            choice.move_id,
            NONE | ASSIST
                | BEAKBLAST
                | BELCH
                | BIDE
                | BLAZINGTORQUE
                | CELEBRATE
                | CHATTER
                | COMBATTORQUE
                | COPYCAT
                | DYNAMAXCANNON
                | FOCUSPUNCH
                | HOLDHANDS
                | ICEBALL
                | INSTRUCT
                | KINGSSHIELD
                | MAGICALTORQUE
                | MEFIRST
                | METEORASSAULT
                | METRONOME
                | MIMIC
                | MIRRORMOVE
                | NATUREPOWER
                | NOXIOUSTORQUE
                | OBSTRUCT
                | OUTRAGE
                | PETALDANCE
                | ROLLOUT
                | SHELLTRAP
                | SKETCH
                | SLEEPTALK
                | STRUGGLE
                | THRASH
                | TRANSFORM
                | UPROAR
                | WICKEDTORQUE
        )
}

fn instructed_choice(state: &mut State, target: BattlePosition) -> Option<(Choice, SlotTarget)> {
    with_focus(state, &target, |state| {
        let side = state.get_side_immutable(&target.side);
        let LastUsedMove::Move(index) = side.last_used_move else {
            return None;
        };
        let active = side.get_active_immutable();
        let last = &active.moves[&index];
        if last.pp <= 0
            || active.copied_move_is_unused(&index)
            || side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::MUSTRECHARGE)
            || !can_instruct(&last.choice)
        {
            return None;
        }
        let mut choice = last.choice.clone();
        choice.move_index = index;
        Some((choice, side.volatile_status_durations.last_move_target))
    })
}

fn execute_immediate(
    turn: &Turn,
    state: &mut State,
    branch: Branch,
    actor: BattlePosition,
    mut choice: Choice,
    selected: SlotTarget,
    external: bool,
) -> Vec<Branch> {
    state.apply_instructions(&branch.ins.instruction_list);
    if state.active_at(&actor).is_none() || is_commanding(state, &actor) {
        state.reverse_instructions(&branch.ins.instruction_list);
        return vec![branch];
    }
    choice.first_move = branch.pending != 0;
    with_focus(state, &actor, |state| {
        modify_choice_priority(state, &actor.side, &mut choice)
    });
    let results = execute_move(
        state,
        actor,
        choice,
        selected,
        None,
        None,
        turn.branch_on_damage,
        external,
        turn.track_last_target,
        |state, target| queued_target(turn, &branch, state, target),
    );
    state.reverse_instructions(&branch.ins.instruction_list);
    extend_move_outcomes(turn, state, branch, actor, results)
}

fn apply_move_effect(
    turn: &Turn,
    state: &mut State,
    mut branch: Branch,
    actor: BattlePosition,
    effect: MoveEffect,
) -> Vec<Branch> {
    let mut followups: Vec<(BattlePosition, Choice, SlotTarget, bool)> = Vec::new();
    state.apply_instructions(&branch.ins.instruction_list);
    match effect {
        MoveEffect::Stall => branch.refreshed_stall |= bit(branch.actor_at(actor)),
        MoveEffect::FaintsFirst(position) => branch.faints_first = Some(position),
        MoveEffect::AllySwitch => swap_occupants(state, &mut branch, actor.side),
        MoveEffect::AfterYou(target) | MoveEffect::Quash(target) => {
            let index = branch.actor_at(target);
            let queued = queued_target(turn, &branch, state, target);
            if queued.pending && queued.choice.move_id != Choices::NONE {
                if matches!(effect, MoveEffect::AfterYou(_)) {
                    branch.immediate |= bit(index);
                    branch.quashed &= !bit(index);
                } else {
                    branch.quashed |= bit(index);
                    branch.quash_count += 1;
                    branch.quash_order[index] = branch.quash_count;
                }
            }
        }
        MoveEffect::Encore(target) => {
            let index = branch.actor_at(target);
            let queued = queued_target(turn, &branch, state, target);
            if queued.pending
                && queued.choice.move_id != Choices::NONE
                && slot_volatiles(state.get_side_immutable(&target.side), target.slot)
                    .is_some_and(|volatiles| volatiles.contains(&PokemonVolatileStatus::ENCORE))
            {
                if let LastUsedMove::Move(move_index) = with_focus(state, &target, |state| {
                    state.get_side_immutable(&target.side).last_used_move
                }) {
                    if let Some(actor) = &turn.actors[index] {
                        let encored_id = state.get_side_immutable(&target.side).pokemon
                            [actor.occupant]
                            .moves[&move_index]
                            .id;
                        if queued.choice.move_id != encored_id {
                            branch.encored_move[index] = Some(move_index);
                            branch.immediate &= !bit(index);
                            branch.round &= !bit(index);
                            branch.quashed &= !bit(index);
                            branch.fractional_advanced &= !bit(index);
                            let choice = branch.choice_for(state, index, actor);
                            let (action_key, prankster) = key(state, target, &choice);
                            branch.keys[index] = action_key;
                            if prankster {
                                branch.prankster_boosted |= bit(index);
                            } else {
                                branch.prankster_boosted &= !bit(index);
                            }
                        }
                    }
                }
            }
        }
        MoveEffect::Round => {
            for target in state.live_active_positions() {
                let queued = queued_target(turn, &branch, state, target);
                if queued.pending && queued.choice.move_id == Choices::ROUND {
                    let index = branch.actor_at(target);
                    branch.immediate |= bit(index);
                    branch.round |= bit(index);
                }
            }
        }
        MoveEffect::Instruct(target) => {
            if let Some((choice, previous_target)) = instructed_choice(state, target) {
                followups.push((target, choice, previous_target, false));
            }
        }
        MoveEffect::Dance(move_id, target) => {
            let choice = &MOVES[&move_id];
            for dancer in collect_dancer_activations(state, &actor, &target, choice) {
                followups.push((
                    dancer.dancer,
                    choice.clone(),
                    target_slot(dancer.dancer, dancer.target),
                    true,
                ));
            }
        }
    }
    state.reverse_instructions(&branch.ins.instruction_list);
    let mut branches = vec![branch];
    for (actor, choice, target, external) in followups {
        branches = branches
            .into_iter()
            .flat_map(|branch| {
                execute_immediate(turn, state, branch, actor, choice.clone(), target, external)
            })
            .collect();
    }
    branches
}

fn extend_move_outcomes(
    turn: &Turn,
    state: &mut State,
    branch: Branch,
    actor: BattlePosition,
    mut results: Vec<MoveOutcome>,
) -> Vec<Branch> {
    let mut index = 0;
    while index < results.len() {
        let mut other = index + 1;
        while other < results.len() {
            if results[index].ins.instruction_list == results[other].ins.instruction_list
                && results[index].effect == results[other].effect
            {
                let duplicate = results.remove(other);
                results[index].ins.percentage += duplicate.ins.percentage;
            } else {
                other += 1;
            }
        }
        index += 1;
    }

    let mut branches = Vec::with_capacity(results.len());
    let mut append = |mut next: Branch, result: MoveOutcome| {
        next.ins.update_percentage(result.ins.percentage / 100.0);
        next.ins
            .instruction_list
            .extend(result.ins.instruction_list);
        if let Some(effect) = result.effect {
            branches.extend(apply_move_effect(turn, state, next, actor, effect));
        } else {
            branches.push(next);
        }
    };
    if let Some(last) = results.pop() {
        for result in results {
            append(branch.clone(), result);
        }
        append(branch, last);
    }
    branches
}

fn move_step(
    turn: &Turn,
    state: &mut State,
    mut branch: Branch,
    index: usize,
    forced_target: Option<usize>,
    out: &mut Vec<StateInstructions>,
) {
    let position = branch.actor_position(index);
    let Some(actor) = &turn.actors[index] else {
        return;
    };
    if (actor.mega || actor.tera) && branch.transformed & bit(index) == 0 {
        for branch in transform(turn, state, branch, index) {
            move_step(turn, state, branch, index, forced_target, out);
        }
        return;
    }
    branch.pending &= !bit(index);
    branch.immediate &= !bit(index);
    branch.first.get_or_insert(position.side);
    branch.faints_first = None;

    state.apply_instructions(&branch.ins.instruction_list);
    let active = acts(state, &position, actor);
    let action_choice = branch.choice_for(state, index, actor);
    let others_pending = turn.actors.iter().enumerate().any(|(other, actor)| {
        branch.pending & bit(other) != 0
            && actor.as_ref().is_some_and(|actor| {
                let position = branch.actor_position(other);
                let recharging =
                    slot_volatiles(state.get_side_immutable(&position.side), position.slot)
                        .is_some_and(|statuses| {
                            statuses.contains(&PokemonVolatileStatus::MUSTRECHARGE)
                        });
                (!is_doubles_state(state)
                    || branch.choice_for(state, other, actor).move_id != Choices::NONE
                    || recharging)
                    && acts(state, &position, actor)
            })
    });
    let action_start = branch.ins.instruction_list.len();
    let branches = if !active {
        state.reverse_instructions(&branch.ins.instruction_list);
        vec![branch]
    } else if !is_doubles_state(state) {
        state.reverse_instructions(&branch.ins.instruction_list);
        let first = if actor.choice.target == MoveTarget::User {
            others_pending
        } else {
            branch.pending & bit(actor_index(&foe_position(position, 0))) != 0
        };
        resolve_one_active_move(turn, state, &branch, index, first)
            .into_iter()
            .map(|ins| Branch {
                ins,
                ..branch.clone()
            })
            .collect()
    } else {
        let mut choice = action_choice.clone();
        if is_commanded(state, &position) {
            choice.flags.pivot = false;
        }
        choice.first_move = others_pending;
        choice.priority = branch.keys[index].priority;
        choice.prankster_boosted = branch.prankster_boosted & bit(index) != 0;
        if branch.round & bit(index) != 0 {
            choice.base_power *= 2.0;
        }
        let results = execute_move(
            state,
            position,
            choice,
            branch.target_for(index, actor),
            branch.target_occupant_for(index, actor),
            forced_target,
            turn.branch_on_damage,
            false,
            turn.track_last_target,
            |state, target| queued_target(turn, &branch, state, target),
        );
        state.reverse_instructions(&branch.ins.instruction_list);
        extend_move_outcomes(turn, state, branch, position, results)
    };
    for mut next in branches {
        let boost_start = next.ins.instruction_list.len();
        doubles_after_action(
            state,
            &mut next.ins,
            action_start,
            position,
            &action_choice,
            next.faints_first,
        );
        if let Some(retried) = retry_trace_after_activation(state, &mut next.ins, action_start) {
            for ins in retried {
                let next = Branch {
                    ins,
                    ..next.clone()
                };
                finish_move_step(
                    turn,
                    state,
                    next,
                    position,
                    &action_choice,
                    action_start,
                    boost_start,
                    out,
                );
            }
        } else {
            finish_move_step(
                turn,
                state,
                next,
                position,
                &action_choice,
                action_start,
                boost_start,
                out,
            );
        }
    }
}

fn finish_move_step(
    turn: &Turn,
    state: &mut State,
    mut next: Branch,
    position: BattlePosition,
    choice: &Choice,
    action_start: usize,
    boost_start: usize,
    out: &mut Vec<StateInstructions>,
) {
    state.apply_instructions(&next.ins.instruction_list);
    if next.ins.instruction_list[action_start..]
        .iter()
        .any(|i| matches!(i, Instruction::ToggleTrickRoom(t) if !t.currently_active))
    {
        for holder in state.live_active_positions() {
            activate_room_service(state, &holder, &mut next.ins);
        }
    }
    if next.ins.instruction_list[action_start..]
        .iter()
        .any(|i| matches!(i, Instruction::ChangeTerrain(_)))
    {
        for holder in state.live_active_positions() {
            activate_terrain_seed(state, &holder, &mut next.ins);
        }
    }
    if is_doubles_state(state) && next.ins.instruction_list.len() > boost_start {
        state.reverse_instructions(&next.ins.instruction_list);
        resolve_foe_boosts(state, &mut next.ins, boost_start);
        state.apply_instructions(&next.ins.instruction_list);
    }
    let ejects = if is_doubles_state(state)
        && next.ins.instruction_list[action_start..]
            .iter()
            .any(|instruction| matches!(instruction, Instruction::Boost(boost) if boost.amount < 0))
        && (0..4).map(self::position).any(|pos| {
            state
                .active_at(&pos)
                .is_some_and(|p| p.item == Items::EJECTPACK)
        }) {
        eject_pack_branches(
            state,
            &next.ins,
            action_start,
            Some(choice.move_id),
            choice.flags.pivot.then_some(position),
            |_, _| {},
        )
    } else {
        state.reverse_instructions(&next.ins.instruction_list);
        continue_after_move(turn, state, next, out);
        return;
    };
    state.reverse_instructions(&next.ins.instruction_list);
    for ins in ejects {
        let next = Branch {
            ins,
            ..next.clone()
        };
        continue_after_move(turn, state, next, out);
    }
}

fn continue_after_move(
    turn: &Turn,
    state: &mut State,
    mut next: Branch,
    out: &mut Vec<StateInstructions>,
) {
    if stop_after_move(turn, state, &mut next) {
        out.push(next.ins);
    } else {
        resolve(turn, state, next, out);
    }
}

fn switch_step(
    turn: &Turn,
    state: &mut State,
    mut branch: Branch,
    index: usize,
    out: &mut Vec<StateInstructions>,
) {
    let position = position(index);
    if turn.kind == Kind::Normal && PURSUIT_INTERCEPTS {
        let pursuers = pursuers(turn, state, &branch, position.side);
        if pursuers != 0 {
            branch.switching = Some(index);
            for (branch, pursuer) in split(branch, pursuers, false) {
                move_step(turn, state, branch, pursuer, Some(position.slot), out);
            }
            return;
        }
    }
    branch.switching = None;
    branch.pending &= !bit(index);
    branch.first.get_or_insert(position.side);
    if let Some(actor) = &turn.actors[index] {
        state.apply_instructions(&branch.ins.instruction_list);
        let side = state.get_side_immutable(&position.side);
        if (turn.kind != Kind::Normal || side.slot_alive(position.slot))
            && side.bench_indices().contains(&actor.choice.switch_id)
        {
            if is_doubles_state(state) {
                if branch.entrants == 0 {
                    branch.entry_start = branch.ins.instruction_list.len();
                }
                if let Some(leaving) = side.active_index_of(position.slot) {
                    let source = roster_source_code(position.side, leaving);
                    clear_linked_residuals(state, source, &mut branch.ins);
                }
                set_saved_action(
                    state,
                    &mut branch.ins,
                    &position,
                    Choices::NONE,
                    SlotTarget::None,
                );
                focused_with_live_foe(state, &mut branch.ins, &position, |state, ins| {
                    if turn.kind == Kind::ResidualSwitch {
                        set_doubles_side_condition(
                            state,
                            position.side,
                            PokemonSideCondition::Protect,
                            0,
                            ins,
                        );
                    }
                    install_switch(state, actor.choice.switch_id, position.side, ins);
                    if matches!(turn.kind, Kind::Normal | Kind::Pivot) {
                        mark_newly_switched(state, position.side, ins);
                    }
                });
                if cfg!(feature = "gen4") {
                    doubles_entry_hazards(state, &position, &mut branch.ins, &[]);
                }
                branch.entrants |= bit(index);
            } else {
                focused_with_live_foe(state, &mut branch.ins, &position, |state, ins| {
                    generate_instructions_from_switch(
                        state,
                        actor.choice.switch_id,
                        position.side,
                        ins,
                    )
                });
            }
        }
        let ended = state.battle_is_over() != 0.0;
        state.reverse_instructions(&branch.ins.instruction_list);
        if ended && branch.entrants == 0 {
            out.push(branch.ins);
            return;
        }
    }
    if turn.kind == Kind::Normal && branch.entrants != 0 {
        branch.entrants = 0;
        for ins in generate_doubles_switch_in(
            state,
            std::mem::take(&mut branch.ins),
            &[position],
            branch.entry_start,
            true,
        ) {
            let mut next = Branch {
                ins,
                ..branch.clone()
            };
            if stop_after_move(turn, state, &mut next) {
                out.push(next.ins);
            } else {
                resolve(turn, state, next, out);
            }
        }
    } else {
        resolve(turn, state, branch, out);
    }
}

fn finish_legacy(
    turn: &Turn,
    state: &mut State,
    mut branch: Branch,
    out: &mut Vec<StateInstructions>,
) {
    if matches!(turn.kind, Kind::Replacement | Kind::ResidualSwitch) {
        out.push(branch.ins);
        return;
    }
    state.apply_instructions(&branch.ins.instruction_list);
    add_end_of_turn_instructions(
        state,
        &mut branch.ins,
        &branch.first.unwrap_or(SideReference::SideOne),
    );
    clear_received_damage(state, &mut branch.ins);
    state.reverse_instructions(&branch.ins.instruction_list);
    out.push(branch.ins);
}

fn clear_damage_dealt(state: &mut State, ins: &mut StateInstructions) {
    for pos in (0..4).map(position) {
        focused(state, ins, &pos, |state, ins| {
            let start = ins.instruction_list.len();
            reset_damage_dealt(state.get_side(&pos.side), &pos.side, ins);
            for instruction in &ins.instruction_list[start..] {
                state.apply_one_instruction(instruction);
            }
        });
    }
}

fn clear_newly_switched(state: &mut State, ins: &mut StateInstructions) {
    for pos in (0..4).map(position) {
        focused(state, ins, &pos, |state, ins| {
            remove_residual_volatile(state, pos.side, PokemonVolatileStatus::NEWLYSWITCHED, ins)
        });
    }
}

fn clear_received_damage(state: &mut State, ins: &mut StateInstructions) {
    for pos in (0..4).map(position) {
        let side = state.get_side_immutable(&pos.side);
        let received = if pos.slot == 0 {
            side.damage_dealt.received
        } else if let Some(partner) = &side.slot_b {
            partner.damage_dealt.received
        } else {
            continue;
        };
        if received != DamageReceived::default() {
            set_damage_received(state, ins, pos, DamageReceived::default());
        }
    }
}

fn finish_switch_phase(
    turn: &Turn,
    state: &mut State,
    mut branch: Branch,
    out: &mut Vec<StateInstructions>,
) {
    let entrants = (0..4)
        .filter(|&index| branch.entrants & bit(index) != 0)
        .map(position)
        .collect::<Vec<_>>();
    branch.entrants = 0;
    let outcomes = if entrants.is_empty() {
        vec![branch.ins.clone()]
    } else {
        generate_doubles_switch_in(
            state,
            std::mem::take(&mut branch.ins),
            &entrants,
            branch.entry_start,
            true,
        )
    };
    for ins in outcomes {
        let mut next = Branch {
            ins,
            ..branch.clone()
        };
        if matches!(turn.kind, Kind::Replacement | Kind::ResidualSwitch) {
            state.apply_instructions(&next.ins.instruction_list);
            mark_post_turn_switch(state, &mut next.ins);
            state.reverse_instructions(&next.ins.instruction_list);
            out.push(next.ins);
        } else if stop_after_move(turn, state, &mut next) {
            out.push(next.ins);
        } else {
            next.phase = Phase::Transformations;
            resolve(turn, state, next, out);
        }
    }
}

fn finish_moves(
    turn: &Turn,
    state: &mut State,
    mut branch: Branch,
    out: &mut Vec<StateInstructions>,
) {
    if !is_doubles_state(state) {
        finish_legacy(turn, state, branch, out);
        return;
    }
    state.apply_instructions(&branch.ins.instruction_list);
    let mut desired_stall = [0; 4];
    for (index, desired) in desired_stall.iter_mut().enumerate() {
        let position = branch.actor_position(index);
        if !present(state, &position) {
            continue;
        }
        let refreshed = branch.refreshed_stall & bit(index) != 0;
        focused(state, &mut branch.ins, &position, |state, ins| {
            let side = state.get_side_immutable(&position.side);
            let ally_switch_streak = side.volatile_status_durations.ally_switch_streak;
            let next_ally_switch_streak = if matches!(side.last_used_move, LastUsedMove::Switch(_))
            {
                0
            } else {
                (-ally_switch_streak).max(0)
            };
            let protect = side.side_conditions.protect;
            let guard = side.side_conditions.wide_guard > 0 || side.side_conditions.quick_guard > 0;
            if has_stalling_shield(side)
                || (refreshed && (guard || cfg!(any(feature = "gen4", feature = "gen5"))))
            {
                *desired = (protect + 1).min(64);
            }
            set_doubles_side_condition(
                state,
                position.side,
                PokemonSideCondition::AllySwitchStreak,
                next_ally_switch_streak,
                ins,
            );
            for volatile_status in [
                PokemonVolatileStatus::FOLLOWME,
                PokemonVolatileStatus::RAGEPOWDER,
                PokemonVolatileStatus::SPOTLIGHT,
                PokemonVolatileStatus::KINGSSHIELD,
            ] {
                if state
                    .get_side_immutable(&position.side)
                    .volatile_statuses
                    .contains(&volatile_status)
                {
                    push_and_apply(
                        state,
                        ins,
                        Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                            side_ref: position.side,
                            volatile_status,
                        }),
                    );
                }
            }
        });
    }
    for side in [SideReference::SideOne, SideReference::SideTwo] {
        remove_doubles_guards(state, side, &mut branch.ins);
    }
    let runs_residual = !matches!(turn.kind, Kind::Replacement | Kind::ResidualSwitch);
    let suffixes = if runs_residual {
        add_doubles_end_of_turn_instructions(state)
    } else {
        vec![StateInstructions::default()]
    };
    let first = out.len();
    for mut ins in suffixes {
        state.apply_instructions(&ins.instruction_list);
        if runs_residual {
            clear_received_damage(state, &mut ins);
            clear_newly_switched(state, &mut ins);
        }
        for (index, desired) in desired_stall.iter().copied().enumerate() {
            let position = branch.actor_position(index);
            if present(state, &position) {
                focused(state, &mut ins, &position, |state, ins| {
                    set_doubles_side_condition(
                        state,
                        position.side,
                        PokemonSideCondition::Protect,
                        desired,
                        ins,
                    );
                });
            }
        }
        state.reverse_instructions(&ins.instruction_list);
        out.push(ins);
    }
    state.reverse_instructions(&branch.ins.instruction_list);
    if let Some((last, others)) = out[first..].split_last_mut() {
        let percentage = branch.ins.percentage;
        let append = |ins: &mut StateInstructions, mut prefix: Vec<Instruction>| {
            if runs_residual {
                ins.percentage = percentage * ins.percentage / 100.0;
            } else {
                ins.percentage = percentage;
            }
            prefix.append(&mut ins.instruction_list);
            ins.instruction_list = prefix;
        };
        for ins in others {
            append(ins, branch.ins.instruction_list.clone());
        }
        append(last, branch.ins.instruction_list);
    }
}

fn fractional_priorities(turn: &Turn, state: &mut State, branch: Branch) -> Vec<Branch> {
    if !is_doubles_state(state) || turn.kind != Kind::Normal {
        return vec![branch];
    }
    if !(0..4).map(position).any(|pos| {
        state.active_at(&pos).is_some_and(|pokemon| {
            pokemon.ability == Abilities::QUICKDRAW
                || matches!(pokemon.item, Items::QUICKCLAW | Items::CUSTAPBERRY)
        })
    }) {
        return vec![branch];
    }
    let move_count = mask(turn, |actor| {
        !is_switch(actor) && actor.choice.move_id != Choices::NONE
    })
    .count_ones();
    let mut branches = vec![branch];
    for (index, actor) in turn.actors.iter().enumerate() {
        let Some(actor) = actor
            .as_ref()
            .filter(|actor| !is_switch(actor) && actor.choice.move_id != Choices::NONE)
        else {
            continue;
        };
        let position = position(index);
        let mut next = Vec::new();
        for mut branch in branches {
            let choice = &actor.choice;
            state.apply_instructions(&branch.ins.instruction_list);
            let quick_draw = choice.category != MoveCategory::Status
                && state.active_at(&position).is_some_and(|pokemon| {
                    pokemon.ability == Abilities::QUICKDRAW
                        && effective_ability_at(state, &position) == Abilities::QUICKDRAW
                });
            let quick_claw = quick_claw_probability(state, &position, choice, move_count > 1);
            let custap = custap_can_activate(state, &position, choice, move_count > 1);
            state.reverse_instructions(&branch.ins.instruction_list);
            let draw = if quick_draw { 0.3 } else { 0.0 };
            let advance = draw + (1.0 - draw) * quick_claw;
            if advance > 0.0 {
                let mut quick = branch.clone();
                quick.fractional_advanced |= bit(index);
                quick.keys[index].advanced = true;
                quick.ins.update_percentage(advance);
                next.push(quick);
                branch.ins.update_percentage(1.0 - advance);
            }
            if custap {
                branch.fractional_advanced |= bit(index);
                branch.keys[index].advanced = true;
                if cfg!(feature = "gen4") {
                    branch.gen4_custap |= bit(index);
                } else {
                    consume_custap(state, &mut branch, index);
                }
            }
            next.push(branch);
        }
        branches = next;
    }
    branches
}

fn resolve(turn: &Turn, state: &mut State, mut branch: Branch, out: &mut Vec<StateInstructions>) {
    match branch.phase {
        Phase::Switches => {
            if let Some(index) = branch.switching {
                return switch_step(turn, state, branch, index, out);
            }
            let candidates = branch.pending & mask(turn, is_switch);
            if candidates != 0 {
                for (branch, index) in split(branch, candidates, true) {
                    switch_step(turn, state, branch, index, out);
                }
            } else {
                finish_switch_phase(turn, state, branch, out);
            }
        }
        Phase::Transformations => {
            let mut candidates = mask(turn, |actor| actor.mega) & !branch.transformed;
            if candidates != 0 {
                state.apply_instructions(&branch.ins.instruction_list);
                for index in 0..4 {
                    if candidates & bit(index) == 0 {
                        continue;
                    }
                    let pos = position(index);
                    let eligible = turn.actors[index].as_ref().map_or(false, |actor| {
                        acts(state, &pos, actor)
                            && with_focus(state, &pos, |state| can_mega(state, &pos.side))
                    });
                    if !eligible {
                        candidates &= !bit(index);
                        branch.transformed |= bit(index);
                    }
                }
                state.reverse_instructions(&branch.ins.instruction_list);
            }
            if candidates != 0 {
                for (branch, index) in split(branch, candidates, true) {
                    for branch in transform(turn, state, branch, index) {
                        resolve(turn, state, branch, out);
                    }
                }
                return;
            }
            for index in 0..4 {
                if mask(turn, |actor| actor.tera) & !branch.transformed & bit(index) != 0 {
                    for branch in transform(turn, state, branch, index) {
                        resolve(turn, state, branch, out);
                    }
                    return;
                }
            }
            branch.phase = Phase::Moves;
            resolve(turn, state, branch, out);
        }
        Phase::Moves => {
            let mut candidates = ready(turn, state, &mut branch);
            if candidates == 0 {
                return finish_moves(turn, state, branch, out);
            }
            if branch.immediate & candidates != 0 {
                candidates &= branch.immediate;
            } else if candidates & !branch.quashed != 0 {
                candidates &= !branch.quashed;
            } else if !DYNAMIC_ORDER {
                if let Some(index) = (0..4)
                    .filter(|index| candidates & bit(*index) != 0)
                    .min_by_key(|index| branch.quash_order[*index])
                {
                    candidates = bit(index);
                }
            }
            let keys = branch.keys;
            for (mut branch, index) in split(branch, candidates, false) {
                if branch.gen4_custap & bit(index) != 0 {
                    state.apply_instructions(&branch.ins.instruction_list);
                    let can_eat = turn.actors[index].as_ref().is_some_and(|actor| {
                        custap_can_activate(
                            state,
                            &branch.actor_position(index),
                            &actor.choice,
                            true,
                        )
                    });
                    state.reverse_instructions(&branch.ins.instruction_list);
                    branch.gen4_custap &= !bit(index);
                    if !can_eat {
                        branch.keys[index].advanced = false;
                        branch.fractional_advanced &= !bit(index);
                        resolve(turn, state, branch, out);
                        continue;
                    }
                    consume_custap(state, &mut branch, index);
                } else if !is_doubles_state(state)
                    && keys[index].advanced
                    && (0..4).any(|other| {
                        other != index
                            && candidates & bit(other) != 0
                            && keys[other].priority == keys[index].priority
                    })
                {
                    consume_custap(state, &mut branch, index);
                }
                move_step(turn, state, branch, index, None, out);
            }
        }
    }
}

pub fn generate_instructions_from_side_actions(
    state: &mut State,
    s1: &SideAction,
    s2: &SideAction,
    branch_on_damage: bool,
) -> Vec<StateInstructions> {
    let selection = |action: &SideAction| match action[0].choice {
        MoveChoice::TeamPreviewDoubles(selection) => Some(selection),
        _ => None,
    };
    if state.team_preview || selection(s1).is_some() || selection(s2).is_some() {
        let distinct =
            |selection: &[PokemonIndex; 4]| (0..4).all(|i| !selection[..i].contains(&selection[i]));
        return match (selection(s1), selection(s2)) {
            (Some(s1), Some(s2)) if state.team_preview && distinct(&s1) && distinct(&s2) => {
                preview::generate_instructions_for_vgc_team_preview(state, s1, s2)
            }
            _ => vec![StateInstructions::default()],
        };
    }

    let previous_history = state.use_last_used_move;
    let mut track_last_target = false;
    if is_doubles_state(state) {
        'rosters: for side in [&state.side_one, &state.side_two] {
            for index in pokemon_index_iter() {
                for mv in side.pokemon[index].moves_with_original() {
                    if mv.id == Choices::INSTRUCT {
                        track_last_target = true;
                        state.use_last_used_move = true;
                        break 'rosters;
                    } else if matches!(
                        mv.id,
                        Choices::MATBLOCK
                            | Choices::ALLYSWITCH
                            | Choices::OBSTRUCT
                            | Choices::DISABLE
                    ) {
                        state.use_last_used_move = true;
                    }
                }
            }
        }
    }
    let mut out = resolve_side_actions(state, s1, s2, branch_on_damage, track_last_target);
    state.use_last_used_move = previous_history;
    if is_doubles_state(state) {
        combine_move_branches(&mut out);
    } else {
        combine_duplicate_instructions(&mut out);
    }
    crate::engine::generate_instructions::expand_random_volatile_durations(out)
}

fn record_missing_fallen_counts(state: &mut State, ins: &mut StateInstructions) {
    for position in state.live_active_positions() {
        let recorded = slot_volatiles(state.get_side_immutable(&position.side), position.slot)
            .is_some_and(|volatiles| {
                PokemonVolatileStatus::FALLEN
                    .iter()
                    .any(|status| volatiles.contains(status))
            });
        if recorded || effective_ability_at(state, &position) != Abilities::SUPREMEOVERLORD {
            continue;
        }
        focused(state, ins, &position, |state, ins| {
            record_supreme_overlord_fallen(
                state.get_side(&position.side),
                position.side,
                true,
                ins,
            );
        });
    }
}

fn resolve_side_actions(
    state: &mut State,
    s1: &SideAction,
    s2: &SideAction,
    branch_on_damage: bool,
    track_last_target: bool,
) -> Vec<StateInstructions> {
    let positions = (0..4).map(position);
    let kind = if force_switch_pending(state) {
        if state.side_one.doubles_effects.residual_switch {
            Kind::ResidualSwitch
        } else {
            Kind::Pivot
        }
    } else if positions.clone().any(|position| {
        let side = state.get_side_immutable(&position.side);
        side.slot_present(position.slot)
            && !side.slot_alive(position.slot)
            && !side.bench_indices().is_empty()
    }) {
        Kind::Replacement
    } else {
        Kind::Normal
    };

    let mut ins = StateInstructions::default();
    record_missing_fallen_counts(state, &mut ins);
    if kind == Kind::ResidualSwitch {
        push_and_apply(
            state,
            &mut ins,
            Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                side_ref: SideReference::SideOne,
                side_condition: PokemonSideCondition::ResidualSwitch,
                amount: -1,
            }),
        );
    }
    if kind == Kind::Normal && state.use_damage_dealt {
        clear_damage_dealt(state, &mut ins);
    }
    let mut actors = [None, None, None, None];
    let mut quashed = 0;
    for position in positions {
        let index = actor_index(&position);
        let slot_choice = [s1, s2][index / 2][position.slot];
        let switching = matches!(slot_choice.choice, MoveChoice::Switch(_));
        actors[index] = match kind {
            Kind::Normal => new_actor(state, &position, &slot_choice).filter(|actor| {
                acts(state, &position, actor) && (!switching || !is_commanded(state, &position))
            }),
            _ if switching => new_actor(state, &position, &slot_choice),
            Kind::Pivot if present(state, &position) => {
                if slot_volatiles(state.get_side_immutable(&position.side), position.slot)
                    .is_some_and(|volatiles| volatiles.contains(&PokemonVolatileStatus::SAVEDQUASH))
                {
                    quashed |= bit(index);
                    focused(state, &mut ins, &position, |state, ins| {
                        push_and_apply(
                            state,
                            ins,
                            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                                side_ref: position.side,
                                volatile_status: PokemonVolatileStatus::SAVEDQUASH,
                            }),
                        );
                    });
                }
                resume(state, &mut ins, &position)
            }
            Kind::Pivot => None,
            Kind::Replacement | Kind::ResidualSwitch => None,
        };
    }
    state.reverse_instructions(&ins.instruction_list);

    let turn = Turn {
        kind,
        actors,
        branch_on_damage,
        track_last_target,
    };
    let mut branch = Branch {
        ins,
        phase: Phase::Switches,
        pending: mask(&turn, |_| true),
        transformed: 0,
        keys: [Key::default(); 4],
        switching: None,
        entrants: 0,
        entry_start: 0,
        first: None,
        swapped: 0,
        immediate: 0,
        round: 0,
        quashed,
        quash_order: [0; 4],
        quash_count: 0,
        refreshed_stall: 0,
        gen4_custap: 0,
        fractional_advanced: 0,
        prankster_boosted: 0,
        encored_move: [None; 4],
        faints_first: None,
    };
    compute_keys(&turn, state, &mut branch);
    let mut out = Vec::with_capacity(4);
    for branch in fractional_priorities(&turn, state, branch) {
        resolve(&turn, state, branch, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pokemon::PokemonName;
    use crate::state::{ActiveSlot, Pokemon, PokemonMoveIndex};

    fn make_state() -> State {
        let mut state = State::default();
        let make_mon = |id, speed, mv| {
            let mut p = Pokemon::default();
            p.id = id;
            p.level = 50;
            p.hp = 150;
            p.maxhp = 150;
            p.speed = speed;
            p.replace_move(PokemonMoveIndex::M0, mv);
            p
        };
        for side in [&mut state.side_one, &mut state.side_two] {
            side.pokemon.pkmn[0] = make_mon(PokemonName::VENUSAUR, 100, Choices::PROTECT);
            side.pokemon.pkmn[1] = make_mon(PokemonName::CHARIZARD, 100, Choices::PROTECT);
            side.active_index = PokemonIndex::P0;
            side.slot_b = Some(ActiveSlot {
                active_index: PokemonIndex::P1,
                ..ActiveSlot::default()
            });
        }
        state
    }

    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    #[test]
    fn quick_draw_and_claw_emit_at_most_two_paths_before_turn_deduplication() {
        let mut state = make_state();
        let index = PokemonMoveIndex::M0;
        let user = &mut state.side_one.pokemon[PokemonIndex::P0];
        user.replace_move(index, Choices::AERIALACE);
        user.speed = 70;
        user.ability = Abilities::QUICKDRAW;
        user.item = Items::QUICKCLAW;
        state.side_two.pokemon[PokemonIndex::P0].replace_move(index, Choices::AERIALACE);
        state.side_one.pokemon[PokemonIndex::P1].speed = 40;
        state.side_two.pokemon[PokemonIndex::P1].speed = 30;
        state.validate().unwrap();
        let action = [
            SlotChoice {
                choice: MoveChoice::Move(index),
                target: SlotTarget::Foe(0),
            },
            SlotChoice::NONE,
        ];
        let before = format!("{state:?}");
        let raw = resolve_side_actions(&mut state, &action, &action, false, false);
        assert_eq!(2, raw.len());
        assert!((raw[0].percentage - 44.0).abs() < 0.001);
        assert!((raw[1].percentage - 56.0).abs() < 0.001);
        for branch in raw {
            state.apply_instructions(&branch.instruction_list);
            state.reverse_instructions(&branch.instruction_list);
            assert_eq!(format!("{state:?}"), before);
        }
    }

    #[test]
    fn illegal_and_duplicate_mega_do_not_multiply_transformation_branches() {
        let sc = |choice, target| SlotChoice { choice, target };
        let m0 = PokemonMoveIndex::M0;

        let mut state = make_state();
        state.side_one.pokemon[PokemonIndex::P0].replace_move(m0, Choices::QUICKATTACK);
        state.side_one.pokemon[PokemonIndex::P1].replace_move(m0, Choices::PROTECT);
        state.side_two.pokemon[PokemonIndex::P0].speed = 90;
        state.side_two.pokemon[PokemonIndex::P1].speed = 80;
        let s1 = [
            sc(MoveChoice::MoveMega(m0), SlotTarget::Foe(0)),
            sc(MoveChoice::MoveMega(m0), SlotTarget::None),
        ];
        let s2 = [SlotChoice::NONE, SlotChoice::NONE];
        let raw = resolve_side_actions(&mut state, &s1, &s2, false, false);
        assert_eq!(1, raw.len());

        let mut state = make_state();
        state.side_one.pokemon[PokemonIndex::P0].item = Items::VENUSAURITE;
        state.side_one.pokemon[PokemonIndex::P0].speed = 120;
        state.side_one.pokemon[PokemonIndex::P0].replace_move(m0, Choices::PROTECT);
        state.side_one.pokemon[PokemonIndex::P1].item = Items::CHARIZARDITEX;
        state.side_one.pokemon[PokemonIndex::P1].speed = 100;
        state.side_one.pokemon[PokemonIndex::P1].replace_move(m0, Choices::QUICKATTACK);
        state.side_two.pokemon[PokemonIndex::P0].item = Items::VENUSAURITE;
        state.side_two.pokemon[PokemonIndex::P0].speed = 100;
        state.side_two.pokemon[PokemonIndex::P0].replace_move(m0, Choices::SWORDSDANCE);
        state.side_two.pokemon[PokemonIndex::P1].speed = 80;
        let s1 = [
            sc(MoveChoice::MoveMega(m0), SlotTarget::None),
            sc(MoveChoice::MoveMega(m0), SlotTarget::Foe(0)),
        ];
        let s2 = [
            sc(MoveChoice::MoveMega(m0), SlotTarget::None),
            SlotChoice::NONE,
        ];
        let raw = resolve_side_actions(&mut state, &s1, &s2, false, false);
        assert_eq!(1, raw.len());
    }
}
