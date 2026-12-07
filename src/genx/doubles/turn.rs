use super::focus::{focused, focused_with_live_foe, with_focus};
use super::options::effective_target_category;
use super::targets::MoveTargetCategory;
use crate::choices::{Choice, Choices, Heal, MoveCategory, MoveTarget, VolatileStatus, MOVES};
use crate::decision::SideAction;
use crate::engine::choice_effects::charge_choice_to_volatile;
use crate::engine::doubles::{ally, preview};
use crate::engine::generate_instructions::{
    actor_cannot_move, add_end_of_turn_instructions, after_move_finish,
    combine_duplicate_instructions, decrement_pp, encore_and_taunt_before_move,
    generate_instructions_from_existing_status_conditions, generate_instructions_from_move,
    generate_instructions_from_move_impl, generate_instructions_from_switch, get_effective_speed,
    mega_evolve, modify_choice_priority, push_and_apply, set_last_used_move_as_move,
};
use crate::engine::items::{get_choice_move_disable_instructions, Items};
use crate::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
use crate::instruction::{
    ChangeItemInstruction, Instruction, RemoveVolatileStatusInstruction,
    SetSavedMoveTargetInstruction, SetSecondMoveSwitchOutMoveInstruction, StateInstructions,
    ToggleTerastallizedInstruction,
};
use crate::state::{
    BattlePosition, PokemonIndex, PokemonStatus, PokemonType, SideReference, State,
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
    first: Option<SideReference>,
}

enum Target {
    Foe(usize),
    User(usize),
    Ally,
    Fail,
    Skip,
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
        let speed = get_effective_speed(state, &side_ref);
        let speed = if cfg!(any(feature = "gen4", feature = "champions")) {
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
        };
        let active = state.get_side_immutable(&side_ref).get_active_immutable();
        Key {
            priority: choice.priority,
            custap: active.item == Items::CUSTAPBERRY && active.hp < active.maxhp / 4,
            speed,
        }
    })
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

fn select_target(state: &State, position: &BattlePosition, actor: &Actor) -> Target {
    let foes = state.get_side_immutable(&position.side.get_other_side());
    let side = state.get_side_immutable(&position.side);
    let category = effective_target_category(actor.choice.move_id, &side.pokemon[actor.occupant]);
    let auxiliary = || {
        [position.slot, 1 - position.slot]
            .iter()
            .copied()
            .find(|slot| foes.slot_alive(*slot))
    };
    if category == MoveTargetCategory::SelfTarget
        || (actor.choice.move_id != Choices::CURSE
            && actor.target == SlotTarget::Own(position.slot))
    {
        return Target::User(auxiliary().unwrap_or(0));
    }
    match actor.target {
        SlotTarget::Own(slot) | SlotTarget::Foe(slot) if slot >= 2 => Target::Fail,
        SlotTarget::Own(slot) if actor.choice.move_id != Choices::CURSE => {
            if side.slot_alive(slot) {
                Target::Ally
            } else {
                Target::Fail
            }
        }
        SlotTarget::Foe(slot) if foes.slot_alive(slot) => Target::Foe(slot),
        _ => match auxiliary() {
            Some(slot) => Target::Foe(slot),
            None if actor.choice.target == MoveTarget::User
                || actor.choice.move_id == Choices::NONE =>
            {
                Target::Foe(0)
            }
            None => Target::Fail,
        },
    }
}

fn try_move_without_target(
    state: &mut State,
    branch: &Branch,
    position: &BattlePosition,
    mut choice: Choice,
) -> Vec<StateInstructions> {
    let swaps = state.focus_instructions(position);
    let mut prefix = branch.ins.instruction_list.clone();
    prefix.extend_from_slice(&swaps);
    state.apply_instructions(&prefix);

    let side_ref = position.side;
    let mut attempt = StateInstructions::default();
    let mut results = Vec::new();
    let side = state.get_side_immutable(&side_ref);
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRUANT)
    {
        push_and_apply(
            state,
            &mut attempt,
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref,
                volatile_status: PokemonVolatileStatus::TRUANT,
            }),
        );
    } else {
        let struggle = choice.move_id == Choices::STRUGGLE;
        if struggle {
            encore_and_taunt_before_move::<true>(state, &mut choice, side_ref, &mut attempt);
        } else {
            encore_and_taunt_before_move::<false>(state, &mut choice, side_ref, &mut attempt);
        }
        let side = state.get_side_immutable(&side_ref);
        if choice.flags.charge {
            let volatile_status = charge_choice_to_volatile(&choice.move_id);
            if side.volatile_statuses.contains(&volatile_status) {
                push_and_apply(
                    state,
                    &mut attempt,
                    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                        side_ref,
                        volatile_status,
                    }),
                );
            }
        }
        if !actor_cannot_move(state.get_side_immutable(&side_ref), &choice) {
            generate_instructions_from_existing_status_conditions(
                state,
                &side_ref,
                &choice,
                &mut attempt,
                &mut results,
            );
            let active = state.get_side_immutable(&side_ref).get_active_immutable();
            if !struggle
                && attempt.percentage > 0.0
                && active.status != PokemonStatus::SLEEP
                && active.moves[&choice.move_index].pp > 0
            {
                if matches!(
                    active.item,
                    Items::CHOICEBAND | Items::CHOICESPECS | Items::CHOICESCARF
                ) {
                    for instruction in
                        get_choice_move_disable_instructions(active, &side_ref, &choice.move_id)
                    {
                        push_and_apply(state, &mut attempt, instruction);
                    }
                }
                if state.use_last_used_move {
                    set_last_used_move_as_move(
                        state.get_side(&side_ref),
                        choice.move_index,
                        side_ref,
                        &mut attempt,
                    );
                }
                decrement_pp(
                    state.get_side(&side_ref),
                    side_ref,
                    &choice,
                    false,
                    &mut attempt,
                );
            }
        }
    }
    state.reverse_instructions(&attempt.instruction_list);
    state.reverse_instructions(&prefix);
    if attempt.percentage > 0.0 {
        results.push(attempt);
    }
    join(&prefix, branch.ins.percentage, results, &swaps)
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

fn hit_foe(
    turn: &Turn,
    state: &mut State,
    branch: &Branch,
    index: usize,
    slot: usize,
    first_move: bool,
    targets_user: bool,
) -> Vec<StateInstructions> {
    let attacker = position(index);
    let defender = BattlePosition {
        side: attacker.side.get_other_side(),
        slot,
    };
    let defender_index = actor_index(&defender);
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

    let mut swaps = state.focus_instructions(&attacker);
    swaps.extend(state.focus_instructions(&defender));
    let mut prefix = branch.ins.instruction_list.clone();
    prefix.extend_from_slice(&swaps);
    state.apply_instructions(&prefix);
    if targets_user {
        choice.target = MoveTarget::User;
        choice.flags.protect = false;
    }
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
    // The doubles driver saves the remaining actions on suspension.
    if state.side_one.slot_b.is_some() || state.side_two.slot_b.is_some() {
        for result in &mut results {
            result.instruction_list.retain(|instruction| {
                !matches!(
                    instruction,
                    Instruction::SetSideOneMoveSecondSwitchOutMove(_)
                        | Instruction::SetSideTwoMoveSecondSwitchOutMove(_)
                )
            });
        }
    }
    after_move_finish(state, &mut results);
    state.reverse_instructions(&prefix);
    join(&prefix, branch.ins.percentage, results, &swaps)
}

fn hit_ally(
    turn: &Turn,
    state: &mut State,
    branch: &Branch,
    index: usize,
    first_move: bool,
) -> Vec<StateInstructions> {
    let mut choice = match &turn.actors[index] {
        Some(actor) => actor.choice.clone(),
        None => return vec![branch.ins.clone()],
    };
    choice.priority = branch.keys[index].priority;
    choice.first_move = first_move;
    state.apply_instructions(&branch.ins.instruction_list);
    let results = ally::generate_instructions_against_ally(
        state,
        &position(index),
        &mut choice,
        turn.branch_on_damage,
    );
    state.reverse_instructions(&branch.ins.instruction_list);
    if results.is_empty() {
        return vec![branch.ins.clone()];
    }
    join(
        &branch.ins.instruction_list,
        branch.ins.percentage,
        results,
        &[],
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
    let target = if !acts(state, &position, actor) {
        Target::Skip
    } else if let Some(slot) = forced_target {
        Target::Foe(slot)
    } else {
        select_target(state, &position, actor)
    };
    let others_pending = turn.actors.iter().enumerate().any(|(other, actor)| {
        branch.pending & bit(other) != 0
            && actor
                .as_ref()
                .map_or(false, |actor| acts(state, &self::position(other), actor))
    });
    state.reverse_instructions(&branch.ins.instruction_list);

    let results = match target {
        Target::Skip => vec![branch.ins.clone()],
        Target::Fail => try_move_without_target(state, &branch, &position, actor.choice.clone()),
        Target::User(slot) => hit_foe(turn, state, &branch, index, slot, others_pending, true),
        Target::Foe(slot) => {
            let first_move = if actor.choice.target == MoveTarget::User {
                others_pending
            } else {
                let defender = BattlePosition {
                    side: position.side.get_other_side(),
                    slot,
                };
                branch.pending & bit(actor_index(&defender)) != 0
            };
            hit_foe(turn, state, &branch, index, slot, first_move, false)
        }
        Target::Ally => {
            let ally = BattlePosition {
                side: position.side,
                slot: 1 - position.slot,
            };
            let first_move = branch.pending & bit(actor_index(&ally)) != 0;
            hit_ally(turn, state, &branch, index, first_move)
        }
    };
    branch.ins.instruction_list = Vec::new();
    for ins in results {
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
            focused_with_live_foe(state, &mut branch.ins, &position, |state, ins| {
                generate_instructions_from_switch(state, actor.choice.switch_id, position.side, ins)
            });
        }
        let ended = state.battle_is_over() != 0.0;
        state.reverse_instructions(&branch.ins.instruction_list);
        if ended {
            out.push(branch.ins);
            return;
        }
    }
    resolve(turn, state, branch, out);
}

fn finish(turn: &Turn, state: &mut State, mut branch: Branch, out: &mut Vec<StateInstructions>) {
    if turn.kind != Kind::Replacement {
        state.apply_instructions(&branch.ins.instruction_list);
        add_end_of_turn_instructions(
            state,
            &mut branch.ins,
            &branch.first.unwrap_or(SideReference::SideOne),
        );
        state.reverse_instructions(&branch.ins.instruction_list);
    }
    out.push(branch.ins);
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
            } else if turn.kind == Kind::Replacement {
                finish(turn, state, branch, out);
            } else {
                branch.phase = Phase::Transformations;
                if DYNAMIC_ORDER {
                    compute_keys(turn, state, &mut branch);
                }
                resolve(turn, state, branch, out);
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
    combine_duplicate_instructions(&mut out);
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
        Kind::Pivot
    } else if positions.iter().any(|position| {
        let side = state.get_side_immutable(&position.side);
        !side.slot_alive(position.slot) && !side.bench_indices().is_empty()
    }) {
        Kind::Replacement
    } else {
        Kind::Normal
    };

    let mut ins = StateInstructions::default();
    let mut actors = [None, None, None, None];
    for position in positions.iter() {
        let slot_choice = [s1, s2][actor_index(position) / 2][position.slot];
        let switching = matches!(slot_choice.choice, MoveChoice::Switch(_));
        actors[actor_index(position)] = match kind {
            Kind::Normal => new_actor(state, position, &slot_choice)
                .filter(|actor| switching || acts(state, position, actor)),
            _ if switching => new_actor(state, position, &slot_choice),
            Kind::Pivot => resume(state, &mut ins, position),
            Kind::Replacement => None,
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
