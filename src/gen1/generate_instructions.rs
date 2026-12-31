use super::choice_effects::{
    charge_choice_to_volatile, choice_after_damage_hit, choice_before_move, choice_special_effect,
    is_partial_trapping_move, modify_choice,
};
use super::damage_calc::{calculate_damage, has_fixed_damage, DamageRolls};
use super::state::{MoveChoice, PokemonVolatileStatus};
use crate::choices::{
    Boost, Choice, Choices, Effect, Heal, MoveCategory, MoveTarget, MultiHitMove, Secondary,
    Status, VolatileStatus, MOVES,
};
use crate::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeDamageDealtDamageInstruction,
    ChangeDamageDealtMoveCategoryInstruction, ChangeSideConditionInstruction,
    ChangeStatusInstruction, DamageInstruction, DecrementPPInstruction,
    DecrementRestTurnsInstruction, HealInstruction, Instruction, RemoveVolatileStatusInstruction,
    SetSleepTurnsInstruction, StateInstructions, SwitchInstruction,
};
use crate::state::{
    PartialTrapLock, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonSideCondition,
    PokemonStatus, PokemonType, Side, SideMovesFirst, SideReference, State,
};
use std::cmp;

pub const MAX_SLEEP_TURNS: i8 = 7;
const PARTIAL_TRAP_END_CHANCES: [f32; 4] = [3.0 / 8.0, 3.0 / 5.0, 1.0 / 2.0, 1.0];
const PP_AFTER_UNDERFLOW: i8 = 63;

fn chance_to_wake_up(turns_asleep: i8) -> f32 {
    1.0 / cmp::max(MAX_SLEEP_TURNS - turns_asleep, 1) as f32
}

fn last_damage_changes(state: &State, owner: SideReference, damage: i16) -> Vec<Instruction> {
    if !state.use_damage_dealt {
        return Vec::new();
    }
    [(owner, damage), (owner.get_other_side(), 0)]
        .iter()
        .filter_map(|&(side_ref, damage)| {
            let previous = state.get_side_immutable(&side_ref).damage_dealt.damage;
            (previous != damage).then(|| {
                Instruction::ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction {
                    side_ref,
                    damage_change: damage - previous,
                })
            })
        })
        .collect()
}

fn set_last_damage(
    state: &mut State,
    owner: SideReference,
    damage: i16,
    incoming_instructions: &mut StateInstructions,
) {
    for instruction in last_damage_changes(state, owner, damage) {
        state.apply_one_instruction(&instruction);
        incoming_instructions.instruction_list.push(instruction);
    }
}

fn keeps_last_damage(move_id: Choices) -> bool {
    matches!(
        move_id,
        Choices::CONFUSERAY
            | Choices::CONVERSION
            | Choices::COUNTER
            | Choices::FOCUSENERGY
            | Choices::GLARE
            | Choices::HAZE
            | Choices::LEECHSEED
            | Choices::LIGHTSCREEN
            | Choices::MIMIC
            | Choices::MIST
            | Choices::POISONGAS
            | Choices::POISONPOWDER
            | Choices::RECOVER
            | Choices::REFLECT
            | Choices::REST
            | Choices::SOFTBOILED
            | Choices::SPLASH
            | Choices::STUNSPORE
            | Choices::SUBSTITUTE
            | Choices::SUPERSONIC
            | Choices::TELEPORT
            | Choices::THUNDERWAVE
            | Choices::TOXIC
            | Choices::TRANSFORM
    )
}

fn is_counterable(move_data: &Choice) -> bool {
    matches!(
        move_data.move_type,
        PokemonType::NORMAL | PokemonType::FIGHTING
    ) && move_data.move_id != Choices::COUNTER
        && (move_data.base_power > 0.0
            || matches!(
                move_data.move_id,
                Choices::SEISMICTOSS | Choices::SONICBOOM | Choices::SUPERFANG
            ))
}

fn record_used_move(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    if !state.use_damage_dealt {
        return;
    }
    let move_data = &MOVES[&choice.move_id];
    let charging = move_data.flags.charge && choice.category == MoveCategory::Status;
    if !charging && !keeps_last_damage(choice.move_id) {
        set_last_damage(state, *attacking_side_ref, 0, incoming_instructions);
    }

    let move_category = if is_counterable(move_data) {
        MoveCategory::Physical
    } else {
        MoveCategory::Status
    };
    let previous_move_category = state
        .get_side_immutable(attacking_side_ref)
        .damage_dealt
        .move_category;
    if previous_move_category != move_category {
        let instruction =
            Instruction::ChangeDamageDealtMoveCatagory(ChangeDamageDealtMoveCategoryInstruction {
                side_ref: *attacking_side_ref,
                move_category,
                previous_move_category,
            });
        state.apply_one_instruction(&instruction);
        incoming_instructions.instruction_list.push(instruction);
    }
}

fn counter_damage(
    state: &State,
    attacking_side_ref: &SideReference,
    defender_choice: &Choice,
) -> (i16, i16) {
    let defending_side = state.get_side_immutable(&attacking_side_ref.get_other_side());
    if defender_choice.move_id == Choices::COUNTER
        || defending_side.damage_dealt.move_category != MoveCategory::Physical
        || defending_side.is_semi_invulnerable()
    {
        return (0, 0);
    }
    let last_damage = state.side_one.damage_dealt.damage + state.side_two.damage_dealt.damage;
    let damage = last_damage.saturating_mul(2);
    (damage, damage)
}

fn self_destruct(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> Option<Instruction> {
    let damage_amount = state
        .get_side_immutable(attacking_side_ref)
        .get_active_immutable()
        .hp;
    (matches!(choice.move_id, Choices::EXPLOSION | Choices::SELFDESTRUCT) && damage_amount > 0)
        .then(|| {
            Instruction::Damage(DamageInstruction {
                side_ref: *attacking_side_ref,
                damage_amount,
            })
        })
}

fn substitute_broke(state: &State, attacking_side_ref: &SideReference, hit_sub: bool) -> bool {
    hit_sub
        && !state
            .get_side_immutable(&attacking_side_ref.get_other_side())
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
}

pub fn generate_instructions_from_switch(
    state: &mut State,
    new_pokemon_index: PokemonIndex,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    state.apply_instructions(&incoming_instructions.instruction_list);

    let side = state.get_side(&switching_side_ref);
    if side.force_switch {
        side.force_switch = false;
        match switching_side_ref {
            SideReference::SideOne => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleSideOneForceSwitch);
            }
            SideReference::SideTwo => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleSideTwoForceSwitch);
            }
        }
    }

    state.re_enable_disabled_moves(
        &switching_side_ref,
        &mut incoming_instructions.instruction_list,
    );
    state.remove_volatile_statuses_on_switch(
        &switching_side_ref,
        &mut incoming_instructions.instruction_list,
    );
    for side_ref in [switching_side_ref, switching_side_ref.get_other_side()] {
        set_partial_trap_lock(state, side_ref, None, incoming_instructions);
    }
    state.reset_toxic(
        &switching_side_ref,
        &mut incoming_instructions.instruction_list,
    );
    state.reset_boosts(
        &switching_side_ref,
        &mut incoming_instructions.instruction_list,
    );

    let switch_instruction = Instruction::Switch(SwitchInstruction {
        side_ref: switching_side_ref,
        previous_index: state.get_side(&switching_side_ref).active_index,
        next_index: new_pokemon_index,
    });

    let side = state.get_side(&switching_side_ref);
    side.active_index = new_pokemon_index;
    incoming_instructions
        .instruction_list
        .push(switch_instruction);

    state.reverse_instructions(&incoming_instructions.instruction_list);
}

fn set_partial_trap_lock(
    state: &mut State,
    side_ref: SideReference,
    new_lock: Option<PartialTrapLock>,
    incoming_instructions: &mut StateInstructions,
) {
    let change = state
        .get_side_immutable(&side_ref)
        .partial_trap_lock_change(side_ref, new_lock);
    if let Some(instruction) = change {
        state.apply_one_instruction(&instruction);
        incoming_instructions.instruction_list.push(instruction);
    }
}

fn start_partial_trap(
    state: &mut State,
    choice: &Choice,
    damage: i16,
    attacking_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let target_side = state.get_side_immutable(&attacking_side_ref.get_other_side());
    if is_partial_trapping_move(choice.move_id) && target_side.get_active_immutable().hp > 0 {
        let lock = PartialTrapLock {
            move_index: choice.move_index,
            uses: 1,
            damage,
        };
        set_partial_trap_lock(state, attacking_side_ref, Some(lock), incoming_instructions);
    }
}

fn repeat_partial_trap(
    state: &mut State,
    choice: &Choice,
    lock: PartialTrapLock,
    attacking_side_ref: SideReference,
    mut incoming_instructions: StateInstructions,
    final_instructions: &mut Vec<StateInstructions>,
) {
    generate_instructions_from_damage(
        state,
        choice,
        lock.damage,
        &attacking_side_ref,
        &mut incoming_instructions,
    );
    let (attacking_side, target_side) = state.get_both_sides_immutable(&attacking_side_ref);
    let chance_to_end = if target_side.get_active_immutable().hp == 0 {
        1.0
    } else {
        PARTIAL_TRAP_END_CHANCES[lock.uses as usize - 1]
    };
    let mut trap_ended = incoming_instructions.clone();
    trap_ended.update_percentage(chance_to_end);
    trap_ended
        .instruction_list
        .extend(attacking_side.partial_trap_lock_change(attacking_side_ref, None));
    state.reverse_instructions(&incoming_instructions.instruction_list);
    final_instructions.push(trap_ended);

    if chance_to_end < 1.0 {
        let next_lock = PartialTrapLock {
            uses: lock.uses + 1,
            ..lock
        };
        incoming_instructions.update_percentage(1.0 - chance_to_end);
        incoming_instructions.instruction_list.extend(
            state
                .get_side_immutable(&attacking_side_ref)
                .partial_trap_lock_change(attacking_side_ref, Some(next_lock)),
        );
        final_instructions.push(incoming_instructions);
    }
}

fn get_instructions_from_volatile_statuses(
    state: &mut State,
    attacker_choice: &Choice,
    volatile_status: &VolatileStatus,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let target_side: SideReference;
    match volatile_status.target {
        MoveTarget::Opponent => target_side = attacking_side_reference.get_other_side(),
        MoveTarget::User => target_side = *attacking_side_reference,
    }

    let side = state.get_side(&target_side);
    let affected_pkmn = side.get_active_immutable();
    let mut blocking_volatiles = side.volatile_statuses.clone();
    if volatile_status.volatile_status == PokemonVolatileStatus::CONFUSION
        && attacker_choice.category != MoveCategory::Status
    {
        blocking_volatiles.remove(&PokemonVolatileStatus::SUBSTITUTE);
    }
    if affected_pkmn.volatile_status_can_be_applied(
        &volatile_status.volatile_status,
        &blocking_volatiles,
        attacker_choice.first_move,
    ) {
        let ins = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: target_side,
            volatile_status: volatile_status.volatile_status,
        });

        side.volatile_statuses
            .insert(volatile_status.volatile_status);
        incoming_instructions.instruction_list.push(ins);

        if volatile_status.volatile_status == PokemonVolatileStatus::SUBSTITUTE {
            let affected_pkmn = state.get_side(&target_side).get_active();
            let damage_taken = affected_pkmn.maxhp / 4;
            let ins = Instruction::Damage(DamageInstruction {
                side_ref: target_side,
                damage_amount: damage_taken,
            });
            affected_pkmn.hp -= damage_taken;
            incoming_instructions.instruction_list.push(ins);
        }
    }
}

pub fn add_remove_status_instructions(
    incoming_instructions: &mut StateInstructions,
    pokemon_index: PokemonIndex,
    side_reference: SideReference,
    side: &mut Side,
) {
    let pkmn = &mut side.pokemon[pokemon_index];
    incoming_instructions
        .instruction_list
        .push(Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: side_reference,
            pokemon_index: pokemon_index,
            old_status: pkmn.status,
            new_status: PokemonStatus::NONE,
        }));
    match pkmn.status {
        PokemonStatus::SLEEP => {
            if pkmn.rest_turns > 0 {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::SetRestTurns(SetSleepTurnsInstruction {
                        side_ref: side_reference,
                        pokemon_index,
                        new_turns: 0,
                        previous_turns: pkmn.rest_turns,
                    }));
                pkmn.rest_turns = 0;
            } else if pkmn.sleep_turns > 0 {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                        side_ref: side_reference,
                        pokemon_index,
                        new_turns: 0,
                        previous_turns: pkmn.sleep_turns,
                    }));
                pkmn.sleep_turns = 0;
            }
        }
        _ => {}
    }
    pkmn.status = PokemonStatus::NONE;
}

pub fn immune_to_status(
    state: &State,
    attacker_choice: &Choice,
    status_target: &MoveTarget,
    target_side_ref: &SideReference,
    status: &PokemonStatus,
    from_secondary: bool,
) -> bool {
    let target_side = state.get_side_immutable(target_side_ref);
    let target_pkmn = target_side.get_active_immutable();
    let substitute_blocks = target_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SUBSTITUTE)
        && (from_secondary || matches!(status, PokemonStatus::POISON | PokemonStatus::TOXIC));

    if target_pkmn.status != PokemonStatus::NONE || target_pkmn.hp <= 0 {
        true
    } else if (substitute_blocks || target_side.side_conditions.safeguard > 0)
        && status_target == &MoveTarget::Opponent
    {
        true
    } else {
        match status {
            PokemonStatus::BURN => target_pkmn.has_type(&PokemonType::FIRE),
            PokemonStatus::FREEZE => {
                target_pkmn.has_type(&PokemonType::ICE) || target_side.has_alive_frozen_pokemon()
            }
            PokemonStatus::SLEEP => {
                status_target == &MoveTarget::Opponent
                    && target_side.has_alive_non_rested_sleeping_pkmn()
            }
            PokemonStatus::PARALYZE => {
                from_secondary && target_pkmn.has_type(&attacker_choice.move_type)
            }
            PokemonStatus::POISON | PokemonStatus::TOXIC => {
                target_pkmn.has_type(&PokemonType::POISON)
                    || target_pkmn.has_type(&PokemonType::STEEL)
            }
            _ => false,
        }
    }
}

fn get_instructions_from_status_effects(
    state: &mut State,
    status: &Status,
    attacker_choice: &Choice,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
    hit_sub: bool,
    from_secondary: bool,
) {
    let target_side_ref: SideReference;
    match status.target {
        MoveTarget::Opponent => target_side_ref = attacking_side_reference.get_other_side(),
        MoveTarget::User => target_side_ref = *attacking_side_reference,
    }

    if hit_sub
        || immune_to_status(
            state,
            attacker_choice,
            &status.target,
            &target_side_ref,
            &status.status,
            from_secondary,
        )
    {
        return;
    }

    let target_side = state.get_side(&target_side_ref);
    let target_side_active = target_side.active_index;
    let target_pkmn = target_side.get_active();

    let status_hit_instruction = Instruction::ChangeStatus(ChangeStatusInstruction {
        side_ref: target_side_ref,
        pokemon_index: target_side_active,
        old_status: target_pkmn.status,
        new_status: status.status,
    });
    target_pkmn.status = status.status;
    incoming_instructions
        .instruction_list
        .push(status_hit_instruction);
}

pub fn get_boost_amount(side: &Side, boost: &PokemonBoostableStat, amount: i8) -> i8 {
    let current_boost = side.get_boost_from_boost_enum(boost);
    let delta = current_boost.saturating_add(amount).clamp(-6, 6) - current_boost;
    if matches!(
        boost,
        PokemonBoostableStat::Accuracy | PokemonBoostableStat::Evasion
    ) {
        return delta;
    }
    let active = side.get_active_immutable();
    let divisor = match (boost, active.status) {
        (PokemonBoostableStat::Attack, PokemonStatus::BURN)
            if !side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::GEN1BURNNULLIFY) =>
        {
            2
        }
        (PokemonBoostableStat::Speed, PokemonStatus::PARALYZE)
            if !side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::GEN1PARALYSISNULLIFY) =>
        {
            4
        }
        _ => 1,
    };
    let current_stat = (side.calculate_boosted_stat(*boost) / divisor).max(1);
    if delta > 0 && current_stat == 999 {
        return delta - 1;
    }
    if delta < 0 && current_stat == 1 {
        return delta + 1;
    }
    delta
}

pub fn apply_boost_instruction(
    target_side: &mut Side,
    stat: &PokemonBoostableStat,
    boost: &i8,
    attacking_side_ref: &SideReference,
    target_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) -> bool {
    let mut boost_was_applied = false;
    let target_pkmn = target_side.get_active_immutable();

    if boost != &0
        && !(target_side_ref != attacking_side_ref
            && target_pkmn
                .immune_to_stats_lowered_by_opponent(&stat, &target_side.volatile_statuses))
        && target_pkmn.hp != 0
    {
        let mut boost_amount = *boost;
        boost_amount = get_boost_amount(target_side, &stat, boost_amount);
        if boost_amount != 0 {
            boost_was_applied = true;
            match stat {
                PokemonBoostableStat::Attack => target_side.attack_boost += boost_amount,
                PokemonBoostableStat::Defense => target_side.defense_boost += boost_amount,
                PokemonBoostableStat::SpecialAttack => {
                    target_side.special_attack_boost += boost_amount
                }
                PokemonBoostableStat::SpecialDefense => {
                    target_side.special_defense_boost += boost_amount
                }
                PokemonBoostableStat::Speed => target_side.speed_boost += boost_amount,
                PokemonBoostableStat::Evasion => target_side.evasion_boost += boost_amount,
                PokemonBoostableStat::Accuracy => target_side.accuracy_boost += boost_amount,
            }
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref: *target_side_ref,
                    stat: *stat,
                    amount: boost_amount,
                }));
        }
    }
    boost_was_applied
}

fn get_instructions_from_boosts(
    state: &mut State,
    boosts: &Boost,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let target_side_ref: SideReference;
    match boosts.target {
        MoveTarget::Opponent => target_side_ref = attacking_side_reference.get_other_side(),
        MoveTarget::User => target_side_ref = *attacking_side_reference,
    }
    let boostable_stats = boosts.boosts.get_as_pokemon_boostable();
    for (pkmn_boostable_stat, boost) in boostable_stats.iter().filter(|(_, b)| b != &0) {
        let side = state.get_side(&target_side_ref);
        if apply_boost_instruction(
            side,
            pkmn_boostable_stat,
            boost,
            attacking_side_reference,
            &target_side_ref,
            incoming_instructions,
        ) {
            if pkmn_boostable_stat == &PokemonBoostableStat::Attack
                && side.get_active_immutable().status == PokemonStatus::BURN
                && attacking_side_reference == &target_side_ref
                && !side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::GEN1BURNNULLIFY)
            {
                let burn_nullify_ins =
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: *attacking_side_reference,
                        volatile_status: PokemonVolatileStatus::GEN1BURNNULLIFY,
                    });
                state.apply_one_instruction(&burn_nullify_ins);
                incoming_instructions
                    .instruction_list
                    .push(burn_nullify_ins);
            } else if pkmn_boostable_stat == &PokemonBoostableStat::Speed
                && side.get_active_immutable().status == PokemonStatus::PARALYZE
                && attacking_side_reference == &target_side_ref
                && !side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::GEN1PARALYSISNULLIFY)
            {
                let paralysis_nullify_ins =
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: *attacking_side_reference,
                        volatile_status: PokemonVolatileStatus::GEN1PARALYSISNULLIFY,
                    });
                state.apply_one_instruction(&paralysis_nullify_ins);
                incoming_instructions
                    .instruction_list
                    .push(paralysis_nullify_ins);
            }
        }
    }
}

fn get_instructions_from_secondaries(
    state: &mut State,
    attacker_choice: &Choice,
    secondaries: &Vec<Secondary>,
    side_reference: &SideReference,
    incoming_instructions: StateInstructions,
    hit_sub: bool,
    sub_broke: bool,
) -> Vec<StateInstructions> {
    let mut return_instruction_list = Vec::with_capacity(4);
    return_instruction_list.push(incoming_instructions);

    for secondary in secondaries {
        if secondary.target == MoveTarget::Opponent
            && hit_sub
            && (sub_broke
                || secondary.effect != Effect::VolatileStatus(PokemonVolatileStatus::CONFUSION))
        {
            continue;
        }
        let secondary_percent_hit = (secondary.chance / 100.0).min(1.0);

        let mut i = 0;
        while i < return_instruction_list.len() {
            let mut secondary_hit_instructions = return_instruction_list.remove(i);

            if secondary_percent_hit < 1.0 {
                let mut secondary_miss_instructions = secondary_hit_instructions.clone();
                secondary_miss_instructions.update_percentage(1.0 - secondary_percent_hit);
                return_instruction_list.insert(i, secondary_miss_instructions);
                i += 1;
            }

            if secondary_percent_hit > 0.0 {
                secondary_hit_instructions.update_percentage(secondary_percent_hit);

                state.apply_instructions(&secondary_hit_instructions.instruction_list);
                match &secondary.effect {
                    Effect::VolatileStatus(volatile_status) => {
                        get_instructions_from_volatile_statuses(
                            state,
                            attacker_choice,
                            &VolatileStatus {
                                target: secondary.target.clone(),
                                volatile_status: volatile_status.clone(),
                            },
                            side_reference,
                            &mut secondary_hit_instructions,
                        );
                    }
                    Effect::Boost(boost) => {
                        get_instructions_from_boosts(
                            state,
                            &Boost {
                                target: secondary.target.clone(),
                                boosts: boost.clone(),
                            },
                            side_reference,
                            &mut secondary_hit_instructions,
                        );
                    }
                    Effect::Status(status) => {
                        get_instructions_from_status_effects(
                            state,
                            &Status {
                                target: secondary.target.clone(),
                                status: status.clone(),
                            },
                            attacker_choice,
                            side_reference,
                            &mut secondary_hit_instructions,
                            hit_sub,
                            true,
                        );
                    }
                    Effect::Heal(heal_amount) => {
                        get_instructions_from_heal(
                            state,
                            &Heal {
                                target: secondary.target.clone(),
                                amount: *heal_amount,
                            },
                            side_reference,
                            &mut secondary_hit_instructions,
                        );
                    }
                    Effect::RemoveItem => {}
                }
                state.reverse_instructions(&secondary_hit_instructions.instruction_list);
                return_instruction_list.insert(i, secondary_hit_instructions);
                i += 1;
            }
        }
    }

    return_instruction_list
}

fn get_instructions_from_heal(
    state: &mut State,
    heal: &Heal,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let target_side_ref: SideReference;
    match heal.target {
        MoveTarget::Opponent => target_side_ref = attacking_side_reference.get_other_side(),
        MoveTarget::User => target_side_ref = *attacking_side_reference,
    }

    let target_pkmn = state.get_side(&target_side_ref).get_active();

    let mut health_recovered = (heal.amount * target_pkmn.maxhp as f32) as i16;
    let final_health = target_pkmn.hp + health_recovered;
    if final_health > target_pkmn.maxhp {
        health_recovered -= final_health - target_pkmn.maxhp;
    } else if final_health < 0 {
        health_recovered -= final_health;
    }

    if health_recovered != 0 {
        let ins = Instruction::Heal(HealInstruction {
            side_ref: target_side_ref,
            heal_amount: health_recovered,
        });
        target_pkmn.hp += health_recovered;
        incoming_instructions.instruction_list.push(ins);
    }
}

fn check_move_hit_or_miss(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    damage: Option<(i16, i16)>,
    incoming_instructions: &mut StateInstructions,
    frozen_instructions: &mut Vec<StateInstructions>,
) {
    let attacking_side = state.get_side_immutable(attacking_side_ref);
    let attacking_pokemon = attacking_side.get_active_immutable();

    let defending_side = state.get_side_immutable(&attacking_side_ref.get_other_side());
    let accuracy_stage = attacking_side.accuracy_boost.clamp(-6, 6);
    let evasion_stage = defending_side.evasion_boost.clamp(-6, 6);
    let percent_hit = if Some((0, 0)) == damage {
        0.0
    } else if choice.accuracy > 0.0
        && choice.accuracy.is_finite()
        && choice.aims_at_opponent()
        && (accuracy_stage != 0 || evasion_stage != 0)
    {
        let factors = [25, 28, 33, 40, 50, 66, 100, 150, 200, 250, 300, 350, 400];
        let accuracy = (f64::from(choice.accuracy) * 255.0 / 100.0).floor();
        let accuracy =
            (accuracy * (f64::from(factors[(accuracy_stage + 6) as usize]) / 100.0)).floor();
        let accuracy =
            (accuracy * (f64::from(factors[(6 - evasion_stage) as usize]) / 100.0)).floor();
        accuracy.clamp(1.0, 255.0) as f32 / 256.0
    } else {
        (choice.accuracy / 100.0).min(1.0)
    };

    if percent_hit < 1.0 {
        let mut move_missed_instruction = incoming_instructions.clone();
        move_missed_instruction.update_percentage(1.0 - percent_hit);
        if percent_hit > 0.0 {
            move_missed_instruction
                .instruction_list
                .extend(last_damage_changes(state, *attacking_side_ref, 0));
        }
        move_missed_instruction
            .instruction_list
            .extend(self_destruct(state, choice, attacking_side_ref));
        if let Some(crash_fraction) = choice.crash {
            let crash_amount = (attacking_pokemon.maxhp as f32 * crash_fraction) as i16;
            let crash_instruction = Instruction::Damage(DamageInstruction {
                side_ref: *attacking_side_ref,
                damage_amount: cmp::min(crash_amount, attacking_pokemon.hp),
            });

            move_missed_instruction
                .instruction_list
                .push(crash_instruction);
        }

        frozen_instructions.push(move_missed_instruction);
    }
    incoming_instructions.update_percentage(percent_hit);
}

fn generate_instructions_from_damage(
    state: &mut State,
    choice: &Choice,
    calculated_damage: i16,
    attacking_side_ref: &SideReference,
    mut incoming_instructions: &mut StateInstructions,
) -> bool {
    let mut hit_sub = false;
    let attacking_side = state.get_side(attacking_side_ref);
    let attacking_pokemon = attacking_side.get_active();

    if calculated_damage <= 0 {
        if let Some(crash_fraction) = choice.crash {
            let crash_amount = (attacking_pokemon.maxhp as f32 * crash_fraction) as i16;
            let damage_taken = cmp::min(crash_amount, attacking_pokemon.hp);
            let crash_instruction = Instruction::Damage(DamageInstruction {
                side_ref: *attacking_side_ref,
                damage_amount: damage_taken,
            });
            attacking_pokemon.hp -= damage_taken;
            incoming_instructions
                .instruction_list
                .push(crash_instruction);
        }
        return hit_sub;
    }

    let percent_hit = (choice.accuracy / 100.0).min(1.0);
    if percent_hit > 0.0 {
        let defending_side = state.get_side(&attacking_side_ref.get_other_side());
        let damage_dealt;
        let last_damage;
        if defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
        {
            last_damage = calculated_damage;
            damage_dealt = cmp::min(calculated_damage, defending_side.substitute_health);
            let substitute_damage_dealt = cmp::min(calculated_damage, damage_dealt);
            let substitute_instruction = Instruction::DamageSubstitute(DamageInstruction {
                side_ref: attacking_side_ref.get_other_side(),
                damage_amount: substitute_damage_dealt,
            });
            defending_side.substitute_health -= substitute_damage_dealt;
            incoming_instructions
                .instruction_list
                .push(substitute_instruction);

            if defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
                && defending_side.substitute_health == 0
            {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: attacking_side_ref.get_other_side(),
                            volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                        },
                    ));
                defending_side
                    .volatile_statuses
                    .remove(&PokemonVolatileStatus::SUBSTITUTE);
            }

            hit_sub = true;
        } else {
            let defending_pokemon = defending_side.get_active();
            damage_dealt = cmp::min(calculated_damage, defending_pokemon.hp);
            last_damage = damage_dealt;
            if damage_dealt != 0 {
                let damage_instruction = Instruction::Damage(DamageInstruction {
                    side_ref: attacking_side_ref.get_other_side(),
                    damage_amount: damage_dealt,
                });
                defending_pokemon.hp -= damage_dealt;
                incoming_instructions
                    .instruction_list
                    .push(damage_instruction);
            }
        }
        if last_damage != 0 {
            set_last_damage(
                state,
                *attacking_side_ref,
                last_damage,
                incoming_instructions,
            );
        }
        if substitute_broke(state, attacking_side_ref, hit_sub) {
            return hit_sub;
        }

        if let Some(drain_fraction) = choice.drain {
            let drain_amount = (damage_dealt as f32 * drain_fraction) as i16;
            set_last_damage(
                state,
                *attacking_side_ref,
                cmp::max(drain_amount, 1),
                incoming_instructions,
            );
            let attacking_pokemon = state.get_side(attacking_side_ref).get_active();
            let heal_amount =
                cmp::min(drain_amount, attacking_pokemon.maxhp - attacking_pokemon.hp);
            if heal_amount != 0 {
                let drain_instruction = Instruction::Heal(HealInstruction {
                    side_ref: *attacking_side_ref,
                    heal_amount: heal_amount,
                });
                attacking_pokemon.hp += heal_amount;
                incoming_instructions
                    .instruction_list
                    .push(drain_instruction);
            }
        }

        let attacking_pokemon = state.get_side(attacking_side_ref).get_active();
        if let Some(recoil_fraction) = choice.recoil {
            let recoil_amount = (damage_dealt as f32 * recoil_fraction) as i16;
            let damage_amount = cmp::min(recoil_amount, attacking_pokemon.hp);
            let recoil_instruction = Instruction::Damage(DamageInstruction {
                side_ref: *attacking_side_ref,
                damage_amount: damage_amount,
            });
            attacking_pokemon.hp -= damage_amount;
            incoming_instructions
                .instruction_list
                .push(recoil_instruction);
        }
        choice_after_damage_hit(
            state,
            &choice,
            attacking_side_ref,
            &mut incoming_instructions,
            hit_sub,
        );
    }
    hit_sub
}

fn move_has_no_effect(state: &State, choice: &Choice, attacking_side_ref: &SideReference) -> bool {
    let (_attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let defender = defending_side.get_active_immutable();
    if choice.move_type == PokemonType::ELECTRIC
        && choice.target == MoveTarget::Opponent
        && defender.has_type(&PokemonType::GROUND)
    {
        return true;
    }
    false
}

fn traps_without_damage(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> bool {
    let target_side = state.get_side_immutable(&attacking_side_ref.get_other_side());
    is_partial_trapping_move(choice.move_id)
        && choice.move_type == PokemonType::NORMAL
        && target_side
            .get_active_immutable()
            .has_type(&PokemonType::GHOST)
        && !target_side.is_semi_invulnerable()
}

fn cannot_use_move(state: &State, attacking_side_ref: &SideReference) -> bool {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    if defending_side.get_active_immutable().hp == 0 {
        return true;
    } else if attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::FLINCH)
    {
        return true;
    }
    false
}

fn foe_has_fainted(
    state: &mut State,
    side_ref: &SideReference,
    incoming_instructions: &StateInstructions,
) -> bool {
    state.apply_instructions(&incoming_instructions.instruction_list);
    let has_fainted = state.get_side(&side_ref.get_other_side()).get_active().hp == 0;
    state.reverse_instructions(&incoming_instructions.instruction_list);
    has_fainted
}

pub fn before_move(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    choice_before_move(state, choice, attacking_side, incoming_instructions);
    modify_choice(state, choice, defender_choice, attacking_side);

    let (attacking_side, _defending_side) = state.get_both_sides_immutable(attacking_side);
    if choice.flags.charge {
        let charge_volatile_status = charge_choice_to_volatile(&choice.move_id);
        if !attacking_side
            .volatile_statuses
            .contains(&charge_volatile_status)
        {
            choice.remove_all_effects();
            choice.accuracy = f32::INFINITY;
            choice.volatile_status = Some(VolatileStatus {
                target: MoveTarget::User,
                volatile_status: charge_volatile_status,
            });
        }
    }
}

fn generate_instructions_from_existing_status_conditions(
    state: &mut State,
    attacking_side_ref: &SideReference,
    incoming_instructions: &mut StateInstructions,
    final_instructions: &mut Vec<StateInstructions>,
) -> Option<StateInstructions> {
    let (attacking_side, _defending_side) = state.get_both_sides(attacking_side_ref);
    let current_active_index = attacking_side.active_index;
    let attacker_active = attacking_side.get_active();
    match attacker_active.status {
        PokemonStatus::FREEZE => {
            final_instructions.push(incoming_instructions.clone());
            incoming_instructions.update_percentage(0.0);
        }
        PokemonStatus::SLEEP => match attacker_active.rest_turns {
            0 => {
                let current_sleep_turns = attacker_active.sleep_turns;
                let chance_to_wake = chance_to_wake_up(current_sleep_turns);
                if chance_to_wake == 1.0 {
                    attacker_active.status = PokemonStatus::NONE;
                    attacker_active.sleep_turns = 0;
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                            side_ref: *attacking_side_ref,
                            pokemon_index: current_active_index,
                            old_status: PokemonStatus::SLEEP,
                            new_status: PokemonStatus::NONE,
                        }));
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                            side_ref: *attacking_side_ref,
                            pokemon_index: current_active_index,
                            new_turns: 0,
                            previous_turns: current_sleep_turns,
                        }));
                    final_instructions.push(incoming_instructions.clone());
                    incoming_instructions.update_percentage(0.0);
                } else {
                    let mut still_asleep_instruction = incoming_instructions.clone();
                    still_asleep_instruction.update_percentage(1.0 - chance_to_wake);
                    still_asleep_instruction
                        .instruction_list
                        .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                            side_ref: *attacking_side_ref,
                            pokemon_index: current_active_index,
                            new_turns: current_sleep_turns + 1,
                            previous_turns: current_sleep_turns,
                        }));
                    final_instructions.push(still_asleep_instruction);

                    incoming_instructions.update_percentage(chance_to_wake);
                    attacker_active.status = PokemonStatus::NONE;
                    attacker_active.sleep_turns = 0;
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                            side_ref: *attacking_side_ref,
                            pokemon_index: current_active_index,
                            old_status: PokemonStatus::SLEEP,
                            new_status: PokemonStatus::NONE,
                        }));
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                            side_ref: *attacking_side_ref,
                            pokemon_index: current_active_index,
                            new_turns: 0,
                            previous_turns: current_sleep_turns,
                        }));
                    final_instructions.push(incoming_instructions.clone());
                    incoming_instructions.update_percentage(0.0);
                }
                return None;
            }
            1 => {
                attacker_active.status = PokemonStatus::NONE;
                attacker_active.rest_turns -= 1;
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: *attacking_side_ref,
                        pokemon_index: current_active_index,
                        old_status: PokemonStatus::SLEEP,
                        new_status: PokemonStatus::NONE,
                    }));
                incoming_instructions
                    .instruction_list
                    .push(Instruction::DecrementRestTurns(
                        DecrementRestTurnsInstruction {
                            side_ref: *attacking_side_ref,
                        },
                    ));
                final_instructions.push(incoming_instructions.clone());
                incoming_instructions.update_percentage(0.0);
            }
            2 | 3 => {
                attacker_active.rest_turns -= 1;
                incoming_instructions
                    .instruction_list
                    .push(Instruction::DecrementRestTurns(
                        DecrementRestTurnsInstruction {
                            side_ref: *attacking_side_ref,
                        },
                    ));
            }
            _ => panic!("Invalid rest_turns value: {}", attacker_active.rest_turns),
        },
        _ => {}
    }

    let confused = incoming_instructions.percentage > 0.0
        && attacking_side.get_active_immutable().status != PokemonStatus::SLEEP
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::CONFUSION);
    let mut confusion_ended = None;
    if confused {
        confusion_ended = state.count_confused_attempt(*attacking_side_ref, incoming_instructions);
    }
    let attacking_side = state.get_side(attacking_side_ref);
    if confused
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::CONFUSION)
    {
        let mut hit_yourself_instruction = incoming_instructions.clone();
        hit_yourself_instruction.update_percentage(0.50);

        let attacking_stat = attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
        let defending_stat = attacking_side.calculate_boosted_stat(PokemonBoostableStat::Defense);

        let attacker_active = attacking_side.get_active();
        let mut damage_dealt = 2.0 * attacker_active.level as f32;
        damage_dealt = damage_dealt.floor() / 5.0;
        damage_dealt = damage_dealt.floor() + 2.0;
        damage_dealt = damage_dealt.floor() * 40.0;
        damage_dealt = damage_dealt * attacking_stat as f32 / defending_stat as f32;
        damage_dealt = damage_dealt.floor() / 50.0;
        damage_dealt = damage_dealt.floor() + 2.0;
        if attacker_active.status == PokemonStatus::BURN {
            damage_dealt /= 2.0;
        }

        let damage_dealt = damage_dealt as i16;
        let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
        if !attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
        {
            hit_yourself_instruction
                .instruction_list
                .push(Instruction::Damage(DamageInstruction {
                    side_ref: *attacking_side_ref,
                    damage_amount: cmp::min(damage_dealt, attacking_side.get_active_immutable().hp),
                }));
        } else if defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
        {
            let substitute_damage = cmp::min(damage_dealt, defending_side.substitute_health);
            hit_yourself_instruction
                .instruction_list
                .push(Instruction::DamageSubstitute(DamageInstruction {
                    side_ref: attacking_side_ref.get_other_side(),
                    damage_amount: substitute_damage,
                }));
            if substitute_damage == defending_side.substitute_health {
                hit_yourself_instruction
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: attacking_side_ref.get_other_side(),
                            volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                        },
                    ));
            }
        }
        hit_yourself_instruction
            .instruction_list
            .extend(last_damage_changes(
                state,
                *attacking_side_ref,
                damage_dealt,
            ));
        hit_yourself_instruction
            .instruction_list
            .extend(attacking_side.partial_trap_lock_change(*attacking_side_ref, None));

        final_instructions.push(hit_yourself_instruction);

        incoming_instructions.update_percentage(0.50);
    }

    let attacking_side = state.get_side_immutable(attacking_side_ref);
    if attacking_side.get_active_immutable().status == PokemonStatus::PARALYZE {
        for attempt in std::iter::once(&mut *incoming_instructions).chain(&mut confusion_ended) {
            let mut fully_paralyzed_instruction = attempt.clone();
            fully_paralyzed_instruction.update_percentage(0.25);
            fully_paralyzed_instruction
                .instruction_list
                .extend(attacking_side.partial_trap_lock_change(*attacking_side_ref, None));
            final_instructions.push(fully_paralyzed_instruction);
            attempt.update_percentage(0.75);
        }
    }
    confusion_ended
}

fn must_recharge(state: &State, side_ref: &SideReference) -> bool {
    state
        .get_side_immutable(side_ref)
        .volatile_statuses
        .contains(&PokemonVolatileStatus::MUSTRECHARGE)
}

fn recharging_move(state: &State, side_ref: &SideReference) -> Option<Choice> {
    let active = state.get_side_immutable(side_ref).get_active_immutable();
    let mut moves = active.moves.into_iter();
    while let Some(known_move) = moves.next() {
        if known_move.choice.flags.recharge {
            let mut choice = known_move.choice.clone();
            choice.move_index = moves.pokemon_move_index;
            choice.first_move = false;
            return Some(choice);
        }
    }
    None
}

pub fn generate_instructions_from_move(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: SideReference,
    mut incoming_instructions: StateInstructions,
    mut final_instructions: &mut Vec<StateInstructions>,
    _branch_if_roll_kills: bool,
) {
    if choice.category == MoveCategory::Switch {
        if choice.first_move || !foe_has_fainted(state, &attacking_side, &incoming_instructions) {
            generate_instructions_from_switch(
                state,
                choice.switch_id,
                attacking_side,
                &mut incoming_instructions,
            );
        }
        final_instructions.push(incoming_instructions);
        return;
    }

    if choice.move_id == Choices::NONE {
        let foe_side = attacking_side.get_other_side();
        let foe_must_switch = state.get_side_immutable(&foe_side).must_switch();
        let started_recharging = must_recharge(state, &attacking_side);
        state.apply_instructions(&incoming_instructions.instruction_list);
        let still_recharging = must_recharge(state, &attacking_side);
        let recharge_waits = !state
            .get_side_immutable(&attacking_side)
            .volatile_statuses
            .contains(&PokemonVolatileStatus::FLINCH)
            && (foe_must_switch
                || state
                    .get_side_immutable(&foe_side)
                    .get_active_immutable()
                    .hp
                    == 0);
        state.reverse_instructions(&incoming_instructions.instruction_list);
        if still_recharging {
            if !recharge_waits {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: attacking_side,
                            volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
                        },
                    ));
            }
        } else if started_recharging {
            if let Some(repeated_choice) = recharging_move(state, &attacking_side) {
                *choice = repeated_choice;
            }
        }
    }

    if choice.move_id == Choices::NONE {
        final_instructions.push(incoming_instructions);
        return;
    }

    state.apply_instructions(&incoming_instructions.instruction_list);

    if state
        .get_side_immutable(&attacking_side)
        .get_active_immutable()
        .hp
        == 0
    {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        final_instructions.push(incoming_instructions);
        return;
    }

    if state
        .get_side_immutable(&attacking_side)
        .immobilized_by_partial_trap()
    {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        final_instructions.push(incoming_instructions);
        return;
    }

    if choice.flags.charge {
        let side = state.get_side(&attacking_side);
        let volatile_status = charge_choice_to_volatile(&choice.move_id);
        if side.volatile_statuses.contains(&volatile_status) {
            choice.flags.charge = false;
            let instruction = Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: attacking_side,
                volatile_status: volatile_status,
            });
            incoming_instructions.instruction_list.push(instruction);
            side.volatile_statuses.remove(&volatile_status);
        }
    }

    if cannot_use_move(state, &attacking_side) {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        final_instructions.push(incoming_instructions);
        return;
    }

    before_move(
        state,
        choice,
        defender_choice,
        &attacking_side,
        &mut incoming_instructions,
    );
    if incoming_instructions.percentage == 0.0 {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        return;
    }

    let repeats_partial_trap = state.partial_trap_lock(&attacking_side).is_some();
    let attacker_side = state.get_side(&attacking_side);
    let active = attacker_side.get_active();
    let used_move = &mut active.moves[&choice.move_index];
    if used_move.pp < 10 && !repeats_partial_trap {
        let pp_decrement_amount = if used_move.pp == 0 && !used_move.choice.flags.charge {
            -PP_AFTER_UNDERFLOW
        } else {
            1
        };
        incoming_instructions
            .instruction_list
            .push(Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: attacking_side,
                move_index: choice.move_index,
                amount: pp_decrement_amount,
            }));
        used_move.pp -= pp_decrement_amount;
    }

    let attacker_started_asleep = state
        .get_side_immutable(&attacking_side)
        .get_active_immutable()
        .status
        == PokemonStatus::SLEEP;
    let confusion_ended = generate_instructions_from_existing_status_conditions(
        state,
        &attacking_side,
        &mut incoming_instructions,
        &mut final_instructions,
    );
    if attacker_started_asleep {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        if incoming_instructions.percentage > 0.0 {
            final_instructions.push(incoming_instructions);
        }
        return;
    }

    if let Some(ended) = confusion_ended {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        state.apply_instructions(&ended.instruction_list);
        generate_instructions_after_status_checks(
            state,
            &mut choice.clone(),
            defender_choice,
            attacking_side,
            ended,
            final_instructions,
        );
        state.apply_instructions(&incoming_instructions.instruction_list);
    }
    generate_instructions_after_status_checks(
        state,
        choice,
        defender_choice,
        attacking_side,
        incoming_instructions,
        final_instructions,
    );
}

fn generate_instructions_after_status_checks(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: SideReference,
    mut incoming_instructions: StateInstructions,
    mut final_instructions: &mut Vec<StateInstructions>,
) {
    record_used_move(state, choice, &attacking_side, &mut incoming_instructions);
    if let Some(lock) = state.partial_trap_lock(&attacking_side) {
        repeat_partial_trap(
            state,
            choice,
            lock,
            attacking_side,
            incoming_instructions,
            final_instructions,
        );
        return;
    }
    if move_has_no_effect(state, &choice, &attacking_side) {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        final_instructions.push(incoming_instructions);
        return;
    }
    choice_special_effect(
        state,
        &choice,
        &defender_choice,
        &attacking_side,
        &mut incoming_instructions,
    );
    let damage = if choice.move_id == Choices::COUNTER {
        Some(counter_damage(state, &attacking_side, defender_choice))
    } else {
        calculate_damage(state, &attacking_side, &choice, DamageRolls::Average)
    };
    check_move_hit_or_miss(
        state,
        &choice,
        &attacking_side,
        damage.filter(|_| !traps_without_damage(state, choice, &attacking_side)),
        &mut incoming_instructions,
        &mut final_instructions,
    );

    if incoming_instructions.percentage == 0.0 {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        return;
    }

    let hit_count;
    match choice.multi_hit() {
        MultiHitMove::None => {
            hit_count = 1;
        }
        MultiHitMove::DoubleHit => {
            hit_count = 2;
        }
        MultiHitMove::TripleHit => {
            hit_count = 3;
        }
        MultiHitMove::TwoToFiveHits => {
            hit_count = 3;
        }
        _ => {
            hit_count = 1;
        }
    }
    let mut hit_sub: bool = false;

    let (mut average_damage, mut average_crit_damage) = (0, 0);
    let does_damage;
    if let Some((regular_damage, crit_damage)) = damage {
        average_damage = regular_damage;
        average_crit_damage = crit_damage;
        does_damage = true
    } else {
        does_damage = false;
    }

    let (attacker_side, defender_side) = state.get_both_sides(&attacking_side);
    let crit_instructions: Option<StateInstructions>;

    if average_damage < defender_side.get_active().hp
        && !has_fixed_damage(choice.move_id)
        && choice.move_id != Choices::COUNTER
    {
        let crit_rate = attacker_side.get_active().crit_rate(&choice.move_id);
        let mut crit = incoming_instructions.clone();
        crit.update_percentage(crit_rate);
        crit_instructions = Some(crit);
        incoming_instructions.update_percentage(1.0 - crit_rate);
    } else {
        crit_instructions = None
    }

    if incoming_instructions.percentage != 0.0 {
        for _ in 0..hit_count {
            if does_damage {
                hit_sub = generate_instructions_from_damage(
                    state,
                    &choice,
                    average_damage,
                    &attacking_side,
                    &mut incoming_instructions,
                );
            }
            if let Some(volatile_status) = &choice.volatile_status {
                get_instructions_from_volatile_statuses(
                    state,
                    &choice,
                    volatile_status,
                    &attacking_side,
                    &mut incoming_instructions,
                );
            }
            start_partial_trap(
                state,
                choice,
                average_damage,
                attacking_side,
                &mut incoming_instructions,
            );
            if let Some(status) = &choice.status {
                get_instructions_from_status_effects(
                    state,
                    status,
                    choice,
                    &attacking_side,
                    &mut incoming_instructions,
                    hit_sub,
                    false,
                );
            }
            if let Some(heal) = &choice.heal {
                get_instructions_from_heal(
                    state,
                    heal,
                    &attacking_side,
                    &mut incoming_instructions,
                );
            }
            if substitute_broke(state, &attacking_side, hit_sub) {
                break;
            }
        }
        let sub_broke = substitute_broke(state, &attacking_side, hit_sub);
        if !sub_broke {
            if let Some(instruction) = self_destruct(state, choice, &attacking_side) {
                state.apply_one_instruction(&instruction);
                incoming_instructions.instruction_list.push(instruction);
            }
        }
        if let Some(boost) = &choice.boost {
            get_instructions_from_boosts(state, boost, &attacking_side, &mut incoming_instructions);
        }

        if let Some(secondaries_vec) = &choice.secondaries {
            state.reverse_instructions(&incoming_instructions.instruction_list);
            let instructions_vec_after_secondaries = get_instructions_from_secondaries(
                state,
                &choice,
                secondaries_vec,
                &attacking_side,
                incoming_instructions,
                hit_sub,
                sub_broke,
            );
            final_instructions.extend(instructions_vec_after_secondaries);
        } else {
            state.reverse_instructions(&incoming_instructions.instruction_list);
            final_instructions.push(incoming_instructions);
        }
    } else {
        state.reverse_instructions(&incoming_instructions.instruction_list);
    }

    if let Some(mut crit_instructions) = crit_instructions {
        if crit_instructions.percentage != 0.0 {
            state.apply_instructions(&crit_instructions.instruction_list);
            for _ in 0..hit_count {
                if does_damage {
                    hit_sub = generate_instructions_from_damage(
                        state,
                        &choice,
                        average_crit_damage,
                        &attacking_side,
                        &mut crit_instructions,
                    );
                }
                if let Some(volatile_status) = &choice.volatile_status {
                    get_instructions_from_volatile_statuses(
                        state,
                        &choice,
                        volatile_status,
                        &attacking_side,
                        &mut crit_instructions,
                    );
                }
                start_partial_trap(
                    state,
                    choice,
                    average_crit_damage,
                    attacking_side,
                    &mut crit_instructions,
                );
                if let Some(status) = &choice.status {
                    get_instructions_from_status_effects(
                        state,
                        status,
                        choice,
                        &attacking_side,
                        &mut crit_instructions,
                        hit_sub,
                        false,
                    );
                }
                if let Some(heal) = &choice.heal {
                    get_instructions_from_heal(
                        state,
                        heal,
                        &attacking_side,
                        &mut crit_instructions,
                    );
                }
                if substitute_broke(state, &attacking_side, hit_sub) {
                    break;
                }
            }

            let sub_broke = substitute_broke(state, &attacking_side, hit_sub);
            if !sub_broke {
                if let Some(instruction) = self_destruct(state, choice, &attacking_side) {
                    state.apply_one_instruction(&instruction);
                    crit_instructions.instruction_list.push(instruction);
                }
            }
            if let Some(boost) = &choice.boost {
                get_instructions_from_boosts(state, boost, &attacking_side, &mut crit_instructions);
            }
            if let Some(secondaries_vec) = &choice.secondaries {
                state.reverse_instructions(&crit_instructions.instruction_list);
                let instructions_vec_after_secondaries = get_instructions_from_secondaries(
                    state,
                    &choice,
                    secondaries_vec,
                    &attacking_side,
                    crit_instructions,
                    hit_sub,
                    sub_broke,
                );
                final_instructions.extend(instructions_vec_after_secondaries);
            } else {
                state.reverse_instructions(&crit_instructions.instruction_list);
                final_instructions.push(crit_instructions);
            }
        }
    }

    combine_duplicate_instructions(&mut final_instructions);
    return;
}

fn combine_duplicate_instructions(list_of_instructions: &mut Vec<StateInstructions>) {
    for i in 0..list_of_instructions.len() {
        let mut j = i + 1;
        while j < list_of_instructions.len() {
            if list_of_instructions[i].instruction_list == list_of_instructions[j].instruction_list
            {
                list_of_instructions[i].percentage += list_of_instructions[j].percentage;
                list_of_instructions.remove(j);
            } else {
                j += 1;
            }
        }
    }
}

fn get_effective_speed(state: &State, side_reference: &SideReference) -> i16 {
    let side = state.get_side_immutable(side_reference);
    let active_pkmn = side.get_active_immutable();

    let mut boosted_speed = side.calculate_boosted_stat(PokemonBoostableStat::Speed) as f32;

    if active_pkmn.status == PokemonStatus::PARALYZE
        && !side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::GEN1PARALYSISNULLIFY)
    {
        boosted_speed *= 0.25;
    }

    boosted_speed as i16
}

pub fn moves_first(
    state: &State,
    side_one_choice: &Choice,
    side_two_choice: &Choice,
) -> SideMovesFirst {
    let side_one_effective_speed = get_effective_speed(&state, &SideReference::SideOne);
    let side_two_effective_speed = get_effective_speed(&state, &SideReference::SideTwo);

    if side_one_choice.category == MoveCategory::Switch
        && side_two_choice.category == MoveCategory::Switch
    {
        return if side_one_effective_speed > side_two_effective_speed {
            SideMovesFirst::SideOne
        } else if side_one_effective_speed == side_two_effective_speed {
            SideMovesFirst::SpeedTie
        } else {
            SideMovesFirst::SideTwo
        };
    } else if side_one_choice.category == MoveCategory::Switch {
        return SideMovesFirst::SideOne;
    } else if side_two_choice.category == MoveCategory::Switch {
        return SideMovesFirst::SideTwo;
    }

    if side_one_choice.priority == side_two_choice.priority {
        if side_one_effective_speed == side_two_effective_speed {
            SideMovesFirst::SpeedTie
        } else if side_one_effective_speed > side_two_effective_speed {
            SideMovesFirst::SideOne
        } else {
            SideMovesFirst::SideTwo
        }
    } else {
        if side_one_choice.priority > side_two_choice.priority {
            SideMovesFirst::SideOne
        } else {
            SideMovesFirst::SideTwo
        }
    }
}

fn add_after_action_instructions(
    state: &mut State,
    choice: &Choice,
    side_ref: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let (side, other_side) = state.get_both_sides_immutable(side_ref);
    let starting_index = side.active_index;
    let foe_is_being_replaced = other_side.get_active_immutable().hp == 0;

    state.apply_instructions(&incoming_instructions.instruction_list);

    let (side, other_side) = state.get_both_sides_immutable(side_ref);
    let is_switch = choice.category == MoveCategory::Switch;
    let takes_residuals = if is_switch {
        side.active_index != starting_index && side.pokemon[starting_index].hp > 0
    } else {
        other_side.get_active_immutable().hp > 0
            && (choice.move_id != Choices::NONE || !foe_is_being_replaced)
    };
    if takes_residuals {
        add_status_damage(state, side_ref, incoming_instructions);
        if !is_switch {
            add_leech_seed_damage(state, side_ref, incoming_instructions);
        }
    }

    state.reverse_instructions(&incoming_instructions.instruction_list);
}

fn add_status_damage(
    state: &mut State,
    side_ref: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let side = state.get_side(side_ref);
    let toxic_count = side.side_conditions.toxic_count as f32;
    let active_pkmn = side.get_active();
    if active_pkmn.hp == 0 {
        return;
    }

    match active_pkmn.status {
        PokemonStatus::BURN => {
            let damage_amount = cmp::max(
                cmp::min((active_pkmn.maxhp as f32 * 0.0625) as i16, active_pkmn.hp),
                1,
            );
            let burn_damage_instruction = Instruction::Damage(DamageInstruction {
                side_ref: *side_ref,
                damage_amount: damage_amount,
            });
            active_pkmn.hp -= damage_amount;
            incoming_instructions
                .instruction_list
                .push(burn_damage_instruction);
        }
        PokemonStatus::POISON => {
            let damage_amount = cmp::max(
                1,
                cmp::min((active_pkmn.maxhp as f32 * 0.0625) as i16, active_pkmn.hp),
            );

            let poison_damage_instruction = Instruction::Damage(DamageInstruction {
                side_ref: *side_ref,
                damage_amount: damage_amount,
            });
            active_pkmn.hp -= damage_amount;
            incoming_instructions
                .instruction_list
                .push(poison_damage_instruction);
        }
        PokemonStatus::TOXIC => {
            let toxic_multiplier = (1.0 / 16.0) * toxic_count + (1.0 / 16.0);
            let damage_amount = cmp::max(
                cmp::min(
                    (active_pkmn.maxhp as f32 * toxic_multiplier) as i16,
                    active_pkmn.hp,
                ),
                1,
            );
            let toxic_damage_instruction = Instruction::Damage(DamageInstruction {
                side_ref: *side_ref,
                damage_amount,
            });
            let toxic_counter_increment_instruction =
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: *side_ref,
                    side_condition: PokemonSideCondition::ToxicCount,
                    amount: 1,
                });
            active_pkmn.hp -= damage_amount;
            side.side_conditions.toxic_count += 1;
            incoming_instructions
                .instruction_list
                .push(toxic_damage_instruction);
            incoming_instructions
                .instruction_list
                .push(toxic_counter_increment_instruction);
        }
        _ => {}
    }
}

fn add_leech_seed_damage(
    state: &mut State,
    side_ref: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let (leechseed_side, other_side) = state.get_both_sides(side_ref);
    if leechseed_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::LEECHSEED)
    {
        let active_pkmn = leechseed_side.get_active();
        let other_active_pkmn = other_side.get_active();
        if active_pkmn.hp == 0 || other_active_pkmn.hp == 0 {
            return;
        }

        let health_sapped = cmp::min((active_pkmn.maxhp as f32 * 0.0625) as i16, active_pkmn.hp);
        let damage_ins = Instruction::Damage(DamageInstruction {
            side_ref: *side_ref,
            damage_amount: health_sapped,
        });
        active_pkmn.hp -= health_sapped;
        incoming_instructions.instruction_list.push(damage_ins);

        let health_recovered = cmp::min(
            health_sapped,
            other_active_pkmn.maxhp - other_active_pkmn.hp,
        );
        if health_recovered > 0 {
            let heal_ins = Instruction::Heal(HealInstruction {
                side_ref: side_ref.get_other_side(),
                heal_amount: health_recovered,
            });
            other_active_pkmn.hp += health_recovered;
            incoming_instructions.instruction_list.push(heal_ins);
        }
    }
}

pub fn add_end_of_turn_instructions(
    state: &mut State,
    incoming_instructions: &mut StateInstructions,
    first_move_side: &SideReference,
) {
    state.apply_instructions(&incoming_instructions.instruction_list);
    if state.side_one.force_switch || state.side_two.force_switch {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        return;
    }

    let sides = [first_move_side, &first_move_side.get_other_side()];

    for side_ref in sides {
        let side = state.get_side(side_ref);
        let active_pkmn = side.get_active();
        if active_pkmn.hp == 0 {
            set_partial_trap_lock(state, *side_ref, None, incoming_instructions);
            continue;
        }

        end_broken_partial_trap(state, *side_ref, incoming_instructions);
        let side = state.get_side(side_ref);
        if side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::FLINCH)
        {
            side.volatile_statuses
                .remove(&PokemonVolatileStatus::FLINCH);
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::FLINCH,
                    },
                ));
        }
    }

    state.reverse_instructions(&incoming_instructions.instruction_list);
}

fn end_broken_partial_trap(
    state: &mut State,
    side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let (side, foe_side) = state.get_both_sides(&side_ref);
    let foe_fainted = foe_side.get_active().hp == 0;
    let foe_is_locked = foe_side
        .volatile_status_durations
        .partial_trap_lock
        .is_some();
    if (foe_fainted || !foe_is_locked)
        && side
            .volatile_statuses
            .remove_with_check(&PokemonVolatileStatus::PARTIALLYTRAPPED)
    {
        incoming_instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref,
                    volatile_status: PokemonVolatileStatus::PARTIALLYTRAPPED,
                },
            ));
    }
    if foe_fainted {
        set_partial_trap_lock(state, side_ref, None, incoming_instructions);
    }
}

fn end_of_turn_triggered(
    state: &State,
    side_one_move: &MoveChoice,
    side_two_move: &MoveChoice,
) -> bool {
    !(matches!(side_one_move, &MoveChoice::Switch(_))
        && side_two_move == &MoveChoice::None
        && state.side_one.get_active_immutable().hp == 0)
        && !(side_one_move == &MoveChoice::None
            && matches!(side_two_move, &MoveChoice::Switch(_))
            && state.side_two.get_active_immutable().hp == 0)
}

fn handle_both_moves(
    state: &mut State,
    first_move_side_choice: &mut Choice,
    second_move_side_choice: &mut Choice,
    first_move_side_ref: SideReference,
    incoming_instructions: StateInstructions,
    state_instructions_vec: &mut Vec<StateInstructions>,
    branch_on_damage: bool,
) {
    generate_instructions_from_move(
        state,
        first_move_side_choice,
        second_move_side_choice,
        first_move_side_ref,
        incoming_instructions,
        state_instructions_vec,
        branch_on_damage,
    );
    for state_instruction in state_instructions_vec.iter_mut() {
        add_after_action_instructions(
            state,
            first_move_side_choice,
            &first_move_side_ref,
            state_instruction,
        );
    }

    second_move_side_choice.first_move = false;
    for state_instruction in std::mem::take(state_instructions_vec) {
        generate_instructions_from_move(
            state,
            &mut second_move_side_choice.clone(),
            first_move_side_choice,
            first_move_side_ref.get_other_side(),
            state_instruction,
            state_instructions_vec,
            branch_on_damage,
        );
    }
    for state_instruction in state_instructions_vec.iter_mut() {
        add_after_action_instructions(
            state,
            second_move_side_choice,
            &first_move_side_ref.get_other_side(),
            state_instruction,
        );
    }
}

fn forced_move_index(
    state: &State,
    side_ref: &SideReference,
    chosen_index: PokemonMoveIndex,
) -> PokemonMoveIndex {
    state
        .partial_trap_lock(side_ref)
        .map_or(chosen_index, |lock| lock.move_index)
}

pub fn generate_instructions_from_move_pair(
    state: &mut State,
    side_one_move: &MoveChoice,
    side_two_move: &MoveChoice,
    branch_on_damage: bool,
) -> Vec<StateInstructions> {
    let mut side_one_choice;
    match side_one_move {
        MoveChoice::Switch(switch_id) => {
            side_one_choice = Choice::default();
            side_one_choice.switch_id = *switch_id;
            side_one_choice.category = MoveCategory::Switch;
        }
        MoveChoice::Move(move_index) => {
            let move_index = forced_move_index(state, &SideReference::SideOne, *move_index);
            side_one_choice = state.side_one.get_active().moves[&move_index]
                .choice
                .clone();
            side_one_choice.move_index = move_index;
        }
        MoveChoice::None => {
            side_one_choice = Choice::default();
        }
    }

    let mut side_two_choice;
    match side_two_move {
        MoveChoice::Switch(switch_id) => {
            side_two_choice = Choice::default();
            side_two_choice.switch_id = *switch_id;
            side_two_choice.category = MoveCategory::Switch;
        }
        MoveChoice::Move(move_index) => {
            let move_index = forced_move_index(state, &SideReference::SideTwo, *move_index);
            side_two_choice = state.side_two.get_active().moves[&move_index]
                .choice
                .clone();
            side_two_choice.move_index = move_index;
        }
        MoveChoice::None => {
            side_two_choice = Choice::default();
        }
    }

    let mut state_instructions_vec: Vec<StateInstructions> = Vec::with_capacity(4);
    let mut incoming_instructions: StateInstructions = StateInstructions::default();
    let runs_end_of_turn = end_of_turn_triggered(state, side_one_move, side_two_move);

    match moves_first(&state, &side_one_choice, &side_two_choice) {
        SideMovesFirst::SideOne => {
            handle_both_moves(
                state,
                &mut side_one_choice,
                &mut side_two_choice,
                SideReference::SideOne,
                incoming_instructions,
                &mut state_instructions_vec,
                branch_on_damage,
            );
            if runs_end_of_turn {
                for state_instruction in state_instructions_vec.iter_mut() {
                    add_end_of_turn_instructions(state, state_instruction, &SideReference::SideOne);
                }
            }
        }
        SideMovesFirst::SideTwo => {
            handle_both_moves(
                state,
                &mut side_two_choice,
                &mut side_one_choice,
                SideReference::SideTwo,
                incoming_instructions,
                &mut state_instructions_vec,
                branch_on_damage,
            );
            if runs_end_of_turn {
                for state_instruction in state_instructions_vec.iter_mut() {
                    add_end_of_turn_instructions(state, state_instruction, &SideReference::SideTwo);
                }
            }
        }
        SideMovesFirst::SpeedTie => {
            let mut side_one_moves_first_instruction = incoming_instructions.clone();
            incoming_instructions.update_percentage(0.5);
            side_one_moves_first_instruction.update_percentage(0.5);

            handle_both_moves(
                state,
                &mut side_one_choice.clone(),
                &mut side_two_choice.clone(),
                SideReference::SideOne,
                side_one_moves_first_instruction,
                &mut state_instructions_vec,
                branch_on_damage,
            );
            if runs_end_of_turn {
                for state_instruction in state_instructions_vec.iter_mut() {
                    add_end_of_turn_instructions(state, state_instruction, &SideReference::SideOne);
                }
            }

            let mut side_two_moves_first_si = Vec::with_capacity(4);
            handle_both_moves(
                state,
                &mut side_two_choice,
                &mut side_one_choice,
                SideReference::SideTwo,
                incoming_instructions,
                &mut side_two_moves_first_si,
                branch_on_damage,
            );
            if runs_end_of_turn {
                for state_instruction in side_two_moves_first_si.iter_mut() {
                    add_end_of_turn_instructions(state, state_instruction, &SideReference::SideTwo);
                }
            }

            state_instructions_vec.extend(side_two_moves_first_si);
        }
    }
    state_instructions_vec
}

pub fn calculate_damage_rolls(
    mut state: State,
    attacking_side_ref: &SideReference,
    mut choice: Choice,
    defending_choice: &Choice,
) -> Option<Vec<i16>> {
    let mut incoming_instructions = StateInstructions::default();

    if choice.flags.charge {
        choice.flags.charge = false;
    }

    if has_fixed_damage(choice.move_id) {
        return calculate_damage(&state, attacking_side_ref, &choice, DamageRolls::Max)
            .map(|(damage, _)| vec![damage]);
    }

    before_move(
        &mut state,
        &mut choice,
        defending_choice,
        attacking_side_ref,
        &mut incoming_instructions,
    );

    let mut return_vec = Vec::with_capacity(4);
    if let Some((damage, crit_damage)) =
        calculate_damage(&state, attacking_side_ref, &choice, DamageRolls::Max)
    {
        return_vec.push(damage);
        return_vec.push(crit_damage);
        Some(return_vec)
    } else {
        None
    }
}

pub fn calculate_both_damage_rolls(
    state: &State,
    mut s1_choice: Choice,
    mut s2_choice: Choice,
    side_one_moves_first: bool,
) -> (Option<Vec<i16>>, Option<Vec<i16>>) {
    if side_one_moves_first {
        s1_choice.first_move = true;
        s2_choice.first_move = false;
    } else {
        s1_choice.first_move = false;
        s2_choice.first_move = true;
    }

    let damages_dealt_s1 = calculate_damage_rolls(
        state.clone(),
        &SideReference::SideOne,
        s1_choice.clone(),
        &s2_choice,
    );
    let damages_dealt_s2 = calculate_damage_rolls(
        state.clone(),
        &SideReference::SideTwo,
        s2_choice,
        &s1_choice,
    );

    (damages_dealt_s1, damages_dealt_s2)
}
