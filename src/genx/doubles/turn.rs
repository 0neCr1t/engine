use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem::discriminant;

use super::focus::{
    focused, focused_with_live_foe, with_focus, with_move_pair, wrap_actor, wrap_move_pair,
};
use super::options::effective_target_category;
use super::targets::MoveTargetCategory;
use crate::choices::{Choice, Choices, Heal, MoveCategory, MoveTarget, VolatileStatus, MOVES};
use crate::decision::SideAction;
use crate::engine::abilities::{any_active_has_damp, Abilities};
use crate::engine::doubles::preview;
use crate::engine::generate_instructions::{
    add_doubles_end_of_turn_instructions, add_end_of_turn_instructions,
    add_remove_status_instructions, after_move_finish, charge_doubles_move,
    combine_duplicate_instructions, damage_doubles_user, doubles_after_action, doubles_after_hit,
    doubles_damaging_hit, doubles_drag, doubles_entry_hazards, doubles_hit_secondaries,
    doubles_move_is_locked, finish_doubles_move, generate_doubles_hit, generate_doubles_switch_in,
    generate_instructions_from_move, generate_instructions_from_move_impl,
    generate_instructions_from_switch, get_effective_speed, install_switch, mark_post_turn_switch,
    mega_evolve, modify_choice_priority, prepare_doubles_move, push_and_apply, spend_doubles_pp,
    white_herb_after_move, DoublesImpact, DoublesRecipient,
};
use crate::engine::items::Items;
use crate::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
use crate::instruction::{
    ApplyVolatileStatusInstruction, ChangeItemInstruction, ChangeSideConditionInstruction,
    Instruction, SetSavedMoveTargetInstruction, SetSecondMoveSwitchOutMoveInstruction,
    StateInstructions, ToggleTerastallizedInstruction,
};
use crate::state::{
    is_doubles_state, pokemon_index_iter, BattlePosition, DamageReceived, PokemonIndex,
    PokemonMoveIndex, PokemonSideCondition, PokemonStatus, PokemonType, ReceivedHit, SideReference,
    State,
};

const DYNAMIC_ORDER: bool = cfg!(any(
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
));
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
    custap: bool,
    speed: i16,
}

struct Actor {
    choice: Choice,
    target: SlotTarget,
    occupant: PokemonIndex,
    mega: bool,
    tera: bool,
}

struct Turn {
    kind: Kind,
    actors: [Option<Actor>; 4],
    branch_on_damage: bool,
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
    first: Option<SideReference>,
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

fn acts(state: &State, position: &BattlePosition, actor: &Actor) -> bool {
    let side = state.get_side_immutable(&position.side);
    side.active_index_of(position.slot) == Some(actor.occupant)
        && side.pokemon[actor.occupant].hp > 0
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
        occupant,
        mega,
        tera,
    })
}

// `state` must have `ins` applied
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
                    new_target: target.code(),
                    previous_target: previous_target.code(),
                }),
            );
        }
    });
}

// Clears the action saved by a pivot and rebuilds it. `state` must have `ins` applied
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

fn key(state: &mut State, index: usize, actor: &Actor) -> Key {
    let side_ref = position(index).side;
    with_focus(state, &position(index), |state| {
        let mut choice = actor.choice.clone();
        modify_choice_priority(state, &side_ref, &mut choice);
        let speed = focused_action_speed(state, &side_ref);
        let active = state.get_side_immutable(&side_ref).get_active_immutable();
        Key {
            priority: choice.priority,
            custap: active.item == Items::CUSTAPBERRY && active.hp < active.maxhp / 4,
            speed,
        }
    })
}

// Speed used to order actions and residuals, with Trick Room applied
pub(crate) fn focused_action_speed(state: &State, side_ref: &SideReference) -> i16 {
    let speed = get_effective_speed(state, side_ref);
    if cfg!(any(feature = "gen4", feature = "champions")) {
        if state.trick_room.active {
            speed.saturating_neg()
        } else {
            speed
        }
    } else {
        let speed = speed.min(10000);
        (if state.trick_room.active {
            10000 - speed
        } else {
            speed
        }) & 0x1fff
    }
}

fn compute_keys(turn: &Turn, state: &mut State, branch: &mut Branch) {
    state.apply_instructions(&branch.ins.instruction_list);
    for (index, actor) in turn.actors.iter().enumerate() {
        if let Some(actor) = actor {
            if branch.pending & bit(index) != 0 {
                branch.keys[index] = key(state, index, actor);
            }
        }
    }
    state.reverse_instructions(&branch.ins.instruction_list);
}

// Branches uniformly over the candidates tied for the best key
fn split(branch: Branch, candidates: u8, speed_only: bool) -> Vec<(Branch, usize)> {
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
    let mut best: Vec<usize> = Vec::with_capacity(4);
    for index in (0..4).filter(|index| candidates & bit(*index) != 0) {
        match best.first().map(|first| key(*first)) {
            Some(best_key) if key(index) < best_key => {}
            Some(best_key) if key(index) == best_key => best.push(index),
            _ => best = vec![index],
        }
    }
    if best.is_empty() {
        return vec![];
    }
    if best.len() == 1 {
        return vec![(branch, best[0])];
    }
    let share = 1.0 / best.len() as f32;
    best.into_iter()
        .map(|index| {
            let mut tied = branch.clone();
            tied.ins.update_percentage(share);
            (tied, index)
        })
        .collect()
}

// Pending move actors that can still act; the others leave the queue
fn ready(turn: &Turn, state: &mut State, branch: &mut Branch) -> u8 {
    let mut candidates = 0;
    state.apply_instructions(&branch.ins.instruction_list);
    for (index, actor) in turn.actors.iter().enumerate() {
        if let Some(actor) = actor {
            if branch.pending & bit(index) != 0 && !is_switch(actor) {
                if acts(state, &position(index), actor) {
                    candidates |= bit(index);
                } else {
                    branch.pending &= !bit(index);
                }
            }
        }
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

fn transform(turn: &Turn, state: &mut State, branch: &mut Branch, index: usize) {
    branch.transformed |= bit(index);
    let position = position(index);
    let actor = match &turn.actors[index] {
        Some(actor) => actor,
        None => return,
    };
    state.apply_instructions(&branch.ins.instruction_list);
    if acts(state, &position, actor) {
        let mut mega_evolved = false;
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
        if cfg!(feature = "gen7") && mega_evolved {
            let updated = key(state, index, actor);
            branch.keys[index].priority = updated.priority;
            branch.keys[index].speed = updated.speed;
        }
    }
    state.reverse_instructions(&branch.ins.instruction_list);
}

fn consume_custap(state: &mut State, branch: &mut Branch, index: usize) {
    let position = position(index);
    state.apply_instructions(&branch.ins.instruction_list);
    focused(state, &mut branch.ins, &position, |state, ins| {
        push_and_apply(
            state,
            ins,
            Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: position.side,
                current_item: Items::CUSTAPBERRY,
                new_item: Items::NONE,
            }),
        )
    });
    state.reverse_instructions(&branch.ins.instruction_list);
}

fn foe_position(actor: BattlePosition, slot: usize) -> BattlePosition {
    BattlePosition {
        side: actor.side.get_other_side(),
        slot,
    }
}

fn eligible_recipient(state: &State, position: BattlePosition) -> bool {
    // Champions' Commander volatile belongs in this check once it is modeled.
    state.active_at(&position).is_some()
}

fn retaliation(state: &mut State, actor: BattlePosition, move_id: Choices) -> Option<ReceivedHit> {
    with_focus(state, &actor, |state| {
        let side = state.get_side_immutable(&actor.side);
        let received = &side.damage_dealt.received;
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
        (hit.recipient_index == side.active_index).then_some(hit)
    })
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
    let category = effective_target_category(choice.move_id, user);
    let sides = state.live_active_positions();
    let foes: Vec<_> = sides
        .iter()
        .copied()
        .filter(|target| target.side != actor.side && eligible_recipient(state, *target))
        .collect();
    let allies: Vec<_> = sides
        .iter()
        .copied()
        .filter(|target| target.side == actor.side && eligible_recipient(state, *target))
        .collect();
    let set = |apparent| MoveTargets {
        category,
        apparent,
        fixed_damage: None,
    };
    let random = || {
        if foes.is_empty() {
            vec![set(Vec::new())]
        } else {
            foes.iter().map(|foe| set(vec![*foe])).collect()
        }
    };
    if let Some(slot) = forced_target {
        return vec![set(vec![foe_position(actor, slot)])];
    }
    let apparent = match category {
        SelfTarget => vec![actor],
        AllAdjacent => allies
            .into_iter()
            .filter(|target| *target != actor)
            .chain(foes)
            .collect(),
        AllAdjacentFoes | FoeSide => foes,
        Allies if choice.move_id == Choices::HOWL && !DYNAMIC_ORDER => vec![actor],
        Allies | AllySide | AllyTeam => allies,
        All => allies.into_iter().chain(foes).collect(),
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
            SlotTarget::None if category == AdjacentAlly => allies
                .into_iter()
                .filter(|target| *target != actor)
                .collect(),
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
    let mandatory;
    let apparent = if matches!(
        choice.move_id,
        Choices::IMPRISON
            | Choices::SNATCH
            | Choices::SPIKES
            | Choices::STEALTHROCK
            | Choices::TERASTARSTORM
            | Choices::TOXICSPIKES
    ) {
        mandatory = state
            .live_active_positions()
            .into_iter()
            .filter(|position| position.side != actor.side && eligible_recipient(state, *position))
            .collect::<Vec<_>>();
        &mandatory
    } else if targets.category == MoveTargetCategory::FoeSide {
        return 0;
    } else {
        &targets.apparent
    };
    apparent
        .iter()
        .filter(|target| {
            **target != actor
                && (target.side != actor.side || cfg!(feature = "gen4"))
                && state
                    .active_at(target)
                    .is_some_and(|p| p.ability == Abilities::PRESSURE)
        })
        .count() as i8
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
            choice
        }
        None => Choice::default(),
    };
    // a drag that displaced the actor cancels its action through `occupant`
    defender_choice.flags.drag = false;
    let mut choice = match &turn.actors[index] {
        Some(actor) => actor.choice.clone(),
        None => return vec![branch.ins.clone()],
    };
    choice.priority = branch.keys[index].priority;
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
            state.reverse_instructions(&start.instruction_list);
            for effect in &mut effects {
                wrap_move_pair(actor, *target, effect);
            }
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
    state.apply_instructions(&ins.instruction_list);
    for (target, hit) in impacts {
        remember_damage(state, &mut ins, actor, *target, hit);
        let mut effects = with_move_pair(state, actor, *target, |state| {
            let mut effects = StateInstructions::default();
            doubles_damaging_hit(state, actor.side, hit, &mut effects);
            state.reverse_instructions(&effects.instruction_list);
            effects
        });
        wrap_move_pair(actor, *target, &mut effects);
        state.apply_instructions(&effects.instruction_list);
        ins.instruction_list.extend(effects.instruction_list);
    }
    if let Some((target, hit)) = impacts.iter().find(|(_, hit)| hit.damage > 0) {
        let mut effects = with_move_pair(state, actor, *target, |state| {
            let mut effects = StateInstructions::default();
            doubles_after_hit(state, actor.side, hit, &mut effects);
            state.reverse_instructions(&effects.instruction_list);
            effects
        });
        wrap_move_pair(actor, *target, &mut effects);
        state.apply_instructions(&effects.instruction_list);
        ins.instruction_list.extend(effects.instruction_list);
    }

    focused(state, &mut ins, &actor, |state, ins| {
        let impacts = impacts.iter().map(|(_, hit)| hit).collect::<Vec<_>>();
        finish_doubles_move(state, actor.side, choice, &impacts, ins);
    });
    for recipient in state.live_active_positions() {
        focused(state, &mut ins, &recipient, |state, ins| {
            white_herb_after_move(state, recipient.side, ins);
        });
    }
    let results = if let Some((target, _)) = impacts.iter().find(|(_, hit)| hit.choice.flags.drag) {
        let mut effects = with_move_pair(state, actor, *target, |state| {
            doubles_drag(state, actor.side)
        });
        for effect in &mut effects {
            wrap_move_pair(actor, *target, effect);
        }
        join(&ins.instruction_list, ins.percentage, effects, &[])
    } else {
        vec![ins.clone()]
    };
    state.reverse_instructions(&ins.instruction_list);
    results
}

fn apply_field_move(
    state: &mut State,
    targets: &[BattlePosition],
    move_id: Choices,
    ins: &mut StateInstructions,
) {
    for target in targets {
        focused(state, ins, target, |state, ins| {
            if move_id == Choices::HAZE {
                state.reset_boosts(&target.side, &mut ins.instruction_list);
            } else {
                let side = state.get_side_immutable(&target.side);
                if side.get_active_immutable().ability != Abilities::SOUNDPROOF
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

fn cure_team(
    state: &mut State,
    actor: BattlePosition,
    move_id: Choices,
    ins: &mut StateInstructions,
) {
    let source = state
        .get_side_immutable(&actor.side)
        .active_index_of(actor.slot);
    let gas = state.live_active_positions().iter().any(|position| {
        state
            .active_at(position)
            .is_some_and(|p| p.ability == Abilities::NEUTRALIZINGGAS)
    });
    let can_cure = |state: &State, recipient: PokemonIndex| {
        let pokemon = &state.get_side_immutable(&actor.side).pokemon[recipient];
        let protected = move_id == Choices::HEALBELL
            && !gas
            && (cfg!(feature = "gen4") || Some(recipient) != source)
            && matches!(
                pokemon.ability,
                Abilities::SOUNDPROOF | Abilities::GOODASGOLD
            );
        pokemon.status != PokemonStatus::NONE && !protected
    };
    for slot in 0..2 {
        let Some(index) = state.get_side_immutable(&actor.side).active_index_of(slot) else {
            continue;
        };
        if can_cure(state, index) {
            let position = BattlePosition {
                side: actor.side,
                slot,
            };
            focused(state, ins, &position, |state, ins| {
                add_remove_status_instructions(ins, index, actor.side, state.get_side(&actor.side));
            });
        }
    }
    for index in pokemon_index_iter() {
        let side = state.get_side_immutable(&actor.side);
        if side.active_index_of(0) == Some(index)
            || side.active_index_of(1) == Some(index)
            || !can_cure(state, index)
        {
            continue;
        }
        let side = state.get_side(&actor.side);
        // Toxic's counter belongs to the active slot, never to a reserve.
        let toxic = std::mem::replace(&mut side.side_conditions.toxic_count, 0);
        add_remove_status_instructions(ins, index, actor.side, side);
        side.side_conditions.toxic_count = toxic;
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

fn run_target_set(
    state: &mut State,
    actor: BattlePosition,
    mut choice: Choice,
    targets: MoveTargets,
    mut ins: StateInstructions,
    base_pp: Option<(PokemonMoveIndex, i8)>,
    branch_on_damage: bool,
    forced: bool,
    queued: &impl Fn(&State, BattlePosition) -> QueueTarget,
) -> Vec<StateInstructions> {
    use MoveTargetCategory::*;

    let Some(user) = state.active_at(&actor) else {
        return vec![ins];
    };
    let user_ability_before_hooks = user.ability;
    state.apply_instructions(&ins.instruction_list);
    if state.active_at(&actor).is_none() {
        state.reverse_instructions(&ins.instruction_list);
        return vec![ins];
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
    if damp || charging || choice.move_id == Choices::SLEEPTALK {
        state.reverse_instructions(&ins.instruction_list);
        return vec![ins];
    }

    if targets.category == All && matches!(choice.move_id, Choices::HAZE | Choices::PERISHSONG) {
        apply_field_move(state, &targets.apparent, choice.move_id, &mut ins);
        state.reverse_instructions(&ins.instruction_list);
        return vec![ins];
    }
    if targets.category == AllyTeam
        && matches!(choice.move_id, Choices::HEALBELL | Choices::AROMATHERAPY)
    {
        cure_team(state, actor, choice.move_id, &mut ins);
        state.reverse_instructions(&ins.instruction_list);
        return vec![ins];
    }
    let field_or_side = matches!(targets.category, All | AllySide | FoeSide | AllyTeam);
    let auxiliary = || {
        IntoIterator::into_iter([actor.slot, 1 - actor.slot])
            .map(|slot| foe_position(actor, slot))
            .find(|target| eligible_recipient(state, *target))
            .unwrap_or(foe_position(actor, 0))
    };
    let recipients = if field_or_side {
        vec![actor]
    } else {
        targets.apparent.clone()
    };
    let auxiliary = auxiliary();
    state.reverse_instructions(&ins.instruction_list);
    choice.spread_hit = targets.apparent.len() > 1;
    let mut branches = vec![MoveBranch {
        ins,
        impacts: Vec::new(),
    }];
    for target in recipients {
        let pair_target = if actor == target { auxiliary } else { target };
        let mut next = Vec::new();
        for branch in branches {
            state.apply_instructions(&branch.ins.instruction_list);
            if actor != target && state.active_at(&target).is_none() {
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
            let aimed_at_pokemon = !field_or_side && actor != target;
            hit_choice.first_move = if aimed_at_pokemon {
                pending
                    || (newly_switched
                        && matches!(choice.move_id, Choices::FISHIOUSREND | Choices::BOLTBEAK))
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
            if hit_choice.move_id == Choices::UPPERHAND
                && (!pending
                    || !matches!(
                        target_choice.category,
                        MoveCategory::Physical | MoveCategory::Special
                    )
                    || target_choice.priority <= 0)
            {
                state.reverse_instructions(&branch.ins.instruction_list);
                next.push(branch);
                continue;
            }
            let results = with_move_pair(state, actor, pair_target, |state| {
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
                        fixed_damage: targets.fixed_damage,
                        branch_on_damage,
                        user_ability_before_hooks,
                    },
                )
            });
            state.reverse_instructions(&branch.ins.instruction_list);
            for mut result in results {
                wrap_move_pair(actor, pair_target, &mut result.ins);
                let mut next_branch = branch.clone();
                next_branch
                    .ins
                    .update_percentage(result.ins.percentage / 100.0);
                next_branch
                    .ins
                    .instruction_list
                    .extend(result.ins.instruction_list);
                if let Some(impact) = result.impact {
                    next_branch.impacts.push((pair_target, impact));
                }
                next.push(next_branch);
            }
        }
        branches = next;
    }
    let mut out = Vec::new();
    for branch in branches {
        for instructions in finish_target_secondaries(state, actor, branch.ins, &branch.impacts) {
            out.extend(finalize_move_branch(
                state,
                actor,
                &choice,
                instructions,
                &branch.impacts,
            ));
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
    forced_target: Option<usize>,
    branch_on_damage: bool,
    queued: impl Fn(&State, BattlePosition) -> QueueTarget,
) -> Vec<StateInstructions> {
    let mut attempt = with_focus(state, &actor, |state| {
        prepare_doubles_move(state, &mut choice, actor.side)
    });
    for stopped in &mut attempt.stopped {
        wrap_actor(actor, stopped);
    }
    let Some(mut ready) = attempt.ready else {
        return attempt.stopped;
    };
    wrap_actor(actor, &mut ready);
    state.apply_instructions(&ready.instruction_list);
    let locked = with_focus(state, &actor, |state| {
        doubles_move_is_locked(state, actor.side, &choice)
    });
    let Some(user) = state.active_at(&actor) else {
        state.reverse_instructions(&ready.instruction_list);
        attempt.stopped.push(ready);
        return attempt.stopped;
    };
    let struggle = choice.move_id == Choices::STRUGGLE;
    let sleeping = user.status == PokemonStatus::SLEEP;
    let base_pp = if struggle || locked {
        None
    } else {
        Some((choice.move_index, 1))
    };
    let choices = if choice.move_id == Choices::SLEEPTALK && sleeping {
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
    let move_chance = 1.0 / choices.len() as f32;
    let mut executions = Vec::new();
    for mut choice in choices {
        choice.sleep_talk_move = sleeping && choice.move_id != Choices::SLEEPTALK;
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
            attempt.stopped.push(stopped);
            continue;
        }
        let target_chance = move_chance / targets.len() as f32;
        for targets in targets {
            executions.push((choice.clone(), targets, target_chance));
        }
    }
    state.reverse_instructions(&ready.instruction_list);
    for (choice, targets, chance) in executions {
        let mut start = ready.clone();
        start.update_percentage(chance);
        attempt.stopped.extend(run_target_set(
            state,
            actor,
            choice,
            targets,
            start,
            base_pp,
            branch_on_damage,
            forced_target.is_some(),
            &queued,
        ));
    }
    combine_move_branches(&mut attempt.stopped);
    attempt.stopped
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
        branch_on_damage,
        |_, _| QueueTarget {
            pending: choice.first_move,
            ..QueueTarget::default()
        },
    )
}

fn stop_after_move(turn: &Turn, state: &mut State, branch: &mut Branch) -> bool {
    state.apply_instructions(&branch.ins.instruction_list);
    if state.battle_is_over() != 0.0 {
        state.reverse_instructions(&branch.ins.instruction_list);
        return true;
    }
    let pivoting = (0..4).map(position).any(|position| {
        present(state, &position)
            && with_focus(state, &position, |state| {
                state.get_side_immutable(&position.side).force_switch
            })
    });
    if pivoting {
        for (index, actor) in turn.actors.iter().enumerate() {
            let position = position(index);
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
            let saved = if actor.choice.move_id != Choices::NONE {
                actor.choice.move_id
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
            set_saved_action(state, &mut branch.ins, &position, saved, actor.target);
        }
    }
    state.reverse_instructions(&branch.ins.instruction_list);
    pivoting
}

fn move_step(
    turn: &Turn,
    state: &mut State,
    mut branch: Branch,
    index: usize,
    forced_target: Option<usize>,
    out: &mut Vec<StateInstructions>,
) {
    let position = position(index);
    let actor = match &turn.actors[index] {
        Some(actor) => actor,
        None => return,
    };
    if (actor.mega || actor.tera) && branch.transformed & bit(index) == 0 {
        transform(turn, state, &mut branch, index);
    }
    branch.pending &= !bit(index);
    branch.first.get_or_insert(position.side);

    state.apply_instructions(&branch.ins.instruction_list);
    let active = acts(state, &position, actor);
    let others_pending = turn.actors.iter().enumerate().any(|(other, actor)| {
        branch.pending & bit(other) != 0
            && actor
                .as_ref()
                .is_some_and(|actor| acts(state, &self::position(other), actor))
    });
    let action_start = branch.ins.instruction_list.len();
    let results = if !active {
        state.reverse_instructions(&branch.ins.instruction_list);
        vec![branch.ins.clone()]
    } else if !is_doubles_state(state) {
        state.reverse_instructions(&branch.ins.instruction_list);
        let first = if actor.choice.target == MoveTarget::User {
            others_pending
        } else {
            branch.pending & bit(actor_index(&foe_position(position, 0))) != 0
        };
        resolve_one_active_move(turn, state, &branch, index, first)
    } else {
        let mut choice = actor.choice.clone();
        choice.first_move = others_pending;
        choice.priority = branch.keys[index].priority;
        let results = execute_move(
            state,
            position,
            choice,
            actor.target,
            forced_target,
            turn.branch_on_damage,
            |state, target| {
                let index = actor_index(&target);
                let mut context = QueueTarget::default();
                if let Some(actor) = &turn.actors[index] {
                    context.newly_switched = is_switch(actor) || !acts(state, &target, actor);
                    if !context.newly_switched || is_switch(actor) {
                        context.choice = actor.choice.clone();
                        context.choice.flags.drag = false;
                        context.choice.priority = branch.keys[index].priority;
                    }
                    context.pending = !context.newly_switched && branch.pending & bit(index) != 0;
                }
                context
            },
        );
        state.reverse_instructions(&branch.ins.instruction_list);
        join(
            &branch.ins.instruction_list,
            branch.ins.percentage,
            results,
            &[],
        )
    };
    branch.ins.instruction_list = Vec::new();
    for mut ins in results {
        doubles_after_action(
            state,
            &mut ins,
            action_start,
            position,
            actor.target,
            &actor.choice,
        );
        let mut next = branch.clone();
        next.ins = ins;
        if stop_after_move(turn, state, &mut next) {
            out.push(next.ins);
        } else {
            resolve(turn, state, next, out);
        }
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
                focused_with_live_foe(state, &mut branch.ins, &position, |state, ins| {
                    install_switch(state, actor.choice.switch_id, position.side, ins);
                });
                if cfg!(feature = "gen4") {
                    doubles_entry_hazards(state, &position, &mut branch.ins);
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
        for ins in
            generate_doubles_switch_in(state, std::mem::take(&mut branch.ins), &[position], true)
        {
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

fn finish(turn: &Turn, state: &mut State, mut branch: Branch, out: &mut Vec<StateInstructions>) {
    if matches!(turn.kind, Kind::Replacement | Kind::ResidualSwitch) {
        out.push(branch.ins);
        return;
    }
    let branches = if is_doubles_state(state) {
        state.apply_instructions(&branch.ins.instruction_list);
        let suffixes = add_doubles_end_of_turn_instructions(state);
        state.reverse_instructions(&branch.ins.instruction_list);
        join(
            &branch.ins.instruction_list,
            branch.ins.percentage,
            suffixes,
            &[],
        )
    } else {
        state.apply_instructions(&branch.ins.instruction_list);
        add_end_of_turn_instructions(
            state,
            &mut branch.ins,
            &branch.first.unwrap_or(SideReference::SideOne),
        );
        state.reverse_instructions(&branch.ins.instruction_list);
        vec![branch.ins]
    };
    for mut ins in branches {
        state.apply_instructions(&ins.instruction_list);
        for position in (0..4)
            .map(position)
            .filter(|position| present(state, position))
            .collect::<Vec<_>>()
        {
            set_damage_received(state, &mut ins, position, DamageReceived::default());
        }
        state.reverse_instructions(&ins.instruction_list);
        out.push(ins);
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
        generate_doubles_switch_in(state, std::mem::take(&mut branch.ins), &entrants, true)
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
            if DYNAMIC_ORDER {
                compute_keys(turn, state, &mut next);
            }
            resolve(turn, state, next, out);
        }
    }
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
                for (mut branch, index) in split(branch, candidates, true) {
                    transform(turn, state, &mut branch, index);
                    resolve(turn, state, branch, out);
                }
                return;
            }
            for index in 0..4 {
                if mask(turn, |actor| actor.tera) & !branch.transformed & bit(index) != 0 {
                    transform(turn, state, &mut branch, index);
                }
            }
            branch.phase = Phase::Moves;
            resolve(turn, state, branch, out);
        }
        Phase::Moves => {
            let candidates = ready(turn, state, &mut branch);
            if candidates == 0 {
                return finish(turn, state, branch, out);
            }
            if DYNAMIC_ORDER {
                compute_keys(turn, state, &mut branch);
            }
            let keys = branch.keys;
            for (mut branch, index) in split(branch, candidates, false) {
                let custap = keys[index].custap
                    && (0..4).any(|other| {
                        other != index
                            && candidates & bit(other) != 0
                            && keys[other].priority == keys[index].priority
                    });
                if custap {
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
        // an incomplete or repeated selection, or one outside the preview, changes nothing
        let distinct =
            |selection: &[PokemonIndex; 4]| (0..4).all(|i| !selection[..i].contains(&selection[i]));
        return match (selection(s1), selection(s2)) {
            (Some(s1), Some(s2)) if state.team_preview && distinct(&s1) && distinct(&s2) => {
                preview::generate_instructions_for_vgc_team_preview(state, s1, s2)
            }
            _ => vec![StateInstructions::default()],
        };
    }

    let mut out = resolve_side_actions(state, s1, s2, branch_on_damage);
    if is_doubles_state(state) {
        combine_move_branches(&mut out);
    } else {
        combine_duplicate_instructions(&mut out);
    }
    out
}

fn resolve_side_actions(
    state: &mut State,
    s1: &SideAction,
    s2: &SideAction,
    branch_on_damage: bool,
) -> Vec<StateInstructions> {
    let positions: Vec<BattlePosition> = (0..4)
        .map(position)
        .filter(|position| present(state, position))
        .collect();
    let kind = if positions.iter().any(|position| {
        with_focus(state, position, |state| {
            state.get_side_immutable(&position.side).force_switch
        })
    }) {
        if state.side_one.doubles_effects.residual_switch {
            Kind::ResidualSwitch
        } else {
            Kind::Pivot
        }
    } else if positions.iter().any(|position| {
        let side = state.get_side_immutable(&position.side);
        !side.slot_alive(position.slot) && !side.bench_indices().is_empty()
    }) {
        Kind::Replacement
    } else {
        Kind::Normal
    };

    let mut ins = StateInstructions::default();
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
    let mut actors = [None, None, None, None];
    for position in positions.iter() {
        let slot_choice = [s1, s2][actor_index(position) / 2][position.slot];
        let switching = matches!(slot_choice.choice, MoveChoice::Switch(_));
        actors[actor_index(position)] = match kind {
            Kind::Normal => new_actor(state, position, &slot_choice)
                .filter(|actor| switching || acts(state, position, actor)),
            _ if switching => new_actor(state, position, &slot_choice),
            Kind::Pivot => resume(state, &mut ins, position),
            Kind::Replacement | Kind::ResidualSwitch => None,
        };
    }
    state.reverse_instructions(&ins.instruction_list);

    let turn = Turn {
        kind,
        actors,
        branch_on_damage,
    };
    let mut branch = Branch {
        ins,
        phase: Phase::Switches,
        pending: mask(&turn, |_| true),
        transformed: 0,
        keys: [Key::default(); 4],
        switching: None,
        entrants: 0,
        first: None,
    };
    compute_keys(&turn, state, &mut branch);
    let mut out = Vec::with_capacity(4);
    resolve(&turn, state, branch, &mut out);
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

    #[test]
    fn illegal_and_duplicate_mega_do_not_multiply_transformation_branches() {
        let sc = |choice, target| SlotChoice { choice, target };
        let m0 = PokemonMoveIndex::M0;

        // Two speed-tied illegal MoveMega (no stones) must not split in Phase::Transformations.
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
        let raw = resolve_side_actions(&mut state, &s1, &s2, false);
        assert_eq!(1, raw.len());

        // Duplicate MoveMega on side_one: P0 (faster) megas first, leaving P1 ineligible
        // so P1 must not tie with side_two P0 at speed 100.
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
        let raw = resolve_side_actions(&mut state, &s1, &s2, false);
        assert_eq!(1, raw.len());
    }
}
