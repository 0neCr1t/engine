use super::abilities::{
    ability_after_damage_hit, ability_before_move, ability_end_of_turn,
    ability_modify_attack_against, ability_modify_attack_being_used, ability_on_switch_in,
    ability_on_switch_out, ability_unless_singles_suppressed, apply_stance_change,
    break_blocking_forme, dark_type_blocks_prankster, effective_ability_focused,
    end_fainted_neutralizing_gas, end_fainted_strong_weather, end_gastro_acid_target_ability,
    focused_abilities, forget_supreme_overlord_fallen, ignores_target_ability_with,
    living_neutralizing_gas_holders, living_neutralizing_gas_holders_after, magic_bounce_active,
    move_modifier_abilities, neutralizing_gas_faints_on_entry, neutralizing_gas_switches_out,
    reflected_move, remove_unburden, singles_gastro_acid_fails, usable_ability, Abilities,
};
#[cfg(feature = "doubles")]
use super::abilities::{
    ability_before_doubles_move, ability_before_doubles_recipient, ability_end_of_turn_branches,
    ability_on_faint_with_entry_order, ability_on_switch_in_at_branches, any_active_has_ability,
    effective_ability_at, effective_move_user_ability, effective_partner_ability, foe_has_unnerve,
    is_priority_blocked_by_foe_ability, neutralizing_gas_active, resolve_foe_boosts,
    sheer_force_eligible, slot_volatiles, trace_candidates,
};
#[cfg(feature = "doubles")]
use super::abilities::{protosynthesis_volatile_from_side, quarkdrive_volatile_from_side};
#[cfg(feature = "doubles")]
use super::choice_effects::run_beat_up_doubles;
use super::choice_effects::{
    apply_custom_hit, charge_choice_to_volatile, choice_after_damage_hit, choice_before_move,
    choice_hazard_clear, choice_special_effect, has_custom_hit, modify_choice, random_hit_effects,
    starts_charging, swap_raw_attack_and_defense, CHOICE_THAWS_USER,
};
#[cfg(feature = "doubles")]
use super::doubles::ally::with_ally_pair;
#[cfg(feature = "doubles")]
use super::doubles::focus::{focused, with_focus, wrap_actor};
#[cfg(feature = "doubles")]
use super::doubles::targets::MoveTargetCategory;
use crate::choices::{
    Boost, Choices, Effect, Heal, MoveTarget, MultiHitMove, Secondary, SideCondition, StatBoosts,
    Status, VolatileStatus, MOVES,
};
use crate::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeDamageDealtDamageInstruction,
    ChangeDamageDealtMoveCategoryInstruction, ChangeItemInstruction,
    ChangeSideConditionInstruction, ChangeTerrain, ChangeType,
    ChangeVolatileStatusDurationInstruction, ChangeWeather, DecrementRestTurnsInstruction,
    DecrementWishInstruction, HealInstruction, RemoveVolatileStatusInstruction,
    SetSecondMoveSwitchOutMoveInstruction, SetSleepTurnsInstruction, ToggleBatonPassingInstruction,
    ToggleDamageDealtHitSubstituteInstruction, ToggleMegaEvolvedInstruction,
    ToggleShedTailingInstruction, ToggleTrickRoomInstruction,
};
use crate::instruction::{ChangeAbilityInstruction, ToggleTerastallizedInstruction};
use crate::instruction::{DecrementFutureSightInstruction, FormeChangeInstruction};
use crate::instruction::{DecrementPPInstruction, SetLastUsedMoveInstruction};
use crate::pokemon::PokemonName;

use super::damage_calc::{
    calculate_damage, chain_mod, is_semi_invulnerable, poke_round, type_chart_immunity,
    type_effectiveness_modifier, weather_modifier, DamageRolls,
};
#[cfg(feature = "doubles")]
use super::items::{
    ability_shield_active, activate_room_service, covert_cloak_filters, eject_pack_branches,
    item_blocks_move, item_consumed, safety_goggles_applies, update_doubles_item,
};
use super::items::{
    activate_focused_terrain_seed, change_held_item, focused_has_item, item_before_move,
    item_before_move_against, item_before_move_user, item_end_of_turn, item_modify_attack_against,
    item_modify_attack_being_used, item_on_switch_in, unburden_activation, Items,
};
use super::state::{MoveChoice, PokemonVolatileStatus, Terrain, Weather};
use crate::choices::{Choice, MoveCategory};
use crate::instruction::{
    ChangeStatusInstruction, DamageInstruction, Instruction, StateInstructions, SwitchInstruction,
};
#[cfg(feature = "doubles")]
use crate::state::{is_doubles_state, BattlePosition, TRAP_SOURCE};
use crate::state::{
    LastUsedMove, Pokemon, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex,
    PokemonSideCondition, PokemonStatus, PokemonType, Side, SideMovesFirst, SideReference, State,
    VolatileStatusBitset,
};
use std::cmp;

#[cfg(feature = "terastallization")]
use crate::choices::MultiAccuracyMove;

#[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
pub const BASE_CRIT_CHANCE: f32 = 1.0 / 16.0;

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const BASE_CRIT_CHANCE: f32 = 1.0 / 24.0;

#[cfg(any(feature = "gen4"))]
pub const MAX_SLEEP_TURNS: i8 = 4;

#[cfg(any(
    feature = "gen5",
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
))]
pub const MAX_SLEEP_TURNS: i8 = 3;

#[cfg(feature = "champions")]
pub const MAX_SLEEP_TURNS: i8 = 2;

#[cfg(not(feature = "champions"))]
pub const THAW_CHANCE: f32 = 0.20;

#[cfg(feature = "champions")]
pub const THAW_CHANCE: f32 = 0.25;

#[cfg(not(feature = "champions"))]
pub const FULLY_PARALYZED_CHANCE: f32 = 0.25;

#[cfg(feature = "champions")]
pub const FULLY_PARALYZED_CHANCE: f32 = 0.125;

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const HIT_SELF_IN_CONFUSION_CHANCE: f32 = 1.0 / 3.0;

#[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
pub const HIT_SELF_IN_CONFUSION_CHANCE: f32 = 1.0 / 2.0;

#[cfg(any(
    feature = "gen5",
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const CONSECUTIVE_PROTECT_CHANCE: f32 = 1.0 / 3.0;

#[cfg(any(feature = "gen4"))]
pub const CONSECUTIVE_PROTECT_CHANCE: f32 = 1.0 / 2.0;

#[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
pub const PARALYSIS_SPEED_MULTIPLIER: f32 = 0.25;

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const PARALYSIS_SPEED_MULTIPLIER: f32 = 0.5;

#[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
pub const BURN_RESIDUAL_DAMAGE_PCT: f32 = 0.125;

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const BURN_RESIDUAL_DAMAGE_PCT: f32 = 0.0625;

#[cfg(any(feature = "gen4", feature = "gen5"))]
pub const PARTIALLY_TRAPPED_DAMAGE_PCT: f32 = 0.0625;

#[cfg(any(
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const PARTIALLY_TRAPPED_DAMAGE_PCT: f32 = 0.125;

#[cfg(not(feature = "champions"))]
pub const SALT_CURE_DAMAGE_DIVISOR: f32 = 8.0;

#[cfg(feature = "champions")]
pub const SALT_CURE_DAMAGE_DIVISOR: f32 = 16.0;

const MEGA_EVOLUTION_CHANGES_MOVE_ORDER: bool = cfg!(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
));

pub(crate) const DYNAMIC_ORDER: bool = cfg!(any(
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
));

pub const SIDE_CONDITION_DURATION: i8 = 5;
pub const TAILWIND_DURATION: i8 = 4;

const PROTECT_VOLATILES: [PokemonVolatileStatus; 8] = [
    PokemonVolatileStatus::PROTECT,
    PokemonVolatileStatus::KINGSSHIELD,
    PokemonVolatileStatus::OBSTRUCT,
    PokemonVolatileStatus::BANEFULBUNKER,
    PokemonVolatileStatus::BURNINGBULWARK,
    PokemonVolatileStatus::SPIKYSHIELD,
    PokemonVolatileStatus::SILKTRAP,
    PokemonVolatileStatus::ENDURE,
];

const TYPE_IMMUNITY_PRECEDES_PROTECT: bool =
    cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"));

pub(crate) const STANCE_CHANGE_BEFORE_STATUS: bool =
    cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"));

#[cfg(feature = "doubles")]
const MOVE_INDICES: [PokemonMoveIndex; 4] = [
    PokemonMoveIndex::M0,
    PokemonMoveIndex::M1,
    PokemonMoveIndex::M2,
    PokemonMoveIndex::M3,
];

#[cfg(not(feature = "champions"))]
fn chance_to_wake_up(turns_asleep: i8) -> f32 {
    if turns_asleep == 0 {
        0.0
    } else {
        1.0 / (1 + MAX_SLEEP_TURNS - turns_asleep) as f32
    }
}

#[cfg(feature = "champions")]
fn chance_to_wake_up(turns_asleep: i8) -> f32 {
    match turns_asleep {
        0 => 0.0,
        1 => 0.333,
        2 => 1.0,
        _ => panic!("turns_asleep should never be above 2 when calculating wake up chance"),
    }
}

pub(crate) fn push_and_apply(
    state: &mut State,
    instructions: &mut StateInstructions,
    instruction: Instruction,
) {
    state.apply_one_instruction(&instruction);
    instructions.instruction_list.push(instruction);
}

fn set_last_used_move_as_switch(
    side: &mut Side,
    new_pokemon_index: PokemonIndex,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    incoming_instructions
        .instruction_list
        .push(Instruction::SetLastUsedMove(SetLastUsedMoveInstruction {
            side_ref: switching_side_ref,
            last_used_move: LastUsedMove::Switch(new_pokemon_index),
            previous_last_used_move: side.last_used_move,
        }));
    side.last_used_move = LastUsedMove::Switch(new_pokemon_index);
}

pub(crate) fn set_last_used_move_as_move(
    side: &mut Side,
    used_move: PokemonMoveIndex,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
    doubles_battle: bool,
) {
    let last_used_move = if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::FLINCH)
    {
        if doubles_battle {
            if !matches!(side.last_used_move, LastUsedMove::Switch(_)) {
                return;
            }
            LastUsedMove::None
        } else {
            if side.last_used_move.has_attempted_move() {
                return;
            }
            LastUsedMove::Attempted
        }
    } else {
        LastUsedMove::Move(used_move)
    };
    if side.last_used_move == last_used_move {
        return;
    }
    incoming_instructions
        .instruction_list
        .push(Instruction::SetLastUsedMove(SetLastUsedMoveInstruction {
            side_ref: switching_side_ref,
            last_used_move,
            previous_last_used_move: side.last_used_move,
        }));
    side.last_used_move = last_used_move;
}

pub(crate) fn install_switch(
    state: &mut State,
    new_pokemon_index: PokemonIndex,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let should_last_used_move = state.use_last_used_move;
    #[cfg(feature = "doubles")]
    let doubles_battle = is_doubles_state(state);
    #[cfg(not(feature = "doubles"))]
    let doubles_battle = false;
    let gas_switching_out = doubles_battle
        && state
            .get_side_immutable(&switching_side_ref)
            .get_active_immutable()
            .ability
            == Abilities::NEUTRALIZINGGAS;
    if !doubles_battle {
        neutralizing_gas_switches_out(state, switching_side_ref, incoming_instructions);
    }

    let (side, opposite_side) = state.get_both_sides(&switching_side_ref);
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

    let mut baton_passing = false;
    if side.baton_passing {
        baton_passing = true;
        side.baton_passing = false;
        match switching_side_ref {
            SideReference::SideOne => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleBatonPassing(
                        ToggleBatonPassingInstruction {
                            side_ref: SideReference::SideOne,
                        },
                    ));
            }
            SideReference::SideTwo => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleBatonPassing(
                        ToggleBatonPassingInstruction {
                            side_ref: SideReference::SideTwo,
                        },
                    ));
            }
        }
    }

    let mut shed_tailing = false;
    if side.shed_tailing {
        shed_tailing = true;
        side.shed_tailing = false;
        match switching_side_ref {
            SideReference::SideOne => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleShedTailing(
                        ToggleShedTailingInstruction {
                            side_ref: SideReference::SideOne,
                        },
                    ));
            }
            SideReference::SideTwo => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleShedTailing(
                        ToggleShedTailingInstruction {
                            side_ref: SideReference::SideTwo,
                        },
                    ));
            }
        }
    }

    #[cfg(feature = "gen5")]
    if side.get_active_immutable().status == PokemonStatus::SLEEP {
        let current_active_index = side.active_index;
        let active = side.get_active();
        if active.rest_turns > 0 {
            let current_rest_turns = active.rest_turns;
            incoming_instructions
                .instruction_list
                .push(Instruction::SetRestTurns(SetSleepTurnsInstruction {
                    side_ref: switching_side_ref,
                    pokemon_index: current_active_index,
                    new_turns: 3,
                    previous_turns: current_rest_turns,
                }));
            active.rest_turns = 3
        } else {
            let current_sleep_turns = active.sleep_turns;
            incoming_instructions
                .instruction_list
                .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: switching_side_ref,
                    pokemon_index: current_active_index,
                    new_turns: 0,
                    previous_turns: current_sleep_turns,
                }));
            active.sleep_turns = 0
        }
    }

    if !doubles_battle
        && opposite_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::PARTIALLYTRAPPED)
    {
        free_partially_trapped(
            opposite_side,
            switching_side_ref.get_other_side(),
            incoming_instructions,
        );
    }
    if opposite_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRAPPED)
    {
        incoming_instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: switching_side_ref.get_other_side(),
                    volatile_status: PokemonVolatileStatus::TRAPPED,
                },
            ));
        opposite_side
            .volatile_statuses
            .remove(&PokemonVolatileStatus::TRAPPED);
    }

    if gas_switching_out {
        ability_on_switch_out(state, &switching_side_ref, incoming_instructions);
    }
    state.re_enable_disabled_moves(
        &switching_side_ref,
        &mut incoming_instructions.instruction_list,
    );
    let statuses = &state
        .get_side_immutable(&switching_side_ref)
        .volatile_statuses;
    let power_trick = statuses.contains(&PokemonVolatileStatus::POWERTRICK);
    if power_trick != statuses.contains(&PokemonVolatileStatus::POWERSHIFT) {
        swap_raw_attack_and_defense(state, switching_side_ref, incoming_instructions);
    }
    state.remove_volatile_statuses_on_switch(
        &switching_side_ref,
        &mut incoming_instructions.instruction_list,
        baton_passing,
        shed_tailing,
    );
    state.reset_toxic_count(
        &switching_side_ref,
        &mut incoming_instructions.instruction_list,
    );
    let side = state.get_side(&switching_side_ref);
    if side.get_active_immutable().hp == 0 {
        reset_protect_streak(side, &switching_side_ref, incoming_instructions);
    }
    if !baton_passing {
        state.reset_boosts(
            &switching_side_ref,
            &mut incoming_instructions.instruction_list,
        );
    }

    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        for condition in [
            PokemonSideCondition::LeechSeedSource,
            PokemonSideCondition::SyrupBombTurns,
            PokemonSideCondition::SyrupBombSource,
            PokemonSideCondition::OctolockSource,
            PokemonSideCondition::TrapSource,
            PokemonSideCondition::BoosterActivated,
        ] {
            if !baton_passing
                || !matches!(
                    condition,
                    PokemonSideCondition::LeechSeedSource | PokemonSideCondition::TrapSource
                )
            {
                set_doubles_condition(
                    state,
                    switching_side_ref,
                    condition,
                    0,
                    incoming_instructions,
                );
            }
        }
    }

    if !gas_switching_out {
        ability_on_switch_out(state, &switching_side_ref, incoming_instructions);
    }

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

    if baton_passing {
        let statuses = &side.volatile_statuses;
        if statuses.contains(&PokemonVolatileStatus::POWERTRICK)
            != statuses.contains(&PokemonVolatileStatus::POWERSHIFT)
        {
            swap_raw_attack_and_defense(state, switching_side_ref, incoming_instructions);
        }
    }
    if should_last_used_move {
        set_last_used_move_as_switch(
            state.get_side(&switching_side_ref),
            new_pokemon_index,
            switching_side_ref,
            incoming_instructions,
        );
    }
}

pub(crate) fn mark_newly_switched(
    state: &mut State,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    if state.tracks_switch_ins() {
        push_and_apply(
            state,
            instructions,
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref,
                volatile_status: PokemonVolatileStatus::NEWLYSWITCHED,
            }),
        );
    }
}

pub(crate) fn generate_instructions_from_switch(
    state: &mut State,
    new_pokemon_index: PokemonIndex,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    generate_instructions_from_switch_at(
        state,
        new_pokemon_index,
        switching_side_ref,
        incoming_instructions,
        #[cfg(feature = "doubles")]
        None,
    );
}

fn generate_instructions_from_switch_at(
    state: &mut State,
    new_pokemon_index: PokemonIndex,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
    #[cfg(feature = "doubles")] dragged_position: Option<BattlePosition>,
) {
    let enters_during_turn = state
        .get_side_immutable(&switching_side_ref)
        .get_active_immutable()
        .hp
        > 0;
    install_switch(
        state,
        new_pokemon_index,
        switching_side_ref,
        incoming_instructions,
    );
    if enters_during_turn {
        mark_newly_switched(state, switching_side_ref, incoming_instructions);
    }
    let apply_healing_wish = |state: &mut State, instructions: &mut StateInstructions| {
        #[cfg(feature = "doubles")]
        if let Some(position) = dragged_position {
            doubles_entry_healing_wish(state, &position, instructions);
            return;
        }
        switch_in_healing_wish(state, switching_side_ref, instructions);
    };
    #[cfg(feature = "doubles")]
    let heal_after_hazards = cfg!(feature = "gen4") && dragged_position.is_some();
    #[cfg(not(feature = "doubles"))]
    let heal_after_hazards = false;

    if !heal_after_hazards {
        apply_healing_wish(state, incoming_instructions);
    }
    switch_in_singles_hazards(state, switching_side_ref, incoming_instructions);
    if state.get_side(&switching_side_ref).get_active().hp > 0 {
        if heal_after_hazards {
            apply_healing_wish(state, incoming_instructions);
        }
        ability_on_switch_in(state, &switching_side_ref, incoming_instructions);
    } else {
        neutralizing_gas_faints_on_entry(state, switching_side_ref, incoming_instructions);
    }
    item_on_switch_in(state, &switching_side_ref, incoming_instructions);
}

fn switch_in_replacements(
    state: &mut State,
    order: [SideReference; 2],
    instructions: &mut StateInstructions,
) {
    let ability_priorities = [
        switch_in_ability_priority(state.get_side(&order[0]).get_active().ability),
        switch_in_ability_priority(state.get_side(&order[1]).get_active().ability),
    ];
    for &priority in SWITCH_IN_PRIORITIES {
        for (index, (side_ref, &ability_priority)) in
            order.iter().zip(&ability_priorities).enumerate()
        {
            if priority == 0 && !cfg!(feature = "gen4") {
                let gas_holders = living_neutralizing_gas_holders(state);
                switch_in_healing_wish(state, *side_ref, instructions);
                switch_in_singles_hazards(state, *side_ref, instructions);
                if index == 1 && ability_priorities[0] >= priority {
                    end_fainted_neutralizing_gas(state, gas_holders, instructions);
                }
            }
            if state.get_side(side_ref).get_active().hp == 0 {
                continue;
            }
            if ability_priority == priority {
                ability_on_switch_in(state, side_ref, instructions);
            }
            if priority == -1 {
                item_on_switch_in(state, side_ref, instructions);
            }
        }
    }
}

fn switch_in_healing_wish(
    state: &mut State,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let side = state.get_side(&switching_side_ref);
    let new_pokemon_index = side.active_index;
    if side.side_conditions.healing_wish > 0 {
        #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
        let mut healing_wish_consumed = false;

        #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6", feature = "gen7"))]
        let mut healing_wish_consumed = true;

        let switched_in_pkmn = side.get_active();
        if switched_in_pkmn.hp < switched_in_pkmn.maxhp {
            let heal_amount = switched_in_pkmn.maxhp - switched_in_pkmn.hp;
            let heal_instruction = Instruction::Heal(HealInstruction {
                side_ref: switching_side_ref,
                heal_amount,
            });
            incoming_instructions
                .instruction_list
                .push(heal_instruction);
            switched_in_pkmn.hp += heal_amount;
            healing_wish_consumed = true;
        }
        if switched_in_pkmn.status != PokemonStatus::NONE {
            add_remove_status_instructions(
                incoming_instructions,
                new_pokemon_index,
                switching_side_ref,
                side,
            );
            healing_wish_consumed = true;
        }

        if healing_wish_consumed {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: switching_side_ref,
                        side_condition: PokemonSideCondition::HealingWish,
                        amount: -1 * side.side_conditions.healing_wish,
                    },
                ));
            side.side_conditions.healing_wish = 0;
        }
    }
}

fn switch_in_singles_hazards(
    state: &mut State,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let ability = ability_unless_singles_suppressed(state, &switching_side_ref);
    let side = state.get_side(&switching_side_ref);
    let active = side.get_active_immutable();
    if active.item != Items::HEAVYDUTYBOOTS {
        let switched_in_pkmn = side.get_active_immutable();
        if side.side_conditions.sticky_web == 1 && switched_in_pkmn.is_grounded_with(ability) {
            apply_boost_unless_singles_suppressed(
                state,
                &PokemonBoostableStat::Speed,
                &-1,
                &switching_side_ref,
                &switching_side_ref,
                incoming_instructions,
            );
        }

        let side = state.get_side_immutable(&switching_side_ref);
        let switched_in_pkmn = side.get_active_immutable();
        let mut toxic_spike_instruction: Option<Instruction> = None;
        if side.side_conditions.toxic_spikes > 0 && switched_in_pkmn.is_grounded_with(ability) {
            if !immune_to_status(
                &state,
                &MoveTarget::User,
                &switching_side_ref,
                &PokemonStatus::POISON,
            ) {
                if side.side_conditions.toxic_spikes == 1 {
                    toxic_spike_instruction =
                        Some(Instruction::ChangeStatus(ChangeStatusInstruction {
                            side_ref: switching_side_ref,
                            pokemon_index: side.active_index,
                            old_status: switched_in_pkmn.status,
                            new_status: PokemonStatus::POISON,
                        }))
                } else if side.side_conditions.toxic_spikes == 2 {
                    toxic_spike_instruction =
                        Some(Instruction::ChangeStatus(ChangeStatusInstruction {
                            side_ref: switching_side_ref,
                            pokemon_index: side.active_index,
                            old_status: switched_in_pkmn.status,
                            new_status: PokemonStatus::TOXIC,
                        }))
                }
            } else if switched_in_pkmn.has_type(&PokemonType::POISON) {
                toxic_spike_instruction = Some(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: switching_side_ref,
                        side_condition: PokemonSideCondition::ToxicSpikes,
                        amount: -1 * side.side_conditions.toxic_spikes,
                    },
                ))
            }

            if let Some(i) = toxic_spike_instruction {
                push_and_apply(state, incoming_instructions, i);
            }
        }

        let side = state.get_side(&switching_side_ref);
        if ability != Abilities::MAGICGUARD {
            if side.side_conditions.stealth_rock == 1 {
                let switched_in_pkmn = side.get_active();
                let multiplier = type_effectiveness_modifier(&PokemonType::ROCK, &switched_in_pkmn);

                let dmg_amount = cmp::min(
                    (switched_in_pkmn.maxhp as f32 * multiplier / 8.0) as i16,
                    switched_in_pkmn.hp,
                );
                let stealth_rock_dmg_instruction = Instruction::Damage(DamageInstruction {
                    side_ref: switching_side_ref,
                    damage_amount: dmg_amount,
                });
                switched_in_pkmn.hp -= dmg_amount;
                incoming_instructions
                    .instruction_list
                    .push(stealth_rock_dmg_instruction);
            }

            let switched_in_pkmn = side.get_active_immutable();
            if side.side_conditions.spikes > 0 && switched_in_pkmn.is_grounded_with(ability) {
                let layer_numerator = match side.side_conditions.spikes {
                    1 => 3,
                    2 => 4,
                    _ => 6,
                };
                let dmg_amount = cmp::min(
                    switched_in_pkmn.maxhp * layer_numerator / 24,
                    switched_in_pkmn.hp,
                );
                let spikes_dmg_instruction = Instruction::Damage(DamageInstruction {
                    side_ref: switching_side_ref,
                    damage_amount: dmg_amount,
                });
                side.get_active().hp -= dmg_amount;
                incoming_instructions
                    .instruction_list
                    .push(spikes_dmg_instruction);
            }
        }
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_action_speed(state: &mut State, position: &BattlePosition) -> i16 {
    with_focus(state, position, |state| {
        focused_action_speed(state, &position.side)
    })
}

#[cfg(feature = "doubles")]
fn speed_orders(sorted: &[(BattlePosition, i16)]) -> Vec<Vec<BattlePosition>> {
    let Some((_, fastest)) = sorted.first() else {
        return vec![vec![]];
    };
    let mut orders = Vec::new();
    for (index, &(position, speed)) in sorted.iter().enumerate() {
        if speed != *fastest {
            break;
        }
        let mut rest = sorted.to_vec();
        rest.remove(index);
        for mut order in speed_orders(&rest) {
            order.insert(0, position);
            orders.push(order);
        }
    }
    orders
}

const SWITCH_IN_PRIORITIES: &[i8] = if cfg!(feature = "gen4") {
    &[13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 0, -1, -2]
} else {
    &[2, 1, 0, -1, -2]
};

fn switch_in_ability_priority(ability: Abilities) -> i8 {
    if cfg!(feature = "gen4") {
        return match ability {
            Abilities::AIRLOCK | Abilities::CLOUDNINE => 13,
            Abilities::TRACE => 12,
            Abilities::DRIZZLE
            | Abilities::DROUGHT
            | Abilities::SANDSTREAM
            | Abilities::SNOWWARNING => 11,
            Abilities::INTIMIDATE => 10,
            Abilities::DOWNLOAD => 9,
            Abilities::ANTICIPATION => 8,
            Abilities::FOREWARN => 7,
            Abilities::FRISK => 6,
            Abilities::SLOWSTART => 5,
            Abilities::MOLDBREAKER => 4,
            Abilities::PRESSURE => 3,
            Abilities::FLOWERGIFT | Abilities::FORECAST => 2,
            _ => 0,
        };
    }
    match ability {
        Abilities::NEUTRALIZINGGAS => 2,
        Abilities::UNNERVE
        | Abilities::ASONEGLASTRIER
        | Abilities::ASONESPECTRIER
        | Abilities::KLUTZ => 1,
        Abilities::MIMICRY | Abilities::SCHOOLING | Abilities::SHIELDSDOWN => -1,
        Abilities::COMMANDER
        | Abilities::COSTAR
        | Abilities::HOSPITALITY
        | Abilities::FLOWERGIFT
        | Abilities::FORECAST
        | Abilities::PROTOSYNTHESIS
        | Abilities::QUARKDRIVE => -2,
        _ => 0,
    }
}

#[cfg(feature = "doubles")]
pub(super) fn activate_entry_terrain_seeds(
    state: &mut State,
    branch: &mut StateInstructions,
    order: &[BattlePosition],
) {
    let active = state.live_active_positions();
    let holders = order.iter().filter(|pos| active.contains(pos));
    for holder in holders.chain(active.iter().filter(|pos| !order.contains(pos))) {
        focused(state, branch, holder, |state, ins| {
            activate_focused_terrain_seed(state, holder.side, ins);
        });
    }
}

#[cfg(feature = "doubles")]
fn entry_ability_branches(
    state: &mut State,
    position: &BattlePosition,
    base: &StateInstructions,
    entry_order: Option<&[BattlePosition]>,
) -> Vec<StateInstructions> {
    let mut outcomes = ability_on_switch_in_at_branches(state, position, base);
    if let Some(order) = entry_order {
        let start = base.instruction_list.len();
        for outcome in &mut outcomes {
            if outcome.instruction_list[start..]
                .iter()
                .any(|ins| matches!(ins, Instruction::ChangeTerrain(_)))
            {
                for instruction in &outcome.instruction_list[start..] {
                    state.apply_one_instruction(instruction);
                }
                activate_entry_terrain_seeds(state, outcome, order);
                for instruction in outcome.instruction_list[start..].iter().rev() {
                    state.reverse_one_instruction(instruction);
                }
            }
        }
    }
    outcomes
}

#[cfg(feature = "doubles")]
pub(crate) fn retry_trace(
    state: &mut State,
    positions: &[BattlePosition],
    branches: Vec<StateInstructions>,
    entry_order: Option<&[BattlePosition]>,
) -> Vec<StateInstructions> {
    if positions.is_empty() {
        return branches;
    }
    let mut retried = Vec::with_capacity(branches.len());
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        let mut can_copy = false;
        let mut speeds = Vec::new();
        for position in positions {
            if state.active_at(position).is_some()
                && effective_ability_at(state, position) == Abilities::TRACE
            {
                can_copy |= !trace_candidates(state, position).is_empty();
                speeds.push((*position, doubles_action_speed(state, position)));
            }
        }
        state.reverse_instructions(&branch.instruction_list);
        if !can_copy {
            retried.push(branch);
            continue;
        }
        speeds.sort_by_key(|(_, speed)| std::cmp::Reverse(*speed));
        let orders = speed_orders(&speeds);
        let mut outcomes = Vec::new();
        for order in &orders {
            let mut order_branches = vec![StateInstructions {
                percentage: branch.percentage / orders.len() as f32,
                ..branch.clone()
            }];
            for position in order {
                order_branches = order_branches
                    .into_iter()
                    .flat_map(|branch| {
                        state.apply_instructions(&branch.instruction_list);
                        let copied = (!trace_candidates(state, position).is_empty())
                            .then(|| entry_ability_branches(state, position, &branch, entry_order));
                        state.reverse_instructions(&branch.instruction_list);
                        copied.unwrap_or_else(|| vec![branch])
                    })
                    .collect();
            }
            outcomes.extend(order_branches);
        }
        combine_duplicate_instructions(&mut outcomes);
        retried.extend(outcomes);
    }
    retried
}

#[cfg(feature = "doubles")]
pub(crate) fn retry_trace_after_activation(
    state: &mut State,
    branch: &mut StateInstructions,
    start: usize,
) -> Option<Vec<StateInstructions>> {
    let (prefix, action) = branch.instruction_list.split_at(start);
    let changed_ability = action.iter().any(|instruction| {
        matches!(
            instruction,
            Instruction::ChangeAbility(_) | Instruction::Transform(_)
        )
    });
    if !is_doubles_state(state)
        || (!changed_ability
            && !action.iter().any(|instruction| {
                matches!(instruction, Instruction::Damage(_) | Instruction::Heal(_))
            }))
    {
        return None;
    }

    for instruction in prefix {
        state.apply_one_instruction(instruction);
    }
    let mut positions = [BattlePosition {
        side: SideReference::SideOne,
        slot: 0,
    }; 4];
    let mut count = 0;
    if changed_ability || neutralizing_gas_active(state) {
        for side in RESIDUAL_SIDES {
            for slot in 0..2 {
                let position = BattlePosition { side: *side, slot };
                if state.active_at(&position).is_some_and(|pokemon| {
                    if pokemon.ability == Abilities::TRACE {
                        effective_ability_at(state, &position) != Abilities::TRACE
                    } else {
                        changed_ability
                    }
                }) {
                    positions[count] = position;
                    count += 1;
                }
            }
        }
    }
    for instruction in prefix.iter().rev() {
        state.reverse_one_instruction(instruction);
    }
    if count == 0 {
        return None;
    }
    state.apply_instructions(&branch.instruction_list);
    let positions = &positions[..count];
    let can_copy = positions
        .iter()
        .any(|position| !trace_candidates(state, position).is_empty());
    state.reverse_instructions(&branch.instruction_list);
    can_copy.then(|| retry_trace(state, positions, vec![std::mem::take(branch)], None))
}

#[cfg(feature = "doubles")]
pub(crate) fn settle_trace(
    state: &mut State,
    positions: &[BattlePosition],
    branches: Vec<StateInstructions>,
    entry_order: Option<&[BattlePosition]>,
) -> Vec<StateInstructions> {
    positions.iter().fold(branches, |branches, _| {
        retry_trace(state, positions, branches, entry_order)
    })
}

#[cfg(feature = "doubles")]
pub(crate) fn generate_doubles_switch_in(
    state: &mut State,
    base: StateInstructions,
    entrants: &[BattlePosition],
    entry_start: usize,
    hazards: bool,
) -> Vec<StateInstructions> {
    state.apply_instructions(&base.instruction_list);
    let original_hp = doubles_hp(state);
    let mut ability_priorities = [0; 4];
    for pos in entrants {
        if let Some(pokemon) = state.active_at(pos) {
            ability_priorities[position_index(pos)] = switch_in_ability_priority(pokemon.ability);
        }
    }
    let mut speeds = Vec::with_capacity(4);
    let mut trace_users = Vec::new();
    for pos in state.live_active_positions() {
        let Pokemon { item, ability, .. } = *state.active_at(&pos).unwrap();
        if matches!(ability, Abilities::TRACE | Abilities::IMPOSTER) {
            trace_users.push(pos);
        }
        if entrants.contains(&pos)
            || matches!(
                item,
                Items::WHITEHERB
                    | Items::ELECTRICSEED
                    | Items::GRASSYSEED
                    | Items::MISTYSEED
                    | Items::PSYCHICSEED
            )
        {
            speeds.push((pos, doubles_action_speed(state, &pos)));
        }
    }
    let waiting_trace_users: Vec<_> = trace_users
        .iter()
        .copied()
        .filter(|position| !cfg!(feature = "gen4") && !entrants.contains(position))
        .collect();
    speeds.sort_by_key(|(_, speed)| std::cmp::Reverse(*speed));
    let orders = speed_orders(&speeds);
    let mut branches = Vec::new();
    let weight = base.percentage / orders.len() as f32;
    state.reverse_instructions(&base.instruction_list);
    for order in orders {
        let start = StateInstructions {
            percentage: weight,
            ..base.clone()
        };
        let mut order_branches =
            retry_trace(state, &waiting_trace_users, vec![start], Some(&order));
        for &priority in SWITCH_IN_PRIORITIES {
            for position in &order {
                let mut next = Vec::new();
                let entered = entrants.contains(position);
                for mut branch in order_branches {
                    state.apply_instructions(&branch.instruction_list);
                    if entered && hazards && priority == 0 && !cfg!(feature = "gen4") {
                        doubles_entry_hazards(state, position, &mut branch, &order);
                    }
                    let mut outcomes = if entered
                        && state.active_at(position).is_some()
                        && ability_priorities[position_index(position)] == priority
                    {
                        entry_ability_branches(state, position, &branch, Some(&order))
                    } else {
                        Vec::new()
                    };
                    let try_entry_item = priority == -1
                        && state
                            .active_at(position)
                            .is_some_and(|pokemon| entered || pokemon.item == Items::WHITEHERB);
                    if try_entry_item && outcomes.is_empty() {
                        focused(state, &mut branch, position, |state, ins| {
                            doubles_entry_item(state, &position.side, ins);
                        });
                    }
                    let start = branch.instruction_list.len();
                    for outcome in &mut outcomes {
                        let consumed_booster = outcome.instruction_list[start..].iter().any(|i| {
                            matches!(i, Instruction::ChangeItem(item)
                                if item.current_item == Items::BOOSTERENERGY && item.new_item == Items::NONE)
                        });
                        if try_entry_item || consumed_booster {
                            for instruction in &outcome.instruction_list[start..] {
                                state.apply_one_instruction(instruction);
                            }
                            focused(state, outcome, position, |state, ins| {
                                if consumed_booster {
                                    set_doubles_condition(
                                        state,
                                        position.side,
                                        PokemonSideCondition::BoosterActivated,
                                        1,
                                        ins,
                                    );
                                }
                                if try_entry_item {
                                    doubles_entry_item(state, &position.side, ins);
                                }
                            });
                            for instruction in outcome.instruction_list[start..].iter().rev() {
                                state.reverse_one_instruction(instruction);
                            }
                        }
                    }
                    state.reverse_instructions(&branch.instruction_list);
                    if outcomes.is_empty() {
                        next.push(branch);
                    } else {
                        next.extend(outcomes);
                    }
                }
                order_branches = next;
            }
        }
        for mut branch in settle_trace(state, &trace_users, order_branches, Some(&order)) {
            state.apply_instructions(&branch.instruction_list);
            for position in &order {
                if state.active_at(position).is_some() {
                    focused(state, &mut branch, position, |state, ins| {
                        if doubles_item_active(
                            state,
                            BattlePosition {
                                side: position.side,
                                slot: 0,
                            },
                        ) {
                            white_herb_after_move(state, position.side, ins);
                        }
                    });
                }
            }
            state.reverse_instructions(&branch.instruction_list);
            resolve_foe_boosts(state, &mut branch, entry_start);
            state.apply_instructions(&branch.instruction_list);
            doubles_emergency_exit(state, &original_hp, false, &mut branch);
            let start = base.instruction_list.len();
            branches.extend(eject_pack_branches(
                state,
                &branch,
                start,
                None,
                None,
                clear_unfillable_switches,
            ));
            state.reverse_instructions(&branch.instruction_list);
        }
    }
    combine_duplicate_instructions(&mut branches);
    branches
}

#[cfg(feature = "doubles")]
fn doubles_entry_item(state: &mut State, side_ref: &SideReference, ins: &mut StateInstructions) {
    let position = BattlePosition {
        side: *side_ref,
        slot: 0,
    };
    if doubles_item_active(state, position) {
        item_on_switch_in(state, side_ref, ins);
        activate_room_service(state, &position, ins);
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_entry_hazards(
    state: &mut State,
    position: &BattlePosition,
    ins: &mut StateInstructions,
    entry_order: &[BattlePosition],
) {
    let was_alive = state.active_at(position).is_some();
    let side_ref = position.side;
    focused(state, ins, position, |state, ins| {
        if !cfg!(feature = "gen4") {
            doubles_entry_healing_wish(state, position, ins);
        }
        let side = state.get_side_immutable(&side_ref);
        let active = side.get_active_immutable();
        let boots = active.item == Items::HEAVYDUTYBOOTS
            && doubles_item_active(
                state,
                BattlePosition {
                    side: side_ref,
                    slot: 0,
                },
            );
        let conditions = side.side_conditions.clone();
        let grounded = doubles_active_is_grounded(state, &side_ref);
        if !boots && conditions.stealth_rock > 0 {
            let multiplier = type_effectiveness_modifier(&PokemonType::ROCK, active);
            let damage = (f32::from(active.maxhp) * multiplier / 8.0) as i16;
            doubles_residual_damage(state, side_ref, damage, ins);
        }
        if !boots && grounded && conditions.spikes > 0 {
            let divisor = [8, 6, 4][usize::from(conditions.spikes.clamp(1, 3) as u8 - 1)];
            let maxhp = state
                .get_side_immutable(&side_ref)
                .get_active_immutable()
                .maxhp;
            doubles_residual_damage(state, side_ref, maxhp / divisor, ins);
        }
        let side = state.get_side_immutable(&side_ref);
        let active = side.get_active_immutable();
        if !grounded || active.hp == 0 {
            return;
        }
        if conditions.toxic_spikes > 0 {
            if active.has_type(&PokemonType::POISON) {
                push_and_apply(
                    state,
                    ins,
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref,
                        side_condition: PokemonSideCondition::ToxicSpikes,
                        amount: -conditions.toxic_spikes,
                    }),
                );
            } else if !boots {
                let status = if conditions.toxic_spikes == 1 {
                    PokemonStatus::POISON
                } else {
                    PokemonStatus::TOXIC
                };
                doubles_residual_status(state, side_ref, status, ins);
            }
        }
        if !boots && conditions.sticky_web > 0 {
            apply_boost_focused(
                state,
                &PokemonBoostableStat::Speed,
                &-1,
                &side_ref.get_other_side(),
                &side_ref,
                ins,
            );
        }
    });
    if cfg!(feature = "gen4") && state.active_at(position).is_some() {
        focused(state, ins, position, |state, ins| {
            doubles_entry_healing_wish(state, position, ins)
        });
    }
    if was_alive && state.active_at(position).is_none() {
        doubles_on_faint(state, position, ins, Some(entry_order));
    }
}

#[cfg(feature = "doubles")]
fn doubles_entry_healing_wish(
    state: &mut State,
    position: &BattlePosition,
    ins: &mut StateInstructions,
) {
    let side_ref = position.side;
    let slot = position.slot as u8;
    let conditions = [
        PokemonSideCondition::SlotHealingWish(slot),
        PokemonSideCondition::SlotLunarDance(slot),
    ];
    let side = state.get_side_immutable(&side_ref);
    if conditions
        .iter()
        .all(|condition| side.get_side_condition(*condition) == 0)
    {
        switch_in_healing_wish(state, side_ref, ins);
        return;
    }
    for condition in conditions {
        let side = state.get_side_immutable(&side_ref);
        if side.get_side_condition(condition) == 0 {
            continue;
        }
        let active = side.get_active_immutable();
        let index = side.active_index;
        let missing_hp = active.maxhp - active.hp;
        let status = active.status;
        let mut missing_pp = Vec::new();
        if matches!(condition, PokemonSideCondition::SlotLunarDance(_)) {
            for move_index in MOVE_INDICES {
                let mv = &active.moves[&move_index];
                let amount = crate::engine::doubles::max_pp(mv.id) - mv.pp;
                if amount > 0 && !matches!(mv.id, Choices::NONE | Choices::STRUGGLE) {
                    missing_pp.push((move_index, amount));
                }
            }
        }
        if cfg!(any(
            feature = "gen8",
            feature = "gen9",
            feature = "champions"
        )) && missing_hp <= 0
            && status == PokemonStatus::NONE
            && missing_pp.is_empty()
        {
            continue;
        }
        doubles_residual_heal(state, side_ref, missing_hp, ins);
        if status != PokemonStatus::NONE {
            add_remove_status_instructions(ins, index, side_ref, state.get_side(&side_ref));
        }
        for (move_index, amount) in missing_pp {
            push_and_apply(
                state,
                ins,
                Instruction::DecrementPP(DecrementPPInstruction {
                    side_ref,
                    move_index,
                    amount: -amount,
                }),
            );
        }
        set_doubles_condition(state, side_ref, condition, 0, ins);
    }
}

fn generate_instructions_from_increment_side_condition(
    state: &mut State,
    side_condition: &SideCondition,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let affected_side_ref;
    match side_condition.target {
        MoveTarget::Opponent => affected_side_ref = attacking_side_reference.get_other_side(),
        MoveTarget::User => affected_side_ref = *attacking_side_reference,
    }

    let max_layers = match side_condition.condition {
        PokemonSideCondition::Spikes => 3,
        PokemonSideCondition::ToxicSpikes => 2,
        _ => 1,
    };

    #[cfg(feature = "doubles")]
    let defer_layer_limit = state.ally_view_foes.is_some()
        && side_condition.target == MoveTarget::Opponent
        && matches!(
            side_condition.condition,
            PokemonSideCondition::Stealthrock
                | PokemonSideCondition::Spikes
                | PokemonSideCondition::ToxicSpikes
        );
    #[cfg(not(feature = "doubles"))]
    let defer_layer_limit = false;
    let affected_side = state.get_side(&affected_side_ref);
    if defer_layer_limit || affected_side.get_side_condition(side_condition.condition) < max_layers
    {
        let ins = Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
            side_ref: affected_side_ref,
            side_condition: side_condition.condition,
            amount: 1,
        });
        affected_side.update_side_condition(side_condition.condition, 1);
        incoming_instructions.instruction_list.push(ins);
    }
}

fn generate_instructions_from_duration_side_conditions(
    state: &mut State,
    side_condition: &SideCondition,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
    duration: i8,
) {
    let affected_side_ref = match side_condition.target {
        MoveTarget::Opponent => attacking_side_reference.get_other_side(),
        MoveTarget::User => *attacking_side_reference,
    };
    if side_condition.condition == PokemonSideCondition::AuroraVeil
        && !state.hail_or_snow_is_active()
    {
        return;
    }
    let affected_side = state.get_side(&affected_side_ref);
    if affected_side.get_side_condition(side_condition.condition) == 0 {
        let ins = Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
            side_ref: affected_side_ref,
            side_condition: side_condition.condition,
            amount: duration,
        });
        affected_side.update_side_condition(side_condition.condition, duration);
        incoming_instructions.instruction_list.push(ins);
    }
}

fn generate_instructions_from_side_conditions(
    state: &mut State,
    side_condition: &SideCondition,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    match side_condition.condition {
        PokemonSideCondition::AuroraVeil
        | PokemonSideCondition::LightScreen
        | PokemonSideCondition::Reflect => {
            let duration = if focused_has_item(state, *attacking_side_reference, Items::LIGHTCLAY) {
                8
            } else {
                SIDE_CONDITION_DURATION
            };
            generate_instructions_from_duration_side_conditions(
                state,
                side_condition,
                attacking_side_reference,
                incoming_instructions,
                duration,
            );
        }
        PokemonSideCondition::Safeguard | PokemonSideCondition::Mist => {
            generate_instructions_from_duration_side_conditions(
                state,
                side_condition,
                attacking_side_reference,
                incoming_instructions,
                SIDE_CONDITION_DURATION,
            );
        }
        PokemonSideCondition::Tailwind => {
            generate_instructions_from_duration_side_conditions(
                state,
                side_condition,
                attacking_side_reference,
                incoming_instructions,
                TAILWIND_DURATION,
            );
        }
        _ => generate_instructions_from_increment_side_condition(
            state,
            side_condition,
            attacking_side_reference,
            incoming_instructions,
        ),
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_may_move_again(state: &State) -> bool {
    is_doubles_state(state)
        && [&state.side_one, &state.side_two].iter().any(|side| {
            crate::state::pokemon_index_iter().any(|index| {
                let pokemon = &side.pokemon[index];
                pokemon.ability == Abilities::DANCER
                    || pokemon
                        .transform_original
                        .as_ref()
                        .is_some_and(|original| original.ability == Abilities::DANCER)
                    || pokemon
                        .moves_with_original()
                        .any(|mv| mv.id == Choices::INSTRUCT)
            })
        })
}

pub(crate) fn get_instructions_from_volatile_statuses(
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

    if volatile_status.target == MoveTarget::Opponent
        && attacker_choice.category == MoveCategory::Status
        && matches!(
            volatile_status.volatile_status,
            PokemonVolatileStatus::ELECTRIFY
                | PokemonVolatileStatus::EMBARGO
                | PokemonVolatileStatus::GASTROACID
                | PokemonVolatileStatus::HEALBLOCK
                | PokemonVolatileStatus::NIGHTMARE
                | PokemonVolatileStatus::OCTOLOCK
                | PokemonVolatileStatus::SPOTLIGHT
                | PokemonVolatileStatus::TARSHOT
                | PokemonVolatileStatus::TELEKINESIS
        )
        && substitute_stops_status_move(state, attacking_side_reference)
    {
        return;
    }
    if volatile_status.volatile_status == PokemonVolatileStatus::YAWN
        && immune_to_status(
            state,
            &MoveTarget::Opponent,
            &target_side,
            &PokemonStatus::SLEEP,
        )
    {
        return;
    }
    if volatile_status.volatile_status == PokemonVolatileStatus::GASTROACID
        && singles_gastro_acid_fails(state, &target_side)
    {
        return;
    }
    let disable_slot = if volatile_status.volatile_status == PokemonVolatileStatus::DISABLE {
        let side = state.get_side_immutable(&target_side);
        let LastUsedMove::Move(index) = side.last_used_move else {
            return;
        };
        let active = side.get_active_immutable();
        let last_move = &active.moves[&index];
        if last_move.pp <= 0
            || last_move.id == Choices::NONE
            || last_move.id == Choices::STRUGGLE
            || active.copied_move_is_unused(&index)
        {
            return;
        }
        Some(index as i8)
    } else {
        None
    };
    let target_ability = ability_unless_singles_suppressed(state, &target_side);
    #[cfg(feature = "doubles")]
    let doubles_battle = is_doubles_state(state);
    #[cfg(not(feature = "doubles"))]
    let doubles_battle = false;
    #[cfg(feature = "doubles")]
    let allow_late_flinch = volatile_status.volatile_status == PokemonVolatileStatus::FLINCH
        && !attacker_choice.first_move
        && doubles_battle
        && (attacker_choice.allow_late_flinch || doubles_may_move_again(state));
    #[cfg(not(feature = "doubles"))]
    let allow_late_flinch = false;
    let side = state.get_side(&target_side);
    let affected_pkmn = side.get_active_immutable();
    if affected_pkmn.volatile_status_can_be_applied(
        &volatile_status.volatile_status,
        target_ability,
        &side.volatile_statuses,
        attacker_choice.first_move || allow_late_flinch,
    ) {
        let ins = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: target_side,
            volatile_status: volatile_status.volatile_status,
        });

        use PokemonVolatileStatus as V;
        let record_move = volatile_status.volatile_status == V::LOCKEDMOVE
            && !attacker_choice.sleep_talk_move
            && affected_pkmn.moves[&attacker_choice.move_index].id == attacker_choice.move_id
            && affected_pkmn
                .moves
                .into_iter()
                .filter(|mv| mv.id.is_rampage())
                .count()
                > 1;
        side.volatile_statuses
            .insert(volatile_status.volatile_status);
        incoming_instructions.instruction_list.push(ins);
        if record_move {
            set_last_used_move_as_move(
                side,
                attacker_choice.move_index,
                target_side,
                incoming_instructions,
                doubles_battle,
            );
        }
        let duration = match volatile_status.volatile_status {
            V::DISABLE => {
                let turns = if cfg!(feature = "gen4") {
                    4 + i8::from(!attacker_choice.first_move)
                } else {
                    5 - i8::from(attacker_choice.first_move)
                };
                Some((disable_slot.unwrap() << 4) | turns)
            }
            V::THROATCHOP => Some(2),
            V::HEALBLOCK => Some(if attacker_choice.move_id == Choices::PSYCHICNOISE {
                2
            } else {
                5
            }),
            V::MAGNETRISE | V::EMBARGO => Some(5),
            V::PARTIALLYTRAPPED => Some(if cfg!(feature = "gen4") { 3 } else { 5 }),
            _ => None,
        };
        if let Some(duration) = duration {
            side.set_timed_volatile(
                volatile_status.volatile_status,
                duration,
                target_side,
                &mut incoming_instructions.instruction_list,
            );
        }
        if volatile_status.volatile_status == V::GASTROACID {
            remove_unburden(side, target_side, incoming_instructions);
            end_gastro_acid_target_ability(state, target_side, incoming_instructions);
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
        PokemonStatus::TOXIC => {
            if side.side_conditions.toxic_count != 0 {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: side_reference,
                            side_condition: PokemonSideCondition::ToxicCount,
                            amount: -1 * side.side_conditions.toxic_count,
                        },
                    ));
                side.side_conditions.toxic_count = 0;
            }
        }
        _ => {}
    }
    pkmn.status = PokemonStatus::NONE;
}

pub fn immune_to_status(
    state: &State,
    status_target: &MoveTarget,
    target_side_ref: &SideReference,
    status: &PokemonStatus,
) -> bool {
    let target_side = state.get_side_immutable(target_side_ref);
    let target_pkmn = target_side.get_active_immutable();
    let (target_ability, partner_ability, attacker_ability) =
        focused_abilities(state, target_side_ref);
    let doubles = partner_ability.is_some();
    let partner_ability = partner_ability.unwrap_or(Abilities::NONE);

    match target_ability {
        Abilities::SHIELDSDOWN if target_pkmn.hp > target_pkmn.maxhp / 2 => return true,
        Abilities::PURIFYINGSALT => return true,
        Abilities::COMATOSE => return true,
        Abilities::LEAFGUARD
            if state.weather_is_active(&Weather::SUN)
                || state.weather_is_active(&Weather::HARSHSUN) =>
        {
            return true
        }
        _ => {}
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    let flower_veil = doubles
        && status_target == &MoveTarget::Opponent
        && target_pkmn.has_type(&PokemonType::GRASS)
        && (target_ability == Abilities::FLOWERVEIL || partner_ability == Abilities::FLOWERVEIL);
    #[cfg(any(feature = "gen4", feature = "gen5"))]
    let flower_veil = false;

    if target_pkmn.status != PokemonStatus::NONE || target_pkmn.hp <= 0 {
        true
    } else if state.terrain.terrain_type == Terrain::MISTYTERRAIN
        && target_pkmn.is_grounded_with(ability_unless_singles_suppressed(state, target_side_ref))
    {
        true
    } else if (target_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SUBSTITUTE)
        || target_side.side_conditions.safeguard > 0)
        && status_target == &MoveTarget::Opponent
    {
        true
    } else if flower_veil {
        true
    } else {
        match status {
            PokemonStatus::BURN => {
                target_pkmn.has_type(&PokemonType::FIRE)
                    || [
                        Abilities::WATERVEIL,
                        Abilities::WATERBUBBLE,
                        Abilities::THERMALEXCHANGE,
                    ]
                    .contains(&target_ability)
            }
            PokemonStatus::FREEZE => {
                target_pkmn.has_type(&PokemonType::ICE)
                    || target_ability == Abilities::MAGMAARMOR
                    || state.weather_is_active(&Weather::SUN)
                    || state.weather_is_active(&Weather::HARSHSUN)
            }
            PokemonStatus::SLEEP => {
                (state.terrain.terrain_type == Terrain::ELECTRICTERRAIN
                    && target_pkmn.is_grounded_with(ability_unless_singles_suppressed(
                        state,
                        target_side_ref,
                    )))
                    || [
                        Abilities::INSOMNIA,
                        Abilities::SWEETVEIL,
                        Abilities::VITALSPIRIT,
                    ]
                    .contains(&target_ability)
                    || partner_ability == Abilities::SWEETVEIL
            }

            #[cfg(any(
                feature = "gen6",
                feature = "gen7",
                feature = "gen8",
                feature = "gen9",
                feature = "champions"
            ))]
            PokemonStatus::PARALYZE => {
                target_pkmn.has_type(&PokemonType::ELECTRIC) || target_ability == Abilities::LIMBER
            }

            #[cfg(any(feature = "gen4", feature = "gen5"))]
            PokemonStatus::PARALYZE => target_ability == Abilities::LIMBER,

            PokemonStatus::POISON | PokemonStatus::TOXIC => {
                ((target_pkmn.has_type(&PokemonType::POISON)
                    || target_pkmn.has_type(&PokemonType::STEEL))
                    && !((status_target == &MoveTarget::Opponent || !doubles)
                        && attacker_ability == Abilities::CORROSION))
                    || [Abilities::IMMUNITY, Abilities::PASTELVEIL].contains(&target_ability)
                    || partner_ability == Abilities::PASTELVEIL
            }
            _ => false,
        }
    }
}

fn sleep_clause_blocks(state: &State, target_side_ref: &SideReference) -> bool {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return false;
    }
    !cfg!(feature = "champions")
        && state
            .get_side_immutable(target_side_ref)
            .has_alive_non_rested_sleeping_pkmn()
}

pub(crate) fn get_instructions_from_status_effects(
    state: &mut State,
    status: &Status,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
    hit_sub: bool,
) {
    let target_side_ref: SideReference;
    match status.target {
        MoveTarget::Opponent => target_side_ref = attacking_side_reference.get_other_side(),
        MoveTarget::User => target_side_ref = *attacking_side_reference,
    }

    if hit_sub
        || immune_to_status(state, &status.target, &target_side_ref, &status.status)
        || (status.status == PokemonStatus::SLEEP && sleep_clause_blocks(state, &target_side_ref))
    {
        return;
    }

    let target_side = state.get_side_immutable(&target_side_ref);
    let target = target_side.get_active_immutable();
    if target.item == Items::LUMBERRY
        || (target.item == Items::CHESTOBERRY && status.status == PokemonStatus::SLEEP)
    {
        change_held_item(state, target_side_ref, Items::NONE, incoming_instructions);
    } else {
        let instruction = Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: target_side_ref,
            pokemon_index: target_side.active_index,
            old_status: target.status,
            new_status: status.status,
        });
        push_and_apply(state, incoming_instructions, instruction);
    }
}

pub fn get_boost_amount(side: &Side, boost: &PokemonBoostableStat, amount: i8) -> i8 {
    let current_boost = side.get_boost_from_boost_enum(boost);

    if amount > 0 {
        return cmp::min(6 - current_boost, amount);
    } else if amount < 0 {
        return cmp::max(-6 - current_boost, amount);
    }
    0
}

pub fn apply_boost_instruction(
    target_side: &mut Side,
    stat: &PokemonBoostableStat,
    boost: &i8,
    attacking_side_ref: &SideReference,
    target_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) -> bool {
    let target_ability = target_side.get_active_immutable().ability;
    apply_boost_with_abilities(
        target_side,
        stat,
        boost,
        attacking_side_ref,
        target_side_ref,
        instructions,
        target_ability,
        None,
        false,
    )
}

pub(crate) fn apply_boost_unless_singles_suppressed(
    state: &mut State,
    stat: &PokemonBoostableStat,
    boost: &i8,
    attacking_side_ref: &SideReference,
    target_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) -> bool {
    let target_ability = ability_unless_singles_suppressed(state, target_side_ref);
    apply_boost_with_abilities(
        state.get_side(target_side_ref),
        stat,
        boost,
        attacking_side_ref,
        target_side_ref,
        instructions,
        target_ability,
        None,
        false,
    )
}

pub fn apply_boost_focused(
    state: &mut State,
    stat: &PokemonBoostableStat,
    boost: &i8,
    attacking_side_ref: &SideReference,
    target_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) -> bool {
    let (target_ability, partner_ability, _) = focused_abilities(state, target_side_ref);
    #[cfg(feature = "doubles")]
    let allied = state.ally_view_foes.is_some();
    #[cfg(not(feature = "doubles"))]
    let allied = false;
    apply_boost_with_abilities(
        state.get_side(target_side_ref),
        stat,
        boost,
        attacking_side_ref,
        target_side_ref,
        instructions,
        target_ability,
        partner_ability,
        allied,
    )
}

fn apply_boost_with_abilities(
    target_side: &mut Side,
    stat: &PokemonBoostableStat,
    boost: &i8,
    attacking_side_ref: &SideReference,
    target_side_ref: &SideReference,
    instructions: &mut StateInstructions,
    target_ability: Abilities,
    partner_ability: Option<Abilities>,
    allied: bool,
) -> bool {
    let target_pkmn = target_side.get_active_immutable();
    if boost == &0 || target_pkmn.hp == 0 {
        return false;
    }
    let lowered_by_opponent = target_side_ref != attacking_side_ref
        && (*boost < 0 || (partner_ability.is_none() && target_ability == Abilities::CONTRARY));
    #[cfg(feature = "doubles")]
    let item_active = partner_ability.is_none()
        || (target_ability != Abilities::KLUTZ
            && !target_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::EMBARGO));
    #[cfg(not(feature = "doubles"))]
    let item_active = true;
    if lowered_by_opponent
        && target_pkmn.immune_to_stats_lowered_by_opponent(
            &stat,
            &target_side.volatile_statuses,
            target_ability,
            item_active,
        )
    {
        return false;
    }
    #[cfg(feature = "doubles")]
    if partner_ability.is_some() && lowered_by_opponent {
        #[cfg(not(any(feature = "gen4", feature = "gen5")))]
        let flower_veil = target_pkmn.has_type(&PokemonType::GRASS)
            && (target_ability == Abilities::FLOWERVEIL
                || partner_ability == Some(Abilities::FLOWERVEIL));
        #[cfg(any(feature = "gen4", feature = "gen5"))]
        let flower_veil = false;
        if flower_veil
            || matches!(
                (stat, target_ability),
                (PokemonBoostableStat::Defense, Abilities::BIGPECKS)
            )
        {
            return false;
        }
    }

    let mut boost_amount = *boost;
    if target_ability == Abilities::CONTRARY {
        boost_amount *= -1;
    }
    boost_amount = get_boost_amount(target_side, &stat, boost_amount);
    if boost_amount == 0 {
        return false;
    }
    match stat {
        PokemonBoostableStat::Attack => target_side.attack_boost += boost_amount,
        PokemonBoostableStat::Defense => target_side.defense_boost += boost_amount,
        PokemonBoostableStat::SpecialAttack => target_side.special_attack_boost += boost_amount,
        PokemonBoostableStat::SpecialDefense => target_side.special_defense_boost += boost_amount,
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

    if boost_amount < 0 && attacking_side_ref != target_side_ref && !allied {
        if target_ability == Abilities::DEFIANT && target_side.attack_boost < 6 {
            let defiant_boost_amount = cmp::min(6 - target_side.attack_boost, 2);
            target_side.attack_boost += defiant_boost_amount;
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref: *target_side_ref,
                    stat: PokemonBoostableStat::Attack,
                    amount: defiant_boost_amount,
                }));
        } else if target_ability == Abilities::COMPETITIVE && target_side.special_attack_boost < 6 {
            let competitive_boost_amount = cmp::min(6 - target_side.special_attack_boost, 2);
            target_side.special_attack_boost += competitive_boost_amount;
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref: *target_side_ref,
                    stat: PokemonBoostableStat::SpecialAttack,
                    amount: competitive_boost_amount,
                }));
        }
    }
    true
}

pub(crate) fn get_instructions_from_boosts(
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
    let (target_ability, partner_ability, _) = focused_abilities(state, &target_side_ref);
    let target_ability = match boosts.target {
        MoveTarget::Opponent => {
            let (user_ability, target_ability) =
                move_modifier_abilities(state, attacking_side_reference);
            let volatiles = &state.get_side_immutable(&target_side_ref).volatile_statuses;
            if boosts.boosts.evasion < 0
                && user_ability != Abilities::NOGUARD
                && target_ability != Abilities::NOGUARD
                && (is_semi_invulnerable(volatiles)
                    || (cfg!(any(feature = "gen5", feature = "gen6", feature = "gen7"))
                        && volatiles.contains(&PokemonVolatileStatus::SKYDROP)))
            {
                return;
            }
            target_ability
        }
        MoveTarget::User => target_ability,
    };
    let boostable_stats = boosts.boosts.get_as_pokemon_boostable();
    #[cfg(feature = "doubles")]
    let allied = state.ally_view_foes.is_some();
    #[cfg(not(feature = "doubles"))]
    let allied = false;
    for (pkmn_boostable_stat, boost) in boostable_stats.iter().filter(|(_, b)| b != &0) {
        apply_boost_with_abilities(
            state.get_side(&target_side_ref),
            pkmn_boostable_stat,
            boost,
            attacking_side_reference,
            &target_side_ref,
            incoming_instructions,
            target_ability,
            partner_ability,
            allied,
        );
    }
}

pub(crate) fn compare_health_with_damage_multiples(max_damage: i16, health: i16) -> (i16, i16) {
    let max_damage_f32 = max_damage as f32;
    let health_f32 = health as f32;

    let mut total_less_than = 0;
    let mut num_less_than = 0;
    let mut num_greater_than = 0;
    let increment = max_damage as f32 * 0.01;
    let mut damage = max_damage_f32 * 0.85;
    for _ in 0..16 {
        if damage < health_f32 {
            total_less_than += damage as i16;
            num_less_than += 1;
        } else if damage > health_f32 {
            num_greater_than += 1;
        }
        damage += increment;
    }

    (total_less_than / num_less_than, num_greater_than)
}

fn get_instructions_from_secondaries(
    state: &mut State,
    attacker_choice: &Choice,
    secondaries: &Vec<Secondary>,
    side_reference: &SideReference,
    incoming_instructions: StateInstructions,
    hit_sub: bool,
) -> Vec<StateInstructions> {
    let mut return_instruction_list = Vec::with_capacity(4);
    return_instruction_list.push(incoming_instructions);
    let stopped_by_substitute = hit_sub
        || (attacker_choice.category == MoveCategory::Status
            && substitute_stops_status_move(state, side_reference));

    for secondary in secondaries {
        if secondary.target == MoveTarget::Opponent && stopped_by_substitute {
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
                            side_reference,
                            &mut secondary_hit_instructions,
                            hit_sub,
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
                    Effect::RemoveItem => {
                        let secondary_target_side_ref: SideReference;
                        match secondary.target {
                            MoveTarget::Opponent => {
                                secondary_target_side_ref = side_reference.get_other_side();
                            }
                            MoveTarget::User => {
                                secondary_target_side_ref = *side_reference;
                            }
                        }
                        change_held_item(
                            state,
                            secondary_target_side_ref,
                            Items::NONE,
                            &mut secondary_hit_instructions,
                        );
                    }
                }
                state.reverse_instructions(&secondary_hit_instructions.instruction_list);
                return_instruction_list.insert(i, secondary_hit_instructions);
                i += 1;
            }
        }
    }

    return_instruction_list
}

pub(crate) fn get_instructions_from_heal(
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

fn apply_gen4_accuracy_stages(accuracy: f64, accuracy_stage: i8, evasion_stage: i8) -> f64 {
    let accuracy_factor = f64::from(3 + accuracy_stage.abs()) / 3.0;
    let evasion_factor = f64::from(3 + evasion_stage.abs()) / 3.0;
    let accuracy = if accuracy_stage < 0 {
        accuracy / accuracy_factor
    } else {
        accuracy * accuracy_factor
    };
    if evasion_stage > 0 {
        accuracy / evasion_factor
    } else {
        accuracy * evasion_factor
    }
}

fn move_hit_probability(state: &State, choice: &Choice, side_ref: &SideReference) -> f32 {
    if choice.accuracy == f32::INFINITY {
        return 1.0;
    }
    if choice.accuracy <= 0.0 {
        return 0.0;
    }
    if matches!(
        choice.move_id,
        Choices::FISSURE | Choices::GUILLOTINE | Choices::HORNDRILL | Choices::SHEERCOLD
    ) {
        return choice.accuracy / 100.0;
    }

    let (attacker, defender) = state.get_both_sides_immutable(side_ref);
    let (user_ability, mut target_ability) = move_modifier_abilities(state, side_ref);
    let targeted = choice.aims_at_opponent();
    if targeted
        && !cfg!(any(feature = "gen4", feature = "gen5"))
        && defender
            .volatile_statuses
            .contains(&PokemonVolatileStatus::MINIMIZE)
        && (matches!(
            choice.move_id,
            Choices::BODYSLAM
                | Choices::DRAGONRUSH
                | Choices::FLYINGPRESS
                | Choices::HEATCRASH
                | Choices::STEAMROLLER
                | Choices::STOMP
        ) || (cfg!(feature = "gen6")
            && matches!(choice.move_id, Choices::PHANTOMFORCE | Choices::SHADOWFORCE))
            || (!cfg!(feature = "gen6") && choice.move_id == Choices::HEAVYSLAM)
            || (!cfg!(any(feature = "gen6", feature = "gen7", feature = "gen8"))
                && choice.move_id == Choices::SUPERCELLSLAM))
    {
        return 1.0;
    }
    if !targeted || ignores_target_ability_with(user_ability, choice, &target_ability) {
        target_ability = Abilities::NONE;
    }
    let accuracy_stage = if target_ability == Abilities::UNAWARE {
        0
    } else {
        attacker.accuracy_boost.clamp(-6, 6)
    };
    let ignores_evasion = matches!(
        choice.move_id,
        Choices::SACREDSWORD | Choices::CHIPAWAY | Choices::DARKESTLARIAT
    ) || user_ability == Abilities::UNAWARE
        || (!cfg!(any(feature = "gen4", feature = "gen5")) && user_ability == Abilities::KEENEYE)
        || (!cfg!(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8"
        )) && matches!(user_ability, Abilities::ILLUMINATE | Abilities::MINDSEYE));
    let evasion_stage = if !targeted || ignores_evasion {
        0
    } else if defender.evasion_boost > 0
        && (defender
            .volatile_statuses
            .contains(&PokemonVolatileStatus::FORESIGHT)
            || defender
                .volatile_statuses
                .contains(&PokemonVolatileStatus::MIRACLEEYE))
    {
        0
    } else {
        defender.evasion_boost.clamp(-6, 6)
    };

    let mut accuracy = f64::from(choice.accuracy);
    let mut modifier = match user_ability {
        Abilities::COMPOUNDEYES if cfg!(feature = "gen4") => 5324,
        Abilities::COMPOUNDEYES => 5325,
        Abilities::VICTORYSTAR => 4506,
        Abilities::HUSTLE
            if choice.category == MoveCategory::Physical
                || (cfg!(feature = "gen4")
                    && choice.category == MoveCategory::Status
                    && matches!(
                        target_ability,
                        Abilities::DRYSKIN
                            | Abilities::FLASHFIRE
                            | Abilities::MOTORDRIVE
                            | Abilities::VOLTABSORB
                            | Abilities::WATERABSORB
                    )
                    && MOVES
                        .get(&choice.move_id)
                        .is_some_and(|move_data| move_data.category == MoveCategory::Physical)) =>
        {
            if cfg!(feature = "gen4") {
                3276
            } else {
                3277
            }
        }
        _ => 4096,
    };
    #[cfg(feature = "doubles")]
    if is_doubles_state(state)
        && effective_partner_ability(state, side_ref) == Abilities::VICTORYSTAR
    {
        modifier = chain_mod(modifier, 4506);
    }

    let wide_lens = focused_has_item(state, *side_ref, Items::WIDELENS);
    if cfg!(feature = "gen4") {
        accuracy = apply_gen4_accuracy_stages(accuracy, accuracy_stage, evasion_stage);
        if wide_lens {
            accuracy *= 1.1;
        }
    } else if wide_lens {
        modifier = chain_mod(modifier, 4505);
    }
    if modifier != 4096 && accuracy.fract() == 0.0 {
        accuracy = f64::from(poke_round(accuracy as i32, modifier));
    }
    if !cfg!(feature = "gen4") {
        let stage = (accuracy_stage - evasion_stage).clamp(-6, 6);
        if stage != 0 {
            accuracy =
                (accuracy * f64::from(3 + stage.max(0)) / f64::from(3 - stage.min(0))).trunc();
        }
    }
    accuracy.ceil().min(100.0) as f32 / 100.0
}

pub(crate) fn check_move_hit_or_miss(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    damage: Option<(i16, i16)>,
    incoming_instructions: &mut StateInstructions,
    frozen_instructions: &mut Vec<StateInstructions>,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let attacking_pokemon = attacking_side.get_active_immutable();

    let mut percent_hit = move_hit_probability(state, choice, attacking_side_ref);
    if percent_hit > 0.0
        && choice.aims_at_opponent()
        && defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::GLAIVERUSH)
    {
        percent_hit = 1.0;
    }
    if Some((0, 0)) == damage {
        percent_hit = 0.0;
    }

    if percent_hit < 1.0 {
        let mut move_missed_instruction = incoming_instructions.clone();
        move_missed_instruction.update_percentage(1.0 - percent_hit);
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

        if Items::BLUNDERPOLICY == attacking_pokemon.item {
            let boost_amount = get_boost_amount(attacking_side, &PokemonBoostableStat::Speed, 2);
            move_missed_instruction
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref: *attacking_side_ref,
                    stat: PokemonBoostableStat::Speed,
                    amount: boost_amount,
                }));
            move_missed_instruction
                .instruction_list
                .push(Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: *attacking_side_ref,
                    current_item: Items::BLUNDERPOLICY,
                    new_item: Items::NONE,
                }));
            move_missed_instruction
                .instruction_list
                .extend(unburden_activation(state, *attacking_side_ref));
        }

        append_rampage_interruption(
            state,
            *attacking_side_ref,
            &incoming_instructions.instruction_list,
            &mut move_missed_instruction,
        );
        frozen_instructions.push(move_missed_instruction);
    }
    incoming_instructions.update_percentage(percent_hit);
}

fn get_instructions_from_drag(
    state: &mut State,
    dragged_side: SideReference,
    incoming_instructions: StateInstructions,
    frozen_instructions: &mut Vec<StateInstructions>,
    #[cfg(feature = "doubles")] dragged_position: Option<BattlePosition>,
) {
    let defending_side = state.get_side(&dragged_side);
    if defending_side.get_active_immutable().hp == 0 {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        frozen_instructions.push(incoming_instructions);
        return;
    }

    #[cfg(not(feature = "doubles"))]
    let defending_side_alive_reserve_indices = defending_side.get_alive_pkmn_indices();
    #[cfg(feature = "doubles")]
    let defending_side_alive_reserve_indices = defending_side.bench_indices();

    state.reverse_instructions(&incoming_instructions.instruction_list);

    let num_alive_reserve = defending_side_alive_reserve_indices.len();
    if num_alive_reserve == 0 {
        frozen_instructions.push(incoming_instructions);
        return;
    }

    for pkmn_id in defending_side_alive_reserve_indices {
        let mut cloned_instructions = incoming_instructions.clone();
        state.apply_instructions(&cloned_instructions.instruction_list);
        generate_instructions_from_switch_at(
            state,
            pkmn_id,
            dragged_side,
            &mut cloned_instructions,
            #[cfg(feature = "doubles")]
            dragged_position,
        );
        state.reverse_instructions(&cloned_instructions.instruction_list);
        cloned_instructions.update_percentage(1.0 / num_alive_reserve as f32);
        frozen_instructions.push(cloned_instructions);
    }
}

pub(crate) fn reset_damage_dealt(
    side: &Side,
    side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    if side.damage_dealt.damage != 0 {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeDamageDealtDamage(
                ChangeDamageDealtDamageInstruction {
                    side_ref: *side_reference,
                    damage_change: 0 - side.damage_dealt.damage,
                },
            ));
    }
    if side.damage_dealt.move_category != MoveCategory::Physical {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeDamageDealtMoveCatagory(
                ChangeDamageDealtMoveCategoryInstruction {
                    side_ref: *side_reference,
                    move_category: MoveCategory::Physical,
                    previous_move_category: side.damage_dealt.move_category,
                },
            ));
    }
    if side.damage_dealt.hit_substitute {
        incoming_instructions
            .instruction_list
            .push(Instruction::ToggleDamageDealtHitSubstitute(
                ToggleDamageDealtHitSubstituteInstruction {
                    side_ref: *side_reference,
                },
            ));
    }
}

fn set_damage_dealt(
    attacking_side: &mut Side,
    attacking_side_ref: &SideReference,
    damage_dealt: i16,
    choice: &Choice,
    hit_substitute: bool,
    incoming_instructions: &mut StateInstructions,
) {
    if attacking_side.damage_dealt.damage != damage_dealt {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeDamageDealtDamage(
                ChangeDamageDealtDamageInstruction {
                    side_ref: *attacking_side_ref,
                    damage_change: damage_dealt - attacking_side.damage_dealt.damage,
                },
            ));
        attacking_side.damage_dealt.damage = damage_dealt;
    }

    if attacking_side.damage_dealt.move_category != choice.category {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeDamageDealtMoveCatagory(
                ChangeDamageDealtMoveCategoryInstruction {
                    side_ref: *attacking_side_ref,
                    move_category: choice.category,
                    previous_move_category: attacking_side.damage_dealt.move_category,
                },
            ));
        attacking_side.damage_dealt.move_category = choice.category;
    }

    if attacking_side.damage_dealt.hit_substitute != hit_substitute {
        incoming_instructions
            .instruction_list
            .push(Instruction::ToggleDamageDealtHitSubstitute(
                ToggleDamageDealtHitSubstituteInstruction {
                    side_ref: *attacking_side_ref,
                },
            ));
        attacking_side.damage_dealt.hit_substitute = hit_substitute;
    }
}

#[derive(Clone, Copy, Default)]
struct HitDamage {
    hit_sub: bool,
    #[cfg(feature = "doubles")]
    amount: i16,
    #[cfg(feature = "doubles")]
    hit_hp: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Gen4FocusSash {
    Inactive,
    Ready,
    Activated,
}

impl Gen4FocusSash {
    fn new(state: &State, target: SideReference) -> Self {
        if cfg!(feature = "gen4") {
            let pokemon = state.get_side_immutable(&target).get_active_immutable();
            if pokemon.hp == pokemon.maxhp && focus_sash_active(state, target) {
                return Self::Ready;
            }
        }
        Self::Inactive
    }

    fn finish(self, state: &mut State, target: SideReference, ins: &mut StateInstructions) {
        let pokemon = state.get_side_immutable(&target).get_active_immutable();
        if self == Self::Activated && pokemon.hp > 0 && pokemon.item == Items::FOCUSSASH {
            consume_focus_sash(state, target, ins);
        }
    }
}

pub(super) fn survival_ability(state: &State, side_ref: SideReference) -> Abilities {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return effective_move_user_ability(state, &side_ref);
    }
    effective_ability_focused(state, &side_ref)
}

pub(super) fn unburden_ability_active(state: &State, side_ref: SideReference) -> bool {
    effective_ability_focused(state, &side_ref) == Abilities::UNBURDEN
}

fn focus_sash_active(state: &State, target: SideReference) -> bool {
    let side = state.get_side_immutable(&target);
    if side.get_active_immutable().item != Items::FOCUSSASH {
        return false;
    }
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return doubles_item_active(
            state,
            BattlePosition {
                side: target,
                slot: 0,
            },
        );
    }
    !side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::EMBARGO)
        && survival_ability(state, target) != Abilities::KLUTZ
}

fn consume_focus_sash(state: &mut State, target: SideReference, ins: &mut StateInstructions) {
    change_held_item(state, target, Items::NONE, ins);
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        item_consumed(
            state,
            &BattlePosition {
                side: target,
                slot: 0,
            },
            ins,
        );
    }
}

pub(super) fn damage_after_survival(
    state: &mut State,
    choice: &Choice,
    attacker: SideReference,
    damage: i16,
    gen4_sash: &mut Gen4FocusSash,
    ins: &mut StateInstructions,
) -> i16 {
    let target = attacker.get_other_side();
    let side = state.get_side_immutable(&target);
    let pokemon = side.get_active_immutable();
    let hp = pokemon.hp;
    if damage < hp || hp <= 0 {
        return damage.min(hp);
    }
    if *gen4_sash != Gen4FocusSash::Inactive {
        *gen4_sash = Gen4FocusSash::Activated;
        return hp - 1;
    }
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::ENDURE)
    {
        return hp - 1;
    }
    if cfg!(feature = "gen4") || hp != pokemon.maxhp {
        return hp;
    }
    #[cfg(feature = "doubles")]
    let shielded =
        is_doubles_state(state) && ability_shield_active(pokemon, &side.volatile_statuses);
    #[cfg(not(feature = "doubles"))]
    let shielded = false;
    let (attacker_ability, target_ability) = move_modifier_abilities(state, &attacker);
    if target_ability == Abilities::STURDY
        && (shielded || !ignores_target_ability_with(attacker_ability, choice, &Abilities::STURDY))
    {
        return hp - 1;
    }
    if focus_sash_active(state, target) {
        consume_focus_sash(state, target, ins);
        return hp - 1;
    }
    hp
}

fn substitute_takes_hit(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> bool {
    state
        .get_side_immutable(&attacking_side_ref.get_other_side())
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SUBSTITUTE)
        && choice.move_id != Choices::SPECTRALTHIEF
        && !choice.flags.sound
        && ability_unless_singles_suppressed(state, attacking_side_ref) != Abilities::INFILTRATOR
        && !champions_stalwart(state, attacking_side_ref)
}

pub(super) fn forme_absorbs_hit(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> bool {
    if !choice.blocked_by_forme || substitute_takes_hit(state, choice, attacking_side_ref) {
        return false;
    }
    let defender = state
        .get_side_immutable(&attacking_side_ref.get_other_side())
        .get_active_immutable();
    match defender.id {
        PokemonName::MIMIKYU | PokemonName::MIMIKYUTOTEM => true,
        PokemonName::EISCUE => choice.category == MoveCategory::Physical,
        _ => false,
    }
}

pub(super) fn forme_absorbs_move(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> bool {
    choice.multi_hit() == MultiHitMove::None && forme_absorbs_hit(state, choice, attacking_side_ref)
}

fn calculate_hit_damage(
    state: &mut State,
    attacking_side_ref: &SideReference,
    choice: &Choice,
) -> Option<(i16, i16)> {
    if !forme_absorbs_hit(state, choice, attacking_side_ref) {
        return calculate_damage(state, attacking_side_ref, choice, DamageRolls::Max);
    }
    let mut broken = StateInstructions::default();
    break_blocking_forme(state, attacking_side_ref, &mut broken);
    let damage = calculate_damage(state, attacking_side_ref, choice, DamageRolls::Max);
    state.reverse_instructions(&broken.instruction_list);
    damage
}

fn generate_instructions_from_damage(
    mut state: &mut State,
    choice: &mut Choice,
    calculated_damage: i16,
    attacking_side_ref: &SideReference,
    mut incoming_instructions: &mut StateInstructions,
    defer_effects: bool,
    gen4_sash: &mut Gen4FocusSash,
) -> HitDamage {
    let mut result = HitDamage::default();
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
        return result;
    }

    let percent_hit = (choice.accuracy / 100.0).min(1.0);

    if percent_hit > 0.0 {
        let should_use_damage_dealt = state.use_damage_dealt;
        let substitute_hit = substitute_takes_hit(state, choice, attacking_side_ref);
        let absorbed = forme_absorbs_hit(state, choice, attacking_side_ref);
        let damage_dealt;
        let mut drain = choice.drain;
        if substitute_hit {
            let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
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

            if should_use_damage_dealt {
                set_damage_dealt(
                    attacking_side,
                    attacking_side_ref,
                    damage_dealt,
                    choice,
                    true,
                    &mut incoming_instructions,
                );
            }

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

            result.hit_sub = true;
        } else if absorbed {
            damage_dealt = 0;
        } else {
            damage_dealt = damage_after_survival(
                state,
                choice,
                *attacking_side_ref,
                calculated_damage,
                gen4_sash,
                incoming_instructions,
            );
            let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
            let attacking_pokemon = attacking_side.get_active();
            let defending_pokemon = defending_side.get_active();
            if defending_pokemon.hp > 0 {
                #[cfg(feature = "doubles")]
                {
                    result.hit_hp = true;
                }
                let knocked_out = damage_dealt >= defending_pokemon.hp;

                let damage_instruction = Instruction::Damage(DamageInstruction {
                    side_ref: attacking_side_ref.get_other_side(),
                    damage_amount: damage_dealt,
                });
                defending_pokemon.hp -= damage_dealt;
                incoming_instructions
                    .instruction_list
                    .push(damage_instruction);

                if knocked_out
                    && !defer_effects
                    && defending_side
                        .volatile_statuses
                        .contains(&PokemonVolatileStatus::DESTINYBOND)
                {
                    let damage_instruction = Instruction::Damage(DamageInstruction {
                        side_ref: *attacking_side_ref,
                        damage_amount: attacking_pokemon.hp,
                    });
                    attacking_pokemon.hp = 0;
                    drain = None;
                    incoming_instructions
                        .instruction_list
                        .push(damage_instruction);
                }

                if should_use_damage_dealt {
                    set_damage_dealt(
                        attacking_side,
                        attacking_side_ref,
                        damage_dealt,
                        choice,
                        false,
                        &mut incoming_instructions,
                    );
                }

                if !defer_effects {
                    ability_after_damage_hit(
                        &mut state,
                        choice,
                        attacking_side_ref,
                        damage_dealt,
                        &mut incoming_instructions,
                    );
                }
            }
        }

        #[cfg(feature = "doubles")]
        {
            result.amount = damage_dealt;
        }
        if defer_effects {
            if absorbed {
                break_blocking_forme(state, attacking_side_ref, incoming_instructions);
            }
            return result;
        }
        let attacking_pokemon = state.get_side(attacking_side_ref).get_active();
        let cannot_heal = attacking_pokemon.hp == 0
            && attacking_pokemon.item == Items::SHELLBELL
            && !choice.flags.heal;
        if let Some(drain_fraction) = drain.filter(|_| !cannot_heal) {
            let drain_amount = (damage_dealt as f32 * drain_fraction) as i16;
            let heal_amount = drain_amount
                .min(attacking_pokemon.maxhp - attacking_pokemon.hp)
                .max(-attacking_pokemon.hp);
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
        if let Some(recoil_fraction) = choice.recoil.filter(|_| !absorbed) {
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
            &mut state,
            &choice,
            attacking_side_ref,
            &mut incoming_instructions,
            result.hit_sub,
        );
        if absorbed {
            break_blocking_forme(state, attacking_side_ref, incoming_instructions);
        }
    }
    result
}

#[cfg(feature = "doubles")]
pub(crate) struct DoublesMoveAttempt {
    pub ready: Vec<StateInstructions>,
    pub stopped: Vec<StateInstructions>,
    pub encored: bool,
}

fn champions_stalwart(state: &State, side_ref: &SideReference) -> bool {
    cfg!(feature = "champions") && move_modifier_abilities(state, side_ref).0 == Abilities::STALWART
}

pub(crate) fn substitute_stops_status_move(state: &State, side_ref: &SideReference) -> bool {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return false;
    }
    let target_side = state.get_side_immutable(&side_ref.get_other_side());
    let infiltrates = cfg!(not(any(feature = "gen4", feature = "gen5")))
        && effective_ability_focused(state, side_ref) == Abilities::INFILTRATOR;
    target_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SUBSTITUTE)
        && !infiltrates
        && !champions_stalwart(state, side_ref)
}

#[cfg(feature = "doubles")]
fn mark_attempted_action(
    state: &State,
    choice: &Choice,
    side_ref: SideReference,
    ins: &mut StateInstructions,
) {
    let side = state.get_side_immutable(&side_ref);
    let previous_last_used_move = side.last_used_move;
    let moves = &side.get_active_immutable().moves;
    let first_action_move = IntoIterator::into_iter(MOVE_INDICES).find(|index| {
        matches!(
            moves[index].id,
            Choices::FAKEOUT | Choices::FIRSTIMPRESSION | Choices::MATBLOCK
        )
    });
    let recorded = match (previous_last_used_move, first_action_move) {
        (LastUsedMove::Move(_), _) | (LastUsedMove::None, None) => return,
        (_, Some(index))
            if matches!(choice.move_id, Choices::BLOODMOON | Choices::GIGATONHAMMER) =>
        {
            index
        }
        _ => choice.move_index,
    };
    if state.use_last_used_move {
        ins.instruction_list
            .push(Instruction::SetLastUsedMove(SetLastUsedMoveInstruction {
                side_ref,
                last_used_move: LastUsedMove::Move(recorded),
                previous_last_used_move,
            }));
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn prepare_doubles_move(
    state: &mut State,
    choice: &mut Choice,
    side_ref: SideReference,
    external: bool,
) -> DoublesMoveAttempt {
    let mut ins = StateInstructions::default();
    let mut stopped = Vec::new();
    let struggle = choice.move_id == Choices::STRUGGLE;
    let stop = choice.move_id == Choices::NONE;
    let incapacitated = if stop {
        PokemonVolatileStatus::MUSTRECHARGE
    } else {
        PokemonVolatileStatus::TRUANT
    };
    let incapacitated_now = state
        .get_side_immutable(&side_ref)
        .volatile_statuses
        .contains(&incapacitated);
    if !stop || incapacitated_now {
        remove_residual_volatile(state, side_ref, PokemonVolatileStatus::GLAIVERUSH, &mut ins);
    }
    if incapacitated_now {
        push_and_apply(
            state,
            &mut ins,
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref,
                volatile_status: incapacitated,
            }),
        );
        abort_forced_move(state, choice, side_ref, &mut ins);
        state.reverse_instructions(&ins.instruction_list);
        return DoublesMoveAttempt {
            ready: Vec::new(),
            stopped: vec![ins],
            encored: false,
        };
    }
    if stop {
        state.reverse_instructions(&ins.instruction_list);
        return DoublesMoveAttempt {
            ready: Vec::new(),
            stopped: vec![ins],
            encored: false,
        };
    }

    if state
        .get_side_immutable(&side_ref)
        .get_active_immutable()
        .ability
        == Abilities::TRUANT
    {
        push_and_apply(
            state,
            &mut ins,
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref,
                volatile_status: PokemonVolatileStatus::TRUANT,
            }),
        );
    }

    let original_first_move = choice.first_move;
    let original_priority = choice.priority;
    let encored = if struggle {
        encore_and_taunt_before_move::<true>(state, choice, side_ref, &mut ins)
    } else {
        encore_and_taunt_before_move::<false>(state, choice, side_ref, &mut ins)
    };
    if encored {
        choice.first_move = original_first_move;
        if cfg!(feature = "champions") {
            modify_choice_priority(state, &side_ref, choice);
        } else {
            choice.priority = original_priority;
        }
    }
    if STANCE_CHANGE_BEFORE_STATUS {
        apply_stance_change(state, choice, &side_ref, &mut ins);
    }
    if actor_cannot_move(state.get_side_immutable(&side_ref), choice) {
        if !external {
            mark_attempted_action(state, choice, side_ref, &mut ins);
        }
        abort_blocked_move(state, choice, side_ref, ins, true, &mut stopped);
        return DoublesMoveAttempt {
            ready: Vec::new(),
            stopped,
            encored,
        };
    }

    let start = ins.instruction_list.len();
    if struggle {
        before_move_hooks::<true>(
            state,
            choice,
            &side_ref,
            &mut ins,
            ability_before_doubles_move,
            item_before_move_user,
        );
    } else {
        before_move_hooks::<false>(
            state,
            choice,
            &side_ref,
            &mut ins,
            ability_before_doubles_move,
            item_before_move_user,
        );
    }
    let mut hooks = ins.instruction_list.split_off(start);
    if !hooks.iter().any(|i| {
        matches!(
            i,
            Instruction::ChangeStatus(_)
                | Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    volatile_status: PokemonVolatileStatus::CONFUSION,
                    ..
                })
        )
    }) {
        state.reverse_instructions(&hooks);
    } else {
        ins.instruction_list.append(&mut hooks);
    }

    let was_charged = doubles_move_is_locked(state, side_ref, choice);
    let continuing_charge = was_charged && choice.flags.charge;
    if continuing_charge {
        choice.flags.charge = false;
    }
    let move_id = choice.move_id;
    if matches!(
        move_id,
        Choices::EXPLOSION
            | Choices::SELFDESTRUCT
            | Choices::MISTYEXPLOSION
            | Choices::MINDBLOWN
            | Choices::FUTURESIGHT
            | Choices::DOOMDESIRE
    ) {
        choice.move_id = Choices::NONE;
    }
    let before = ins.instruction_list.len();
    choice_before_move(state, choice, &side_ref, &mut ins);
    choice.move_id = move_id;
    if continuing_charge {
        choice.flags.charge = true;
    }
    let mut effects = ins.instruction_list.split_off(before);
    if !effects
        .iter()
        .any(|i| matches!(i, Instruction::ChangeStatus(_)))
    {
        state.reverse_instructions(&effects);
    } else {
        ins.instruction_list.append(&mut effects);
    }

    let applied = ins.instruction_list.len();
    let actor = state.get_side_immutable(&side_ref).get_active_immutable();
    let confusion_ended = if actor.status == PokemonStatus::SLEEP
        && actor.rest_turns > 1
        && !matches!(choice.move_id, Choices::SLEEPTALK | Choices::SNORE)
    {
        let woken_up = status_before_move(state, &side_ref, choice, &mut ins, &mut stopped);
        stopped.extend(woken_up);
        stopped.push(ins.clone());
        ins.percentage = 0.0;
        None
    } else {
        existing_status_conditions::<false>(state, &side_ref, choice, &mut ins, &mut stopped)
    };
    state.reverse_instructions(&ins.instruction_list);
    for attempt in &mut stopped {
        if !external {
            mark_attempted_action(state, choice, side_ref, attempt);
        }
        state.apply_instructions(&attempt.instruction_list);
        abort_forced_move(state, choice, side_ref, attempt);
        state.reverse_instructions(&attempt.instruction_list);
    }
    state.apply_instructions(&ins.instruction_list);
    let actor = state.get_side_immutable(&side_ref).get_active_immutable();
    if choice.move_id == Choices::SLEEPTALK && actor.status == PokemonStatus::SLEEP {
        if let [instruction @ Instruction::SetSleepTurns(change), ..] =
            &ins.instruction_list[applied..]
        {
            if actor.sleep_turns == change.previous_turns {
                state.apply_one_instruction(instruction);
            }
        }
    }

    state.reverse_instructions(&ins.instruction_list);
    let mut ready = Vec::new();
    for mut ins in std::iter::once(ins).chain(confusion_ended) {
        if ins.percentage <= 0.0 {
            continue;
        }
        state.apply_instructions(&ins.instruction_list);
        for instruction in hooks.iter().chain(&effects) {
            push_and_apply(state, &mut ins, instruction.clone());
        }
        if !struggle && !external && state.use_last_used_move {
            set_last_used_move_as_move(
                state.get_side(&side_ref),
                choice.move_index,
                side_ref,
                &mut ins,
                true,
            );
        }
        state.reverse_instructions(&ins.instruction_list);
        ready.push(ins);
    }
    DoublesMoveAttempt {
        ready,
        stopped,
        encored,
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn spend_doubles_pp(
    state: &mut State,
    side_ref: SideReference,
    move_index: PokemonMoveIndex,
    amount: i8,
    ins: &mut StateInstructions,
) {
    let pp = state
        .get_side_immutable(&side_ref)
        .get_active_immutable()
        .moves[&move_index]
        .pp;
    let amount = pp.min(amount);
    if amount > 0 {
        push_and_apply(
            state,
            ins,
            Instruction::DecrementPP(DecrementPPInstruction {
                side_ref,
                move_index,
                amount,
            }),
        );
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_move_is_locked(
    state: &State,
    side_ref: SideReference,
    choice: &Choice,
) -> bool {
    let side = state.get_side_immutable(&side_ref);
    side.volatile_statuses
        .contains(&PokemonVolatileStatus::LOCKEDMOVE)
        || (choice.flags.charge
            && side
                .volatile_statuses
                .contains(&charge_choice_to_volatile(&choice.move_id)))
}

#[cfg(feature = "doubles")]
pub(crate) fn charge_doubles_move(
    state: &mut State,
    choice: &mut Choice,
    side_ref: SideReference,
    ins: &mut StateInstructions,
) -> bool {
    if !choice.flags.charge {
        return false;
    }
    let side = state.get_side_immutable(&side_ref);
    let volatile_status = charge_choice_to_volatile(&choice.move_id);
    if side.volatile_statuses.contains(&volatile_status) {
        push_and_apply(
            state,
            ins,
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref,
                volatile_status,
            }),
        );
        choice.flags.charge = false;
        false
    } else {
        let skip = match choice.move_id {
            Choices::SOLARBEAM | Choices::SOLARBLADE | Choices::ELECTROSHOT => {
                let mut probe = choice.clone();
                modify_choice(state, &mut probe, &Choice::default(), &side_ref);
                !probe.flags.charge
                    || match choice.move_id {
                        Choices::ELECTROSHOT => state.weather_is_active(&Weather::HEAVYRAIN),
                        _ => side.get_active_immutable().ability == Abilities::MEGASOL,
                    }
            }
            _ => false,
        };
        if skip {
            choice.flags.charge = false;
        } else {
            push_and_apply(
                state,
                ins,
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref,
                    volatile_status,
                }),
            );
        }
        !skip
    }
}

#[cfg(feature = "doubles")]
#[derive(Clone)]
pub(crate) struct DoublesImpact {
    pub(crate) choice: Choice,
    pub(crate) damage: i16,
    pub(crate) hp_damage: i16,
    pub(crate) last_hp_damage: Option<i16>,
    pub(crate) hit_sub: bool,
    pub(crate) deferred_secondaries: bool,
    drain: i16,
    reactive_items: HitItems,
    pub(crate) deferred_contact: bool,
}

#[cfg(feature = "doubles")]
pub(crate) struct DoublesHit {
    pub(crate) ins: StateInstructions,
    pub(crate) impact: Option<DoublesImpact>,
    pub(crate) ally_cotton_down_triggers: u8,
}

#[cfg(feature = "doubles")]
impl DoublesHit {
    fn no_impact(ins: StateInstructions) -> Self {
        Self {
            ins,
            impact: None,
            ally_cotton_down_triggers: 0,
        }
    }
}

#[cfg(feature = "doubles")]
pub(crate) struct DoublesRecipient<'a> {
    pub(crate) choice: &'a Choice,
    pub(crate) allied: bool,
    pub(crate) targeted: bool,
    pub(crate) target_category: MoveTargetCategory,
    pub(crate) psychic_blocked: bool,
    pub(crate) fixed_damage: Option<i16>,
    pub(crate) branch_on_damage: bool,
    pub(crate) user_ability_before_hooks: Abilities,
    pub(crate) single_hit: bool,
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_move_type(
    state: &State,
    choice: &Choice,
    side_ref: SideReference,
) -> PokemonType {
    if choice.move_id == Choices::STRUGGLE {
        return PokemonType::TYPELESS;
    }
    let mut modified = choice.clone();
    modify_hit_choice::<false>(
        state,
        &mut modified,
        &Choice::default(),
        &side_ref,
        Abilities::NONE,
        false,
        false,
    );
    modified.move_type
}

#[cfg(feature = "doubles")]
fn dice_for_doubles_hit(
    state: &State,
    attacker: SideReference,
    choice: &Choice,
    defender: &Pokemon,
    damage: Option<(i16, i16)>,
    fixed: bool,
    branch: bool,
) -> Vec<(f32, i16)> {
    let Some((normal, critical)) = damage else {
        return vec![(1.0, 0)];
    };
    let rate = crit_rate(state, attacker, choice, defender.ability);
    let (ordinary, extra) =
        damage_outcomes_with_rate(defender, normal, critical, fixed, branch, rate);
    std::iter::once(ordinary)
        .chain(extra)
        .filter(|(p, _)| *p > 0.0)
        .collect()
}

#[cfg(feature = "doubles")]
fn before_doubles_recipient(
    state: &mut State,
    choice: &mut Choice,
    attacker: SideReference,
    ins: &mut StateInstructions,
) {
    ability_before_doubles_recipient(state, choice, &attacker);
    item_before_move_against(state, choice, &attacker, ins);
}

fn type_blocks_before_magic_bounce(state: &State, choice: &Choice, side: &SideReference) -> bool {
    TYPE_IMMUNITY_PRECEDES_PROTECT
        && choice.move_id == Choices::THUNDERWAVE
        && target_is_immune_to_attack_type(state, choice, side)
}

fn target_blocks_custom_hit(state: &State, choice: &Choice, user: SideReference) -> bool {
    if choice.category != MoveCategory::Status {
        return false;
    }
    let (source, target) = move_modifier_abilities(state, &user);
    let defender = state.get_side_immutable(&user.get_other_side());
    ((is_semi_invulnerable(&defender.volatile_statuses)
        || defender
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SKYDROP))
        && ![source, target].contains(&Abilities::NOGUARD))
        || (target == Abilities::GOODASGOLD
            && !ignores_target_ability_with(source, choice, &target))
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_magic_bounce_active(
    state: &State,
    attacker: SideReference,
    choice: &Choice,
    category: MoveTargetCategory,
    allied: bool,
    psychic_blocked: bool,
) -> bool {
    let side_target = category == MoveTargetCategory::FoeSide;
    if psychic_blocked
        || !magic_bounce_active(state, &attacker, choice, side_target)
        || type_blocks_before_magic_bounce(state, choice, &attacker)
    {
        return false;
    }
    if side_target {
        return true;
    }
    let (source, target) = move_modifier_abilities(state, &attacker);
    let partner = effective_partner_ability(state, &attacker.get_other_side());
    (allied || !is_priority_blocked_by_foe_ability([target, partner], source, choice))
        && !apply_doubles_protection(state, attacker, &mut choice.clone(), category)
}

#[cfg(feature = "doubles")]
pub(crate) fn generate_doubles_hit(
    state: &mut State,
    mut choice: Choice,
    side_ref: SideReference,
    recipient: DoublesRecipient<'_>,
) -> Vec<DoublesHit> {
    let mut ins = StateInstructions::default();
    let mut out = Vec::new();
    let foe_ref = side_ref.get_other_side();
    let struggle = choice.move_id == Choices::STRUGGLE;

    if !recipient.targeted {
        choice.flags.protect = false;
    }
    let self_boost = choice.boost.clone().filter(|boost| {
        recipient.targeted && choice.spread_hit && boost.target == MoveTarget::User
    });
    if self_boost.is_some() {
        choice.boost = None;
    }

    let pollen_heal = recipient.allied && choice.move_id == Choices::POLLENPUFF;
    if pollen_heal {
        let user = state.get_side_immutable(&side_ref);
        if user
            .volatile_statuses
            .contains(&PokemonVolatileStatus::HEALBLOCK)
        {
            return vec![DoublesHit::no_impact(ins)];
        }
        choice.category = MoveCategory::Status;
        choice.heal = Some(Heal {
            amount: 0.5,
            target: MoveTarget::Opponent,
        });
    }

    let original_item = state
        .get_side_immutable(&side_ref)
        .get_active_immutable()
        .item;
    let defender_item = state
        .get_side_immutable(&foe_ref)
        .get_active_immutable()
        .item;
    let has_item_recipient =
        recipient.targeted && !matches!(defender_item, Items::ROCKYHELMET | Items::WEAKNESSPOLICY);
    let target_ability = state
        .get_side_immutable(&foe_ref)
        .get_active_immutable()
        .ability;
    let has_ability_recipient = recipient.targeted
        && !(recipient.allied
            && matches!(
                target_ability,
                Abilities::DAZZLING | Abilities::QUEENLYMAJESTY | Abilities::ARMORTAIL
            ))
        && !(cfg!(feature = "gen4")
            && matches!(
                target_ability,
                Abilities::LIGHTNINGROD | Abilities::STORMDRAIN
            ));
    let damaging_attempt = matches!(
        choice.category,
        MoveCategory::Physical | MoveCategory::Special
    );
    if struggle {
        modify_hit_choice::<true>(
            state,
            &mut choice,
            recipient.choice,
            &side_ref,
            recipient.user_ability_before_hooks,
            has_item_recipient,
            has_ability_recipient,
        );
    } else {
        modify_hit_choice::<false>(
            state,
            &mut choice,
            recipient.choice,
            &side_ref,
            recipient.user_ability_before_hooks,
            has_item_recipient,
            has_ability_recipient,
        );
    }
    if let Some(secondaries) = &mut choice.secondaries {
        secondaries.retain(|secondary| {
            !(secondary.chance == 100.0
                && secondary.target == MoveTarget::User
                && matches!(secondary.effect, Effect::Heal(fraction) if
                    original_item == Items::LIFEORB && fraction == -0.1))
        });
    }

    let (attacker, defender) = state.get_both_sides_immutable(&side_ref);
    let blocked_by_substitute = recipient.targeted
        && choice.category == MoveCategory::Status
        && defender
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
        && !choice.flags.bypasssub
        && !pollen_heal
        && if choice.has_bounced {
            cfg!(feature = "gen5")
                || effective_move_user_ability(state, &side_ref) != Abilities::INFILTRATOR
        } else {
            attacker.get_active_immutable().ability != Abilities::INFILTRATOR
        }
        && !champions_stalwart(state, &side_ref);
    let absorbed = damaging_attempt
        && choice.category == MoveCategory::Status
        && matches!(
            target_ability,
            Abilities::LIGHTNINGROD
                | Abilities::STORMDRAIN
                | Abilities::VOLTABSORB
                | Abilities::WATERABSORB
                | Abilities::SAPSIPPER
                | Abilities::EARTHEATER
        );
    let ion_immunity = !absorbed || cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"));
    let immune = recipient.targeted
        && (recipient.psychic_blocked
            || item_blocks_move(
                state,
                &BattlePosition {
                    side: side_ref,
                    slot: 0,
                },
                &BattlePosition {
                    side: foe_ref,
                    slot: 0,
                },
                &choice,
            )
            || (has_custom_hit(choice.move_id)
                && target_blocks_custom_hit(state, &choice, side_ref))
            || (choice.target == MoveTarget::Opponent
                && ion_immunity
                && move_has_no_effect(state, &choice, &side_ref, false))
            || (damaging_attempt
                && ion_immunity
                && super::damage_calc::doubles_hit_type_multiplier(
                    defender,
                    &choice,
                    effective_move_user_ability(state, &side_ref),
                ) == 0.0
                && !matches!(choice.move_id, Choices::THOUSANDARROWS | Choices::STRUGGLE)));
    let mut did_accuracy = false;
    if cfg!(feature = "gen4") && !immune {
        let mut misses = Vec::new();
        check_move_hit_or_miss(state, &choice, &side_ref, None, &mut ins, &mut misses);
        out.extend(misses.into_iter().map(DoublesHit::no_impact));
        did_accuracy = true;
    }
    let protected = ins.percentage > 0.0
        && recipient.targeted
        && !recipient.psychic_blocked
        && !(immune && TYPE_IMMUNITY_PRECEDES_PROTECT)
        && apply_doubles_protection(state, side_ref, &mut choice, recipient.target_category);
    if protected {
        let mut blocked = Vec::new();
        finish_protected_move(state, &choice, &side_ref, ins, &mut blocked);
        out.extend(blocked.into_iter().map(DoublesHit::no_impact));
        return out;
    }
    if ins.percentage <= 0.0 {
        return out;
    }
    if immune || blocked_by_substitute {
        if choice.crash.is_some() {
            generate_instructions_from_damage(
                state,
                &mut choice,
                0,
                &side_ref,
                &mut ins,
                true,
                &mut Gen4FocusSash::Inactive,
            );
        }
        state.reverse_instructions(&ins.instruction_list);
        append_rampage_interruption(state, side_ref, &Vec::new(), &mut ins);
        out.push(DoublesHit::no_impact(ins));
        return out;
    }
    if !did_accuracy {
        let mut misses = Vec::new();
        check_move_hit_or_miss(state, &choice, &side_ref, None, &mut ins, &mut misses);
        out.extend(misses.into_iter().map(DoublesHit::no_impact));
    }
    if ins.percentage <= 0.0 {
        return out;
    }
    if recipient.targeted && rampage_nullified(&choice) {
        end_interrupted_rampage(state, side_ref, &mut ins);
    }
    if choice.move_id == Choices::FEINT
        && cfg!(feature = "gen4")
        && slot_protection(state.get_side_immutable(&foe_ref)) != Some(Choices::PROTECT)
    {
        out.push(DoublesHit::no_impact(ins));
        return out;
    }
    let effect_target = if recipient.targeted {
        foe_ref
    } else {
        side_ref
    };
    if let Some(effects) = random_hit_effects(state, &choice, side_ref, effect_target) {
        state.reverse_instructions(&ins.instruction_list);
        out.extend(effects.into_iter().map(|effect| {
            let mut branch = ins.clone();
            branch.update_percentage(effect.percentage / 100.0);
            branch.instruction_list.extend(effect.instruction_list);
            DoublesHit::no_impact(branch)
        }));
        return out;
    }
    if matches!(
        choice.move_id,
        Choices::JUNGLEHEALING | Choices::LUNARBLESSING
    ) {
        let target = if recipient.targeted {
            foe_ref
        } else {
            side_ref
        };
        let side = state.get_side(&target);
        if side.get_active_immutable().status != PokemonStatus::NONE {
            add_remove_status_instructions(&mut ins, side.active_index, target, side);
        }
    }
    if recipient.targeted && choice.category != MoveCategory::Status {
        before_doubles_recipient(state, &mut choice, side_ref, &mut ins);
    }
    let mut gen4_sash = Gen4FocusSash::new(state, foe_ref);
    let mut ally_cotton_down_triggers = 0;
    if matches!(choice.move_id, Choices::FUTURESIGHT | Choices::DOOMDESIRE) {
        choice.remove_all_effects();
    } else if recipient.fixed_damage.is_none() {
        if choice.move_id == Choices::BEATUP {
            ally_cotton_down_triggers =
                run_beat_up_doubles(state, &mut choice, &side_ref, &mut gen4_sash, &mut ins);
        } else if has_custom_hit(choice.move_id) {
            apply_custom_hit(state, &choice, side_ref, &mut ins);
        } else {
            choice_special_effect(state, &mut choice, &side_ref, &mut ins);
        }
    }
    let (attacker, defender) = state.get_both_sides_immutable(&side_ref);
    let fixed = recipient.fixed_damage.or_else(|| {
        choice.move_id.fixed_damage(
            attacker.get_active_immutable(),
            defender.get_active_immutable(),
        )
    });
    let damage = fixed
        .map(|damage| (damage, damage))
        .or_else(|| calculate_hit_damage(state, &side_ref, &choice));
    if damage == Some((0, 0)) {
        generate_instructions_from_damage(
            state,
            &mut choice,
            0,
            &side_ref,
            &mut ins,
            true,
            &mut gen4_sash,
        );
        state.reverse_instructions(&ins.instruction_list);
        append_rampage_interruption(state, side_ref, &Vec::new(), &mut ins);
        out.push(DoublesHit {
            ins,
            impact: None,
            ally_cotton_down_triggers,
        });
        return out;
    }
    let defender = state.get_side_immutable(&side_ref.get_other_side());
    let target = defender.get_active_immutable();
    let rolls = dice_for_doubles_hit(
        state,
        side_ref,
        &choice,
        target,
        damage,
        fixed.is_some() || forme_absorbs_move(state, &choice, &side_ref),
        recipient.branch_on_damage,
    );
    let reactive_items = HitItems {
        helmet: defender_item == Items::ROCKYHELMET
            && choice.flags.contact
            && !cfg!(feature = "gen4"),
        weakness_policy: defender_item == Items::WEAKNESSPOLICY
            && fixed.is_none()
            && matches!(
                choice.category,
                MoveCategory::Physical | MoveCategory::Special
            )
            && !cfg!(any(feature = "gen4", feature = "gen5"))
            && super::damage_calc::doubles_hit_type_multiplier(
                defender,
                &choice,
                effective_move_user_ability(state, &side_ref),
            ) > 1.0,
    };
    state.reverse_instructions(&ins.instruction_list);

    out.extend(run_doubles_hit_rolls(
        state,
        side_ref,
        choice,
        ins,
        DoublesRolls {
            values: rolls,
            does_damage: damage.is_some(),
            reactive_items,
            self_boost,
            single_hit: recipient.single_hit,
            ally_cotton_down_triggers,
            gen4_sash,
        },
    ));
    out
}

#[cfg(feature = "doubles")]
pub(crate) const DOUBLES_GUARDS: [PokemonSideCondition; 4] = [
    PokemonSideCondition::WideGuard,
    PokemonSideCondition::QuickGuard,
    PokemonSideCondition::CraftyShield,
    PokemonSideCondition::MatBlock,
];

const SLOT_SHIELDS: [(PokemonVolatileStatus, Choices, bool); 7] = [
    (PokemonVolatileStatus::PROTECT, Choices::PROTECT, true),
    (
        PokemonVolatileStatus::SPIKYSHIELD,
        Choices::SPIKYSHIELD,
        true,
    ),
    (
        PokemonVolatileStatus::BANEFULBUNKER,
        Choices::BANEFULBUNKER,
        true,
    ),
    (
        PokemonVolatileStatus::KINGSSHIELD,
        Choices::KINGSSHIELD,
        false,
    ),
    (PokemonVolatileStatus::OBSTRUCT, Choices::OBSTRUCT, false),
    (PokemonVolatileStatus::SILKTRAP, Choices::SILKTRAP, false),
    (
        PokemonVolatileStatus::BURNINGBULWARK,
        Choices::BURNINGBULWARK,
        false,
    ),
];

#[cfg(feature = "doubles")]
pub(crate) fn protection_volatile(move_id: Choices) -> Option<PokemonVolatileStatus> {
    let shield = match move_id {
        Choices::DETECT => Choices::PROTECT,
        Choices::ENDURE => return Some(PokemonVolatileStatus::ENDURE),
        _ => move_id,
    };
    SLOT_SHIELDS
        .iter()
        .find_map(|&(status, id, _)| (id == shield).then_some(status))
}

pub(crate) fn active_shield(side: &Side) -> Option<Choices> {
    SLOT_SHIELDS
        .iter()
        .find_map(|&(status, shield, _)| side.volatile_statuses.contains(&status).then_some(shield))
}

fn shield_blocks(shield: Choices, choice: &Choice) -> bool {
    choice.flags.protect
        && (choice.category != MoveCategory::Status
            || SLOT_SHIELDS
                .iter()
                .any(|&(_, move_id, blocks_status)| shield == move_id && blocks_status))
}

fn stop_at_shield(choice: &mut Choice, contact_shield: Option<Choices>) {
    choice.remove_effects_for_protect();
    if choice.crash.is_some() {
        choice.accuracy = 0.0;
    }
    let mut boosts = StatBoosts::default();
    match contact_shield {
        Some(Choices::SPIKYSHIELD) => {
            choice.heal = Some(Heal {
                target: MoveTarget::User,
                amount: -0.125,
            })
        }
        Some(Choices::BANEFULBUNKER) => {
            choice.status = Some(Status {
                target: MoveTarget::User,
                status: PokemonStatus::POISON,
            })
        }
        Some(Choices::BURNINGBULWARK) => {
            choice.status = Some(Status {
                target: MoveTarget::User,
                status: PokemonStatus::BURN,
            })
        }
        Some(Choices::KINGSSHIELD) => {
            boosts.attack = if cfg!(any(feature = "gen6", feature = "gen7")) {
                -2
            } else {
                -1
            }
        }
        Some(Choices::OBSTRUCT) => boosts.defense = -2,
        Some(Choices::SILKTRAP) => boosts.speed = -1,
        _ => {}
    }
    if boosts != StatBoosts::default() {
        choice.boost = Some(Boost {
            target: MoveTarget::User,
            boosts,
        });
    }
}

#[cfg(feature = "doubles")]
fn slot_protection(side: &Side) -> Option<Choices> {
    let mut shield = active_shield(side)?;
    if shield == Choices::PROTECT {
        if let LastUsedMove::Move(index) = side.last_used_move {
            if side.get_active_immutable().moves[&index].id == Choices::OBSTRUCT {
                shield = Choices::OBSTRUCT;
            }
        }
    }
    Some(shield)
}

#[cfg(feature = "doubles")]
pub(crate) fn has_stalling_shield(side: &Side) -> bool {
    SLOT_SHIELDS
        .iter()
        .any(|(status, _, _)| side.volatile_statuses.contains(status))
        || side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::ENDURE)
}

#[cfg(feature = "doubles")]
fn apply_doubles_protection(
    state: &State,
    attacker: SideReference,
    choice: &mut Choice,
    target_category: MoveTargetCategory,
) -> bool {
    let (source, target) = state.get_both_sides_immutable(&attacker);
    let status = choice.category == MoveCategory::Status;
    let sc = &target.side_conditions;
    let natural_priority = MOVES[&choice.move_id].priority;
    let priority = if cfg!(feature = "gen5") {
        natural_priority
    } else {
        choice.priority
    };
    let guard = (sc.crafty_shield > 0
        && status
        && !matches!(
            target_category,
            MoveTargetCategory::SelfTarget | MoveTargetCategory::All
        ))
        || (choice.flags.protect
            && ((sc.quick_guard > 0 && priority > 0)
                || (sc.mat_block > 0 && !status)
                || (sc.wide_guard > 0
                    && (!status || !cfg!(any(feature = "gen5", feature = "gen6")))
                    && matches!(
                        target_category,
                        MoveTargetCategory::AllAdjacent | MoveTargetCategory::AllAdjacentFoes
                    ))));
    let shield = slot_protection(target).filter(|shield| shield_blocks(*shield, choice));
    if !guard && shield.is_none() {
        return false;
    }

    let pads = source.get_active_immutable().item == Items::PROTECTIVEPADS
        && doubles_item_active(
            state,
            BattlePosition {
                side: attacker,
                slot: 0,
            },
        );
    let punishes = choice.flags.contact && !guard && !pads && !field_fails_move(state, choice);
    stop_at_shield(choice, shield.filter(|_| punishes));
    true
}

#[cfg(feature = "doubles")]
pub(crate) fn remove_doubles_guards(
    state: &mut State,
    side: SideReference,
    ins: &mut StateInstructions,
) {
    for guard in DOUBLES_GUARDS {
        let amount = state.get_side_immutable(&side).get_side_condition(guard);
        if amount > 0 {
            set_doubles_side_condition(state, side, guard, 0, ins);
        }
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn set_doubles_side_condition(
    state: &mut State,
    side: SideReference,
    condition: PokemonSideCondition,
    value: i8,
    ins: &mut StateInstructions,
) {
    let amount = value
        - state
            .get_side_immutable(&side)
            .get_side_condition(condition);
    if amount != 0 {
        push_and_apply(
            state,
            ins,
            Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                side_ref: side,
                side_condition: condition,
                amount,
            }),
        );
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn break_doubles_protection(
    state: &mut State,
    side: SideReference,
    break_guards: bool,
    ins: &mut StateInstructions,
) {
    let blocked = slot_protection(state.get_side_immutable(&side)).is_some()
        || (break_guards
            && DOUBLES_GUARDS.iter().any(|condition| {
                state
                    .get_side_immutable(&side)
                    .get_side_condition(*condition)
                    > 0
            }));
    for (volatile, _, _) in SLOT_SHIELDS {
        if state
            .get_side_immutable(&side)
            .volatile_statuses
            .contains(&volatile)
        {
            push_and_apply(
                state,
                ins,
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: side,
                    volatile_status: volatile,
                }),
            );
        }
    }
    if break_guards {
        remove_doubles_guards(state, side, ins);
    }
    if blocked && !cfg!(any(feature = "gen4", feature = "gen5")) {
        set_doubles_side_condition(state, side, PokemonSideCondition::Protect, 0, ins);
    }
}

#[cfg(feature = "doubles")]
#[derive(Clone, Copy)]
struct HitItems {
    helmet: bool,
    weakness_policy: bool,
}

#[cfg(feature = "doubles")]
struct DoublesRolls {
    values: Vec<(f32, i16)>,
    does_damage: bool,
    reactive_items: HitItems,
    self_boost: Option<Boost>,
    single_hit: bool,
    ally_cotton_down_triggers: u8,
    gen4_sash: Gen4FocusSash,
}

#[cfg(feature = "doubles")]
fn run_doubles_hit_rolls(
    state: &mut State,
    side_ref: SideReference,
    mut choice: Choice,
    ins: StateInstructions,
    rolls: DoublesRolls,
) -> Vec<DoublesHit> {
    let foe_ref = side_ref.get_other_side();
    let mut out = Vec::new();
    let DoublesRolls {
        values,
        does_damage,
        reactive_items,
        self_boost,
        single_hit,
        ally_cotton_down_triggers,
        gen4_sash,
    } = rolls;
    let hit_count = if single_hit {
        1
    } else {
        move_hit_count(state, &choice, &side_ref)
    };
    let per_hit_contact = hit_count > 1;
    let deferred_secondaries = choice.spread_hit && hit_count == 1;
    for (roll_chance, damage_amount) in values {
        let mut start = ins.clone();
        start.update_percentage(roll_chance);
        let mut branches = vec![(start, HitTotal::default(), gen4_sash)];
        for hit_index in 0..hit_count {
            let mut next = Vec::new();
            for (mut hit, mut total, mut gen4_sash) in branches {
                state.apply_instructions(&hit.instruction_list);
                let defender = state.get_side_immutable(&foe_ref);
                let user = state.get_side_immutable(&side_ref).get_active_immutable();
                let interrupted = hit_index > 0
                    && (user.hp == 0
                        || (user.status == PokemonStatus::SLEEP
                            && (!choice.sleep_talk_move || cfg!(feature = "gen4"))));
                if does_damage && (interrupted || defender.get_active_immutable().hp == 0) {
                    state.reverse_instructions(&hit.instruction_list);
                    next.push((hit, total, gen4_sash));
                    continue;
                }
                let dealt = if does_damage {
                    generate_instructions_from_damage(
                        state,
                        &mut choice,
                        damage_amount,
                        &side_ref,
                        &mut hit,
                        true,
                        &mut gen4_sash,
                    )
                } else {
                    HitDamage::default()
                };
                total.add(
                    dealt,
                    choice.drain,
                    MOVES.get(&choice.move_id).and_then(|m| m.drain).is_some(),
                );
                apply_doubles_hit_effects(state, &side_ref, &mut choice, &mut hit, dealt.hit_sub);
                let secondaries = choice
                    .secondaries
                    .as_ref()
                    .filter(|_| !deferred_secondaries)
                    .map(|secondaries| uncloaked_secondaries(state, foe_ref, secondaries));
                state.reverse_instructions(&hit.instruction_list);
                let hits = if let Some(secondaries) = secondaries {
                    get_instructions_from_secondaries(
                        state,
                        &choice,
                        &secondaries,
                        &side_ref,
                        hit,
                        dealt.hit_sub,
                    )
                } else {
                    vec![hit]
                };
                for mut hit in hits {
                    let mut total = total;
                    if per_hit_contact && !dealt.hit_sub && dealt.amount > 0 {
                        state.apply_instructions(&hit.instruction_list);
                        let user_destiny_bonded =
                            knocked_out_destiny_bond_foe(state, side_ref, &choice);
                        choice.earlier_hits_damage = total.hp_damage - dealt.amount;
                        total.ally_cotton_down_triggers += u8::from(run_doubles_damaging_hit(
                            state,
                            &choice,
                            side_ref,
                            dealt.amount,
                            reactive_items,
                            user_destiny_bonded,
                            &mut hit,
                        ));
                        state.reverse_instructions(&hit.instruction_list);
                    }
                    next.push((hit, total, gen4_sash));
                }
            }
            branches = next;
        }
        for (mut hit, total, gen4_sash) in branches {
            let mut effect_choice = choice.clone();
            let boost = choice.boost.as_ref().filter(|boost| {
                !matches!(choice.move_id, Choices::DEFOG | Choices::MINIMIZE)
                    && (!total.hit_sub || boost.target == MoveTarget::User)
            });
            if boost.is_some() || gen4_sash == Gen4FocusSash::Activated {
                state.apply_instructions(&hit.instruction_list);
                if let Some(boost) = boost {
                    let before_boosts = hit.instruction_list.len();
                    apply_move_boosts(state, &choice, boost, &side_ref, &mut hit);
                    if !reflected_pivot_succeeds(
                        state,
                        &choice,
                        side_ref,
                        hit.instruction_list.len() > before_boosts,
                    ) {
                        effect_choice.flags.pivot = false;
                    }
                }
                gen4_sash.finish(state, foe_ref, &mut hit);
                state.reverse_instructions(&hit.instruction_list);
            }
            effect_choice.boost = self_boost.clone();
            out.push(DoublesHit {
                ins: hit,
                impact: Some(DoublesImpact {
                    choice: effect_choice,
                    damage: total.damage,
                    hp_damage: total.hp_damage,
                    last_hp_damage: total.last_hp_damage,
                    hit_sub: total.hit_sub,
                    drain: total.drain,
                    reactive_items,
                    deferred_contact: !per_hit_contact,
                    deferred_secondaries,
                }),
                ally_cotton_down_triggers: ally_cotton_down_triggers
                    + total.ally_cotton_down_triggers,
            });
        }
    }
    out
}

fn apply_move_boosts(
    state: &mut State,
    choice: &Choice,
    boost: &Boost,
    side_ref: &SideReference,
    ins: &mut StateInstructions,
) {
    let foe_ref = side_ref.get_other_side();
    let bypasses_substitute = if choice.move_id == Choices::DEFOG {
        !cfg!(any(feature = "gen4", feature = "gen5"))
            && move_modifier_abilities(state, side_ref).0 == Abilities::INFILTRATOR
    } else {
        choice.flags.bypasssub
    };
    let removed_substitute = bypasses_substitute
        && state
            .get_side(&foe_ref)
            .volatile_statuses
            .remove_with_check(&PokemonVolatileStatus::SUBSTITUTE);
    get_instructions_from_boosts(state, boost, side_ref, ins);
    if removed_substitute {
        state
            .get_side(&foe_ref)
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
    }
}

#[cfg(feature = "doubles")]
#[derive(Clone, Copy, Default)]
struct HitTotal {
    damage: i16,
    hp_damage: i16,
    last_hp_damage: Option<i16>,
    drain: i16,
    hit_sub: bool,
    ally_cotton_down_triggers: u8,
}

#[cfg(feature = "doubles")]
impl HitTotal {
    fn add(&mut self, hit: HitDamage, drain: Option<f32>, move_drains: bool) {
        self.damage += hit.amount;
        self.hit_sub = hit.hit_sub;
        if hit.hit_sub {
            if move_drains {
                if let Some(drain) = drain.filter(|_| hit.amount > 0) {
                    let amount = (f32::from(hit.amount) * drain.abs()).ceil() as i16;
                    self.drain += if drain > 0.0 { amount } else { -amount };
                }
            }
        } else {
            self.hp_damage += hit.amount;
            if hit.hit_hp {
                self.last_hp_damage = Some(hit.amount);
                if let Some(drain) = drain.filter(|_| hit.amount > 0) {
                    let heal = f32::from(hit.amount) * drain;
                    self.drain += if cfg!(feature = "gen4") {
                        (heal.abs().floor() as i16).max(1) * if drain > 0.0 { 1 } else { -1 }
                    } else {
                        heal.round() as i16
                    };
                }
            }
        }
    }
}

#[cfg(feature = "doubles")]
fn apply_doubles_hit_effects(
    state: &mut State,
    side_ref: &SideReference,
    choice: &mut Choice,
    ins: &mut StateInstructions,
    hit_sub: bool,
) {
    if !hit_sub {
        apply_hit_effects(state, side_ref, choice, ins, false);
        return;
    }
    let mut through_substitute = choice.clone();
    if through_substitute
        .heal
        .as_ref()
        .is_some_and(|heal| heal.target == MoveTarget::Opponent)
    {
        through_substitute.heal = None;
    }
    if through_substitute
        .volatile_status
        .as_ref()
        .is_some_and(|effect| effect.target == MoveTarget::Opponent)
    {
        through_substitute.volatile_status = None;
    }
    if through_substitute
        .status
        .as_ref()
        .is_some_and(|status| status.target == MoveTarget::Opponent)
    {
        through_substitute.status = None;
    }
    apply_hit_effects(state, side_ref, &through_substitute, ins, false);
}

#[cfg(feature = "doubles")]
fn uncloaked_secondaries<'a>(
    state: &State,
    target_side: SideReference,
    secondaries: &'a Vec<Secondary>,
) -> std::borrow::Cow<'a, Vec<Secondary>> {
    let target = BattlePosition {
        side: target_side,
        slot: 0,
    };
    if secondaries
        .iter()
        .any(|secondary| covert_cloak_filters(state, &target, secondary))
    {
        std::borrow::Cow::Owned(
            secondaries
                .iter()
                .filter(|secondary| !covert_cloak_filters(state, &target, secondary))
                .cloned()
                .collect(),
        )
    } else {
        std::borrow::Cow::Borrowed(secondaries)
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_hit_secondaries(
    state: &mut State,
    side_ref: SideReference,
    impact: &DoublesImpact,
) -> Vec<StateInstructions> {
    let baseline = StateInstructions::default();
    let Some(secondaries) = &impact.choice.secondaries else {
        return vec![baseline];
    };
    let secondaries = uncloaked_secondaries(state, side_ref.get_other_side(), secondaries);
    get_instructions_from_secondaries(
        state,
        &impact.choice,
        &secondaries,
        &side_ref,
        baseline,
        impact.hit_sub,
    )
}

#[cfg(feature = "doubles")]
pub(crate) fn knocked_out_destiny_bond_foe(
    state: &State,
    side_ref: SideReference,
    choice: &Choice,
) -> bool {
    let foe = state.get_side_immutable(&side_ref.get_other_side());
    !choice.ally_target
        && foe.get_active_immutable().hp == 0
        && foe
            .volatile_statuses
            .contains(&PokemonVolatileStatus::DESTINYBOND)
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_damaging_hit(
    state: &mut State,
    side_ref: SideReference,
    impact: &DoublesImpact,
    user_destiny_bonded: bool,
    ins: &mut StateInstructions,
) -> bool {
    run_doubles_damaging_hit(
        state,
        &impact.choice,
        side_ref,
        impact.hp_damage,
        impact.reactive_items,
        user_destiny_bonded,
        ins,
    )
}

#[cfg(feature = "doubles")]
fn run_doubles_damaging_hit(
    state: &mut State,
    choice: &Choice,
    side_ref: SideReference,
    hp_damage: i16,
    reactive_items: HitItems,
    user_destiny_bonded: bool,
    ins: &mut StateInstructions,
) -> bool {
    let foe_ref = side_ref.get_other_side();
    let mut ally_cotton_down = false;
    let user = state.get_side_immutable(&side_ref).get_active_immutable();
    let magic_guard = user.ability == Abilities::MAGICGUARD;
    if user.hp > 0 || cfg!(feature = "champions") {
        let mut choice = choice.clone();
        choice.user_destiny_bonded = user_destiny_bonded;
        let target_ability = state
            .get_side_immutable(&foe_ref)
            .get_active_immutable()
            .ability;
        if magic_guard && matches!(target_ability, Abilities::ROUGHSKIN | Abilities::IRONBARBS) {
            choice.flags.contact = false;
        }
        ally_cotton_down = choice.ally_target
            && effective_move_user_ability(state, &foe_ref) == Abilities::COTTONDOWN;
        ability_after_damage_hit(state, &mut choice, &side_ref, hp_damage, ins);
        if cfg!(any(feature = "gen5", feature = "gen6"))
            && !choice.ally_target
            && matches!(
                effective_move_user_ability(state, &foe_ref),
                Abilities::ROUGHSKIN | Abilities::IRONBARBS | Abilities::AFTERMATH
            )
            && state
                .get_side_immutable(&side_ref)
                .get_active_immutable()
                .hp
                <= 0
            && state.side_one.visible_alive_pkmn() == 0
            && state.side_two.visible_alive_pkmn() == 0
        {
            push_and_apply(
                state,
                ins,
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: foe_ref,
                    side_condition: PokemonSideCondition::LastFaint,
                    amount: 1,
                }),
            );
        }
    }
    if reactive_items.helmet && !magic_guard {
        let user = state.get_side_immutable(&side_ref).get_active_immutable();
        damage_doubles_user(state, side_ref, (user.maxhp / 6).max(1), ins);
    }
    let target = state.get_side_immutable(&foe_ref).get_active_immutable();
    if reactive_items.weakness_policy && target.hp > 0 && target.item == Items::WEAKNESSPOLICY {
        for stat in [
            PokemonBoostableStat::Attack,
            PokemonBoostableStat::SpecialAttack,
        ] {
            apply_boost_instruction(state.get_side(&foe_ref), &stat, &2, &foe_ref, &foe_ref, ins);
        }
        change_held_item(state, foe_ref, Items::NONE, ins);
        item_consumed(
            state,
            &BattlePosition {
                side: foe_ref,
                slot: 0,
            },
            ins,
        );
    }
    ally_cotton_down
}

#[cfg(feature = "doubles")]
pub(crate) fn damage_doubles_user(
    state: &mut State,
    side_ref: SideReference,
    amount: i16,
    ins: &mut StateInstructions,
) {
    let damage_amount = amount.min(
        state
            .get_side_immutable(&side_ref)
            .get_active_immutable()
            .hp,
    );
    if damage_amount > 0 {
        push_and_apply(
            state,
            ins,
            Instruction::Damage(DamageInstruction {
                side_ref,
                damage_amount,
            }),
        );
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn finish_doubles_move(
    state: &mut State,
    side_ref: SideReference,
    choice: &Choice,
    hits: &[(BattlePosition, DoublesImpact)],
    flung_life_orb: bool,
    ins: &mut StateInstructions,
) {
    let user = state.get_side_immutable(&side_ref).get_active_immutable();
    if user.hp <= 0 {
        return;
    }
    let impacts = hits.iter().map(|(_, impact)| impact);
    let drain: i16 = impacts.clone().map(|impact| impact.drain).sum();
    let recoil: f32 = impacts
        .clone()
        .map(|impact| {
            let damage = f32::from(impact.damage);
            match impact.choice.recoil {
                Some(0.33) => damage / 3.0,
                Some(fraction) => damage * fraction,
                None => 0.0,
            }
        })
        .sum();
    let recoil = if recoil == 0.0 {
        0
    } else if cfg!(feature = "gen4") {
        (recoil.floor() as i16).max(1)
    } else {
        (recoil.round() as i16).max(1)
    };
    let substitute_only = impacts.clone().all(|impact| impact.hp_damage == 0);
    let damaging_hit = impacts.clone().any(|impact| impact.damage > 0);
    let life_orb = damaging_hit
        && (user.item == Items::LIFEORB || flung_life_orb)
        && user.ability != Abilities::MAGICGUARD
        && (!cfg!(feature = "gen4") || !substitute_only)
        && !(user.ability == Abilities::SHEERFORCE && sheer_force_eligible(choice));
    if drain > 0 {
        let heal_amount = drain.min(user.maxhp - user.hp);
        if heal_amount > 0 {
            push_and_apply(
                state,
                ins,
                Instruction::Heal(HealInstruction {
                    side_ref,
                    heal_amount,
                }),
            );
        }
    }
    damage_doubles_user(state, side_ref, (-drain).max(0), ins);
    damage_doubles_user(state, side_ref, recoil, ins);
    if choice.move_id == Choices::STRUGGLE && damaging_hit {
        let hp = state
            .get_side_immutable(&side_ref)
            .get_active_immutable()
            .maxhp;
        let rounded = !cfg!(feature = "gen4") && hp % 4 >= 2;
        damage_doubles_user(state, side_ref, (hp / 4 + i16::from(rounded)).max(1), ins);
    }
    if life_orb {
        let hp = state
            .get_side_immutable(&side_ref)
            .get_active_immutable()
            .maxhp;
        damage_doubles_user(state, side_ref, (hp / 10).max(1), ins);
    }
    if let Some(boost) = impacts
        .clone()
        .find_map(|impact| impact.choice.boost.as_ref())
    {
        get_instructions_from_boosts(state, boost, &side_ref, ins);
    }
    if impacts.clone().any(|impact| impact.choice.flags.pivot)
        && state
            .get_side_immutable(&side_ref)
            .get_active_immutable()
            .hp
            > 0
    {
        apply_pivot_instructions(state, side_ref, choice, &Choice::default(), ins, false);
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_drag(
    state: &mut State,
    dragged_position: BattlePosition,
) -> Vec<StateInstructions> {
    let mut out = Vec::new();
    if state
        .get_side_immutable(&dragged_position.side)
        .get_active_immutable()
        .ability
        == Abilities::GUARDDOG
    {
        out.push(StateInstructions::default());
    } else {
        get_instructions_from_drag(
            state,
            dragged_position.side,
            StateInstructions::default(),
            &mut out,
            Some(dragged_position),
        );
    }
    out
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_after_hit(
    state: &mut State,
    side_ref: SideReference,
    impact: &DoublesImpact,
    ins: &mut StateInstructions,
) {
    if impact.damage > 0 || impact.choice.blocked_by_forme {
        let user = state.get_side(&side_ref).get_active();
        let loafing = user.ability == Abilities::TRUANT;
        if loafing {
            user.ability = Abilities::NONE;
        }
        choice_after_damage_hit(state, &impact.choice, &side_ref, ins, impact.hit_sub);
        if loafing {
            state.get_side(&side_ref).get_active().ability = Abilities::TRUANT;
        }
    }
}

fn reflected_pivot_succeeds(
    state: &State,
    choice: &Choice,
    source: SideReference,
    boost_applied: bool,
) -> bool {
    !choice.has_bounced
        || choice.move_id != Choices::PARTINGSHOT
        || cfg!(feature = "gen6")
        || boost_applied
        || move_modifier_abilities(state, &source).1 == Abilities::MIRRORARMOR
}

fn move_has_no_effect(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    check_psychic_terrain: bool,
) -> bool {
    let (_attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let defender = defending_side.get_active_immutable();

    if choice.has_bounced
        && choice.aims_at_opponent()
        && (is_semi_invulnerable(&defending_side.volatile_statuses)
            || defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SKYDROP))
    {
        return true;
    }

    if dark_type_blocks_prankster(state, choice, attacking_side_ref) {
        return true;
    }

    if choice.move_id == Choices::TRANSFORM {
        let (user_ability, _, target_ability) = focused_abilities(state, attacking_side_ref);
        if is_semi_invulnerable(&defending_side.volatile_statuses)
            || (target_ability == Abilities::GOODASGOLD
                && !ignores_target_ability_with(user_ability, choice, &target_ability))
        {
            return true;
        }
    }

    let grass_is_immune = choice.move_id == Choices::LEECHSEED
        || (cfg!(not(any(feature = "gen4", feature = "gen5"))) && choice.flags.powder);
    if grass_is_immune
        && choice.target == MoveTarget::Opponent
        && defender.has_type(&PokemonType::GRASS)
    {
        return true;
    }

    if choice.move_type == PokemonType::ELECTRIC
        && choice.target == MoveTarget::Opponent
        && defender.has_type(&PokemonType::GROUND)
    {
        return true;
    } else if choice.move_id == Choices::ENCORE {
        return match state
            .get_side_immutable(&attacking_side_ref.get_other_side())
            .last_used_move
        {
            LastUsedMove::Move(index) => {
                defender.moves[&index].id == Choices::TRANSFORM
                    || defender.copied_move_is_unused(&index)
            }
            _ => true,
        };
    }
    check_psychic_terrain && psychic_terrain_blocks(state, choice, attacking_side_ref)
}

fn psychic_terrain_blocks(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> bool {
    let defending_side_ref = attacking_side_ref.get_other_side();
    state.terrain_is_active(&Terrain::PSYCHICTERRAIN)
        && state
            .get_side_immutable(&defending_side_ref)
            .get_active_immutable()
            .is_grounded_with(ability_unless_singles_suppressed(
                state,
                &defending_side_ref,
            ))
        && choice.aims_at_opponent()
        && choice.priority > 0
}

fn abort_forced_move(
    state: &mut State,
    choice: &Choice,
    side_ref: SideReference,
    ins: &mut StateInstructions,
) {
    let side = state.get_side_immutable(&side_ref);
    if choice.flags.charge {
        let volatile_status = charge_choice_to_volatile(&choice.move_id);
        if side.volatile_statuses.contains(&volatile_status) {
            push_and_apply(
                state,
                ins,
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref,
                    volatile_status,
                }),
            );
        }
    }
    end_interrupted_rampage(state, side_ref, ins);
}

fn rampage_nullified(choice: &Choice) -> bool {
    choice.move_id.is_rampage() && choice.category == MoveCategory::Status
}

pub(crate) fn end_interrupted_rampage(
    state: &mut State,
    side_ref: SideReference,
    ins: &mut StateInstructions,
) {
    let side = state.get_side_immutable(&side_ref);
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::LOCKEDMOVE)
    {
        let fatigue = side.volatile_status_durations.lockedmove >= 2;
        end_rampage(state, side_ref, ins, fatigue);
    }
}

fn append_rampage_interruption(
    state: &mut State,
    side_ref: SideReference,
    applied: &Vec<Instruction>,
    branch: &mut StateInstructions,
) {
    if !state
        .get_side_immutable(&side_ref)
        .volatile_statuses
        .contains(&PokemonVolatileStatus::LOCKEDMOVE)
    {
        return;
    }
    state.reverse_instructions(applied);
    state.apply_instructions(&branch.instruction_list);
    end_interrupted_rampage(state, side_ref, branch);
    state.reverse_instructions(&branch.instruction_list);
    state.apply_instructions(applied);
}

fn end_rampage(
    state: &mut State,
    side_ref: SideReference,
    ins: &mut StateInstructions,
    fatigue: bool,
) {
    let ability = survival_ability(state, side_ref);
    let active = state.get_side_immutable(&side_ref).get_active_immutable();
    let keep_move_disables = ability == Abilities::GORILLATACTICS || active.item.is_choice();
    let fatigue = fatigue && active.hp > 0 && ability != Abilities::OWNTEMPO;
    let check_lum_berry = fatigue && active.item == Items::LUMBERRY;
    state.end_rampage(side_ref, ins, keep_move_disables, fatigue);
    if check_lum_berry {
        #[cfg(feature = "doubles")]
        if is_doubles_state(state) {
            update_doubles_item(
                state,
                &BattlePosition {
                    side: side_ref,
                    slot: 0,
                },
                ins,
            );
            return;
        }
        super::items::cure_singles_rampage_confusion(state, side_ref, ins);
    }
}

pub(crate) fn finish_rampage_after_move(
    state: &mut State,
    side_ref: SideReference,
    ins: &mut StateInstructions,
) {
    let side = state.get_side_immutable(&side_ref);
    if !cfg!(feature = "gen4")
        && side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::LOCKEDMOVE)
        && side.volatile_status_durations.lockedmove >= 2
    {
        end_rampage(state, side_ref, ins, true);
    }
}

fn abort_blocked_move(
    state: &mut State,
    choice: &Choice,
    side_ref: SideReference,
    mut ins: StateInstructions,
    status_first: bool,
    stopped: &mut Vec<StateInstructions>,
) {
    abort_forced_move(state, choice, side_ref, &mut ins);
    let checks_status = match state
        .get_side_immutable(&side_ref)
        .get_active_immutable()
        .status
    {
        PokemonStatus::SLEEP => true,
        PokemonStatus::FREEZE => !CHOICE_THAWS_USER.contains(&choice.move_id),
        _ => false,
    };
    if status_first && checks_status {
        let woken_up = status_before_move(state, &side_ref, choice, &mut ins, stopped);
        stopped.extend(woken_up);
    }
    state.reverse_instructions(&ins.instruction_list);
    if ins.percentage > 0.0 {
        stopped.push(ins);
    }
}

fn cannot_use_move(state: &State, choice: &Choice, attacking_side_ref: &SideReference) -> bool {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);

    if defending_side.get_active_immutable().hp == 0 && choice.category != MoveCategory::Status {
        return true;
    }
    actor_cannot_move(attacking_side, choice)
}

pub(crate) fn actor_cannot_move(attacking_side: &Side, choice: &Choice) -> bool {
    if attacking_side.move_blocked_by_volatile(choice) {
        return true;
    }
    if attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TAUNT)
        && matches!(choice.category, MoveCategory::Status)
    {
        return true;
    } else if attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::FLINCH)
    {
        return true;
    }
    false
}

#[cfg(feature = "terastallization")]
fn terastallized_base_power_floor(
    state: &mut State,
    choice: &mut Choice,
    attacking_side: &SideReference,
) {
    let attacker = state
        .get_side_immutable(attacking_side)
        .get_active_immutable();

    if attacker.terastallized
        && choice.move_type == attacker.tera_type
        && choice.base_power < 60.0
        && choice.priority <= 0
        && choice.multi_hit() == MultiHitMove::None
        && choice.multi_accuracy() == MultiAccuracyMove::None
    {
        choice.base_power = 60.0;
    }
}

fn before_move<const STRUGGLE: bool>(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: &SideReference,
    incoming_instructions: &mut StateInstructions,
) -> bool {
    let ability = before_move_hooks::<STRUGGLE>(
        state,
        choice,
        attacking_side,
        incoming_instructions,
        ability_before_move,
        item_before_move,
    );
    choice_before_move(state, choice, attacking_side, incoming_instructions);
    modify_hit_choice::<STRUGGLE>(
        state,
        choice,
        defender_choice,
        attacking_side,
        ability,
        true,
        true,
    );
    charge_move(choice, state.get_side_immutable(attacking_side));
    apply_protect(state, choice, attacking_side)
}

fn before_move_hooks<const STRUGGLE: bool>(
    state: &mut State,
    choice: &mut Choice,
    attacking_side: &SideReference,
    incoming_instructions: &mut StateInstructions,
    ability_hook: impl FnOnce(&mut State, &mut Choice, &SideReference, &mut StateInstructions),
    item_hook: impl FnOnce(&mut State, &mut Choice, &SideReference, &mut StateInstructions),
) -> Abilities {
    #[cfg(feature = "terastallization")]
    if !STRUGGLE {
        terastallized_base_power_floor(state, choice, attacking_side);
    }

    let (ability, item) = if STRUGGLE {
        let active = state
            .get_side_immutable(attacking_side)
            .get_active_immutable();
        (active.ability, active.item)
    } else {
        (Abilities::NONE, Items::NONE)
    };
    if !STRUGGLE
        || !matches!(
            ability,
            Abilities::PROTEAN | Abilities::LIBERO | Abilities::GORILLATACTICS
        )
    {
        ability_hook(state, choice, attacking_side, incoming_instructions);
    }
    if !STRUGGLE
        || !matches!(
            item,
            Items::CHOICEBAND | Items::CHOICESPECS | Items::CHOICESCARF
        )
    {
        item_hook(state, choice, attacking_side, incoming_instructions);
    }
    ability
}

fn modify_hit_choice<const STRUGGLE: bool>(
    state: &State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: &SideReference,
    user_ability_before_hooks: Abilities,
    has_recipient: bool,
    has_ability_recipient: bool,
) {
    modify_choice(state, choice, defender_choice, attacking_side);

    if !STRUGGLE || user_ability_before_hooks != Abilities::NORMALIZE {
        ability_modify_attack_being_used(state, choice, defender_choice, attacking_side);
    }
    let type_blocks_absorption =
        choice.has_bounced && type_blocks_before_magic_bounce(state, choice, attacking_side);
    let reflected_thunder_wave = choice.has_bounced && choice.move_id == Choices::THUNDERWAVE;
    if has_ability_recipient
        && !type_blocks_absorption
        && (!STRUGGLE
            || state
                .get_side_immutable(&attacking_side.get_other_side())
                .get_active_immutable()
                .ability
                != Abilities::WONDERGUARD)
    {
        ability_modify_attack_against(state, choice, defender_choice, attacking_side);
        if reflected_thunder_wave && (choice.boost.is_some() || choice.heal.is_some()) {
            choice.accuracy = f32::INFINITY;
            choice.flags.bypasssub = true;
            choice.move_type = PokemonType::TYPELESS;
        }
    }

    item_modify_attack_being_used(state, choice, attacking_side);
    if has_recipient {
        item_modify_attack_against(state, choice, attacking_side);
    }

    let defending_side = state.get_side_immutable(&attacking_side.get_other_side());
    if defending_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::INGRAIN)
        || (defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
            && choice.category != MoveCategory::Status)
    {
        choice.flags.drag = false;
    }
}

fn charge_move(choice: &mut Choice, attacking_side: &Side) {
    if starts_charging(choice, attacking_side) {
        choice.remove_all_effects();
        choice.accuracy = f32::INFINITY;
        choice.volatile_status = Some(VolatileStatus {
            target: MoveTarget::User,
            volatile_status: charge_choice_to_volatile(&choice.move_id),
        });
    }
}

fn finish_protected_move(
    state: &mut State,
    choice: &Choice,
    attacking_side: &SideReference,
    mut instructions: StateInstructions,
    final_instructions: &mut Vec<StateInstructions>,
) {
    if !cfg!(feature = "gen4") {
        end_interrupted_rampage(state, *attacking_side, &mut instructions);
    }
    if let Some(status) = &choice.status {
        get_instructions_from_status_effects(
            state,
            status,
            attacking_side,
            &mut instructions,
            false,
        );
    }
    if let Some(heal) = &choice.heal {
        get_instructions_from_heal(state, heal, attacking_side, &mut instructions);
    }
    if let Some(boost) = &choice.boost {
        get_instructions_from_boosts(state, boost, attacking_side, &mut instructions);
    }
    let attacker = state
        .get_side_immutable(attacking_side)
        .get_active_immutable();
    if choice.crash.is_some() && attacker.hp > 0 {
        check_move_hit_or_miss(
            state,
            choice,
            attacking_side,
            None,
            &mut instructions,
            final_instructions,
        );
        state.reverse_instructions(&instructions.instruction_list);
        return;
    }
    state.reverse_instructions(&instructions.instruction_list);
    final_instructions.push(instructions);
}

fn apply_protect(state: &State, choice: &mut Choice, attacking_side: &SideReference) -> bool {
    let defender = state.get_side_immutable(&attacking_side.get_other_side());
    let Some(shield) = active_shield(defender).filter(|shield| shield_blocks(*shield, choice))
    else {
        return false;
    };
    let punishes = choice.flags.contact
        && !fails_before_shield(state, choice, defender)
        && !(TYPE_IMMUNITY_PRECEDES_PROTECT
            && target_is_immune_to_attack_type(state, choice, attacking_side));
    stop_at_shield(choice, punishes.then_some(shield));
    true
}

fn fails_before_shield(state: &State, choice: &Choice, defender: &Side) -> bool {
    match choice.move_id {
        Choices::SUCKERPUNCH => choice.base_power == 0.0,
        Choices::COUNTER | Choices::COMEUPPANCE => defender.damage_dealt.damage == 0,
        _ => field_fails_move(state, choice),
    }
}

fn field_fails_move(state: &State, choice: &Choice) -> bool {
    match choice.move_id {
        Choices::STEELROLLER => choice.base_power == 0.0,
        _ => weather_modifier(&choice.move_type, &state.get_weather()) == 0.0,
    }
}

fn target_is_immune_to_attack_type(
    state: &State,
    choice: &Choice,
    attacking_side: &SideReference,
) -> bool {
    if choice.move_id == Choices::STRUGGLE {
        return false;
    }
    if choice.move_type == PokemonType::GROUND {
        return !active_is_grounded(state, &attacking_side.get_other_side());
    }
    type_chart_immunity(
        ability_unless_singles_suppressed(state, attacking_side),
        state.get_side_immutable(&attacking_side.get_other_side()),
        choice,
    )
}

pub(crate) fn generate_instructions_from_existing_status_conditions(
    state: &mut State,
    attacking_side_ref: &SideReference,
    attacker_choice: &Choice,
    incoming_instructions: &mut StateInstructions,
    final_instructions: &mut Vec<StateInstructions>,
) -> Option<StateInstructions> {
    existing_status_conditions::<true>(
        state,
        attacking_side_ref,
        attacker_choice,
        incoming_instructions,
        final_instructions,
    )
}

fn status_before_move(
    state: &mut State,
    attacking_side_ref: &SideReference,
    attacker_choice: &Choice,
    incoming_instructions: &mut StateInstructions,
    final_instructions: &mut Vec<StateInstructions>,
) -> Option<StateInstructions> {
    let (attacking_side, _defending_side) = state.get_both_sides(attacking_side_ref);
    let current_active_index = attacking_side.active_index;
    let attacker_active = attacking_side.get_active();
    match attacker_active.status {
        PokemonStatus::FREEZE => {
            let mut still_frozen_instruction = incoming_instructions.clone();
            still_frozen_instruction.update_percentage(1.0 - THAW_CHANCE);
            final_instructions.push(still_frozen_instruction);

            incoming_instructions.update_percentage(THAW_CHANCE);
            attacker_active.status = PokemonStatus::NONE;
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: attacking_side_ref.clone(),
                    pokemon_index: current_active_index,
                    old_status: PokemonStatus::FREEZE,
                    new_status: PokemonStatus::NONE,
                }));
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
                } else if chance_to_wake == 0.0 {
                    if attacker_choice.move_id == Choices::SLEEPTALK {
                        incoming_instructions
                            .instruction_list
                            .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                side_ref: *attacking_side_ref,
                                pokemon_index: current_active_index,
                                new_turns: current_sleep_turns + 1,
                                previous_turns: current_sleep_turns,
                            }));
                    } else {
                        let mut still_asleep_instruction = incoming_instructions.clone();
                        still_asleep_instruction.update_percentage(1.0);
                        still_asleep_instruction
                            .instruction_list
                            .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                side_ref: *attacking_side_ref,
                                pokemon_index: current_active_index,
                                new_turns: current_sleep_turns + 1,
                                previous_turns: current_sleep_turns,
                            }));
                        final_instructions.push(still_asleep_instruction);
                        incoming_instructions.update_percentage(0.0);
                    }
                } else {
                    let do_nothing_percentage;
                    let mut do_nothing_instructions = incoming_instructions.clone();
                    if attacker_choice.move_id == Choices::SLEEPTALK {
                        do_nothing_percentage = chance_to_wake;
                        do_nothing_instructions
                            .instruction_list
                            .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                                side_ref: *attacking_side_ref,
                                pokemon_index: current_active_index,
                                old_status: PokemonStatus::SLEEP,
                                new_status: PokemonStatus::NONE,
                            }));
                        do_nothing_instructions
                            .instruction_list
                            .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                side_ref: *attacking_side_ref,
                                pokemon_index: current_active_index,
                                new_turns: 0,
                                previous_turns: current_sleep_turns,
                            }));
                        incoming_instructions
                            .instruction_list
                            .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                side_ref: *attacking_side_ref,
                                pokemon_index: current_active_index,
                                new_turns: current_sleep_turns + 1,
                                previous_turns: current_sleep_turns,
                            }));
                        attacker_active.sleep_turns += 1;
                    } else {
                        do_nothing_percentage = 1.0 - chance_to_wake;
                        do_nothing_instructions
                            .instruction_list
                            .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                side_ref: *attacking_side_ref,
                                pokemon_index: current_active_index,
                                new_turns: current_sleep_turns + 1,
                                previous_turns: current_sleep_turns,
                            }));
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
                        attacker_active.status = PokemonStatus::NONE;
                        attacker_active.sleep_turns = 0;
                    }
                    do_nothing_instructions.update_percentage(do_nothing_percentage);
                    incoming_instructions.update_percentage(1.0 - do_nothing_percentage);
                    if attacker_choice.move_id == Choices::SLEEPTALK {
                        return Some(do_nothing_instructions);
                    }
                    final_instructions.push(do_nothing_instructions);
                }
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
    None
}

fn confusion_before_move(
    state: &mut State,
    attacking_side_ref: &SideReference,
    attacker_choice: &Choice,
    incoming_instructions: &mut StateInstructions,
    final_instructions: &mut Vec<StateInstructions>,
) -> Option<StateInstructions> {
    let attacking_side = state.get_side(attacking_side_ref);
    let confused = incoming_instructions.percentage > 0.0
        && (attacking_side.get_active_immutable().status != PokemonStatus::SLEEP
            || matches!(attacker_choice.move_id, Choices::SLEEPTALK | Choices::SNORE))
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::CONFUSION);
    let mut confusion_ended = None;
    if confused {
        confusion_ended = state.count_confused_attempt(*attacking_side_ref, incoming_instructions);
    }
    let attacker_ability = ability_unless_singles_suppressed(state, attacking_side_ref);
    let attacking_side = state.get_side(attacking_side_ref);
    if confused
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::CONFUSION)
    {
        let mut hit_yourself_instruction = incoming_instructions.clone();
        hit_yourself_instruction.update_percentage(HIT_SELF_IN_CONFUSION_CHANCE);

        let attacking_stat = attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
        let defending_stat = attacking_side.calculate_boosted_stat(PokemonBoostableStat::Defense);

        let attacker_active = attacking_side.get_active();
        let mut damage_dealt = 2.0 * attacker_active.level as f32;
        damage_dealt = damage_dealt.floor() / 5.0;
        damage_dealt = damage_dealt.floor() + 2.0;
        damage_dealt = damage_dealt.floor() * 40.0;
        damage_dealt = damage_dealt * attacking_stat as f32 / defending_stat as f32;
        damage_dealt = damage_dealt.floor() / 50.0;
        damage_dealt = damage_dealt.floor();
        if cfg!(feature = "gen4")
            && attacker_active.status == PokemonStatus::BURN
            && attacker_ability != Abilities::GUTS
        {
            damage_dealt = (damage_dealt / 2.0).floor();
        }
        damage_dealt = (damage_dealt + 2.0) * 0.925;

        let damage_dealt = cmp::min(damage_dealt as i16, attacker_active.hp);
        let damage_instruction = Instruction::Damage(DamageInstruction {
            side_ref: *attacking_side_ref,
            damage_amount: damage_dealt,
        });
        hit_yourself_instruction
            .instruction_list
            .push(damage_instruction);

        final_instructions.push(hit_yourself_instruction);

        incoming_instructions.update_percentage(1.0 - HIT_SELF_IN_CONFUSION_CHANCE);
    }
    confusion_ended
}

fn existing_status_conditions<const CHECK_STALL: bool>(
    state: &mut State,
    attacking_side_ref: &SideReference,
    attacker_choice: &Choice,
    incoming_instructions: &mut StateInstructions,
    final_instructions: &mut Vec<StateInstructions>,
) -> Option<StateInstructions> {
    if let Some(mut woken_up) = status_before_move(
        state,
        attacking_side_ref,
        attacker_choice,
        incoming_instructions,
        final_instructions,
    ) {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        state.apply_instructions(&woken_up.instruction_list);
        let confusion_ended = confusion_before_move(
            state,
            attacking_side_ref,
            attacker_choice,
            &mut woken_up,
            final_instructions,
        );
        state.reverse_instructions(&woken_up.instruction_list);
        state.apply_instructions(&incoming_instructions.instruction_list);
        final_instructions.extend(std::iter::once(woken_up).chain(confusion_ended));
    }
    let mut confusion_ended = confusion_before_move(
        state,
        attacking_side_ref,
        attacker_choice,
        incoming_instructions,
        final_instructions,
    );

    let attacking_side = state.get_side(attacking_side_ref);
    if attacking_side.get_active_immutable().status == PokemonStatus::PARALYZE {
        for attempt in std::iter::once(&mut *incoming_instructions).chain(&mut confusion_ended) {
            let mut fully_paralyzed_instruction = attempt.clone();
            fully_paralyzed_instruction.update_percentage(FULLY_PARALYZED_CHANCE);
            final_instructions.push(fully_paralyzed_instruction);
            attempt.update_percentage(1.0 - FULLY_PARALYZED_CHANCE);
        }
    }

    let protect_streak = attacking_side.side_conditions.protect;
    let sleeping = attacking_side.get_active_immutable().status == PokemonStatus::SLEEP;
    if CHECK_STALL && protect_streak > 0 {
        if let Some(vs) = &attacker_choice.volatile_status {
            if PROTECT_VOLATILES.contains(&vs.volatile_status) {
                if !STANCE_CHANGE_BEFORE_STATUS
                    && attacker_choice.move_id == Choices::KINGSSHIELD
                    && !sleeping
                {
                    let start = incoming_instructions.instruction_list.len();
                    apply_stance_change(
                        state,
                        attacker_choice,
                        attacking_side_ref,
                        incoming_instructions,
                    );
                    if let Some(ended) = &mut confusion_ended {
                        ended
                            .instruction_list
                            .extend_from_slice(&incoming_instructions.instruction_list[start..]);
                    }
                }
                let protect_success_chance = CONSECUTIVE_PROTECT_CHANCE.powi(protect_streak as i32);
                for attempt in std::iter::once(incoming_instructions).chain(&mut confusion_ended) {
                    let mut protect_fail_instruction = attempt.clone();
                    protect_fail_instruction.update_percentage(1.0 - protect_success_chance);
                    final_instructions.push(protect_fail_instruction);
                    attempt.update_percentage(protect_success_chance);
                }
            }
        }
    }
    confusion_ended
}

pub(crate) fn decrement_pp(
    attacker_side: &mut Side,
    attacking_side: SideReference,
    choice: &Choice,
    pressure: bool,
    incoming_instructions: &mut StateInstructions,
) {
    if attacker_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::LOCKEDMOVE)
    {
        return;
    }
    let active = attacker_side.get_active();
    if active.moves[&choice.move_index].pp < 10 || choice.move_id == Choices::TRANSFORM {
        let pp_decrement_amount = if pressure { 2 } else { 1 };
        incoming_instructions
            .instruction_list
            .push(Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: attacking_side,
                move_index: choice.move_index,
                amount: pp_decrement_amount,
            }));
        active.moves[&choice.move_index].pp -= pp_decrement_amount;
    }
}

fn encored_choice(state: &State, side_ref: &SideReference, choice: &Choice) -> Option<Choice> {
    let side = state.get_side_immutable(side_ref);
    if !side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::ENCORE)
    {
        return None;
    }
    let LastUsedMove::Move(last_used_move) = side.last_used_move else {
        panic!("Encore should not be active when last used move is not a move");
    };
    if choice.move_index == last_used_move {
        return None;
    }
    let mut encored = MOVES
        .get(&side.get_active_immutable().moves[&last_used_move].id)
        .unwrap()
        .clone();
    encored.move_index = last_used_move;
    encored.prankster_boosted = if cfg!(feature = "champions") {
        move_priority(state, side_ref, &encored).1
    } else {
        choice.prankster_boosted
    };
    Some(encored)
}

#[cfg_attr(feature = "gen4", allow(unused_variables))]
pub(crate) fn encore_and_taunt_before_move<const STRUGGLE: bool>(
    state: &mut State,
    choice: &mut Choice,
    attacking_side: SideReference,
    incoming_instructions: &mut StateInstructions,
) -> bool {
    let mut replaced = false;
    if !STRUGGLE {
        if let Some(encored) = encored_choice(state, &attacking_side, choice) {
            *choice = encored;
            replaced = true;
        }
    }
    let side = state.get_side(&attacking_side);
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::ENCORE)
    {
        #[cfg(not(feature = "gen4"))]
        if side.volatile_status_durations.encore == 2 {
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: attacking_side,
                        volatile_status: PokemonVolatileStatus::ENCORE,
                    },
                ));
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: attacking_side,
                        volatile_status: PokemonVolatileStatus::ENCORE,
                        amount: -2,
                    },
                ));
            side.volatile_status_durations.encore = 0;
            side.volatile_statuses
                .remove(&PokemonVolatileStatus::ENCORE);
        } else {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: attacking_side,
                        volatile_status: PokemonVolatileStatus::ENCORE,
                        amount: 1,
                    },
                ));
            side.volatile_status_durations.encore += 1;
        }
    }

    #[cfg(not(feature = "gen4"))]
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TAUNT)
    {
        match side.volatile_status_durations.taunt {
            0 | 1 => {
                incoming_instructions.instruction_list.push(
                    Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: attacking_side,
                            volatile_status: PokemonVolatileStatus::TAUNT,
                            amount: 1,
                        },
                    ),
                );
                side.volatile_status_durations.taunt += 1;
            }

            2 => {
                side.volatile_statuses.remove(&PokemonVolatileStatus::TAUNT);
                incoming_instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: attacking_side,
                            volatile_status: PokemonVolatileStatus::TAUNT,
                        },
                    ));
                incoming_instructions.instruction_list.push(
                    Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: attacking_side,
                            volatile_status: PokemonVolatileStatus::TAUNT,
                            amount: -2,
                        },
                    ),
                );
                side.volatile_status_durations.taunt = 0;
                state.re_enable_disabled_moves(
                    &attacking_side,
                    &mut incoming_instructions.instruction_list,
                );
            }
            _ => panic!(
                "Taunt duration cannot be {} when taunt volatile is active",
                side.volatile_status_durations.taunt
            ),
        }
    }
    replaced
}

fn push_glaive_rush_removal(
    side: &Side,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::GLAIVERUSH)
    {
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref,
                    volatile_status: PokemonVolatileStatus::GLAIVERUSH,
                },
            ));
    }
}

#[inline]
pub fn generate_instructions_from_move(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: SideReference,
    incoming_instructions: StateInstructions,
    final_instructions: &mut Vec<StateInstructions>,
    branch_on_damage: bool,
) {
    let gas_holders = living_neutralizing_gas_holders_after(state, &incoming_instructions);
    if gas_holders.iter().all(Option::is_none) {
        generate_instructions_from_move_impl::<false>(
            state,
            choice,
            defender_choice,
            attacking_side,
            incoming_instructions,
            final_instructions,
            branch_on_damage,
        );
        return;
    }
    let mut attempted = Vec::with_capacity(4);
    generate_instructions_from_move_impl::<false>(
        state,
        choice,
        defender_choice,
        attacking_side,
        incoming_instructions,
        &mut attempted,
        branch_on_damage,
    );
    for branch in attempted.iter_mut() {
        state.apply_instructions(&branch.instruction_list);
        end_fainted_neutralizing_gas(state, gas_holders, branch);
        state.reverse_instructions(&branch.instruction_list);
    }
    final_instructions.append(&mut attempted);
    combine_duplicate_instructions(final_instructions);
}

pub(crate) fn generate_instructions_from_move_impl<const STRUGGLE: bool>(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: SideReference,
    mut incoming_instructions: StateInstructions,
    final_instructions: &mut Vec<StateInstructions>,
    branch_on_damage: bool,
) {
    if choice.category == MoveCategory::Switch {
        final_instructions.push(incoming_instructions);
        return;
    }

    if choice.move_id == Choices::NONE {
        if state
            .get_side_immutable(&attacking_side)
            .volatile_statuses
            .contains(&PokemonVolatileStatus::MUSTRECHARGE)
            && !state
                .get_side_immutable(&attacking_side.get_other_side())
                .must_switch()
        {
            push_glaive_rush_removal(
                state.get_side_immutable(&attacking_side),
                attacking_side,
                &mut incoming_instructions,
            );
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: attacking_side,
                        volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
                    },
                ));
        }
        final_instructions.push(incoming_instructions);
        return;
    }

    state.apply_instructions(&incoming_instructions.instruction_list);

    let waits_for_pivot = !choice.first_move
        && state
            .get_side_immutable(&attacking_side.get_other_side())
            .force_switch;

    let attacker_side = state.get_side_immutable(&attacking_side);
    if !waits_for_pivot
        && attacker_side.get_active_immutable().hp > 0
        && attacker_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TRUANT)
        && ability_unless_singles_suppressed(state, &attacking_side)
            == attacker_side.get_active_immutable().ability
    {
        remove_residual_volatile(
            state,
            attacking_side,
            PokemonVolatileStatus::GLAIVERUSH,
            &mut incoming_instructions,
        );
        loaf_from_truant(state, choice, attacking_side, &mut incoming_instructions);
        if cfg!(feature = "gen4") {
            if let Some(woken_up) = status_before_move(
                state,
                &attacking_side,
                choice,
                &mut incoming_instructions,
                final_instructions,
            ) {
                final_instructions.push(woken_up);
            }
        }
        state.reverse_instructions(&incoming_instructions.instruction_list);
        if incoming_instructions.percentage > 0.0 {
            final_instructions.push(incoming_instructions);
        }
        return;
    }

    if !choice.first_move && defender_choice.flags.drag {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        final_instructions.push(incoming_instructions);
        return;
    }

    encore_and_taunt_before_move::<STRUGGLE>(
        state,
        choice,
        attacking_side,
        &mut incoming_instructions,
    );

    if waits_for_pivot {
        state
            .get_side(&attacking_side)
            .switch_out_move_second_saved_move = choice.move_id;
        state.reverse_instructions(&incoming_instructions.instruction_list);
        final_instructions.push(incoming_instructions);
        return;
    }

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

    remove_residual_volatile(
        state,
        attacking_side,
        PokemonVolatileStatus::GLAIVERUSH,
        &mut incoming_instructions,
    );

    let attacker = state
        .get_side_immutable(&attacking_side)
        .get_active_immutable();
    let attacker_status = attacker.status;
    let starts_truant_rest =
        !cfg!(feature = "gen4") && !choice.sleep_talk_move && attacker.ability == Abilities::TRUANT;
    if !starts_truant_rest {
        generate_instructions_for_attempted_move::<STRUGGLE>(
            state,
            choice,
            defender_choice,
            attacking_side,
            incoming_instructions,
            final_instructions,
            branch_on_damage,
        );
        return;
    }

    let held_by_status = match attacker_status {
        PokemonStatus::SLEEP => !matches!(choice.move_id, Choices::SLEEPTALK | Choices::SNORE),
        PokemonStatus::FREEZE => true,
        _ => false,
    };
    let action_start = incoming_instructions.instruction_list.len();
    let mut attempted = Vec::with_capacity(4);
    generate_instructions_for_attempted_move::<STRUGGLE>(
        state,
        choice,
        defender_choice,
        attacking_side,
        incoming_instructions,
        &mut attempted,
        branch_on_damage,
    );
    for branch in attempted.iter_mut() {
        let acted = !held_by_status
            || branch.instruction_list[action_start..]
                .iter()
                .any(|instruction| {
                    matches!(
                        instruction,
                        Instruction::ChangeStatus(change)
                            if change.side_ref == attacking_side
                                && change.new_status == PokemonStatus::NONE
                    )
                });
        if acted {
            start_truant_rest(state, attacking_side, branch);
        }
    }
    final_instructions.append(&mut attempted);
    combine_duplicate_instructions(final_instructions);
}

fn loaf_from_truant(
    state: &mut State,
    choice: &Choice,
    side_ref: SideReference,
    ins: &mut StateInstructions,
) {
    let ends_with_the_turn = cfg!(feature = "gen4")
        && state
            .get_side_immutable(&side_ref)
            .get_active_immutable()
            .ability
            == Abilities::TRUANT;
    if !ends_with_the_turn {
        push_and_apply(
            state,
            ins,
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref,
                volatile_status: PokemonVolatileStatus::TRUANT,
            }),
        );
    }
    abort_forced_move(state, choice, side_ref, ins);
}

fn start_truant_rest(state: &mut State, side_ref: SideReference, ins: &mut StateInstructions) {
    state.apply_instructions(&ins.instruction_list);
    let side = state.get_side_immutable(&side_ref);
    if side.get_active_immutable().hp > 0
        && survival_ability(state, side_ref) == Abilities::TRUANT
        && !side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TRUANT)
        && !side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::MUSTRECHARGE)
    {
        push_and_apply(
            state,
            ins,
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref,
                volatile_status: PokemonVolatileStatus::TRUANT,
            }),
        );
    }
    state.reverse_instructions(&ins.instruction_list);
}

fn generate_instructions_for_attempted_move<const STRUGGLE: bool>(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: SideReference,
    mut incoming_instructions: StateInstructions,
    mut final_instructions: &mut Vec<StateInstructions>,
    branch_on_damage: bool,
) {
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

    if STANCE_CHANGE_BEFORE_STATUS && !choice.sleep_talk_move {
        apply_stance_change(state, choice, &attacking_side, &mut incoming_instructions);
    }

    if state
        .get_side_immutable(&attacking_side)
        .move_blocked_by_volatile(choice)
    {
        if state.use_last_used_move {
            set_last_used_move_as_move(
                state.get_side(&attacking_side),
                choice.move_index,
                attacking_side,
                &mut incoming_instructions,
                false,
            );
        }
        let heal_blocked = choice.flags.heal
            && state
                .get_side_immutable(&attacking_side)
                .volatile_statuses
                .contains(&PokemonVolatileStatus::HEALBLOCK);
        abort_blocked_move(
            state,
            choice,
            attacking_side,
            incoming_instructions,
            !heal_blocked && !choice.sleep_talk_move,
            final_instructions,
        );
        return;
    }

    let protected = before_move::<STRUGGLE>(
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

    if !STRUGGLE && state.use_last_used_move {
        set_last_used_move_as_move(
            state.get_side(&attacking_side),
            choice.move_index,
            attacking_side,
            &mut incoming_instructions,
            false,
        );
    }

    if cannot_use_move(state, &choice, &attacking_side) {
        end_interrupted_rampage(state, attacking_side, &mut incoming_instructions);
        state.reverse_instructions(&incoming_instructions.instruction_list);
        final_instructions.push(incoming_instructions);
        return;
    }

    if !STRUGGLE {
        let pressure = choice.target == MoveTarget::Opponent
            && choice.move_id != Choices::STICKYWEB
            && ability_unless_singles_suppressed(state, &attacking_side.get_other_side())
                == Abilities::PRESSURE;
        let attacker_side = state.get_side(&attacking_side);
        decrement_pp(
            attacker_side,
            attacking_side,
            choice,
            pressure,
            &mut incoming_instructions,
        );
    }

    let mut confusion_ended = None;
    if !choice.sleep_talk_move {
        let first_stopped = final_instructions.len();
        confusion_ended = generate_instructions_from_existing_status_conditions(
            state,
            &attacking_side,
            &choice,
            &mut incoming_instructions,
            &mut final_instructions,
        );
        for stopped in &mut final_instructions[first_stopped..] {
            append_rampage_interruption(
                state,
                attacking_side,
                &incoming_instructions.instruction_list,
                stopped,
            );
        }
    }
    if let Some(ended) = confusion_ended {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        state.apply_instructions(&ended.instruction_list);
        generate_instructions_after_status_checks::<STRUGGLE>(
            state,
            &mut choice.clone(),
            defender_choice,
            attacking_side,
            ended,
            protected,
            final_instructions,
            branch_on_damage,
        );
        state.apply_instructions(&incoming_instructions.instruction_list);
    }
    generate_instructions_after_status_checks::<STRUGGLE>(
        state,
        choice,
        defender_choice,
        attacking_side,
        incoming_instructions,
        protected,
        final_instructions,
        branch_on_damage,
    );
}

fn generate_instructions_after_status_checks<const STRUGGLE: bool>(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: SideReference,
    mut incoming_instructions: StateInstructions,
    protected: bool,
    mut final_instructions: &mut Vec<StateInstructions>,
    branch_on_damage: bool,
) {
    let attacker = state
        .get_side_immutable(&attacking_side)
        .get_active_immutable();
    if choice.move_id == Choices::SLEEPTALK && attacker.status == PokemonStatus::SLEEP {
        let new_choices = attacker.get_sleep_talk_choices();
        state.reverse_instructions(&incoming_instructions.instruction_list);
        if new_choices.is_empty() {
            final_instructions.push(incoming_instructions);
            return;
        }
        let num_choices = new_choices.len() as f32;
        for mut new_choice in new_choices {
            new_choice.sleep_talk_move = true;
            new_choice.prankster_boosted = choice.prankster_boosted;
            let mut sleep_talk_instructions = incoming_instructions.clone();
            sleep_talk_instructions.update_percentage(1.0 / num_choices);
            generate_instructions_from_move_impl::<false>(
                state,
                &mut new_choice,
                defender_choice,
                attacking_side,
                sleep_talk_instructions,
                &mut final_instructions,
                false,
            );
        }
        return;
    } else if attacker.status == PokemonStatus::SLEEP && !choice.sleep_talk_move {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        if incoming_instructions.percentage > 0.0 {
            final_instructions.push(incoming_instructions);
        }
        return;
    }

    if !STANCE_CHANGE_BEFORE_STATUS && incoming_instructions.percentage > 0.0 {
        apply_stance_change(state, choice, &attacking_side, &mut incoming_instructions);
    }

    if !protected
        && choice.target == MoveTarget::Opponent
        && !psychic_terrain_blocks(state, choice, &attacking_side)
        && !type_blocks_before_magic_bounce(state, choice, &attacking_side)
        && magic_bounce_active(
            state,
            &attacking_side,
            choice,
            cfg!(feature = "gen5") && !choice.aims_at_opponent(),
        )
    {
        let reflector = attacking_side.get_other_side();
        let mut reflected = reflected_move(choice);
        choice.flags.drag = false;
        modify_hit_choice::<false>(
            state,
            &mut reflected,
            choice,
            &reflector,
            Abilities::MAGICBOUNCE,
            true,
            true,
        );
        let protected = apply_protect(state, &mut reflected, &reflector);
        resolve_singles_hit::<false>(
            state,
            &mut reflected,
            choice,
            reflector,
            incoming_instructions,
            protected,
            final_instructions,
            branch_on_damage,
        );
        return;
    }
    resolve_singles_hit::<STRUGGLE>(
        state,
        choice,
        defender_choice,
        attacking_side,
        incoming_instructions,
        protected,
        final_instructions,
        branch_on_damage,
    );
}

fn resolve_singles_hit<const STRUGGLE: bool>(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: SideReference,
    mut incoming_instructions: StateInstructions,
    protected: bool,
    mut final_instructions: &mut Vec<StateInstructions>,
    branch_on_damage: bool,
) {
    let custom_hit = has_custom_hit(choice.move_id);
    let custom_targeted =
        custom_hit && choice.aims_at_opponent() && choice.move_id != Choices::FLOWERSHIELD;
    let custom_blocked = custom_targeted
        && (target_blocks_custom_hit(state, choice, attacking_side)
            || (choice.category == MoveCategory::Status
                && !choice.flags.bypasssub
                && substitute_stops_status_move(state, &attacking_side))
            || (!cfg!(any(feature = "gen4", feature = "gen5"))
                && choice.flags.powder
                && focused_has_item(state, attacking_side.get_other_side(), Items::SAFETYGOGGLES)));
    let bounced_into_substitute = choice.has_bounced
        && choice.aims_at_opponent()
        && !choice.flags.bypasssub
        && substitute_stops_status_move(state, &attacking_side);
    let no_effect = if protected && !TYPE_IMMUNITY_PRECEDES_PROTECT {
        psychic_terrain_blocks(state, choice, &attacking_side)
    } else {
        move_has_no_effect(state, &choice, &attacking_side, true)
    };
    if no_effect || bounced_into_substitute || custom_blocked {
        end_interrupted_rampage(state, attacking_side, &mut incoming_instructions);
        state.reverse_instructions(&incoming_instructions.instruction_list);
        final_instructions.push(incoming_instructions);
        return;
    }
    if protected {
        finish_protected_move(
            state,
            choice,
            &attacking_side,
            incoming_instructions,
            final_instructions,
        );
        combine_duplicate_instructions(final_instructions);
        return;
    }
    if rampage_nullified(choice) {
        end_interrupted_rampage(state, attacking_side, &mut incoming_instructions);
    }
    if !custom_hit {
        choice_special_effect(state, choice, &attacking_side, &mut incoming_instructions);
    }
    let (attacker_side, defender_side) = state.get_both_sides_immutable(&attacking_side);
    let attacker = attacker_side.get_active_immutable();
    let defender = defender_side.get_active_immutable();
    let fixed_damage = choice.move_id.fixed_damage(attacker, defender);
    let damage = if let Some(fixed_damage) = fixed_damage {
        if type_effectiveness_modifier(&choice.move_type, defender) == 0.0 {
            Some((0, 0))
        } else {
            Some((fixed_damage, fixed_damage))
        }
    } else {
        calculate_hit_damage(state, &attacking_side, choice)
    };
    check_move_hit_or_miss(
        state,
        &choice,
        &attacking_side,
        damage,
        &mut incoming_instructions,
        &mut final_instructions,
    );

    if incoming_instructions.percentage == 0.0 {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        return;
    }

    if let Some(effects) = random_hit_effects(state, choice, attacking_side, attacking_side) {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        for effect in effects {
            let mut branch = incoming_instructions.clone();
            branch.update_percentage(effect.percentage / 100.0);
            branch.instruction_list.extend(effect.instruction_list);
            state.apply_instructions(&branch.instruction_list);
            run_move::<STRUGGLE>(
                state,
                attacking_side,
                branch,
                1,
                false,
                0,
                choice,
                defender_choice,
                &mut final_instructions,
            );
        }
        combine_duplicate_instructions(final_instructions);
        return;
    }
    let damage = if custom_hit {
        apply_custom_hit(state, choice, attacking_side, &mut incoming_instructions);
        if choice.move_id == Choices::SPECTRALTHIEF {
            calculate_hit_damage(state, &attacking_side, choice)
        } else {
            damage
        }
    } else {
        damage
    };

    let hit_count = move_hit_count(state, choice, &attacking_side);

    let (_, defender_ability) = move_modifier_abilities(state, &attacking_side);
    let defender_active = state
        .get_side_immutable(&attacking_side.get_other_side())
        .get_active_immutable();
    let does_damage = damage.is_some();
    let ((regular_chance, regular_damage), branch) = match damage {
        Some((max_damage_dealt, max_crit_damage)) => damage_outcomes_with_rate(
            defender_active,
            max_damage_dealt,
            max_crit_damage,
            fixed_damage.is_some() || forme_absorbs_move(state, choice, &attacking_side),
            branch_on_damage,
            crit_rate(state, attacking_side, choice, defender_ability),
        ),
        None => ((1.0, 0), None),
    };
    let mut branch_instructions = None;
    if let Some((branch_chance, branch_damage)) = branch {
        let mut branch_ins = incoming_instructions.clone();
        branch_ins.update_percentage(branch_chance);
        branch_instructions = Some((branch_ins, branch_damage));
        incoming_instructions.update_percentage(regular_chance);
    }

    if incoming_instructions.percentage != 0.0 {
        run_move::<STRUGGLE>(
            state,
            attacking_side,
            incoming_instructions,
            hit_count,
            does_damage,
            regular_damage,
            choice,
            defender_choice,
            &mut final_instructions,
        );
    } else {
        state.reverse_instructions(&incoming_instructions.instruction_list);
    }

    if let Some((branch_ins, branch_damage)) = branch_instructions {
        if branch_ins.percentage != 0.0 {
            state.apply_instructions(&branch_ins.instruction_list);
            run_move::<STRUGGLE>(
                state,
                attacking_side,
                branch_ins,
                hit_count,
                does_damage,
                branch_damage,
                choice,
                defender_choice,
                &mut final_instructions,
            );
        }
    }

    combine_duplicate_instructions(&mut final_instructions);
    return;
}

fn move_hit_count(state: &mut State, choice: &Choice, attacking_side: &SideReference) -> i8 {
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
            hit_count = if ability_unless_singles_suppressed(state, attacking_side)
                == Abilities::SKILLLINK
            {
                5
            } else if state.get_side(attacking_side).get_active().item == Items::LOADEDDICE {
                4
            } else {
                3
            };
        }
        MultiHitMove::PopulationBomb => {
            hit_count = if focused_has_item(state, *attacking_side, Items::WIDELENS) {
                9
            } else {
                6
            };
        }
        MultiHitMove::TripleAxel => hit_count = 3,
    }

    hit_count
}

fn crit_rate(
    state: &State,
    attacker: SideReference,
    choice: &Choice,
    defender_ability: Abilities,
) -> f32 {
    let high_crit = choice.move_id.increased_crit_ratio();
    let scope_lens = focused_has_item(state, attacker, Items::SCOPELENS);
    let statuses = &state.get_side_immutable(&attacker).volatile_statuses;
    #[cfg(feature = "doubles")]
    let cheer_stage = if !is_doubles_state(state) {
        0
    } else if statuses.contains(&PokemonVolatileStatus::DRAGONCHEER2) {
        2
    } else if statuses.contains(&PokemonVolatileStatus::DRAGONCHEER1) {
        1
    } else {
        0
    };
    #[cfg(not(feature = "doubles"))]
    let cheer_stage = 0;
    if scope_lens || cheer_stage != 0 {
        let (attacker_ability, defender_ability) = move_modifier_abilities(state, &attacker);
        if matches!(
            defender_ability,
            Abilities::BATTLEARMOR | Abilities::SHELLARMOR
        ) && !ignores_target_ability_with(attacker_ability, choice, &defender_ability)
        {
            return 0.0;
        }
        let defender = state
            .get_side_immutable(&attacker.get_other_side())
            .get_active_immutable();
        if choice.move_id.guaranteed_crit()
            || (attacker_ability == Abilities::MERCILESS
                && matches!(
                    defender.status,
                    PokemonStatus::POISON | PokemonStatus::TOXIC
                ))
        {
            return 1.0;
        }
        let stage = cheer_stage
            + usize::from(scope_lens)
            + usize::from(high_crit)
            + usize::from(attacker_ability == Abilities::SUPERLUCK)
            + 2 * usize::from(scope_lens && statuses.contains(&PokemonVolatileStatus::FOCUSENERGY));
        if cfg!(any(feature = "gen4", feature = "gen5")) && scope_lens {
            return [BASE_CRIT_CHANCE, 1.0 / 8.0, 1.0 / 4.0, 1.0 / 3.0, 1.0 / 2.0][stage.min(4)];
        }
        return [BASE_CRIT_CHANCE, 1.0 / 8.0, 1.0 / 2.0, 1.0][stage.min(3)];
    }
    if matches!(
        defender_ability,
        Abilities::BATTLEARMOR | Abilities::SHELLARMOR
    ) {
        0.0
    } else if choice.move_id.guaranteed_crit() {
        1.0
    } else if high_crit {
        1.0 / 8.0
    } else {
        BASE_CRIT_CHANCE
    }
}

fn damage_outcomes_with_rate(
    defender: &Pokemon,
    max_damage_dealt: i16,
    max_crit_damage: i16,
    fixed_damage: bool,
    branch_on_damage: bool,
    crit_rate: f32,
) -> ((f32, i16), Option<(f32, i16)>) {
    let average = |damage: i16| (damage as f32 * 0.925) as i16;
    let min_damage_dealt = (max_damage_dealt as f32 * 0.85) as i16;
    if fixed_damage {
        ((1.0, max_damage_dealt), None)
    } else if branch_on_damage && max_damage_dealt >= defender.hp && min_damage_dealt < defender.hp
    {
        let (average_non_kill_damage, num_kill_rolls) =
            compare_health_with_damage_multiples(max_damage_dealt, defender.hp);

        let branch_chance = ((1.0 - crit_rate) * (num_kill_rolls as f32 / 16.0)) + crit_rate;
        (
            (1.0 - branch_chance, average_non_kill_damage),
            Some((branch_chance, defender.hp)),
        )
    } else if branch_on_damage && max_damage_dealt < defender.hp {
        (
            (1.0 - crit_rate, average(max_damage_dealt)),
            Some((crit_rate, average(max_crit_damage))),
        )
    } else if crit_rate == 1.0 {
        ((1.0, average(max_crit_damage)), None)
    } else {
        ((1.0, average(max_damage_dealt)), None)
    }
}

pub(crate) fn combine_duplicate_instructions(list_of_instructions: &mut Vec<StateInstructions>) {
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

pub(crate) fn get_effective_speed(state: &State, side_reference: &SideReference) -> i16 {
    let side = state.get_side_immutable(side_reference);
    let active_pkmn = side.get_active_immutable();

    let mut boosted_speed = side.calculate_boosted_stat(PokemonBoostableStat::Speed) as f32;

    match state.weather.weather_type {
        Weather::SUN | Weather::HARSHSUN if active_pkmn.ability == Abilities::CHLOROPHYLL => {
            boosted_speed *= 2.0
        }
        Weather::RAIN | Weather::HEAVYRAIN if active_pkmn.ability == Abilities::SWIFTSWIM => {
            boosted_speed *= 2.0
        }
        Weather::SAND if active_pkmn.ability == Abilities::SANDRUSH => boosted_speed *= 2.0,
        Weather::HAIL if active_pkmn.ability == Abilities::SLUSHRUSH => boosted_speed *= 2.0,
        Weather::SNOW
            if active_pkmn.ability == Abilities::SLUSHRUSH
                && state.weather_is_active(&Weather::SNOW) =>
        {
            boosted_speed *= 2.0
        }
        _ => {}
    }

    match active_pkmn.ability {
        Abilities::SURGESURFER if state.terrain.terrain_type == Terrain::ELECTRICTERRAIN => {
            boosted_speed *= 2.0
        }
        Abilities::UNBURDEN
            if active_pkmn.item == Items::NONE
                && side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::UNBURDEN)
                && unburden_ability_active(state, *side_reference) =>
        {
            boosted_speed *= 2.0;
        }
        Abilities::QUICKFEET if active_pkmn.status != PokemonStatus::NONE => boosted_speed *= 1.5,
        _ => {}
    }

    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SLOWSTART)
    {
        boosted_speed *= 0.5;
    }

    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPE)
        || side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::QUARKDRIVESPE)
    {
        boosted_speed *= 1.5;
    }

    if side.side_conditions.tailwind > 0 {
        boosted_speed *= 2.0
    }

    match active_pkmn.item {
        Items::IRONBALL => boosted_speed *= 0.5,
        Items::CHOICESCARF => boosted_speed *= 1.5,
        _ => {}
    }

    if active_pkmn.status == PokemonStatus::PARALYZE && active_pkmn.ability != Abilities::QUICKFEET
    {
        boosted_speed *= PARALYSIS_SPEED_MULTIPLIER;
    }

    boosted_speed as i16
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_item_active(state: &State, position: BattlePosition) -> bool {
    let side = state.get_side_immutable(&position.side);
    let ability = if position.slot == 0 {
        effective_move_user_ability(state, &position.side)
    } else {
        effective_ability_at(state, &position)
    };
    ability != Abilities::KLUTZ
        && slot_volatiles(side, position.slot)
            .is_some_and(|volatiles| !volatiles.contains(&PokemonVolatileStatus::EMBARGO))
}

fn grounded_with(side: &Side, ability: Abilities, item: Items) -> bool {
    let active = side.get_active_immutable();
    let volatiles = &side.volatile_statuses;
    if item == Items::IRONBALL
        || volatiles.contains(&PokemonVolatileStatus::INGRAIN)
        || volatiles.contains(&PokemonVolatileStatus::SMACKDOWN)
    {
        return true;
    }
    !volatiles.contains(&PokemonVolatileStatus::MAGNETRISE)
        && !volatiles.contains(&PokemonVolatileStatus::TELEKINESIS)
        && (volatiles.contains(&PokemonVolatileStatus::ROOST)
            || !active.has_type(&PokemonType::FLYING))
        && !matches!(ability, Abilities::LEVITATE | Abilities::EELEVATE)
        && item != Items::AIRBALLOON
}

pub(crate) fn active_is_grounded(state: &State, side_ref: &SideReference) -> bool {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return doubles_active_is_grounded(state, side_ref);
    }
    let side = state.get_side_immutable(side_ref);
    let ability = effective_ability_focused(state, side_ref);
    let item = if ability == Abilities::KLUTZ
        || side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::EMBARGO)
    {
        Items::NONE
    } else {
        side.get_active_immutable().item
    };
    grounded_with(side, ability, item)
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_active_is_grounded(state: &State, side_ref: &SideReference) -> bool {
    let side = state.get_side_immutable(side_ref);
    let ability = super::abilities::effective_ability_focused(state, side_ref);
    let item = if doubles_item_active(
        state,
        BattlePosition {
            side: *side_ref,
            slot: 0,
        },
    ) {
        side.get_active_immutable().item
    } else {
        Items::NONE
    };
    grounded_with(side, ability, item)
}

pub(crate) fn modify_choice_priority(
    state: &State,
    side_reference: &SideReference,
    choice: &mut Choice,
) {
    let (priority, prankster_boosted) = move_priority(state, side_reference, choice);
    choice.priority = priority;
    choice.prankster_boosted = prankster_boosted;
}

pub(crate) fn move_priority(
    state: &State,
    side_reference: &SideReference,
    choice: &Choice,
) -> (i8, bool) {
    let side = state.get_side_immutable(side_reference);
    let active_pkmn = side.get_active_immutable();
    let mut priority = choice.priority;
    let mut prankster_boosted = false;

    if choice.move_id == Choices::GRASSYGLIDE && state.terrain_is_active(&Terrain::GRASSYTERRAIN) {
        #[cfg(not(feature = "doubles"))]
        {
            priority += 1;
        }
        #[cfg(feature = "doubles")]
        if !is_doubles_state(state) || doubles_active_is_grounded(state, side_reference) {
            priority += 1;
        }
    }

    #[cfg(feature = "doubles")]
    let ability = if is_doubles_state(state) {
        if let Some(override_priority) =
            super::choice_effects::doubles_move_priority(choice.move_id)
        {
            priority = override_priority;
        }
        match active_pkmn.ability {
            Abilities::PRANKSTER | Abilities::GALEWINGS | Abilities::TRIAGE => {
                super::abilities::effective_ability_focused(state, side_reference)
            }
            ability => ability,
        }
    } else {
        effective_ability_focused(state, side_reference)
    };
    #[cfg(not(feature = "doubles"))]
    let ability = effective_ability_focused(state, side_reference);
    match ability {
        Abilities::PRANKSTER if choice.category == MoveCategory::Status => {
            priority += 1;
            prankster_boosted = true;
        }
        Abilities::GALEWINGS
            if choice.move_type == PokemonType::FLYING && active_pkmn.hp == active_pkmn.maxhp =>
        {
            priority += 1
        }
        Abilities::TRIAGE if choice.flags.heal => priority += 3,
        _ => {}
    }
    (priority, prankster_boosted)
}

fn pursuit_intercepts(switching_side: &Side, switching_choice: &Choice) -> bool {
    switching_choice.category == MoveCategory::Switch
        && !switching_side.baton_passing
        && !switching_side.shed_tailing
}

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

fn moves_first(
    state: &State,
    side_one_choice: &Choice,
    side_two_choice: &Choice,
    mega_speeds: (Option<i16>, Option<i16>),
    incoming_instructions: &mut StateInstructions,
) -> SideMovesFirst {
    let side_one_effective_speed = mega_speeds
        .0
        .unwrap_or_else(|| get_effective_speed(&state, &SideReference::SideOne));
    let side_two_effective_speed = mega_speeds
        .1
        .unwrap_or_else(|| get_effective_speed(&state, &SideReference::SideTwo));

    if side_one_choice.category == MoveCategory::Switch
        && side_two_choice.category == MoveCategory::Switch
    {
        return match focused_action_speed(state, &SideReference::SideOne)
            .cmp(&focused_action_speed(state, &SideReference::SideTwo))
        {
            cmp::Ordering::Greater => SideMovesFirst::SideOne,
            cmp::Ordering::Equal => SideMovesFirst::SpeedTie,
            cmp::Ordering::Less => SideMovesFirst::SideTwo,
        };
    } else if side_one_choice.category == MoveCategory::Switch {
        return if side_two_choice.move_id != Choices::PURSUIT
            || !pursuit_intercepts(&state.side_one, side_one_choice)
        {
            SideMovesFirst::SideOne
        } else {
            SideMovesFirst::SideTwo
        };
    } else if side_two_choice.category == MoveCategory::Switch {
        return if side_one_choice.move_id == Choices::PURSUIT
            && pursuit_intercepts(&state.side_two, side_two_choice)
        {
            SideMovesFirst::SideOne
        } else {
            SideMovesFirst::SideTwo
        };
    }

    let side_one_active = state.side_one.get_active_immutable();
    let side_two_active = state.side_two.get_active_immutable();
    if side_one_choice.priority == side_two_choice.priority {
        if side_one_active.item == Items::CUSTAPBERRY
            && side_one_active.hp < side_one_active.maxhp / 4
        {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideOne,
                    new_item: Items::NONE,
                    current_item: Items::CUSTAPBERRY,
                }));
            incoming_instructions
                .instruction_list
                .extend(unburden_activation(state, SideReference::SideOne));
            return SideMovesFirst::SideOne;
        } else if side_two_active.item == Items::CUSTAPBERRY
            && side_two_active.hp < side_two_active.maxhp / 4
        {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideTwo,
                    new_item: Items::NONE,
                    current_item: Items::CUSTAPBERRY,
                }));
            incoming_instructions
                .instruction_list
                .extend(unburden_activation(state, SideReference::SideTwo));
            return SideMovesFirst::SideTwo;
        }

        if side_one_effective_speed == side_two_effective_speed {
            return SideMovesFirst::SpeedTie;
        }

        match state.trick_room.active {
            true => {
                if side_one_effective_speed < side_two_effective_speed {
                    SideMovesFirst::SideOne
                } else {
                    SideMovesFirst::SideTwo
                }
            }
            false => {
                if side_one_effective_speed > side_two_effective_speed {
                    SideMovesFirst::SideOne
                } else {
                    SideMovesFirst::SideTwo
                }
            }
        }
    } else {
        if side_one_choice.priority > side_two_choice.priority {
            SideMovesFirst::SideOne
        } else {
            SideMovesFirst::SideTwo
        }
    }
}

pub(crate) fn get_active_protosynthesis(
    volatiles: &VolatileStatusBitset,
) -> Option<PokemonVolatileStatus> {
    if volatiles.contains(&PokemonVolatileStatus::PROTOSYNTHESISATK) {
        Some(PokemonVolatileStatus::PROTOSYNTHESISATK)
    } else if volatiles.contains(&PokemonVolatileStatus::PROTOSYNTHESISDEF) {
        Some(PokemonVolatileStatus::PROTOSYNTHESISDEF)
    } else if volatiles.contains(&PokemonVolatileStatus::PROTOSYNTHESISSPA) {
        Some(PokemonVolatileStatus::PROTOSYNTHESISSPA)
    } else if volatiles.contains(&PokemonVolatileStatus::PROTOSYNTHESISSPD) {
        Some(PokemonVolatileStatus::PROTOSYNTHESISSPD)
    } else if volatiles.contains(&PokemonVolatileStatus::PROTOSYNTHESISSPE) {
        Some(PokemonVolatileStatus::PROTOSYNTHESISSPE)
    } else {
        None
    }
}

pub(crate) fn get_active_quarkdrive(
    volatiles: &VolatileStatusBitset,
) -> Option<PokemonVolatileStatus> {
    if volatiles.contains(&PokemonVolatileStatus::QUARKDRIVEATK) {
        Some(PokemonVolatileStatus::QUARKDRIVEATK)
    } else if volatiles.contains(&PokemonVolatileStatus::QUARKDRIVEDEF) {
        Some(PokemonVolatileStatus::QUARKDRIVEDEF)
    } else if volatiles.contains(&PokemonVolatileStatus::QUARKDRIVESPA) {
        Some(PokemonVolatileStatus::QUARKDRIVESPA)
    } else if volatiles.contains(&PokemonVolatileStatus::QUARKDRIVESPD) {
        Some(PokemonVolatileStatus::QUARKDRIVESPD)
    } else if volatiles.contains(&PokemonVolatileStatus::QUARKDRIVESPE) {
        Some(PokemonVolatileStatus::QUARKDRIVESPE)
    } else {
        None
    }
}

fn clear_paradox_boost_focused(
    side: &mut Side,
    side_ref: SideReference,
    ability: Abilities,
    get_volatile: fn(&VolatileStatusBitset) -> Option<PokemonVolatileStatus>,
    incoming_instructions: &mut StateInstructions,
    #[cfg(feature = "doubles")] doubles: bool,
) {
    #[cfg(feature = "doubles")]
    if doubles && side.damage_dealt.occupant_effects.booster_activated {
        return;
    }
    if side.get_active_immutable().ability == ability {
        if let Some(volatile_status) = get_volatile(&side.volatile_statuses) {
            let active = side.get_active();
            if active.item == Items::BOOSTERENERGY {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ChangeItem(ChangeItemInstruction {
                        side_ref,
                        current_item: Items::BOOSTERENERGY,
                        new_item: Items::NONE,
                    }));
                active.item = Items::NONE;
                #[cfg(feature = "doubles")]
                if doubles {
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::ChangeSideCondition(
                            ChangeSideConditionInstruction {
                                side_ref,
                                side_condition: PokemonSideCondition::BoosterActivated,
                                amount: 1,
                            },
                        ));
                    side.damage_dealt.occupant_effects.booster_activated = true;
                }
            } else {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref,
                            volatile_status,
                        },
                    ));
                side.volatile_statuses.remove(&volatile_status);
            }
        }
    }
}

#[cfg(feature = "doubles")]
fn for_each_other_slot(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
    should_visit: impl Fn(&Side) -> bool,
    mut action: impl FnMut(&mut Side, SideReference, &mut StateInstructions),
) {
    for side_ref in sides {
        let visit = {
            let side = state.get_side_immutable(side_ref);
            side.slot_alive(1) && should_visit(side)
        };
        if visit {
            let swap = Instruction::SwapSlots(*side_ref);
            push_and_apply(state, incoming_instructions, swap.clone());
            action(state.get_side(side_ref), *side_ref, incoming_instructions);
            push_and_apply(state, incoming_instructions, swap);
        }
    }
}

#[cfg(feature = "doubles")]
fn activate_paradox_boost_focused(
    side: &mut Side,
    side_ref: SideReference,
    ability: Abilities,
    get_volatile: fn(&VolatileStatusBitset) -> Option<PokemonVolatileStatus>,
    compute_volatile: fn(&Side) -> PokemonVolatileStatus,
    incoming_instructions: &mut StateInstructions,
) {
    if side.get_active_immutable().hp > 0
        && side.get_active_immutable().ability == ability
        && get_volatile(&side.volatile_statuses).is_none()
    {
        let volatile_status = compute_volatile(side);
        incoming_instructions
            .instruction_list
            .push(Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref,
                    volatile_status,
                },
            ));
        side.volatile_statuses.insert(volatile_status);
    }
}

fn clear_paradox_for_sides(
    state: &mut State,
    sides: [&SideReference; 2],
    ability: Abilities,
    get_volatile: fn(&VolatileStatusBitset) -> Option<PokemonVolatileStatus>,
    incoming_instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    let doubles = is_doubles_state(state);
    for side_ref in sides {
        let side = state.get_side(side_ref);
        #[cfg(feature = "doubles")]
        if doubles && side.get_active_immutable().hp == 0 {
            continue;
        }
        clear_paradox_boost_focused(
            side,
            *side_ref,
            ability,
            get_volatile,
            incoming_instructions,
            #[cfg(feature = "doubles")]
            doubles,
        );
    }
    #[cfg(feature = "doubles")]
    for_each_other_slot(
        state,
        sides,
        incoming_instructions,
        |side| {
            side.slot_b.as_ref().map_or(false, |slot_b| {
                side.pokemon[slot_b.active_index].ability == ability
                    && get_volatile(&slot_b.volatile_statuses).is_some()
            })
        },
        |side, side_ref, ins| {
            clear_paradox_boost_focused(side, side_ref, ability, get_volatile, ins, doubles)
        },
    );
}

#[cfg(feature = "doubles")]
fn activate_paradox_for_sides(
    state: &mut State,
    sides: [&SideReference; 2],
    ability: Abilities,
    get_volatile: fn(&VolatileStatusBitset) -> Option<PokemonVolatileStatus>,
    compute_volatile: fn(&Side) -> PokemonVolatileStatus,
    incoming_instructions: &mut StateInstructions,
) {
    for side_ref in sides {
        activate_paradox_boost_focused(
            state.get_side(side_ref),
            *side_ref,
            ability,
            get_volatile,
            compute_volatile,
            incoming_instructions,
        );
    }
    for_each_other_slot(
        state,
        sides,
        incoming_instructions,
        |side| {
            side.slot_b.as_ref().map_or(false, |slot_b| {
                side.pokemon[slot_b.active_index].ability == ability
                    && get_volatile(&slot_b.volatile_statuses).is_none()
            })
        },
        |side, side_ref, ins| {
            activate_paradox_boost_focused(
                side,
                side_ref,
                ability,
                get_volatile,
                compute_volatile,
                ins,
            )
        },
    );
}

fn on_weather_end(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    if state.weather.weather_type == Weather::SUN {
        clear_paradox_for_sides(
            state,
            sides,
            Abilities::PROTOSYNTHESIS,
            get_active_protosynthesis,
            incoming_instructions,
        );
    }
}

fn on_terrain_end(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    if state.terrain.terrain_type == Terrain::ELECTRICTERRAIN {
        clear_paradox_for_sides(
            state,
            sides,
            Abilities::QUARKDRIVE,
            get_active_quarkdrive,
            incoming_instructions,
        );
    }
}

pub(super) fn set_weather_from(
    state: &mut State,
    weather: Weather,
    turns: i8,
    source: SideReference,
    instructions: &mut StateInstructions,
) {
    let rock = match weather {
        Weather::SUN => Items::HEATROCK,
        Weather::RAIN => Items::DAMPROCK,
        Weather::SAND => Items::SMOOTHROCK,
        Weather::HAIL | Weather::SNOW => Items::ICYROCK,
        _ => unreachable!(),
    };
    let duration = if turns == 5 && focused_has_item(state, source, rock) {
        8
    } else {
        turns
    };
    set_weather(state, weather, duration, instructions);
}

pub(crate) fn set_weather(
    state: &mut State,
    new_weather: Weather,
    new_weather_turns_remaining: i8,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    let doubles = is_doubles_state(state);
    #[cfg(feature = "doubles")]
    if doubles && state.weather.weather_type == Weather::SUN && new_weather != Weather::SUN {
        on_weather_end(
            state,
            [&SideReference::SideOne, &SideReference::SideTwo],
            instructions,
        );
    }
    instructions
        .instruction_list
        .push(Instruction::ChangeWeather(ChangeWeather {
            new_weather,
            new_weather_turns_remaining,
            previous_weather: state.weather.weather_type,
            previous_weather_turns_remaining: state.weather.turns_remaining,
        }));
    state.weather.weather_type = new_weather;
    state.weather.turns_remaining = new_weather_turns_remaining;
    #[cfg(feature = "doubles")]
    if doubles && new_weather == Weather::SUN && state.weather_is_active(&Weather::SUN) {
        activate_paradox_for_sides(
            state,
            [&SideReference::SideOne, &SideReference::SideTwo],
            Abilities::PROTOSYNTHESIS,
            get_active_protosynthesis,
            protosynthesis_volatile_from_side,
            instructions,
        );
    }
}

pub(super) fn set_terrain_from(
    state: &mut State,
    terrain: Terrain,
    source: SideReference,
    instructions: &mut StateInstructions,
) {
    let duration = if !cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"))
        && focused_has_item(state, source, Items::TERRAINEXTENDER)
    {
        8
    } else {
        5
    };
    set_terrain(state, terrain, duration, instructions);
}

pub(crate) fn set_terrain(
    state: &mut State,
    new_terrain: Terrain,
    new_terrain_turns_remaining: i8,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    let doubles = is_doubles_state(state);
    #[cfg(feature = "doubles")]
    if doubles
        && state.terrain.terrain_type == Terrain::ELECTRICTERRAIN
        && new_terrain != Terrain::ELECTRICTERRAIN
    {
        on_terrain_end(
            state,
            [&SideReference::SideOne, &SideReference::SideTwo],
            instructions,
        );
    }
    instructions
        .instruction_list
        .push(Instruction::ChangeTerrain(ChangeTerrain {
            new_terrain,
            new_terrain_turns_remaining,
            previous_terrain: state.terrain.terrain_type,
            previous_terrain_turns_remaining: state.terrain.turns_remaining,
        }));
    state.terrain.terrain_type = new_terrain;
    state.terrain.turns_remaining = new_terrain_turns_remaining;
    #[cfg(feature = "doubles")]
    let singles = !doubles;
    #[cfg(not(feature = "doubles"))]
    let singles = true;
    if singles && new_terrain != Terrain::NONE {
        for side in [SideReference::SideOne, SideReference::SideTwo] {
            activate_focused_terrain_seed(state, side, instructions);
        }
    }
    #[cfg(feature = "doubles")]
    if doubles
        && new_terrain == Terrain::ELECTRICTERRAIN
        && state.terrain_is_active(&Terrain::ELECTRICTERRAIN)
    {
        activate_paradox_for_sides(
            state,
            [&SideReference::SideOne, &SideReference::SideTwo],
            Abilities::QUARKDRIVE,
            get_active_quarkdrive,
            quarkdrive_volatile_from_side,
            instructions,
        );
    }
}

pub(crate) fn add_end_of_turn_instructions(
    state: &mut State,
    incoming_instructions: &mut StateInstructions,
    first_move_side: &SideReference,
) {
    if state.side_one.force_switch || state.side_two.force_switch {
        return;
    }
    use PokemonSideCondition as C;
    use Residual::*;

    let mut sides = [*first_move_side, first_move_side.get_other_side()];
    let first_speed = get_effective_speed(state, &sides[0]);
    let second_speed = get_effective_speed(state, &sides[1]);
    if (first_speed < second_speed && !state.trick_room.active)
        || (first_speed > second_speed && state.trick_room.active)
    {
        sides.swap(0, 1);
    }
    let refs = [&sides[0], &sides[1]];
    let ins = incoming_instructions;
    let gas_holders = living_neutralizing_gas_holders(state);

    singles_slot(state, sides, &[Sitrus], ins);
    if cfg!(feature = "gen4") {
        expire_side_condition(state, ins, C::Reflect);
        expire_side_condition(state, ins, C::LightScreen);
        singles_slot(state, sides, &[GrassyTerrain], ins);
        expire_side_condition(state, ins, C::Tailwind);
        singles_slot(state, sides, &[Wish], ins);
        decrement_weather(state, ins, refs);
        singles_slot(state, sides, &[WeatherChip], ins);
        singles_slot(
            state,
            sides,
            &[
                SpeedBoost,
                RecoveryItem,
                LeechSeed,
                Burn,
                Poison,
                ShedSkin,
                Bind,
                BadDreams,
                Timers,
                Yawn,
                Orb,
            ],
            ins,
        );
        singles_slot(state, sides, &[FutureSight], ins);
        singles_slot(state, sides, &[Perish], ins);
        decrement_trick_room(state, ins);
        singles_slot(state, sides, &[Roost], ins);
        expire_side_condition(state, ins, C::AuroraVeil);
        decrement_terrain(state, ins, refs);
        singles_slot(state, sides, &[SlowStart], ins);
        for side_ref in sides {
            residual_truant(state, side_ref, ins);
        }
    } else {
        decrement_weather(state, ins, refs);
        singles_slot(state, sides, &[WeatherChip], ins);
        if !cfg!(any(feature = "gen5", feature = "gen6")) {
            singles_slot(state, sides, &[Sitrus], ins);
        }
        singles_slot(state, sides, &[FutureSight], ins);
        singles_slot(state, sides, &[Wish], ins);
        singles_slot(
            state,
            sides,
            &[GrassyTerrain, StatusCure, RecoveryItem],
            ins,
        );
        singles_slot(state, sides, &[LeechSeed], ins);
        singles_slot(state, sides, &[Poison], ins);
        singles_slot(state, sides, &[Burn], ins);
        singles_slot(state, sides, &[ShedSkin], ins);
        if [&state.side_one, &state.side_two]
            .iter()
            .any(|side| !side.volatile_statuses.is_empty())
        {
            singles_slot(state, sides, &[Bind], ins);
            singles_slot(state, sides, &[Timers], ins);
            singles_slot(state, sides, &[Yawn], ins);
            singles_slot(state, sides, &[Perish], ins);
            singles_slot(state, sides, &[Roost], ins);
        }
        expire_side_condition(state, ins, C::Reflect);
        expire_side_condition(state, ins, C::LightScreen);
        expire_side_condition(state, ins, C::Tailwind);
        expire_side_condition(state, ins, C::AuroraVeil);
        decrement_trick_room(state, ins);
        decrement_terrain(state, ins, refs);
        singles_slot(state, sides, &[BadDreams, SlowStart, SpeedBoost, Orb], ins);
    }
    singles_slot(state, sides, &[Form], ins);
    singles_slot(state, sides, &[Cleanup], ins);
    singles_slot(state, sides, &[Berry], ins);
    end_fainted_neutralizing_gas(state, gas_holders, ins);
    for side_ref in sides {
        remove_residual_volatile(state, side_ref, PokemonVolatileStatus::NEWLYSWITCHED, ins);
    }
}

#[inline(always)]
fn singles_slot(
    state: &mut State,
    sides: [SideReference; 2],
    steps: &[Residual],
    ins: &mut StateInstructions,
) {
    for side_ref in sides {
        for &step in steps {
            singles_residual(state, side_ref, step, ins);
            end_fainted_strong_weather(state, ins);
        }
    }
}

fn decrement_weather(
    state: &mut State,
    incoming_instructions: &mut StateInstructions,
    sides: [&SideReference; 2],
) {
    if state.weather.turns_remaining > 0 && state.weather.weather_type != Weather::NONE {
        let weather_dissipate_instruction = Instruction::DecrementWeatherTurnsRemaining;
        incoming_instructions
            .instruction_list
            .push(weather_dissipate_instruction);
        state.weather.turns_remaining -= 1;
        if state.weather.turns_remaining == 0 {
            on_weather_end(state, sides, incoming_instructions);
            let weather_end_instruction = Instruction::ChangeWeather(ChangeWeather {
                new_weather: Weather::NONE,
                new_weather_turns_remaining: 0,
                previous_weather: state.weather.weather_type,
                previous_weather_turns_remaining: 0,
            });
            incoming_instructions
                .instruction_list
                .push(weather_end_instruction);
            state.weather.weather_type = Weather::NONE;
        }
    }
}

fn decrement_trick_room(state: &mut State, incoming_instructions: &mut StateInstructions) {
    if state.trick_room.turns_remaining > 0 && state.trick_room.active {
        incoming_instructions
            .instruction_list
            .push(Instruction::DecrementTrickRoomTurnsRemaining);
        state.trick_room.turns_remaining -= 1;
        if state.trick_room.turns_remaining == 0 {
            incoming_instructions
                .instruction_list
                .push(Instruction::ToggleTrickRoom(ToggleTrickRoomInstruction {
                    currently_active: true,
                    new_trickroom_turns_remaining: 0,
                    previous_trickroom_turns_remaining: 0,
                }));
            state.trick_room.active = false;
        }
    }
}

fn decrement_terrain(
    state: &mut State,
    incoming_instructions: &mut StateInstructions,
    sides: [&SideReference; 2],
) {
    if state.terrain.turns_remaining > 0 && state.terrain.terrain_type != Terrain::NONE {
        let terrain_dissipate_instruction = Instruction::DecrementTerrainTurnsRemaining;
        incoming_instructions
            .instruction_list
            .push(terrain_dissipate_instruction);
        state.terrain.turns_remaining -= 1;
        if state.terrain.turns_remaining == 0 {
            on_terrain_end(state, sides, incoming_instructions);
            let terrain_end_instruction = Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::NONE,
                new_terrain_turns_remaining: 0,
                previous_terrain: state.terrain.terrain_type,
                previous_terrain_turns_remaining: 0,
            });
            incoming_instructions
                .instruction_list
                .push(terrain_end_instruction);
            state.terrain.terrain_type = Terrain::NONE;
        }
    }
}

#[inline(always)]
fn singles_residual(
    state: &mut State,
    side_ref: SideReference,
    event: Residual,
    ins: &mut StateInstructions,
) {
    use PokemonVolatileStatus as V;
    use Residual::*;

    if matches!(event, FutureSight) {
        singles_future_sight(state, side_ref, ins);
        return;
    }
    if matches!(event, Wish) {
        residual_wish(state.get_side(&side_ref), &side_ref, ins);
        return;
    }

    let side = state.get_side_immutable(&side_ref);
    let active = side.get_active_immutable();
    if active.hp == 0 {
        return;
    }
    let item = active.item;
    let status = active.status;
    match event {
        WeatherChip => {
            let ability = effective_ability_focused(state, &side_ref);
            let takes_weather_damage = ability != Abilities::MAGICGUARD
                && ability != Abilities::OVERCOAT
                && ((state.weather_is_active(&Weather::HAIL)
                    && ability != Abilities::ICEBODY
                    && !active.has_type(&PokemonType::ICE))
                    || (state.weather_is_active(&Weather::SAND)
                        && ![PokemonType::GROUND, PokemonType::STEEL, PokemonType::ROCK]
                            .iter()
                            .any(|t| active.has_type(t))));
            if takes_weather_damage {
                let damage_amount = cmp::min(active.maxhp / 16, active.hp);
                push_and_apply(
                    state,
                    ins,
                    Instruction::Damage(DamageInstruction {
                        side_ref,
                        damage_amount,
                    }),
                );
            }
            if matches!(
                ability,
                Abilities::SOLARPOWER
                    | Abilities::DRYSKIN
                    | Abilities::RAINDISH
                    | Abilities::ICEBODY
            ) || (cfg!(feature = "gen4") && ability == Abilities::HYDRATION)
            {
                ability_end_of_turn(state, &side_ref, ins);
            }
        }
        GrassyTerrain
            if state.terrain.turns_remaining > 0
                && state.terrain.terrain_type == Terrain::GRASSYTERRAIN
                && active.is_grounded_with(effective_ability_focused(state, &side_ref)) =>
        {
            let heal_amount = cmp::min(active.maxhp / 16, active.maxhp - active.hp);
            if heal_amount > 0 {
                push_and_apply(
                    state,
                    ins,
                    Instruction::Heal(HealInstruction {
                        side_ref,
                        heal_amount,
                    }),
                );
            }
        }
        StatusCure if effective_ability_focused(state, &side_ref) == Abilities::HYDRATION => {
            ability_end_of_turn(state, &side_ref, ins)
        }
        ShedSkin if effective_ability_focused(state, &side_ref) == Abilities::SHEDSKIN => {
            ability_end_of_turn(state, &side_ref, ins)
        }
        RecoveryItem if matches!(item, Items::LEFTOVERS | Items::BLACKSLUDGE) => {
            item_end_of_turn(state, &side_ref, ins);
        }
        Sitrus if item == Items::SITRUSBERRY => item_end_of_turn(state, &side_ref, ins),
        Berry
            if matches!(
                item,
                Items::LUMBERRY
                    | Items::SITRUSBERRY
                    | Items::ASPEARBERRY
                    | Items::CHERIBERRY
                    | Items::CHESTOBERRY
                    | Items::PECHABERRY
                    | Items::RAWSTBERRY
            ) =>
        {
            item_end_of_turn(state, &side_ref, ins)
        }
        Orb if matches!(item, Items::TOXICORB | Items::FLAMEORB) => {
            item_end_of_turn(state, &side_ref, ins);
        }
        Poison if matches!(status, PokemonStatus::POISON | PokemonStatus::TOXIC) => {
            singles_status_residual(state, side_ref, ins);
        }
        Burn if status == PokemonStatus::BURN => singles_status_residual(state, side_ref, ins),
        LeechSeed if side.volatile_statuses.contains(&V::LEECHSEED) => {
            singles_leech_seed(state, side_ref, ins);
        }
        Bind => {
            let trapper_fainted = state
                .get_side_immutable(&side_ref.get_other_side())
                .get_active_immutable()
                .hp
                == 0;
            let side = state.get_side(&side_ref);
            tick_timed_volatile(side, side_ref, V::PARTIALLYTRAPPED, ins);
            if trapper_fainted && side.volatile_statuses.contains(&V::PARTIALLYTRAPPED) {
                free_partially_trapped(side, side_ref, ins);
            }
            if side.volatile_statuses.contains(&V::PARTIALLYTRAPPED) {
                let active = side.get_active();
                let damage_amount = cmp::min(
                    (active.maxhp as f32 * PARTIALLY_TRAPPED_DAMAGE_PCT) as i16,
                    active.hp,
                );
                ins.instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref,
                        damage_amount,
                    }));
                active.hp -= damage_amount;
            }
            if side.volatile_statuses.contains(&V::SALTCURE) && side.get_active_immutable().hp > 0 {
                let active = side.get_active();
                let divisor = if active.has_type(&PokemonType::WATER)
                    || active.has_type(&PokemonType::STEEL)
                {
                    SALT_CURE_DAMAGE_DIVISOR / 2.0
                } else {
                    SALT_CURE_DAMAGE_DIVISOR
                };
                let damage_amount = cmp::min((active.maxhp as f32 / divisor) as i16, active.hp);
                ins.instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref,
                        damage_amount,
                    }));
                active.hp -= damage_amount;
            }
        }
        Timers => tick_timed_volatiles(state.get_side(&side_ref), side_ref, ins),
        Yawn => residual_yawn(state, &side_ref, ins),
        Perish => residual_perish(state.get_side(&side_ref), &side_ref, ins),
        Roost => remove_residual_volatile(state, side_ref, V::ROOST, ins),
        SpeedBoost if effective_ability_focused(state, &side_ref) == Abilities::SPEEDBOOST => {
            ability_end_of_turn(state, &side_ref, ins)
        }
        SlowStart => residual_slow_start(state.get_side(&side_ref), &side_ref, ins),
        BadDreams if effective_ability_focused(state, &side_ref) == Abilities::BADDREAMS => {
            if state
                .get_side_immutable(&side_ref.get_other_side())
                .get_active_immutable()
                .hp
                > 0
            {
                ability_end_of_turn(state, &side_ref, ins);
            }
        }
        Form if matches!(
            effective_ability_focused(state, &side_ref),
            Abilities::HUNGERSWITCH | Abilities::SHIELDSDOWN | Abilities::SCHOOLING
        ) =>
        {
            ability_end_of_turn(state, &side_ref, ins);
        }
        Cleanup => {
            residual_locked_move(state, side_ref, ins);
            remove_residual_volatile(state, side_ref, V::FLINCH, ins);
            residual_protect(state.get_side(&side_ref), &side_ref, ins);
        }
        _ => {}
    }
}

struct FutureStrike {
    move_id: Choices,
    side_ref: SideReference,
    pokemon_index: PokemonIndex,
}

impl FutureStrike {
    fn scheduled_by(side: &Side, side_ref: SideReference) -> FutureStrike {
        let pokemon_index = side.future_sight.1;
        let knows = |move_id| {
            side.pokemon[pokemon_index]
                .moves
                .into_iter()
                .any(|known| known.id == move_id)
        };
        FutureStrike {
            move_id: if knows(Choices::DOOMDESIRE) && !knows(Choices::FUTURESIGHT) {
                Choices::DOOMDESIRE
            } else {
                Choices::FUTURESIGHT
            },
            side_ref,
            pokemon_index,
        }
    }

    fn active_slot(&self, state: &State) -> Option<usize> {
        let side = state.get_side_immutable(&self.side_ref);
        if side.pokemon[self.pokemon_index].hp <= 0 {
            return None;
        }
        #[cfg(feature = "doubles")]
        if side.active_index_of(1) == Some(self.pokemon_index) {
            return Some(1);
        }
        (side.active_index == self.pokemon_index).then_some(0)
    }

    fn reaches(&self, state: &State, target: SideReference) -> bool {
        let side = state.get_side_immutable(&target);
        side.get_active_immutable().hp > 0
            && (target != self.side_ref || side.active_index != self.pokemon_index)
    }
}

fn revert_fainted_user(user: &mut Pokemon) {
    user.terastallized = false;
    if !(cfg!(feature = "champions") && user.mega_evolved) {
        user.types = user.base_types;
    }
    if let Some(original) = user.transform_original.take() {
        user.types = original.types;
        user.special_attack = original.special_attack;
        return;
    }
    #[cfg(any(feature = "gen6", feature = "gen7"))]
    if let Some(special_attack) = user.special_attack_before_mega() {
        user.special_attack = special_attack;
    }
}

fn focus_future_striker(view: &mut State, strike: &FutureStrike) {
    let slot = strike.active_slot(view);
    #[cfg(feature = "doubles")]
    if slot == Some(1) {
        view.get_side(&strike.side_ref).swap_slots();
    }
    #[cfg(feature = "doubles")]
    let item_active = !is_doubles_state(view)
        || doubles_item_active(
            view,
            BattlePosition {
                side: strike.side_ref,
                slot: 0,
            },
        );
    #[cfg(not(feature = "doubles"))]
    let item_active = true;

    let side = view.get_side(&strike.side_ref);
    if slot.is_none() {
        side.active_index = strike.pokemon_index;
        side.special_attack_boost = 0;
        side.volatile_statuses = VolatileStatusBitset::default();
    }
    let user = side.get_active();
    if user.hp <= 0 {
        revert_fainted_user(user);
    }
    if cfg!(feature = "gen4") {
        if user.item == Items::LIFEORB {
            user.item = Items::NONE;
        }
        return;
    }
    if slot.is_none() || !item_active {
        user.item = Items::NONE;
    }
    if slot.is_none()
        || matches!(
            user.ability,
            Abilities::MOLDBREAKER | Abilities::TERAVOLT | Abilities::TURBOBLAZE
        )
        || (cfg!(feature = "gen5")
            && matches!(user.ability, Abilities::INFILTRATOR | Abilities::NORMALIZE))
    {
        user.ability = Abilities::NONE;
    }
}

fn apply_replacement_ability(
    state: &State,
    view: &mut State,
    strike: &FutureStrike,
    choice: &mut Choice,
) {
    let replacement = state
        .get_side_immutable(&strike.side_ref)
        .get_active_immutable();
    if replacement.hp <= 0 {
        return;
    }
    let (ability, target_ability) = move_modifier_abilities(state, &strike.side_ref);
    match ability {
        Abilities::BATTERY | Abilities::POWERSPOT => choice.base_power *= 1.3,
        Abilities::STEELYSPIRIT if choice.move_type == PokemonType::STEEL => {
            choice.base_power *= 1.5
        }
        Abilities::NEUTRALIZINGGAS
        | Abilities::AIRLOCK
        | Abilities::CLOUDNINE
        | Abilities::BEADSOFRUIN => {
            let user = view.get_side(&strike.side_ref).get_active();
            user.ability = ability;
            user.hp = user.hp.max(1);
        }
        #[cfg(feature = "doubles")]
        Abilities::VESSELOFRUIN if is_doubles_state(state) => {
            if !any_active_has_ability(view, Abilities::VESSELOFRUIN) {
                let user = view.get_side(&strike.side_ref).get_active();
                user.special_attack = poke_round(user.special_attack as i32, 3072) as i16;
            }
        }
        Abilities::VESSELOFRUIN if target_ability != Abilities::VESSELOFRUIN => {
            choice.base_power *= 0.75
        }
        _ => {}
    }
}

fn on_future_striker(
    state: &mut State,
    strike: &FutureStrike,
    ins: &mut StateInstructions,
    f: impl FnOnce(&mut State, &mut StateInstructions),
) {
    #[cfg(feature = "doubles")]
    {
        let position = BattlePosition {
            side: strike.side_ref,
            slot: strike.active_slot(state).unwrap_or(0),
        };
        focused(state, ins, &position, f);
    }
    #[cfg(not(feature = "doubles"))]
    {
        let _ = strike;
        f(state, ins);
    }
}

fn resolve_future_strike(
    state: &mut State,
    view: &mut State,
    target: SideReference,
    strike: &FutureStrike,
    ins: &mut StateInstructions,
) -> (i16, bool) {
    focus_future_striker(view, strike);
    let mut choice = MOVES[&strike.move_id].clone();
    choice.first_move = false;
    if !cfg!(feature = "gen4") && strike.side_ref != target && strike.active_slot(state).is_none() {
        apply_replacement_ability(state, view, strike, &mut choice);
    }
    modify_hit_choice::<false>(
        view,
        &mut choice,
        &MOVES[&Choices::NONE],
        &strike.side_ref,
        Abilities::NONE,
        true,
        !cfg!(feature = "gen4"),
    );
    let user_item = view
        .get_side_immutable(&strike.side_ref)
        .get_active_immutable()
        .item;
    let max_damage = |choice: &Choice| {
        calculate_damage(view, &strike.side_ref, choice, DamageRolls::Max)
            .map_or(0, |(damage, _)| damage)
    };
    #[cfg(feature = "doubles")]
    let commanding = state
        .get_side_immutable(&target)
        .volatile_statuses
        .contains(&PokemonVolatileStatus::COMMANDING);
    #[cfg(not(feature = "doubles"))]
    let commanding = false;
    let mut damage = if commanding { 0 } else { max_damage(&choice) };
    if damage > 0 && !cfg!(feature = "gen4") {
        item_before_move_against(state, &mut choice, &target.get_other_side(), ins);
        if matches!(
            user_item,
            Items::PSYCHICGEM | Items::STEELGEM | Items::NORMALGEM
        ) {
            on_future_striker(state, strike, ins, |state, ins| {
                item_before_move_user(state, &mut choice, &strike.side_ref, ins)
            });
        }
        damage = max_damage(&choice);
    }
    let magic_guard = matches!(
        move_modifier_abilities(view, &strike.side_ref),
        (Abilities::MAGICGUARD, _)
    );
    (
        (damage as f32 * 0.925) as i16,
        user_item == Items::LIFEORB && !magic_guard,
    )
}

fn land_future_strike(
    state: &mut State,
    target: SideReference,
    strike: &FutureStrike,
    ins: &mut StateInstructions,
) {
    let (damage, life_orb) = if strike.reaches(state, target) {
        let mut view = state.clone();
        view.get_side(&target).get_active().ability = survival_ability(state, target);
        #[cfg(feature = "doubles")]
        if strike.side_ref == target {
            let attacker = BattlePosition {
                side: target,
                slot: strike.active_slot(state).unwrap_or(0),
            };
            let defender = BattlePosition {
                side: target,
                slot: 0,
            };
            with_ally_pair(&mut view, attacker, defender, |view| {
                resolve_future_strike(state, view, target, strike, ins)
            })
        } else {
            resolve_future_strike(state, &mut view, target, strike, ins)
        }
        #[cfg(not(feature = "doubles"))]
        resolve_future_strike(state, &mut view, target, strike, ins)
    } else {
        (0, false)
    };
    let hp = state.get_side_immutable(&target).get_active_immutable().hp;
    let damage_amount = damage.min(hp);
    #[cfg(feature = "doubles")]
    let records_no_damage = !is_doubles_state(state);
    #[cfg(not(feature = "doubles"))]
    let records_no_damage = true;
    if damage_amount > 0 || records_no_damage {
        push_and_apply(
            state,
            ins,
            Instruction::Damage(DamageInstruction {
                side_ref: target,
                damage_amount,
            }),
        );
    }
    if life_orb {
        on_future_striker(state, strike, ins, |state, ins| {
            let user = state
                .get_side_immutable(&strike.side_ref)
                .get_active_immutable();
            let damage_amount = (user.maxhp / 10).max(1).min(user.hp);
            push_and_apply(
                state,
                ins,
                Instruction::Damage(DamageInstruction {
                    side_ref: strike.side_ref,
                    damage_amount,
                }),
            );
        });
    }
}

fn residual_truant(state: &mut State, side_ref: SideReference, ins: &mut StateInstructions) {
    let side = state.get_side_immutable(&side_ref);
    let active = side.get_active_immutable();
    if active.hp == 0 || usable_ability(active) != Abilities::TRUANT {
        return;
    }
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRUANT)
    {
        remove_residual_volatile(state, side_ref, PokemonVolatileStatus::TRUANT, ins);
    } else if survival_ability(state, side_ref) == Abilities::TRUANT
        && !switched_or_transformed(ins, side_ref)
    {
        push_and_apply(
            state,
            ins,
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref,
                volatile_status: PokemonVolatileStatus::TRUANT,
            }),
        );
    }
}

fn mark_arriving_truant(state: &mut State, side_ref: SideReference, ins: &mut StateInstructions) {
    let side = state.get_side_immutable(&side_ref);
    let active = side.get_active_immutable();
    if active.hp > 0
        && usable_ability(active) == Abilities::TRUANT
        && !side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TRUANT)
        && switched_or_transformed(ins, side_ref)
    {
        push_and_apply(
            state,
            ins,
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref,
                volatile_status: PokemonVolatileStatus::TRUANT,
            }),
        );
    }
}

fn switched_or_transformed(ins: &StateInstructions, side_ref: SideReference) -> bool {
    ins.instruction_list
        .iter()
        .any(|instruction| match instruction {
            Instruction::Switch(switch) => switch.side_ref == side_ref,
            Instruction::Transform(transform) => transform.side_ref == side_ref,
            _ => false,
        })
}

fn singles_future_sight(state: &mut State, target: SideReference, ins: &mut StateInstructions) {
    let source = target.get_other_side();
    let attacker = state.get_side_immutable(&source);
    let turns = attacker.future_sight.0;
    if turns == 0 {
        return;
    }
    if turns == 1 {
        let strike = FutureStrike::scheduled_by(attacker, source);
        land_future_strike(state, target, &strike, ins);
    }
    push_and_apply(
        state,
        ins,
        Instruction::DecrementFutureSight(DecrementFutureSightInstruction { side_ref: source }),
    );
}

fn singles_status_residual(
    state: &mut State,
    side_ref: SideReference,
    ins: &mut StateInstructions,
) {
    let ability = effective_ability_focused(state, &side_ref);
    let side = state.get_side(&side_ref);
    let toxic_count = side.side_conditions.toxic_count;
    let active = side.get_active();
    let toxic = active.status == PokemonStatus::TOXIC;
    let poison_heal = active.status != PokemonStatus::BURN && ability == Abilities::POISONHEAL;
    let damage_factor = match active.status {
        PokemonStatus::BURN if ability == Abilities::HEATPROOF => BURN_RESIDUAL_DAMAGE_PCT / 2.0,
        PokemonStatus::BURN => BURN_RESIDUAL_DAMAGE_PCT,
        PokemonStatus::TOXIC => (f32::from(toxic_count) + 1.0) / 16.0,
        _ => 0.125,
    };
    if ability != Abilities::MAGICGUARD && !poison_heal {
        let damage_amount =
            cmp::min((f32::from(active.maxhp) * damage_factor) as i16, active.hp).max(1);
        active.hp -= damage_amount;
        ins.instruction_list
            .push(Instruction::Damage(DamageInstruction {
                side_ref,
                damage_amount,
            }));
    }
    if toxic {
        side.side_conditions.toxic_count += 1;
        ins.instruction_list.push(Instruction::ChangeSideCondition(
            ChangeSideConditionInstruction {
                side_ref,
                side_condition: PokemonSideCondition::ToxicCount,
                amount: 1,
            },
        ));
    }
    if poison_heal {
        ability_end_of_turn(state, &side_ref, ins);
    }
}

fn singles_leech_seed(state: &mut State, side_ref: SideReference, ins: &mut StateInstructions) {
    let ability = effective_ability_focused(state, &side_ref);
    let (side, other) = state.get_both_sides(&side_ref);
    let active = side.get_active();
    let recipient = other.get_active();
    if recipient.hp == 0 || ability == Abilities::MAGICGUARD {
        return;
    }

    let damage_amount = cmp::min(active.maxhp / 8, active.hp);
    active.hp -= damage_amount;
    ins.instruction_list
        .push(Instruction::Damage(DamageInstruction {
            side_ref,
            damage_amount,
        }));
    let heal_amount = cmp::min(damage_amount, recipient.maxhp - recipient.hp);
    if heal_amount > 0 {
        recipient.hp += heal_amount;
        ins.instruction_list
            .push(Instruction::Heal(HealInstruction {
                side_ref: side_ref.get_other_side(),
                heal_amount,
            }));
    }
}

fn residual_wish(
    side: &mut Side,
    side_ref: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let side_wish = side.wish;
    let active_pkmn = side.get_active();

    if side_wish.0 > 0 {
        let decrement_wish_instruction = Instruction::DecrementWish(DecrementWishInstruction {
            side_ref: *side_ref,
        });
        if side_wish.0 == 1 && 0 < active_pkmn.hp && active_pkmn.hp < active_pkmn.maxhp {
            #[cfg(not(feature = "gen4"))]
            let heal_amount = cmp::min(active_pkmn.maxhp - active_pkmn.hp, side_wish.1);

            #[cfg(feature = "gen4")]
            let heal_amount = cmp::min(active_pkmn.maxhp - active_pkmn.hp, active_pkmn.maxhp / 2);

            let wish_heal_instruction = Instruction::Heal(HealInstruction {
                side_ref: *side_ref,
                heal_amount,
            });
            incoming_instructions
                .instruction_list
                .push(wish_heal_instruction);
            active_pkmn.hp += heal_amount;
        }
        side.wish.0 -= 1;
        incoming_instructions
            .instruction_list
            .push(decrement_wish_instruction);
    }
}

fn free_partially_trapped(side: &mut Side, side_ref: SideReference, ins: &mut StateInstructions) {
    ins.instruction_list.push(Instruction::RemoveVolatileStatus(
        RemoveVolatileStatusInstruction {
            side_ref,
            volatile_status: PokemonVolatileStatus::PARTIALLYTRAPPED,
        },
    ));
    side.volatile_statuses
        .remove(&PokemonVolatileStatus::PARTIALLYTRAPPED);
    side.set_timed_volatile(
        PokemonVolatileStatus::PARTIALLYTRAPPED,
        0,
        side_ref,
        &mut ins.instruction_list,
    );
}

fn tick_timed_volatile(
    side: &mut Side,
    side_ref: SideReference,
    status: PokemonVolatileStatus,
    ins: &mut StateInstructions,
) {
    if !side.volatile_statuses.contains(&status) {
        return;
    }
    let Some(index) = status.timed_index() else {
        return;
    };
    let value = side.volatile_status_durations.timed[index];
    if value == 0 {
        return;
    }
    let turns = if status == PokemonVolatileStatus::DISABLE {
        value & 15
    } else {
        value
    };
    let next = if turns <= 1 { 0 } else { value - 1 };
    side.set_timed_volatile(status, next, side_ref, &mut ins.instruction_list);
    if next == 0 {
        #[cfg(feature = "doubles")]
        if status == PokemonVolatileStatus::PARTIALLYTRAPPED
            && side.volatile_status_durations.timed[TRAP_SOURCE] != 0
        {
            let amount = -side.volatile_status_durations.timed[TRAP_SOURCE];
            side.volatile_status_durations.timed[TRAP_SOURCE] = 0;
            ins.instruction_list.push(Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref,
                    side_condition: PokemonSideCondition::TrapSource,
                    amount,
                },
            ));
        }
        side.volatile_statuses.remove(&status);
        ins.instruction_list.push(Instruction::RemoveVolatileStatus(
            RemoveVolatileStatusInstruction {
                side_ref,
                volatile_status: status,
            },
        ));
    }
}

fn tick_timed_volatiles(side: &mut Side, side_ref: SideReference, ins: &mut StateInstructions) {
    for status in PokemonVolatileStatus::TIMED {
        if status != PokemonVolatileStatus::PARTIALLYTRAPPED {
            tick_timed_volatile(side, side_ref, status, ins);
        }
    }
}

fn residual_slow_start(
    side: &mut Side,
    side_ref: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SLOWSTART)
    {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::SLOWSTART,
                    amount: -1,
                },
            ));
        side.volatile_status_durations.slowstart -= 1;
        if side.volatile_status_durations.slowstart == 0 {
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::SLOWSTART,
                    },
                ));
            side.volatile_statuses
                .remove(&PokemonVolatileStatus::SLOWSTART);
        }
    }
}

fn residual_locked_move(
    state: &mut State,
    side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let side = state.get_side(&side_ref);
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::LOCKEDMOVE)
    {
        let fatigue = side.volatile_status_durations.lockedmove >= 2;
        if fatigue || side.get_active_immutable().status == PokemonStatus::SLEEP {
            end_rampage(state, side_ref, incoming_instructions, fatigue);
        } else {
            side.advance_rampage(side_ref, incoming_instructions);
        }
    }
}

fn residual_yawn(
    state: &mut State,
    side_ref: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let side = state.get_side(side_ref);
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::YAWN)
    {
        match side.volatile_status_durations.yawn {
            0 => {
                incoming_instructions.instruction_list.push(
                    Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: *side_ref,
                            volatile_status: PokemonVolatileStatus::YAWN,
                            amount: 1,
                        },
                    ),
                );
                side.volatile_status_durations.yawn += 1;
            }
            1 => {
                side.volatile_statuses.remove(&PokemonVolatileStatus::YAWN);
                incoming_instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: *side_ref,
                            volatile_status: PokemonVolatileStatus::YAWN,
                        },
                    ));
                incoming_instructions.instruction_list.push(
                    Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: *side_ref,
                            volatile_status: PokemonVolatileStatus::YAWN,
                            amount: -1,
                        },
                    ),
                );
                side.volatile_status_durations.yawn -= 1;

                if side.get_active_immutable().status == PokemonStatus::NONE
                    && !sleep_clause_blocks(state, side_ref)
                {
                    let side = state.get_side(side_ref);
                    side.get_active().status = PokemonStatus::SLEEP;
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                            side_ref: *side_ref,
                            pokemon_index: side.active_index,
                            old_status: PokemonStatus::NONE,
                            new_status: PokemonStatus::SLEEP,
                        }));
                }
            }
            _ => {
                side.volatile_statuses.remove(&PokemonVolatileStatus::YAWN);
                incoming_instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: *side_ref,
                            volatile_status: PokemonVolatileStatus::YAWN,
                        },
                    ));
                crate::state::reset_yawn_duration(
                    &mut side.volatile_status_durations.yawn,
                    *side_ref,
                    &mut incoming_instructions.instruction_list,
                );
            }
        }
    }
}

fn residual_perish(
    side: &mut Side,
    side_ref: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PERISH1)
    {
        let active_pkmn = side.get_active();
        incoming_instructions
            .instruction_list
            .push(Instruction::Damage(DamageInstruction {
                side_ref: *side_ref,
                damage_amount: active_pkmn.hp,
            }));
        active_pkmn.hp = 0;
    }

    if side
        .volatile_statuses
        .remove_with_check(&PokemonVolatileStatus::PERISH2)
    {
        side.volatile_statuses
            .insert(PokemonVolatileStatus::PERISH1);
        incoming_instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::PERISH2,
                },
            ));
        incoming_instructions
            .instruction_list
            .push(Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::PERISH1,
                },
            ));
    }
    if side
        .volatile_statuses
        .remove_with_check(&PokemonVolatileStatus::PERISH3)
    {
        side.volatile_statuses
            .insert(PokemonVolatileStatus::PERISH2);
        incoming_instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::PERISH3,
                },
            ));
        incoming_instructions
            .instruction_list
            .push(Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::PERISH2,
                },
            ));
    }
    if side
        .volatile_statuses
        .remove_with_check(&PokemonVolatileStatus::PERISH4)
    {
        side.volatile_statuses
            .insert(PokemonVolatileStatus::PERISH3);
        incoming_instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::PERISH4,
                },
            ));
        incoming_instructions
            .instruction_list
            .push(Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::PERISH3,
                },
            ));
    }
}

fn residual_protect(
    side: &mut Side,
    side_ref: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let possible_statuses = [
        PokemonVolatileStatus::PROTECT,
        PokemonVolatileStatus::KINGSSHIELD,
        PokemonVolatileStatus::OBSTRUCT,
        PokemonVolatileStatus::BANEFULBUNKER,
        PokemonVolatileStatus::BURNINGBULWARK,
        PokemonVolatileStatus::SPIKYSHIELD,
        PokemonVolatileStatus::SILKTRAP,
        PokemonVolatileStatus::ENDURE,
    ];

    let mut protect_vs = None;
    for status in &possible_statuses {
        if side.volatile_statuses.contains(status) {
            protect_vs = Some(*status);
            break;
        }
    }

    if let Some(protect_vs) = protect_vs {
        incoming_instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: protect_vs,
                },
            ));
        side.volatile_statuses.remove(&protect_vs);
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: *side_ref,
                    side_condition: PokemonSideCondition::Protect,
                    amount: 1,
                },
            ));
        side.side_conditions.protect += 1;
    } else {
        reset_protect_streak(side, side_ref, incoming_instructions);
    }
}

fn reset_protect_streak(
    side: &mut Side,
    side_ref: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    if side.side_conditions.protect > 0 {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: *side_ref,
                    side_condition: PokemonSideCondition::Protect,
                    amount: -side.side_conditions.protect,
                },
            ));
        side.side_conditions.protect = 0;
    }
}

const RESIDUAL_SIDES: [&SideReference; 2] = [&SideReference::SideOne, &SideReference::SideTwo];

#[cfg(feature = "doubles")]
fn position_index(position: &BattlePosition) -> usize {
    let side = usize::from(position.side == SideReference::SideTwo);
    side * 2 + position.slot
}

#[cfg(feature = "doubles")]
pub(crate) fn roster_source_code(side: SideReference, index: PokemonIndex) -> i8 {
    let offset = if side == SideReference::SideOne { 1 } else { 7 };
    offset + index as i8
}

#[cfg(feature = "doubles")]
pub(crate) fn active_trap_source(state: &State, source: i8) -> Option<BattlePosition> {
    let side = if source <= 6 {
        SideReference::SideOne
    } else {
        SideReference::SideTwo
    };
    let team = state.get_side_immutable(&side);
    (0..2).find_map(|slot| {
        let index = team.active_index_of(slot)?;
        (roster_source_code(side, index) == source && team.pokemon[index].hp > 0)
            .then_some(BattlePosition { side, slot })
    })
}

#[cfg(feature = "doubles")]
pub(crate) fn clear_linked_residuals(state: &mut State, source: i8, ins: &mut StateInstructions) {
    for pos in state.live_active_positions() {
        focused(state, ins, &pos, |state, ins| {
            let effects = &state
                .get_side_immutable(&pos.side)
                .damage_dealt
                .occupant_effects;
            let syrup = effects.syrup_bomb_source == source;
            let octolock = effects.octolock_source == source;
            if syrup {
                remove_syrup_bomb(state, pos.side, ins);
            }
            if octolock {
                remove_residual_volatile(state, pos.side, PokemonVolatileStatus::OCTOLOCK, ins);
                set_doubles_condition(
                    state,
                    pos.side,
                    PokemonSideCondition::OctolockSource,
                    0,
                    ins,
                );
            }
        });
    }
}

#[cfg(feature = "doubles")]
fn doubles_hp(state: &State) -> [i16; 4] {
    std::array::from_fn(|index| {
        let side = RESIDUAL_SIDES[index / 2];
        let side = state.get_side_immutable(side);
        side.active_index_of(index % 2)
            .map_or(0, |occupant| side.pokemon[occupant].hp.max(0))
    })
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_on_faint(
    state: &mut State,
    position: &BattlePosition,
    ins: &mut StateInstructions,
    entry_order: Option<&[BattlePosition]>,
) {
    if let Some(index) = state
        .get_side_immutable(&position.side)
        .active_index_of(position.slot)
    {
        clear_linked_residuals(state, roster_source_code(position.side, index), ins);
    }
    set_doubles_force_switch(state, position, false, ins);
    ability_on_faint_with_entry_order(state, position, ins, entry_order);
    if !cfg!(feature = "gen4")
        && state.side_one.visible_alive_pkmn() == 0
        && state.side_two.visible_alive_pkmn() == 0
    {
        let other = position.side.get_other_side();
        for (side_ref, active) in [(other, false), (position.side, true)] {
            if state
                .get_side_immutable(&side_ref)
                .doubles_effects
                .last_faint
                != active
            {
                push_and_apply(
                    state,
                    ins,
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref,
                        side_condition: PokemonSideCondition::LastFaint,
                        amount: if active { 1 } else { -1 },
                    }),
                );
            }
        }
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn place_position_effect(
    state: &mut State,
    actor: BattlePosition,
    target: BattlePosition,
    move_id: Choices,
    ins: &mut StateInstructions,
) {
    let condition = match move_id {
        Choices::HEALINGWISH => PokemonSideCondition::SlotHealingWish(actor.slot as u8),
        Choices::LUNARDANCE => PokemonSideCondition::SlotLunarDance(actor.slot as u8),
        Choices::FUTURESIGHT | Choices::DOOMDESIRE => {
            let striker = BattlePosition {
                side: target.side.get_other_side(),
                slot: target.slot,
            };
            let turns = PokemonSideCondition::FutureStrikeTurns(target.slot as u8);
            let Some(caster) = state
                .get_side_immutable(&actor.side)
                .active_index_of(actor.slot)
            else {
                return;
            };
            if state
                .get_side_immutable(&target.side)
                .get_side_condition(turns)
                > 0
                || with_focus(state, &striker, |state| {
                    state.get_side_immutable(&striker.side).future_sight.0 > 0
                })
            {
                return;
            }
            let doom_desire = 12 * i8::from(move_id == Choices::DOOMDESIRE);
            set_doubles_condition(state, target.side, turns, 3, ins);
            set_doubles_condition(
                state,
                target.side,
                PokemonSideCondition::FutureStrikeSource(target.slot as u8),
                roster_source_code(actor.side, caster) + doom_desire,
                ins,
            );
            return;
        }
        _ => return,
    };
    set_doubles_condition(state, actor.side, condition, 1, ins);
}

#[cfg(feature = "doubles")]
pub(crate) fn place_trap_source(
    state: &mut State,
    actor: BattlePosition,
    target: BattlePosition,
    ins: &mut StateInstructions,
) {
    if let Some(index) = state
        .get_side_immutable(&actor.side)
        .active_index_of(actor.slot)
    {
        let source = roster_source_code(actor.side, index);
        focused(state, ins, &target, |state, ins| {
            set_doubles_condition(
                state,
                target.side,
                PokemonSideCondition::TrapSource,
                source,
                ins,
            );
        });
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_after_action(
    state: &mut State,
    ins: &mut StateInstructions,
    start: usize,
    actor: BattlePosition,
    choice: &Choice,
    faints_first: Option<BattlePosition>,
) {
    let move_id = choice.move_id;
    if !is_doubles_state(state)
        || !ins.instruction_list[start..].iter().any(|instruction| {
            matches!(
                instruction,
                Instruction::Damage(_)
                    | Instruction::Heal(_)
                    | Instruction::Switch(_)
                    | Instruction::ChangeItem(_)
                    | Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        volatile_status: PokemonVolatileStatus::LEECHSEED
                            | PokemonVolatileStatus::SYRUPBOMB
                            | PokemonVolatileStatus::OCTOLOCK,
                        ..
                    })
            )
        })
    {
        return;
    }
    for instruction in &ins.instruction_list[..start] {
        state.apply_one_instruction(instruction);
    }
    let original_hp = doubles_hp(state);
    let sheer_force = effective_ability_at(state, &actor) == Abilities::SHEERFORCE
        && sheer_force_eligible(choice);
    let original_actor = state
        .get_side_immutable(&actor.side)
        .active_index_of(actor.slot);
    let mut focused_slots = [0; 2];
    let mut fainted = Vec::new();
    let mut position_effects = Vec::new();
    let mut consumed_berries = Vec::new();
    let mut departed_sources = Vec::new();
    let can_consume = !matches!(
        move_id,
        Choices::KNOCKOFF
            | Choices::INCINERATE
            | Choices::CORROSIVEGAS
            | Choices::FLING
            | Choices::TRICK
            | Choices::SWITCHEROO
    );

    for instruction in &ins.instruction_list[start..] {
        let damage_side = match instruction {
            Instruction::Damage(hit) if hit.damage_amount > 0 => Some(hit.side_ref),
            Instruction::Heal(hit) if hit.heal_amount < 0 => Some(hit.side_ref),
            Instruction::ChangeItem(change) if can_consume && change.new_item == Items::NONE => {
                if let Some(berry) = harvest_berry_code(change.current_item) {
                    let index = state.get_side_immutable(&change.side_ref).active_index;
                    consumed_berries.push((change.side_ref, index, berry));
                }
                None
            }
            Instruction::ApplyVolatileStatus(effect) => {
                let pos = BattlePosition {
                    side: effect.side_ref,
                    slot: focused_slots[usize::from(effect.side_ref == SideReference::SideTwo)],
                };
                let metadata = match effect.volatile_status {
                    PokemonVolatileStatus::LEECHSEED => {
                        let source = if pos == actor {
                            BattlePosition {
                                side: actor.side.get_other_side(),
                                slot: focused_slots
                                    [usize::from(actor.side == SideReference::SideOne)],
                            }
                        } else {
                            actor
                        };
                        Some((
                            PokemonSideCondition::LeechSeedSource,
                            position_index(&source) as i8 + 1,
                        ))
                    }
                    PokemonVolatileStatus::SYRUPBOMB => {
                        if let Some(index) = original_actor {
                            let target = state.get_side_immutable(&pos.side).active_index;
                            position_effects.push((
                                pos,
                                target,
                                PokemonSideCondition::SyrupBombSource,
                                roster_source_code(actor.side, index),
                            ));
                        }
                        Some((PokemonSideCondition::SyrupBombTurns, 3))
                    }
                    PokemonVolatileStatus::OCTOLOCK => original_actor.map(|index| {
                        (
                            PokemonSideCondition::OctolockSource,
                            roster_source_code(actor.side, index),
                        )
                    }),
                    _ => None,
                };
                if let Some((condition, value)) = metadata {
                    let index = state.get_side_immutable(&pos.side).active_index;
                    position_effects.push((pos, index, condition, value));
                }
                None
            }
            Instruction::Switch(change) => {
                departed_sources.push(roster_source_code(change.side_ref, change.previous_index));
                None
            }
            Instruction::SwapSlots(side) => {
                let index = usize::from(*side == SideReference::SideTwo);
                if state.get_side_immutable(side).slot_present(1) {
                    focused_slots[index] ^= 1;
                }
                None
            }
            _ => None,
        };
        let was_alive = damage_side
            .is_some_and(|side| state.get_side_immutable(&side).get_active_immutable().hp > 0);
        state.apply_one_instruction(instruction);
        if let Some(side) = damage_side {
            let active = state.get_side_immutable(&side);
            let position = BattlePosition {
                side,
                slot: focused_slots[usize::from(side == SideReference::SideTwo)],
            };
            if was_alive && active.get_active_immutable().hp <= 0 {
                fainted.push((position, active.active_index));
            }
        }
    }
    for (side_ref, index, berry) in consumed_berries {
        set_doubles_condition(
            state,
            side_ref,
            PokemonSideCondition::HarvestBerry(index),
            berry,
            ins,
        );
    }
    for (pos, index, condition, value) in position_effects {
        if state
            .get_side_immutable(&pos.side)
            .active_index_of(pos.slot)
            == Some(index)
        {
            focused(state, ins, &pos, |state, ins| {
                set_doubles_condition(state, pos.side, condition, value, ins)
            });
        }
    }
    for source in departed_sources {
        clear_linked_residuals(state, source, ins);
    }
    fainted.sort_by_key(|(position, _)| {
        (
            state
                .get_side_immutable(&position.side)
                .doubles_effects
                .last_faint,
            Some(*position) != faints_first,
        )
    });
    for (position, index) in fainted {
        let side = state.get_side_immutable(&position.side);
        if side.active_index_of(position.slot) == Some(index) && side.pokemon[index].hp <= 0 {
            doubles_on_faint(state, &position, ins, None);
        }
    }
    doubles_emergency_exit(state, &original_hp, sheer_force, ins);
    state.reverse_instructions(&ins.instruction_list);
}

#[cfg(feature = "doubles")]
fn set_doubles_force_switch(
    state: &mut State,
    pos: &BattlePosition,
    force: bool,
    ins: &mut StateInstructions,
) {
    focused(state, ins, pos, |state, ins| {
        if state.get_side_immutable(&pos.side).force_switch != force {
            let toggle = match pos.side {
                SideReference::SideOne => Instruction::ToggleSideOneForceSwitch,
                SideReference::SideTwo => Instruction::ToggleSideTwoForceSwitch,
            };
            push_and_apply(state, ins, toggle);
        }
    });
}

#[cfg(feature = "doubles")]
fn clear_unfillable_switches(state: &mut State, ins: &mut StateInstructions) {
    for pos in state.live_active_positions() {
        let side = state.get_side_immutable(&pos.side);
        if !side.has_alive_reserve() {
            set_doubles_force_switch(state, &pos, false, ins);
        }
    }
}

#[cfg(feature = "doubles")]
fn doubles_emergency_exit(
    state: &mut State,
    original_hp: &[i16; 4],
    sheer_force: bool,
    ins: &mut StateInstructions,
) {
    if state.battle_has_ended() || (sheer_force && !cfg!(feature = "champions")) {
        return;
    }
    for pos in state.live_active_positions() {
        let active = state.active_at(&pos).unwrap();
        let half = active.maxhp / 2;
        if active.hp > half
            || original_hp[position_index(&pos)] <= half
            || !state.get_side_immutable(&pos.side).has_alive_reserve()
            || !matches!(
                effective_ability_at(state, &pos),
                Abilities::EMERGENCYEXIT | Abilities::WIMPOUT
            )
        {
            continue;
        }
        if !cfg!(feature = "champions") {
            for other in state.live_active_positions() {
                if other != pos {
                    set_doubles_force_switch(state, &other, false, ins);
                }
            }
        }
        set_doubles_force_switch(state, &pos, true, ins);
    }
}

#[cfg(feature = "doubles")]
fn set_doubles_condition(
    state: &mut State,
    side_ref: SideReference,
    side_condition: PokemonSideCondition,
    value: i8,
    ins: &mut StateInstructions,
) {
    let amount = value
        - state
            .get_side_immutable(&side_ref)
            .get_side_condition(side_condition);
    if amount != 0 {
        push_and_apply(
            state,
            ins,
            Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                side_ref,
                side_condition,
                amount,
            }),
        );
    }
}

#[cfg(feature = "doubles")]
fn doubles_residual_damage(
    state: &mut State,
    side_ref: SideReference,
    amount: i16,
    ins: &mut StateInstructions,
) {
    let active = state.get_side_immutable(&side_ref).get_active_immutable();
    if active.hp > 0 && effective_ability_focused(state, &side_ref) != Abilities::MAGICGUARD {
        push_and_apply(
            state,
            ins,
            Instruction::Damage(DamageInstruction {
                side_ref,
                damage_amount: amount.max(1).min(active.hp),
            }),
        );
    }
}

#[cfg(feature = "doubles")]
fn doubles_residual_heal(
    state: &mut State,
    side_ref: SideReference,
    amount: i16,
    ins: &mut StateInstructions,
) {
    let side = state.get_side_immutable(&side_ref);
    let active = side.get_active_immutable();
    let heal_amount = amount.max(1).min(active.maxhp - active.hp);
    if active.hp > 0
        && heal_amount > 0
        && !side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::HEALBLOCK)
    {
        push_and_apply(
            state,
            ins,
            Instruction::Heal(HealInstruction {
                side_ref,
                heal_amount,
            }),
        );
    }
}

#[cfg(feature = "doubles")]
fn doubles_residual_status(
    state: &mut State,
    side_ref: SideReference,
    status: PokemonStatus,
    ins: &mut StateInstructions,
) {
    if !immune_to_status(state, &MoveTarget::User, &side_ref, &status) {
        let side = state.get_side_immutable(&side_ref);
        push_and_apply(
            state,
            ins,
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref,
                pokemon_index: side.active_index,
                old_status: side.get_active_immutable().status,
                new_status: status,
            }),
        );
    }
}

#[derive(Clone, Copy)]
enum Residual {
    WeatherChip,
    FutureSight,
    Wish,
    GrassyTerrain,
    StatusCure,
    ShedSkin,
    RecoveryItem,
    Sitrus,
    Berry,
    #[cfg(feature = "doubles")]
    AquaRing,
    #[cfg(feature = "doubles")]
    Ingrain,
    LeechSeed,
    Poison,
    Burn,
    #[cfg(feature = "doubles")]
    Nightmare,
    #[cfg(feature = "doubles")]
    Curse,
    Bind,
    Timers,
    #[cfg(feature = "doubles")]
    Octolock,
    Yawn,
    Perish,
    Roost,
    SpeedBoost,
    SlowStart,
    #[cfg(feature = "doubles")]
    Moody,
    #[cfg(feature = "doubles")]
    Harvest,
    BadDreams,
    Orb,
    Form,
    Cleanup,
}

#[cfg(feature = "doubles")]
#[derive(Clone, Copy)]
enum ResidualEvent {
    Field(fn(&mut State, &mut StateInstructions)),
    CopyFoeBoosts,
    Slot(&'static [Residual]),
}

#[cfg(feature = "doubles")]
fn expire_weather(state: &mut State, ins: &mut StateInstructions) {
    decrement_weather(state, ins, RESIDUAL_SIDES);
}

#[cfg(feature = "doubles")]
fn expire_terrain(state: &mut State, ins: &mut StateInstructions) {
    if !ins
        .instruction_list
        .iter()
        .any(|instruction| matches!(instruction, Instruction::ChangeTerrain(_)))
    {
        decrement_terrain(state, ins, RESIDUAL_SIDES);
    }
}

#[inline(always)]
fn expire_side_condition(
    state: &mut State,
    ins: &mut StateInstructions,
    side_condition: PokemonSideCondition,
) {
    for &&side_ref in &RESIDUAL_SIDES {
        if state
            .get_side_immutable(&side_ref)
            .get_side_condition(side_condition)
            > 0
        {
            push_and_apply(
                state,
                ins,
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref,
                    side_condition,
                    amount: -1,
                }),
            );
        }
    }
}

#[cfg(feature = "doubles")]
fn residual_events() -> &'static [ResidualEvent] {
    use PokemonSideCondition as C;
    use Residual::*;
    use ResidualEvent::{Field, Slot};

    const REFLECT: ResidualEvent = Field(|s, i| expire_side_condition(s, i, C::Reflect));
    const LIGHT_SCREEN: ResidualEvent = Field(|s, i| expire_side_condition(s, i, C::LightScreen));
    const SAFEGUARD: ResidualEvent = Field(|s, i| expire_side_condition(s, i, C::Safeguard));
    const MIST: ResidualEvent = Field(|s, i| expire_side_condition(s, i, C::Mist));
    const TAILWIND: ResidualEvent = Field(|s, i| expire_side_condition(s, i, C::Tailwind));
    const LUCKY_CHANT: ResidualEvent = Field(|s, i| expire_side_condition(s, i, C::LuckyChant));
    const AURORA_VEIL: ResidualEvent = Field(|s, i| expire_side_condition(s, i, C::AuroraVeil));
    if cfg!(feature = "gen4") {
        return &[
            REFLECT,
            LIGHT_SCREEN,
            MIST,
            SAFEGUARD,
            TAILWIND,
            LUCKY_CHANT,
            AURORA_VEIL,
            Slot(&[Wish]),
            Field(expire_weather),
            Slot(&[WeatherChip]),
            Slot(&[
                Ingrain,
                AquaRing,
                SpeedBoost,
                StatusCure,
                RecoveryItem,
                LeechSeed,
                Burn,
                Poison,
                Nightmare,
                Curse,
                Bind,
                BadDreams,
                Yawn,
                Orb,
                Berry,
            ]),
            Slot(&[FutureSight]),
            Slot(&[Perish]),
            Field(decrement_trick_room),
            Field(expire_terrain),
            Slot(&[Roost]),
            Slot(&[Cleanup]),
        ];
    }
    &[
        Field(expire_weather),
        Slot(&[WeatherChip]),
        Slot(&[FutureSight]),
        Slot(&[Wish]),
        Slot(&[GrassyTerrain, StatusCure, RecoveryItem]),
        Slot(&[AquaRing]),
        Slot(&[Ingrain]),
        Slot(&[LeechSeed]),
        Slot(&[Poison]),
        Slot(&[Burn]),
        Slot(&[Nightmare]),
        Slot(&[Curse]),
        Slot(&[Bind]),
        Slot(&[Octolock]),
        Slot(&[Yawn]),
        Slot(&[Perish]),
        Slot(&[Roost]),
        REFLECT,
        LIGHT_SCREEN,
        SAFEGUARD,
        MIST,
        TAILWIND,
        LUCKY_CHANT,
        AURORA_VEIL,
        Field(decrement_trick_room),
        Field(expire_terrain),
        Slot(&[BadDreams, Harvest, SlowStart, SpeedBoost, Moody, Orb]),
        ResidualEvent::CopyFoeBoosts,
        Slot(&[Form]),
        Slot(&[Berry]),
        Slot(&[Cleanup]),
    ]
}

#[cfg(feature = "doubles")]
fn residual_pending(state: &mut State, pos: &BattlePosition, event: Residual) -> bool {
    use PokemonVolatileStatus as V;
    use Residual::*;
    let side = state.get_side_immutable(&pos.side);
    let slot = if pos.slot == 1 {
        side.slot_b.as_ref()
    } else {
        None
    };
    let active = &side.pokemon[slot.map_or(side.active_index, |slot| slot.active_index)];
    let volatiles = slot.map_or(&side.volatile_statuses, |slot| &slot.volatile_statuses);
    let has = |v| volatiles.contains(&v);
    if matches!(event, FutureSight) {
        return slot.map_or(side.future_sight.0, |slot| slot.future_sight.0) > 0
            || side.doubles_effects.future_strike_turns[pos.slot] > 0;
    }
    if matches!(event, Wish) {
        return slot.map_or(side.wish.0, |slot| slot.wish.0) > 0;
    }
    if active.hp <= 0 {
        return false;
    }
    let has_ability = |abilities: &[Abilities]| {
        abilities.contains(&active.ability) && abilities.contains(&effective_ability_at(state, pos))
    };
    match event {
        WeatherChip => {
            matches!(state.get_weather(), Weather::SAND | Weather::HAIL)
                || has_ability(&[
                    Abilities::SOLARPOWER,
                    Abilities::DRYSKIN,
                    Abilities::ICEBODY,
                    Abilities::RAINDISH,
                ])
                || (cfg!(feature = "gen4") && has_ability(&[Abilities::HYDRATION]))
        }
        FutureSight | Wish | ShedSkin | Sitrus | Timers => unreachable!(),
        GrassyTerrain => {
            state.terrain_is_active(&Terrain::GRASSYTERRAIN)
                && active.hp < active.maxhp
                && with_focus(state, pos, |state| {
                    doubles_active_is_grounded(state, &pos.side)
                })
        }
        StatusCure => {
            (has_ability(&[Abilities::HEALER])
                && state
                    .active_at(&BattlePosition {
                        slot: 1 - pos.slot,
                        ..*pos
                    })
                    .is_some_and(|p| p.status != PokemonStatus::NONE))
                || (active.status != PokemonStatus::NONE
                    && has_ability(&[Abilities::HYDRATION, Abilities::SHEDSKIN]))
        }
        RecoveryItem => {
            matches!(active.item, Items::LEFTOVERS | Items::BLACKSLUDGE)
                && doubles_item_active(state, *pos)
        }
        AquaRing => has(V::AQUARING),
        Ingrain => has(V::INGRAIN),
        LeechSeed => has(V::LEECHSEED),
        Poison => matches!(active.status, PokemonStatus::POISON | PokemonStatus::TOXIC),
        Burn => active.status == PokemonStatus::BURN,
        Nightmare => has(V::NIGHTMARE) && active.status == PokemonStatus::SLEEP,
        Curse => has(V::CURSE),
        Bind => has(V::PARTIALLYTRAPPED) || has(V::SALTCURE),
        Octolock => has(V::OCTOLOCK) || has(V::SYRUPBOMB),
        Yawn => has(V::YAWN),
        Perish => [V::PERISH1, V::PERISH2, V::PERISH3, V::PERISH4]
            .iter()
            .copied()
            .any(has),
        Roost => has(V::ROOST),
        SpeedBoost => {
            !has(V::NEWLYSWITCHED)
                && slot.map_or(side.speed_boost, |slot| slot.speed_boost) < 6
                && has_ability(&[Abilities::SPEEDBOOST])
        }
        SlowStart => has(V::SLOWSTART),
        Moody => has_ability(&[Abilities::MOODY]),
        Harvest => {
            active.item == Items::NONE
                && has_ability(&[Abilities::HARVEST])
                && harvest_berry(state, pos).is_some()
        }
        BadDreams => has_ability(&[Abilities::BADDREAMS]),
        Orb => {
            matches!(active.item, Items::FLAMEORB | Items::TOXICORB)
                && doubles_item_active(state, *pos)
        }
        Berry => {
            matches!(
                active.item,
                Items::LUMBERRY
                    | Items::SITRUSBERRY
                    | Items::ASPEARBERRY
                    | Items::CHERIBERRY
                    | Items::CHESTOBERRY
                    | Items::PECHABERRY
                    | Items::RAWSTBERRY
            ) && doubles_item_active(state, *pos)
        }
        Form => has_ability(&[
            Abilities::HUNGERSWITCH,
            Abilities::SHIELDSDOWN,
            Abilities::SCHOOLING,
        ]),
        Cleanup => {
            let durations = slot.map_or(&side.volatile_status_durations, |slot| {
                &slot.volatile_status_durations
            });
            slot.map_or(side.side_conditions.protect, |slot| slot.protect) > 0
                || durations.timed[..TRAP_SOURCE] != [0; TRAP_SOURCE]
                || [
                    V::LOCKEDMOVE,
                    V::FLINCH,
                    V::HELPINGHAND,
                    V::PROTECT,
                    V::OBSTRUCT,
                    V::BANEFULBUNKER,
                    V::BURNINGBULWARK,
                    V::SPIKYSHIELD,
                    V::SILKTRAP,
                    V::ENDURE,
                ]
                .iter()
                .copied()
                .any(has)
        }
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn add_doubles_end_of_turn_instructions(state: &mut State) -> Vec<StateInstructions> {
    let original_hp = doubles_hp(state);
    let mut speeds = Vec::with_capacity(4);
    for &&side in &RESIDUAL_SIDES {
        for slot in 0..2 {
            if state.get_side_immutable(&side).slot_present(slot) {
                let pos = BattlePosition { side, slot };
                speeds.push((pos, doubles_action_speed(state, &pos)));
            }
        }
    }
    speeds.sort_by_key(|(_, speed)| std::cmp::Reverse(*speed));
    let mut branches = vec![StateInstructions::default()];
    let mut next = Vec::new();
    let mut boost_copies_resolved = false;
    for &event in residual_events() {
        for mut branch in branches.drain(..) {
            state.apply_instructions(&branch.instruction_list);
            if state.battle_has_ended() {
                state.reverse_instructions(&branch.instruction_list);
                next.push(branch);
                continue;
            }
            match event {
                ResidualEvent::CopyFoeBoosts => {
                    state.reverse_instructions(&branch.instruction_list);
                    resolve_foe_boosts(state, &mut branch, 0);
                    next.push(branch);
                }
                ResidualEvent::Field(step) => {
                    step(state, &mut branch);
                    state.reverse_instructions(&branch.instruction_list);
                    next.push(branch);
                }
                ResidualEvent::Slot(steps) => {
                    let mut pending = [(
                        BattlePosition {
                            side: SideReference::SideOne,
                            slot: 0,
                        },
                        0,
                    ); 4];
                    let mut count = 0;
                    for entry in speeds.iter().copied().filter(|(pos, _)| {
                        steps.iter().any(|&step| residual_pending(state, pos, step))
                    }) {
                        pending[count] = entry;
                        count += 1;
                    }
                    state.reverse_instructions(&branch.instruction_list);
                    let pending = &pending[..count];
                    if pending.is_empty() {
                        next.push(branch);
                        continue;
                    }
                    let order = pending.iter().map(|(pos, _)| *pos);
                    if !pending.windows(2).any(|pair| pair[0].1 == pair[1].1) {
                        next.extend(run_residual_order(state, branch, order, steps));
                        continue;
                    }
                    let canonical = run_residual_order(state, branch.clone(), order, steps);
                    if !residual_order_observable(state, &branch, pending, steps, &canonical) {
                        next.extend(canonical);
                        continue;
                    }
                    let orders = speed_orders(pending);
                    branch.percentage /= orders.len() as f32;
                    for order in orders {
                        next.extend(run_residual_order(state, branch.clone(), order, steps));
                    }
                }
            }
        }
        boost_copies_resolved |= matches!(event, ResidualEvent::CopyFoeBoosts);
        combine_duplicate_instructions(&mut next);
        std::mem::swap(&mut branches, &mut next);
    }
    let mut finished = Vec::with_capacity(branches.len());
    for mut branch in branches {
        if !boost_copies_resolved {
            resolve_foe_boosts(state, &mut branch, 0);
        }
        state.apply_instructions(&branch.instruction_list);
        doubles_emergency_exit(state, &original_hp, false, &mut branch);
        finished.extend(eject_pack_branches(
            state,
            &branch,
            0,
            None,
            None,
            mark_post_turn_switch,
        ));
        state.reverse_instructions(&branch.instruction_list);
    }
    finished
}

#[cfg(feature = "doubles")]
fn run_residual_order(
    state: &mut State,
    base: StateInstructions,
    order: impl IntoIterator<Item = BattlePosition>,
    steps: &[Residual],
) -> Vec<StateInstructions> {
    let mut outcomes = vec![base];
    let mut next = Vec::new();
    for pos in order {
        for &step in steps {
            for branch in outcomes.drain(..) {
                run_residual_slot(state, branch, &pos, step, &mut next);
            }
            std::mem::swap(&mut outcomes, &mut next);
        }
    }
    outcomes
}

#[cfg(feature = "doubles")]
fn residual_order_observable(
    state: &mut State,
    base: &StateInstructions,
    pending: &[(BattlePosition, i16)],
    steps: &[Residual],
    canonical: &[StateInstructions],
) -> bool {
    state.apply_instructions(&base.instruction_list);
    let alive = state.live_active_positions().len();
    let interacting = pending.iter().any(|(pos, _)| {
        steps.iter().any(|&step| match step {
            Residual::LeechSeed => residual_pending(state, pos, step),
            Residual::StatusCure => {
                effective_ability_at(state, pos) == Abilities::HEALER
                    && residual_pending(state, pos, step)
            }
            _ => false,
        })
    });
    state.reverse_instructions(&base.instruction_list);
    interacting
        || canonical.iter().any(|outcome| {
            state.apply_instructions(&outcome.instruction_list);
            let fainted = state.live_active_positions().len() < alive;
            state.reverse_instructions(&outcome.instruction_list);
            fainted
        })
}

#[cfg(feature = "doubles")]
pub(crate) fn mark_post_turn_switch(state: &mut State, ins: &mut StateInstructions) {
    let pending = [&state.side_one, &state.side_two].iter().any(|side| {
        side.force_switch || side.slot_b.as_ref().is_some_and(|slot| slot.force_switch)
    });
    if pending {
        set_doubles_condition(
            state,
            SideReference::SideOne,
            PokemonSideCondition::ResidualSwitch,
            1,
            ins,
        );
    }
}

#[cfg(feature = "doubles")]
fn run_residual_slot(
    state: &mut State,
    mut base: StateInstructions,
    pos: &BattlePosition,
    event: Residual,
    out: &mut Vec<StateInstructions>,
) {
    state.apply_instructions(&base.instruction_list);
    if (!matches!(event, Residual::WeatherChip | Residual::Perish) && state.battle_has_ended())
        || !residual_pending(state, pos, event)
    {
        state.reverse_instructions(&base.instruction_list);
        out.push(base);
        return;
    }
    if matches!(event, Residual::Harvest) {
        out.extend(doubles_harvest(state, &base, pos));
        state.reverse_instructions(&base.instruction_list);
        return;
    }
    if matches!(event, Residual::Moody) {
        out.extend(doubles_moody(state, &base, pos));
        state.reverse_instructions(&base.instruction_list);
        return;
    }
    if matches!(event, Residual::StatusCure)
        && effective_ability_at(state, pos) == Abilities::HEALER
    {
        let mut outcomes = with_focus(state, pos, |state| {
            ability_end_of_turn_branches(state, &pos.side, &base)
        });
        let start = base.instruction_list.len();
        for outcome in &mut outcomes {
            let mut suffix = StateInstructions {
                instruction_list: outcome.instruction_list.split_off(start),
                ..Default::default()
            };
            wrap_actor(*pos, &mut suffix);
            outcome.instruction_list.extend(suffix.instruction_list);
        }
        state.reverse_instructions(&base.instruction_list);
        out.extend(outcomes);
        return;
    }
    if matches!(event, Residual::StatusCure)
        && effective_ability_at(state, pos) == Abilities::SHEDSKIN
    {
        let mut uncured = base.clone();
        uncured.update_percentage(2.0 / 3.0);
        base.update_percentage(1.0 / 3.0);
        focused(state, &mut base, pos, |state, ins| {
            ability_end_of_turn(state, &pos.side, ins)
        });
        state.reverse_instructions(&base.instruction_list);
        out.extend([base, uncured]);
        return;
    }

    let residual_start = base.instruction_list.len();
    let before = doubles_hp(state);
    match event {
        Residual::FutureSight => doubles_future_sight(state, pos, &mut base),
        Residual::LeechSeed => doubles_leech_seed(state, pos, &mut base),
        _ => focused(state, &mut base, pos, |state, ins| {
            residual_on_focused_slot(state, pos.side, event, ins)
        }),
    }
    if matches!(event, Residual::Berry) {
        let start = base.instruction_list.len();
        if let Some(berry) = base.instruction_list[residual_start..start]
            .iter()
            .find_map(|instruction| match instruction {
                Instruction::ChangeItem(change) if change.new_item == Items::NONE => {
                    harvest_berry_code(change.current_item)
                }
                _ => None,
            })
        {
            let index = state
                .get_side_immutable(&pos.side)
                .active_index_of(pos.slot)
                .unwrap();
            set_doubles_condition(
                state,
                pos.side,
                PokemonSideCondition::HarvestBerry(index),
                berry,
                &mut base,
            );
        }
    }
    for (index, hp) in IntoIterator::into_iter(before).enumerate() {
        let side = if index < 2 {
            SideReference::SideOne
        } else {
            SideReference::SideTwo
        };
        let target = BattlePosition {
            side,
            slot: index % 2,
        };
        if hp > 0 && state.active_at(&target).is_none() {
            doubles_on_faint(state, &target, &mut base, None);
        }
    }
    state.reverse_instructions(&base.instruction_list);
    if let Some(retried) = retry_trace_after_activation(state, &mut base, residual_start) {
        out.extend(retried);
    } else {
        out.push(base);
    }
}

#[cfg(feature = "doubles")]
pub(crate) const HARVEST_BERRIES: &[Items] = &[
    Items::ASPEARBERRY,
    Items::BABIRIBERRY,
    Items::CHARTIBERRY,
    Items::CHERIBERRY,
    Items::CHESTOBERRY,
    Items::CHILANBERRY,
    Items::CHOPLEBERRY,
    Items::COBABERRY,
    Items::COLBURBERRY,
    Items::CUSTAPBERRY,
    Items::HABANBERRY,
    Items::KASIBBERRY,
    Items::KEBIABERRY,
    Items::LIECHIBERRY,
    Items::LUMBERRY,
    Items::OCCABERRY,
    Items::PASSHOBERRY,
    Items::PAYAPABERRY,
    Items::PECHABERRY,
    Items::PETAYABERRY,
    Items::RAWSTBERRY,
    Items::RINDOBERRY,
    Items::ROSELIBERRY,
    Items::SALACBERRY,
    Items::SHUCABERRY,
    Items::SITRUSBERRY,
    Items::TANGABERRY,
    Items::WACANBERRY,
    Items::YACHEBERRY,
];

#[cfg(feature = "doubles")]
fn harvest_berry_code(item: Items) -> Option<i8> {
    HARVEST_BERRIES
        .iter()
        .position(|&berry| berry == item)
        .map(|index| index as i8 + 1)
}

#[cfg(feature = "doubles")]
fn harvest_berry(state: &State, pos: &BattlePosition) -> Option<(PokemonIndex, Items)> {
    let side = state.get_side_immutable(&pos.side);
    let occupant = side.active_index_of(pos.slot)?;
    let berry = side.get_side_condition(PokemonSideCondition::HarvestBerry(occupant));
    HARVEST_BERRIES
        .get(berry.wrapping_sub(1) as usize)
        .copied()
        .map(|item| (occupant, item))
}

#[cfg(feature = "doubles")]
fn doubles_harvest(
    state: &mut State,
    base: &StateInstructions,
    pos: &BattlePosition,
) -> Vec<StateInstructions> {
    let Some((index, item)) = harvest_berry(state, pos) else {
        return vec![base.clone()];
    };
    let mut recovered = base.clone();
    let start = recovered.instruction_list.len();
    let condition = PokemonSideCondition::HarvestBerry(index);
    set_doubles_condition(state, pos.side, condition, 0, &mut recovered);
    focused(state, &mut recovered, pos, |state, ins| {
        push_and_apply(
            state,
            ins,
            Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: pos.side,
                current_item: Items::NONE,
                new_item: item,
            }),
        );
    });
    let sun = matches!(state.get_weather(), Weather::SUN | Weather::HARSHSUN);
    for instruction in recovered.instruction_list[start..].iter().rev() {
        state.reverse_one_instruction(instruction);
    }
    if sun {
        vec![recovered]
    } else {
        let mut missed = base.clone();
        missed.update_percentage(0.5);
        recovered.update_percentage(0.5);
        vec![recovered, missed]
    }
}

#[cfg(feature = "doubles")]
fn doubles_moody(
    state: &mut State,
    base: &StateInstructions,
    pos: &BattlePosition,
) -> Vec<StateInstructions> {
    use PokemonBoostableStat as S;
    let stats: &[S] = if cfg!(any(feature = "gen5", feature = "gen6", feature = "gen7")) {
        &[
            S::Attack,
            S::Defense,
            S::SpecialAttack,
            S::SpecialDefense,
            S::Speed,
            S::Accuracy,
            S::Evasion,
        ]
    } else {
        &[
            S::Attack,
            S::Defense,
            S::SpecialAttack,
            S::SpecialDefense,
            S::Speed,
        ]
    };
    let (raises, drops) = with_focus(state, pos, |state| {
        let side = state.get_side_immutable(&pos.side);
        let raises: Vec<_> = stats
            .iter()
            .copied()
            .filter(|stat| side.get_boost_from_boost_enum(stat) < 6)
            .map(Some)
            .collect();
        let drops: Vec<_> = stats
            .iter()
            .copied()
            .filter(|stat| side.get_boost_from_boost_enum(stat) > -6)
            .map(Some)
            .collect();
        (raises, drops)
    });
    let raises = if raises.is_empty() {
        vec![None]
    } else {
        raises
    };
    let mut outcomes = Vec::new();
    for raise in &raises {
        let drops = drops
            .iter()
            .copied()
            .filter(|drop| drop != raise)
            .collect::<Vec<_>>();
        let drops = if drops.is_empty() { vec![None] } else { drops };
        let weight = base.percentage / (raises.len() * drops.len()) as f32;
        for drop in drops {
            let start = base.instruction_list.len();
            let mut outcome = StateInstructions {
                percentage: weight,
                ..base.clone()
            };
            focused(state, &mut outcome, pos, |state, ins| {
                for (stat, amount) in [(*raise, 2), (drop, -1)] {
                    if let Some(stat) = stat {
                        apply_boost_focused(state, &stat, &amount, &pos.side, &pos.side, ins);
                    }
                }
            });
            for instruction in outcome.instruction_list[start..].iter().rev() {
                state.reverse_one_instruction(instruction);
            }
            outcomes.push(outcome);
        }
    }
    outcomes
}

#[cfg(feature = "doubles")]
fn residual_on_focused_slot(
    state: &mut State,
    side_ref: SideReference,
    event: Residual,
    ins: &mut StateInstructions,
) {
    use PokemonVolatileStatus as V;
    use Residual::*;
    if matches!(event, Bind) {
        tick_timed_volatile(
            state.get_side(&side_ref),
            side_ref,
            V::PARTIALLYTRAPPED,
            ins,
        );
        let source = state
            .get_side_immutable(&side_ref)
            .volatile_status_durations
            .timed[TRAP_SOURCE];
        if source != 0
            && active_trap_source(state, source).is_none_or(|position| {
                slot_volatiles(state.get_side_immutable(&position.side), position.slot)
                    .is_some_and(|volatiles| volatiles.contains(&V::NEWLYSWITCHED))
            })
        {
            let side = state.get_side(&side_ref);
            if side.volatile_statuses.contains(&V::PARTIALLYTRAPPED) {
                free_partially_trapped(side, side_ref, ins);
            }
            set_doubles_condition(state, side_ref, PokemonSideCondition::TrapSource, 0, ins);
        }
    }
    let side = state.get_side_immutable(&side_ref);
    let active = side.get_active_immutable();
    let maxhp = active.maxhp;
    let ability = effective_ability_focused(state, &side_ref);
    match event {
        WeatherChip => {
            use Abilities as A;
            let weather = state.get_weather();
            let weather_guard = ability == A::OVERCOAT
                || safety_goggles_applies(
                    state,
                    &BattlePosition {
                        side: side_ref,
                        slot: 0,
                    },
                );
            match weather {
                Weather::HAIL
                    if !weather_guard
                        && !active.has_type(&PokemonType::ICE)
                        && ability != A::ICEBODY =>
                {
                    doubles_residual_damage(state, side_ref, maxhp / 16, ins);
                }
                Weather::SAND
                    if !weather_guard
                        && ![PokemonType::GROUND, PokemonType::STEEL, PokemonType::ROCK]
                            .iter()
                            .any(|t| active.has_type(t))
                        && !matches!(ability, A::SANDRUSH | A::SANDVEIL | A::SANDFORCE) =>
                {
                    doubles_residual_damage(state, side_ref, maxhp / 16, ins);
                }
                Weather::SUN | Weather::HARSHSUN
                    if matches!(ability, A::SOLARPOWER | A::DRYSKIN) =>
                {
                    doubles_residual_damage(state, side_ref, maxhp / 8, ins);
                }
                Weather::RAIN | Weather::HEAVYRAIN if ability == A::DRYSKIN => {
                    doubles_residual_heal(state, side_ref, maxhp / 8, ins);
                }
                Weather::RAIN | Weather::HEAVYRAIN
                    if cfg!(feature = "gen4") && ability == A::HYDRATION =>
                {
                    ability_end_of_turn(state, &side_ref, ins);
                }
                Weather::RAIN | Weather::HEAVYRAIN if ability == A::RAINDISH => {
                    doubles_residual_heal(state, side_ref, maxhp / 16, ins);
                }
                Weather::HAIL | Weather::SNOW if ability == A::ICEBODY => {
                    doubles_residual_heal(state, side_ref, maxhp / 16, ins);
                }
                _ => {}
            }
        }
        Wish => residual_wish(state.get_side(&side_ref), &side_ref, ins),
        GrassyTerrain | AquaRing | Ingrain => {
            doubles_residual_heal(state, side_ref, maxhp / 16, ins);
        }
        StatusCure | Form => ability_end_of_turn(state, &side_ref, ins),
        RecoveryItem
            if active.item == Items::BLACKSLUDGE && !active.has_type(&PokemonType::POISON) =>
        {
            doubles_residual_damage(state, side_ref, maxhp / 8, ins);
        }
        RecoveryItem => doubles_residual_heal(state, side_ref, maxhp / 16, ins),
        Orb => {
            let status = if active.item == Items::FLAMEORB {
                PokemonStatus::BURN
            } else {
                PokemonStatus::TOXIC
            };
            doubles_residual_status(state, side_ref, status, ins);
        }
        Berry => {
            if !foe_has_unnerve(state, &side_ref) {
                item_end_of_turn(state, &side_ref, ins);
            }
        }
        Poison => {
            let toxic = active.status == PokemonStatus::TOXIC;
            let count = side.side_conditions.toxic_count;
            if toxic && count < 15 {
                push_and_apply(
                    state,
                    ins,
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref,
                        side_condition: PokemonSideCondition::ToxicCount,
                        amount: 1,
                    }),
                );
            }
            if ability == Abilities::POISONHEAL {
                doubles_residual_heal(state, side_ref, maxhp / 8, ins);
            } else {
                let damage = if toxic {
                    (i32::from(maxhp) * i32::from((count + 1).min(15)) / 16) as i16
                } else {
                    maxhp / 8
                };
                doubles_residual_damage(state, side_ref, damage, ins);
            }
        }
        Burn => {
            let factor = BURN_RESIDUAL_DAMAGE_PCT
                * if ability == Abilities::HEATPROOF {
                    0.5
                } else {
                    1.0
                };
            doubles_residual_damage(state, side_ref, (f32::from(maxhp) * factor) as i16, ins);
        }
        Nightmare | Curse => doubles_residual_damage(state, side_ref, maxhp / 4, ins),
        Bind => {
            let trapped = side.volatile_statuses.contains(&V::PARTIALLYTRAPPED);
            let salt_cured = side.volatile_statuses.contains(&V::SALTCURE);
            let salt_divisor = SALT_CURE_DAMAGE_DIVISOR
                / if active.has_type(&PokemonType::WATER) || active.has_type(&PokemonType::STEEL) {
                    2.0
                } else {
                    1.0
                };
            if trapped {
                doubles_residual_damage(
                    state,
                    side_ref,
                    (f32::from(maxhp) * PARTIALLY_TRAPPED_DAMAGE_PCT) as i16,
                    ins,
                );
            }
            if salt_cured {
                doubles_residual_damage(
                    state,
                    side_ref,
                    (f32::from(maxhp) / salt_divisor) as i16,
                    ins,
                );
            }
        }
        Octolock => {
            if side.volatile_statuses.contains(&V::OCTOLOCK) {
                for stat in [
                    PokemonBoostableStat::Defense,
                    PokemonBoostableStat::SpecialDefense,
                ] {
                    apply_boost_focused(
                        state,
                        &stat,
                        &-1,
                        &side_ref.get_other_side(),
                        &side_ref,
                        ins,
                    );
                }
            }
            if state
                .get_side_immutable(&side_ref)
                .volatile_statuses
                .contains(&V::SYRUPBOMB)
            {
                apply_boost_focused(
                    state,
                    &PokemonBoostableStat::Speed,
                    &-1,
                    &side_ref.get_other_side(),
                    &side_ref,
                    ins,
                );
                let remaining = state
                    .get_side_immutable(&side_ref)
                    .damage_dealt
                    .occupant_effects
                    .syrup_bomb_turns;
                if remaining > 1 {
                    set_doubles_condition(
                        state,
                        side_ref,
                        PokemonSideCondition::SyrupBombTurns,
                        remaining - 1,
                        ins,
                    );
                } else {
                    remove_syrup_bomb(state, side_ref, ins);
                }
            }
        }
        Yawn => {
            let allow_sleep =
                !immune_to_status(state, &MoveTarget::User, &side_ref, &PokemonStatus::SLEEP);
            let start = ins.instruction_list.len();
            residual_yawn(state, &side_ref, ins);
            if !allow_sleep
                && matches!(
                    ins.instruction_list.get(start + 2),
                    Some(Instruction::ChangeStatus(_))
                )
            {
                state.reverse_one_instruction(&ins.instruction_list.pop().unwrap());
            }
        }
        Perish => residual_perish(state.get_side(&side_ref), &side_ref, ins),
        Roost => remove_residual_volatile(state, side_ref, V::ROOST, ins),
        SpeedBoost => ability_end_of_turn(state, &side_ref, ins),
        SlowStart => residual_slow_start(state.get_side(&side_ref), &side_ref, ins),
        BadDreams => ability_end_of_turn(state, &side_ref, ins),
        Cleanup => {
            tick_timed_volatiles(state.get_side(&side_ref), side_ref, ins);
            residual_locked_move(state, side_ref, ins);
            remove_residual_volatile(state, side_ref, V::FLINCH, ins);
            remove_residual_volatile(state, side_ref, V::HELPINGHAND, ins);
            residual_protect(state.get_side(&side_ref), &side_ref, ins);
        }
        FutureSight | LeechSeed | Moody | Harvest | ShedSkin | Sitrus | Timers => {
            unreachable!()
        }
    }
}

#[cfg(feature = "doubles")]
fn remove_syrup_bomb(state: &mut State, side_ref: SideReference, ins: &mut StateInstructions) {
    remove_residual_volatile(state, side_ref, PokemonVolatileStatus::SYRUPBOMB, ins);
    for condition in [
        PokemonSideCondition::SyrupBombSource,
        PokemonSideCondition::SyrupBombTurns,
    ] {
        set_doubles_condition(state, side_ref, condition, 0, ins);
    }
}

pub(crate) fn remove_residual_volatile(
    state: &mut State,
    side_ref: SideReference,
    volatile_status: PokemonVolatileStatus,
    ins: &mut StateInstructions,
) {
    if state
        .get_side_immutable(&side_ref)
        .volatile_statuses
        .contains(&volatile_status)
    {
        push_and_apply(
            state,
            ins,
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref,
                volatile_status,
            }),
        );
    }
}

#[cfg(feature = "doubles")]
fn doubles_future_sight(state: &mut State, pos: &BattlePosition, ins: &mut StateInstructions) {
    let effects = &state.get_side_immutable(&pos.side).doubles_effects;
    let (turns, source) = (
        effects.future_strike_turns[pos.slot],
        effects.future_strike_source[pos.slot],
    );
    if turns > 0 {
        focused(state, ins, pos, |state, ins| {
            if turns == 1 && (1..=24).contains(&source) {
                let doom_desire = source > 12;
                let source = if doom_desire { source - 12 } else { source };
                let source_side = if source <= 6 {
                    SideReference::SideOne
                } else {
                    SideReference::SideTwo
                };
                let source_index = crate::state::pokemon_index_iter()
                    .nth((source as usize - 1) % 6)
                    .unwrap();
                let strike = FutureStrike {
                    move_id: if doom_desire {
                        Choices::DOOMDESIRE
                    } else {
                        Choices::FUTURESIGHT
                    },
                    side_ref: source_side,
                    pokemon_index: source_index,
                };
                land_future_strike(state, pos.side, &strike, ins);
                set_doubles_condition(
                    state,
                    pos.side,
                    PokemonSideCondition::FutureStrikeSource(pos.slot as u8),
                    0,
                    ins,
                );
            }
            set_doubles_condition(
                state,
                pos.side,
                PokemonSideCondition::FutureStrikeTurns(pos.slot as u8),
                turns - 1,
                ins,
            );
        });
        return;
    }
    let target = BattlePosition {
        side: pos.side.get_other_side(),
        slot: if state
            .get_side_immutable(&pos.side.get_other_side())
            .slot_present(pos.slot)
        {
            pos.slot
        } else {
            0
        },
    };
    focused(state, ins, pos, |state, ins| {
        focused(state, ins, &target, |state, ins| {
            let source = state.get_side_immutable(&pos.side);
            if source.future_sight.0 == 1 {
                let strike = FutureStrike::scheduled_by(source, pos.side);
                land_future_strike(state, target.side, &strike, ins);
            }
            push_and_apply(
                state,
                ins,
                Instruction::DecrementFutureSight(DecrementFutureSightInstruction {
                    side_ref: pos.side,
                }),
            );
        });
    });
}

#[cfg(feature = "doubles")]
fn doubles_leech_seed(state: &mut State, pos: &BattlePosition, ins: &mut StateInstructions) {
    let source = with_focus(state, pos, |state| {
        let source = state
            .get_side_immutable(&pos.side)
            .damage_dealt
            .occupant_effects
            .leech_seed_source;
        match source {
            1..=4 => BattlePosition {
                side: if source <= 2 {
                    SideReference::SideOne
                } else {
                    SideReference::SideTwo
                },
                slot: (source as usize - 1) % 2,
            },
            _ => BattlePosition {
                side: pos.side.get_other_side(),
                slot: 0,
            },
        }
    });
    if state.active_at(&source).is_none()
        || effective_ability_at(state, pos) == Abilities::MAGICGUARD
    {
        return;
    }
    let target = state.active_at(pos).unwrap();
    let damage = (target.maxhp / 8).max(1).min(target.hp);
    let ooze = effective_ability_at(state, pos) == Abilities::LIQUIDOOZE;
    focused(state, ins, pos, |state, ins| {
        doubles_residual_damage(state, pos.side, damage, ins)
    });
    focused(state, ins, &source, |state, ins| {
        if ooze {
            doubles_residual_damage(state, source.side, damage, ins);
        } else {
            doubles_residual_heal(state, source.side, damage, ins);
        }
    });
}

fn apply_hit_effects(
    state: &mut State,
    attacking_side: &SideReference,
    choice: &Choice,
    instructions: &mut StateInstructions,
    hit_sub: bool,
) {
    if let Some(side_condition) = &choice.side_condition {
        generate_instructions_from_side_conditions(
            state,
            side_condition,
            attacking_side,
            instructions,
        );
    }
    if matches!(choice.move_id, Choices::DEFOG | Choices::MINIMIZE) {
        if let Some(boost) = &choice.boost {
            apply_move_boosts(state, choice, boost, attacking_side, instructions);
        }
    }
    choice_hazard_clear(state, choice, attacking_side, instructions);
    if let Some(volatile_status) = choice
        .volatile_status
        .as_ref()
        .filter(|effect| !(hit_sub && effect.target == MoveTarget::Opponent))
    {
        get_instructions_from_volatile_statuses(
            state,
            choice,
            volatile_status,
            attacking_side,
            instructions,
        );
    }
    if let Some(status) = &choice.status {
        get_instructions_from_status_effects(state, status, attacking_side, instructions, hit_sub);
    }
    if let Some(heal) = &choice.heal {
        get_instructions_from_heal(state, heal, attacking_side, instructions);
    }
}

fn run_move<const STRUGGLE: bool>(
    state: &mut State,
    attacking_side: SideReference,
    mut instructions: StateInstructions,
    hit_count: i8,
    does_damage: bool,
    damage_amount: i16,
    choice: &mut Choice,
    defender_choice: &Choice,
    final_instructions: &mut Vec<StateInstructions>,
) {
    let mut hit_sub = false;
    let target = attacking_side.get_other_side();
    let mut gen4_sash = Gen4FocusSash::new(state, target);
    for _ in 0..hit_count {
        if does_damage {
            hit_sub = generate_instructions_from_damage(
                state,
                choice,
                damage_amount,
                &attacking_side,
                &mut instructions,
                false,
                &mut gen4_sash,
            )
            .hit_sub;
        }
        apply_hit_effects(state, &attacking_side, choice, &mut instructions, hit_sub);
    }

    let before_boosts = instructions.instruction_list.len();
    if let Some(boost) = choice
        .boost
        .as_ref()
        .filter(|_| !matches!(choice.move_id, Choices::DEFOG | Choices::MINIMIZE))
    {
        if choice.has_bounced {
            apply_move_boosts(state, choice, boost, &attacking_side, &mut instructions);
        } else {
            get_instructions_from_boosts(state, boost, &attacking_side, &mut instructions);
        }
    }
    let pivot_succeeds = reflected_pivot_succeeds(
        state,
        choice,
        attacking_side,
        instructions.instruction_list.len() > before_boosts,
    );
    gen4_sash.finish(state, target, &mut instructions);

    #[cfg(feature = "doubles")]
    if STRUGGLE && does_damage {
        let user = state
            .get_side_immutable(&attacking_side)
            .get_active_immutable();
        let rounded = !cfg!(feature = "gen4") && user.maxhp % 4 >= 2;
        let recoil = (user.maxhp / 4 + i16::from(rounded)).max(1).min(user.hp);
        if recoil > 0 {
            push_and_apply(
                state,
                &mut instructions,
                Instruction::Damage(DamageInstruction {
                    side_ref: attacking_side,
                    damage_amount: recoil,
                }),
            );
        }
    }

    if choice.flags.drag
        && ability_unless_singles_suppressed(state, &attacking_side.get_other_side())
            != Abilities::GUARDDOG
    {
        get_instructions_from_drag(
            state,
            target,
            instructions,
            final_instructions,
            #[cfg(feature = "doubles")]
            None,
        );
        return;
    }

    let start_len = final_instructions.len();
    if state
        .get_side_immutable(&attacking_side.get_other_side())
        .get_active_immutable()
        .item
        == Items::COVERTCLOAK
    {
        state.reverse_instructions(&instructions.instruction_list);
        final_instructions.push(instructions);
    } else if let Some(secondaries_vec) = &choice.secondaries {
        state.reverse_instructions(&instructions.instruction_list);
        let instructions_vec_after_secondaries = get_instructions_from_secondaries(
            state,
            &choice,
            secondaries_vec,
            &attacking_side,
            instructions,
            hit_sub,
        );
        final_instructions.extend(instructions_vec_after_secondaries);
    } else {
        state.reverse_instructions(&instructions.instruction_list);
        final_instructions.push(instructions);
    }

    if choice.move_id.is_rampage() {
        for branch in &mut final_instructions[start_len..] {
            state.apply_instructions(&branch.instruction_list);
            finish_rampage_after_move(state, attacking_side, branch);
            state.reverse_instructions(&branch.instruction_list);
        }
    }

    if choice.flags.pivot && pivot_succeeds {
        for branch in final_instructions[start_len..].iter_mut() {
            state.apply_instructions(&branch.instruction_list);
            if state
                .get_side_immutable(&attacking_side)
                .get_active_immutable()
                .hp
                > 0
            {
                apply_pivot_instructions(
                    state,
                    attacking_side,
                    choice,
                    defender_choice,
                    branch,
                    !choice.has_bounced,
                );
                if cfg!(feature = "gen4") && state.get_side_immutable(&attacking_side).force_switch
                {
                    mark_arriving_truant(state, attacking_side.get_other_side(), branch);
                }
            }
            state.reverse_instructions(&branch.instruction_list);
        }
    }
}

fn apply_pivot_instructions(
    state: &mut State,
    attacking_side: SideReference,
    choice: &Choice,
    defender_choice: &Choice,
    instructions: &mut StateInstructions,
    save_opponent: bool,
) {
    match attacking_side {
        SideReference::SideOne => {
            if state.side_one.has_alive_reserve() {
                if choice.move_id == Choices::BATONPASS {
                    state.side_one.baton_passing = !state.side_one.baton_passing;
                    instructions
                        .instruction_list
                        .push(Instruction::ToggleBatonPassing(
                            ToggleBatonPassingInstruction {
                                side_ref: SideReference::SideOne,
                            },
                        ));
                } else if choice.move_id == Choices::SHEDTAIL {
                    state.side_one.shed_tailing = !state.side_one.shed_tailing;
                    instructions
                        .instruction_list
                        .push(Instruction::ToggleShedTailing(
                            ToggleShedTailingInstruction {
                                side_ref: SideReference::SideOne,
                            },
                        ));
                }
                state.side_one.force_switch = !state.side_one.force_switch;
                instructions
                    .instruction_list
                    .push(Instruction::ToggleSideOneForceSwitch);

                if !save_opponent {
                    return;
                }
                if choice.first_move {
                    instructions.instruction_list.push(
                        Instruction::SetSideTwoMoveSecondSwitchOutMove(
                            SetSecondMoveSwitchOutMoveInstruction {
                                new_choice: defender_choice.move_id,
                                previous_choice: state.side_two.switch_out_move_second_saved_move,
                            },
                        ),
                    );
                    state.side_two.switch_out_move_second_saved_move = defender_choice.move_id;
                } else {
                    instructions.instruction_list.push(
                        Instruction::SetSideTwoMoveSecondSwitchOutMove(
                            SetSecondMoveSwitchOutMoveInstruction {
                                new_choice: Choices::NONE,
                                previous_choice: state.side_two.switch_out_move_second_saved_move,
                            },
                        ),
                    );
                    state.side_two.switch_out_move_second_saved_move = defender_choice.move_id;
                }
            }
        }
        SideReference::SideTwo => {
            if state.side_two.has_alive_reserve() {
                if choice.move_id == Choices::BATONPASS {
                    state.side_two.baton_passing = !state.side_two.baton_passing;
                    instructions
                        .instruction_list
                        .push(Instruction::ToggleBatonPassing(
                            ToggleBatonPassingInstruction {
                                side_ref: SideReference::SideTwo,
                            },
                        ));
                } else if choice.move_id == Choices::SHEDTAIL {
                    state.side_two.shed_tailing = !state.side_two.shed_tailing;
                    instructions
                        .instruction_list
                        .push(Instruction::ToggleShedTailing(
                            ToggleShedTailingInstruction {
                                side_ref: SideReference::SideTwo,
                            },
                        ));
                }
                state.side_two.force_switch = !state.side_two.force_switch;
                instructions
                    .instruction_list
                    .push(Instruction::ToggleSideTwoForceSwitch);

                if !save_opponent {
                    return;
                }
                if choice.first_move {
                    instructions.instruction_list.push(
                        Instruction::SetSideOneMoveSecondSwitchOutMove(
                            SetSecondMoveSwitchOutMoveInstruction {
                                new_choice: defender_choice.move_id,
                                previous_choice: state.side_one.switch_out_move_second_saved_move,
                            },
                        ),
                    );
                    state.side_one.switch_out_move_second_saved_move = defender_choice.move_id;
                } else {
                    instructions.instruction_list.push(
                        Instruction::SetSideOneMoveSecondSwitchOutMove(
                            SetSecondMoveSwitchOutMoveInstruction {
                                new_choice: Choices::NONE,
                                previous_choice: state.side_one.switch_out_move_second_saved_move,
                            },
                        ),
                    );
                    state.side_one.switch_out_move_second_saved_move = defender_choice.move_id;
                }
            }
        }
    }
}

pub(crate) fn after_move_finish(
    state: &mut State,
    final_instructions: &mut Vec<StateInstructions>,
) {
    for state_instructions in final_instructions.iter_mut() {
        state.apply_instructions(&state_instructions.instruction_list);

        end_fainted_strong_weather(state, state_instructions);
        for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
            white_herb_after_move(state, side_ref, state_instructions);
        }
        state.reverse_instructions(&state_instructions.instruction_list);
    }
}

pub(crate) fn white_herb_after_move(
    state: &mut State,
    side_ref: SideReference,
    state_instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    let (doubles, start) = (
        is_doubles_state(state),
        state_instructions.instruction_list.len(),
    );
    let side = state.get_side(&side_ref);
    if side.get_active_immutable().item == Items::WHITEHERB
        && side.reset_negative_boosts(side_ref, state_instructions)
    {
        #[cfg(feature = "doubles")]
        if doubles {
            state_instructions.mark_set_boosts(start);
        }
        change_held_item(state, side_ref, Items::NONE, state_instructions);
    }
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
    after_move_finish(state, state_instructions_vec);

    second_move_side_choice.first_move = false;
    for state_instruction in std::mem::take(state_instructions_vec) {
        if first_move_side_choice.move_id == Choices::PARTINGSHOT {
            let reflector_switch = match first_move_side_ref {
                SideReference::SideOne => Instruction::ToggleSideTwoForceSwitch,
                SideReference::SideTwo => Instruction::ToggleSideOneForceSwitch,
            };
            if state_instruction
                .instruction_list
                .contains(&reflector_switch)
            {
                state_instructions_vec.push(state_instruction);
                continue;
            }
        }
        generate_instructions_from_move(
            state,
            &mut second_move_side_choice.clone(),
            first_move_side_choice,
            first_move_side_ref.get_other_side(),
            state_instruction,
            state_instructions_vec,
            branch_on_damage,
        );
        after_move_finish(state, state_instructions_vec);
    }
}

fn run_mega_evolutions(
    state: &mut State,
    s1_mega: bool,
    s2_mega: bool,
    incoming_instructions: &mut StateInstructions,
) -> (Option<i16>, Option<i16>) {
    let mut evolve = |state: &mut State, side_ref: SideReference| {
        mega_evolve(state, side_ref, incoming_instructions);
        Some(get_effective_speed(state, &side_ref))
    };
    let evolved_speeds = match (s1_mega, s2_mega) {
        (true, true) => {
            let s1_speed = get_effective_speed(state, &SideReference::SideOne);
            let s2_speed = get_effective_speed(state, &SideReference::SideTwo);

            if s1_speed > s2_speed {
                let s1_evolved = evolve(state, SideReference::SideOne);
                (s1_evolved, evolve(state, SideReference::SideTwo))
            } else {
                let s2_evolved = evolve(state, SideReference::SideTwo);
                (evolve(state, SideReference::SideOne), s2_evolved)
            }
        }
        (true, false) => (evolve(state, SideReference::SideOne), None),
        (false, true) => (None, evolve(state, SideReference::SideTwo)),
        (false, false) => (None, None),
    };

    if !MEGA_EVOLUTION_CHANGES_MOVE_ORDER {
        (None, None)
    } else if DYNAMIC_ORDER && (s1_mega || s2_mega) {
        (
            Some(get_effective_speed(state, &SideReference::SideOne)),
            Some(get_effective_speed(state, &SideReference::SideTwo)),
        )
    } else {
        evolved_speeds
    }
}

pub(crate) fn mega_evolve(
    state: &mut State,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side(&side_ref);
    let active_pkmn = side.get_active();

    let mega_evolve_data = active_pkmn
        .id
        .mega_evolve_target(active_pkmn.item)
        .unwrap_or_else(|| {
            panic!(
                "cannot mega evolve {:?} with {:?}",
                active_pkmn.id, active_pkmn.item
            )
        });

    instructions
        .instruction_list
        .push(Instruction::FormeChange(FormeChangeInstruction {
            side_ref,
            name_change: mega_evolve_data.id as i16 - active_pkmn.id as i16,
        }));
    active_pkmn.id = mega_evolve_data.id;

    active_pkmn.recalculate_stats(&side_ref, instructions);

    let loses_unburden = active_pkmn.ability == Abilities::UNBURDEN
        && mega_evolve_data.ability != Abilities::UNBURDEN;
    if mega_evolve_data.ability != active_pkmn.ability {
        instructions
            .instruction_list
            .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref,
                ability_change: mega_evolve_data.ability as i16 - active_pkmn.ability as i16,
            }));
        active_pkmn.ability = mega_evolve_data.ability;
    }
    if mega_evolve_data.ability != active_pkmn.base_ability {
        instructions
            .instruction_list
            .push(Instruction::ChangeBaseAbility(ChangeAbilityInstruction {
                side_ref,
                ability_change: mega_evolve_data.ability as i16 - active_pkmn.base_ability as i16,
            }));
        active_pkmn.base_ability = mega_evolve_data.ability;
    }

    if mega_evolve_data.types != active_pkmn.types {
        instructions
            .instruction_list
            .push(Instruction::ChangeType(ChangeType {
                side_ref,
                new_types: mega_evolve_data.types,
                old_types: active_pkmn.types,
            }));
        active_pkmn.types = mega_evolve_data.types;
    }

    instructions
        .instruction_list
        .push(Instruction::ToggleMegaEvolved(
            ToggleMegaEvolvedInstruction { side_ref },
        ));
    active_pkmn.mega_evolved = true;

    if loses_unburden {
        remove_unburden(side, side_ref, instructions);
    }
    forget_supreme_overlord_fallen(side, side_ref, instructions);
    ability_on_switch_in(state, &side_ref, instructions);
}

pub fn generate_instructions_for_bss_team_preview(
    state: &mut State,
    side_one_move: (PokemonIndex, PokemonIndex, PokemonIndex),
    side_two_move: (PokemonIndex, PokemonIndex, PokemonIndex),
) -> Vec<StateInstructions> {
    let mut state_instructions: StateInstructions = StateInstructions::default();

    for (side_ref, move_choice) in [
        (SideReference::SideOne, side_one_move),
        (SideReference::SideTwo, side_two_move),
    ] {
        team_preview_switch_in(state, side_ref, move_choice.0, &mut state_instructions);
    }

    let pkmn_speed_order = if get_effective_speed(state, &SideReference::SideOne)
        > get_effective_speed(state, &SideReference::SideTwo)
    {
        vec![SideReference::SideOne, SideReference::SideTwo]
    } else {
        vec![SideReference::SideTwo, SideReference::SideOne]
    };

    for side_ref in pkmn_speed_order.iter() {
        ability_on_switch_in(state, side_ref, &mut state_instructions);
        item_on_switch_in(state, side_ref, &mut state_instructions);
    }
    state.reverse_instructions(&state_instructions.instruction_list);

    for (side_ref, move_choice) in [
        (SideReference::SideOne, side_one_move),
        (SideReference::SideTwo, side_two_move),
    ] {
        team_preview_faint_unselected(
            state,
            side_ref,
            &[move_choice.0, move_choice.1, move_choice.2],
            &mut state_instructions,
        );
    }

    state_instructions
        .instruction_list
        .push(Instruction::ToggleTeamPreview);

    vec![state_instructions]
}

pub(crate) fn team_preview_switch_in(
    state: &mut State,
    side_ref: SideReference,
    next_index: PokemonIndex,
    state_instructions: &mut StateInstructions,
) {
    let should_last_used_move = state.use_last_used_move;
    let side = state.get_side(&side_ref);
    state_instructions
        .instruction_list
        .push(Instruction::Switch(SwitchInstruction {
            side_ref,
            previous_index: side.active_index,
            next_index,
        }));
    if should_last_used_move {
        state_instructions
            .instruction_list
            .push(Instruction::SetLastUsedMove(SetLastUsedMoveInstruction {
                side_ref,
                last_used_move: LastUsedMove::Switch(next_index),
                previous_last_used_move: side.last_used_move,
            }));
        side.last_used_move = LastUsedMove::Switch(next_index);
    }
    side.active_index = next_index;
}

pub(crate) fn team_preview_faint_unselected(
    state: &State,
    side_ref: SideReference,
    selected: &[PokemonIndex],
    state_instructions: &mut StateInstructions,
) {
    let mut pkmn_iter = state.get_side_immutable(&side_ref).pokemon.into_iter();
    while let Some(pkmn) = pkmn_iter.next() {
        if !selected.contains(&pkmn_iter.pokemon_index) {
            state_instructions
                .instruction_list
                .push(Instruction::TeamPreviewFaintIndex(
                    side_ref,
                    pkmn_iter.pokemon_index,
                    pkmn.id,
                    pkmn.hp,
                ));
        }
    }
}

pub(crate) fn expand_random_volatile_durations(
    branches: Vec<StateInstructions>,
) -> Vec<StateInstructions> {
    let mut result = Vec::new();
    for branch in branches {
        let mut expanded = vec![branch];
        let len = expanded[0].instruction_list.len();
        for index in 1..len {
            let Instruction::ChangeVolatileStatusDuration(change) =
                &expanded[0].instruction_list[index]
            else {
                continue;
            };
            let Instruction::ApplyVolatileStatus(applied) =
                &expanded[0].instruction_list[index - 1]
            else {
                continue;
            };
            if change.side_ref != applied.side_ref
                || change.volatile_status != applied.volatile_status
            {
                continue;
            }
            #[cfg_attr(not(feature = "doubles"), allow(unused_mut))]
            let mut in_focus = true;
            let removed = expanded[0].instruction_list[index + 1..]
                .iter()
                .any(|instruction| match instruction {
                    #[cfg(feature = "doubles")]
                    Instruction::SwapSlots(side_ref) if *side_ref == change.side_ref => {
                        in_focus = !in_focus;
                        false
                    }
                    Instruction::RemoveVolatileStatus(remove) => {
                        in_focus
                            && remove.side_ref == change.side_ref
                            && remove.volatile_status == change.volatile_status
                    }
                    _ => false,
                });
            if removed {
                continue;
            }
            let possibilities = match change.volatile_status {
                PokemonVolatileStatus::PARTIALLYTRAPPED => {
                    if cfg!(feature = "gen4") {
                        4
                    } else {
                        2
                    }
                }
                PokemonVolatileStatus::DISABLE if cfg!(feature = "gen4") => 4,
                _ => continue,
            };
            let mut next = Vec::with_capacity(expanded.len() * possibilities);
            for original in expanded {
                for delta in 0..possibilities {
                    let mut variant = original.clone();
                    if let Instruction::ChangeVolatileStatusDuration(change) =
                        &mut variant.instruction_list[index]
                    {
                        change.amount += delta as i8;
                    }
                    variant.percentage /= possibilities as f32;
                    next.push(variant);
                }
            }
            expanded = next;
        }
        result.extend(expanded);
    }
    result
}

fn generate_instructions_from_switch_pair(
    state: &mut State,
    side_one_choice: &Choice,
    side_two_choice: &Choice,
    replacing: bool,
    mut base: StateInstructions,
) -> Vec<StateInstructions> {
    let side_one = (SideReference::SideOne, side_one_choice.switch_id);
    let side_two = (SideReference::SideTwo, side_two_choice.switch_id);
    if replacing {
        for &(side_ref, switch_id) in &[side_one, side_two] {
            install_switch(state, switch_id, side_ref, &mut base);
            if cfg!(feature = "gen4") {
                switch_in_healing_wish(state, side_ref, &mut base);
                switch_in_singles_hazards(state, side_ref, &mut base);
            }
        }
    }
    let orders = match moves_first(
        state,
        side_one_choice,
        side_two_choice,
        (None, None),
        &mut StateInstructions::default(),
    ) {
        SideMovesFirst::SideOne => vec![[side_one, side_two]],
        SideMovesFirst::SideTwo => vec![[side_two, side_one]],
        SideMovesFirst::SpeedTie => vec![[side_one, side_two], [side_two, side_one]],
    };
    state.reverse_instructions(&base.instruction_list);
    base.update_percentage(1.0 / orders.len() as f32);

    orders
        .into_iter()
        .map(|order| {
            let mut instructions = base.clone();
            state.apply_instructions(&instructions.instruction_list);
            if replacing {
                switch_in_replacements(state, [order[0].0, order[1].0], &mut instructions);
                for &(side_ref, _) in &order {
                    white_herb_after_move(state, side_ref, &mut instructions);
                }
            } else {
                for &(side_ref, switch_id) in &order {
                    generate_instructions_from_switch(
                        state,
                        switch_id,
                        side_ref,
                        &mut instructions,
                    );
                    for &(herb_side_ref, _) in &order {
                        white_herb_after_move(state, herb_side_ref, &mut instructions);
                    }
                }
                add_end_of_turn_instructions(state, &mut instructions, &order[0].0);
            }
            state.reverse_instructions(&instructions.instruction_list);
            instructions
        })
        .collect()
}

pub fn generate_instructions_from_move_pair(
    state: &mut State,
    side_one_move: &MoveChoice,
    side_two_move: &MoveChoice,
    branch_on_damage: bool,
) -> Vec<StateInstructions> {
    #[cfg(feature = "bss")]
    if state.team_preview {
        let (s1_lead, s1_reserve_1, s1_reserve_2) = match side_one_move {
            MoveChoice::TeamPreview(a, b, c) => (*a, *b, *c),
            _ => panic!("Side one move is not a team preview"),
        };
        let (s2_lead, s2_reserve_1, s2_reserve_2) = match side_two_move {
            MoveChoice::TeamPreview(a, b, c) => (*a, *b, *c),
            _ => panic!("Side two move is not a team preview"),
        };
        return generate_instructions_for_bss_team_preview(
            state,
            (s1_lead, s1_reserve_1, s1_reserve_2),
            (s2_lead, s2_reserve_1, s2_reserve_2),
        );
    }

    let mut side_one_choice;
    let mut s1_tera = false;
    let mut s1_mega = false;
    let mut s1_replacing_fainted_pkmn = false;
    match side_one_move {
        MoveChoice::Switch(switch_id) => {
            if state.side_one.get_active().hp == 0 {
                s1_replacing_fainted_pkmn = true;
            }
            side_one_choice = Choice::default();
            side_one_choice.switch_id = *switch_id;
            side_one_choice.category = MoveCategory::Switch;
        }
        MoveChoice::Move(move_index) => {
            side_one_choice = state.side_one.get_active().moves[move_index].choice.clone();
            side_one_choice.move_index = *move_index;
        }
        MoveChoice::MoveTera(move_index) => {
            side_one_choice = state.side_one.get_active().moves[move_index].choice.clone();
            side_one_choice.move_index = *move_index;
            s1_tera = true;
        }
        MoveChoice::MoveMega(move_index) => {
            side_one_choice = state.side_one.get_active().moves[move_index].choice.clone();
            side_one_choice.move_index = *move_index;
            s1_mega = true;
        }
        MoveChoice::TeamPreview(_, _, _) => {
            panic!("Team preview should not be handled in generate_instructions_from_move_pair");
        }
        #[cfg(feature = "doubles")]
        MoveChoice::TeamPreviewDoubles(_) => {
            panic!("Team preview should not be handled in generate_instructions_from_move_pair");
        }
        #[cfg(feature = "doubles")]
        MoveChoice::Struggle => panic!("Synthetic Struggle requires the doubles turn driver"),
        MoveChoice::None => {
            side_one_choice = Choice::default();
        }
    }

    let mut side_two_choice;
    let mut s2_replacing_fainted_pkmn = false;
    let mut s2_tera = false;
    let mut s2_mega = false;
    match side_two_move {
        MoveChoice::Switch(switch_id) => {
            if state.side_two.get_active().hp == 0 {
                s2_replacing_fainted_pkmn = true;
            }
            side_two_choice = Choice::default();
            side_two_choice.switch_id = *switch_id;
            side_two_choice.category = MoveCategory::Switch;
        }
        MoveChoice::Move(move_index) => {
            side_two_choice = state.side_two.get_active().moves[move_index].choice.clone();
            side_two_choice.move_index = *move_index;
        }
        MoveChoice::MoveTera(move_index) => {
            side_two_choice = state.side_two.get_active().moves[move_index].choice.clone();
            side_two_choice.move_index = *move_index;
            s2_tera = true;
        }
        MoveChoice::MoveMega(move_index) => {
            side_two_choice = state.side_two.get_active().moves[move_index].choice.clone();
            side_two_choice.move_index = *move_index;
            s2_mega = true;
        }
        MoveChoice::TeamPreview(_, _, _) => {
            panic!("Team preview should not be handled in generate_instructions_from_move_pair");
        }
        #[cfg(feature = "doubles")]
        MoveChoice::TeamPreviewDoubles(_) => {
            panic!("Team preview should not be handled in generate_instructions_from_move_pair");
        }
        #[cfg(feature = "doubles")]
        MoveChoice::Struggle => panic!("Synthetic Struggle requires the doubles turn driver"),
        MoveChoice::None => {
            side_two_choice = Choice::default();
        }
    }

    let mut state_instructions_vec: Vec<StateInstructions> = Vec::with_capacity(4);
    let mut incoming_instructions: StateInstructions = StateInstructions::default();

    if state.use_damage_dealt
        && !(s1_replacing_fainted_pkmn
            || s2_replacing_fainted_pkmn
            || state.side_one.force_switch
            || state.side_two.force_switch)
    {
        for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
            reset_damage_dealt(
                state.get_side(&side_ref),
                &side_ref,
                &mut incoming_instructions,
            );
        }
        state.apply_instructions(&incoming_instructions.instruction_list);
    }

    if side_one_choice.category == MoveCategory::Switch
        && side_two_choice.category == MoveCategory::Switch
    {
        return expand_random_volatile_durations(generate_instructions_from_switch_pair(
            state,
            &side_one_choice,
            &side_two_choice,
            s1_replacing_fainted_pkmn || s2_replacing_fainted_pkmn,
            incoming_instructions,
        ));
    }

    if side_one_choice.move_id == Choices::PURSUIT
        && pursuit_intercepts(&state.side_two, &side_two_choice)
    {
        get_instructions_from_pursuit_hitting_switching_target(
            state,
            SideReference::SideOne,
            SideReference::SideTwo,
            &mut side_one_choice,
            &mut side_two_choice,
            incoming_instructions,
            &mut state_instructions_vec,
            s1_mega,
            s1_tera,
            branch_on_damage,
        );
        return state_instructions_vec;
    } else if side_two_choice.move_id == Choices::PURSUIT
        && pursuit_intercepts(&state.side_one, &side_one_choice)
    {
        get_instructions_from_pursuit_hitting_switching_target(
            state,
            SideReference::SideTwo,
            SideReference::SideOne,
            &mut side_two_choice,
            &mut side_one_choice,
            incoming_instructions,
            &mut state_instructions_vec,
            s2_mega,
            s2_tera,
            branch_on_damage,
        );
        return state_instructions_vec;
    }

    if let MoveChoice::Switch(switch_id) = side_one_move {
        generate_instructions_from_switch(
            state,
            *switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );
    }
    if let MoveChoice::Switch(switch_id) = side_two_move {
        generate_instructions_from_switch(
            state,
            *switch_id,
            SideReference::SideTwo,
            &mut incoming_instructions,
        );
    }
    if s1_tera {
        state.side_one.get_active().terastallized = true;
        incoming_instructions
            .instruction_list
            .push(Instruction::ToggleTerastallized(
                ToggleTerastallizedInstruction {
                    side_ref: SideReference::SideOne,
                },
            ));
    }
    if s2_tera {
        state.side_two.get_active().terastallized = true;
        incoming_instructions
            .instruction_list
            .push(Instruction::ToggleTerastallized(
                ToggleTerastallizedInstruction {
                    side_ref: SideReference::SideTwo,
                },
            ));
    }

    let mut set_move_priorities = |state: &State| {
        modify_choice_priority(state, &SideReference::SideOne, &mut side_one_choice);
        modify_choice_priority(state, &SideReference::SideTwo, &mut side_two_choice);
    };
    if !MEGA_EVOLUTION_CHANGES_MOVE_ORDER {
        set_move_priorities(state);
    }
    let mega_speeds = run_mega_evolutions(state, s1_mega, s2_mega, &mut incoming_instructions);
    if MEGA_EVOLUTION_CHANGES_MOVE_ORDER {
        set_move_priorities(state);
    }

    state.reverse_instructions(&incoming_instructions.instruction_list);

    match moves_first(
        &state,
        &side_one_choice,
        &side_two_choice,
        mega_speeds,
        &mut incoming_instructions,
    ) {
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

            for state_instruction in state_instructions_vec.iter_mut() {
                state.apply_instructions(&state_instruction.instruction_list);
                if !(s1_replacing_fainted_pkmn
                    || s2_replacing_fainted_pkmn
                    || state.side_one.force_switch
                    || state.side_two.force_switch)
                {
                    add_end_of_turn_instructions(state, state_instruction, &SideReference::SideOne);
                }
                state.reverse_instructions(&state_instruction.instruction_list);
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
            for state_instruction in state_instructions_vec.iter_mut() {
                state.apply_instructions(&state_instruction.instruction_list);
                if !(s1_replacing_fainted_pkmn
                    || s2_replacing_fainted_pkmn
                    || state.side_one.force_switch
                    || state.side_two.force_switch)
                {
                    add_end_of_turn_instructions(state, state_instruction, &SideReference::SideTwo);
                }
                state.reverse_instructions(&state_instruction.instruction_list);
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
            for state_instruction in state_instructions_vec.iter_mut() {
                state.apply_instructions(&state_instruction.instruction_list);
                if !(s1_replacing_fainted_pkmn
                    || s2_replacing_fainted_pkmn
                    || state.side_one.force_switch
                    || state.side_two.force_switch)
                {
                    add_end_of_turn_instructions(state, state_instruction, &SideReference::SideOne);
                }
                state.reverse_instructions(&state_instruction.instruction_list);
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
            for state_instruction in side_two_moves_first_si.iter_mut() {
                state.apply_instructions(&state_instruction.instruction_list);
                if !(s1_replacing_fainted_pkmn
                    || s2_replacing_fainted_pkmn
                    || state.side_one.force_switch
                    || state.side_two.force_switch)
                {
                    add_end_of_turn_instructions(state, state_instruction, &SideReference::SideTwo);
                }
                state.reverse_instructions(&state_instruction.instruction_list);
            }

            state_instructions_vec.extend(side_two_moves_first_si);
        }
    }
    expand_random_volatile_durations(state_instructions_vec)
}

fn cancel_pivot(
    state: &mut State,
    pivoting_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let clear_saved_move = SetSecondMoveSwitchOutMoveInstruction {
        new_choice: Choices::NONE,
        previous_choice: state
            .get_side_immutable(&pivoting_side_ref.get_other_side())
            .switch_out_move_second_saved_move,
    };
    let instructions = match pivoting_side_ref {
        SideReference::SideOne => vec![
            Instruction::ToggleSideOneForceSwitch,
            Instruction::SetSideTwoMoveSecondSwitchOutMove(clear_saved_move),
        ],
        SideReference::SideTwo => vec![
            Instruction::ToggleSideTwoForceSwitch,
            Instruction::SetSideOneMoveSecondSwitchOutMove(clear_saved_move),
        ],
    };
    state.apply_instructions(&instructions);
    incoming_instructions.instruction_list.extend(instructions);
}

fn get_instructions_from_pursuit_hitting_switching_target(
    state: &mut State,
    pursuiting_side_ref: SideReference,
    switching_side_ref: SideReference,
    pursuit_choice: &mut Choice,
    switching_choice: &mut Choice,
    mut incoming_instructions: StateInstructions,
    state_instructions_vec: &mut Vec<StateInstructions>,
    pursuiting_side_mega: bool,
    pursuiting_side_tera: bool,
    branch_on_damage: bool,
) {
    if pursuiting_side_mega {
        mega_evolve(state, pursuiting_side_ref, &mut incoming_instructions);
    }
    if pursuiting_side_tera {
        state
            .get_side(&pursuiting_side_ref)
            .get_active()
            .terastallized = true;
        incoming_instructions
            .instruction_list
            .push(Instruction::ToggleTerastallized(
                ToggleTerastallizedInstruction {
                    side_ref: pursuiting_side_ref,
                },
            ));
    }

    state.reverse_instructions(&incoming_instructions.instruction_list);

    pursuit_choice.base_power *= 2.0;
    generate_instructions_from_move(
        state,
        pursuit_choice,
        &Choice::default(),
        pursuiting_side_ref,
        incoming_instructions,
        state_instructions_vec,
        branch_on_damage,
    );
    after_move_finish(state, state_instructions_vec);

    let mut i = 0;
    let vec_len = state_instructions_vec.len();
    switching_choice.first_move = false;
    while i < vec_len {
        let mut state_instruction = state_instructions_vec.remove(0);
        state.apply_instructions(&state_instruction.instruction_list);
        if state.get_side(&switching_side_ref).get_active().hp > 0 {
            generate_instructions_from_switch(
                state,
                switching_choice.switch_id,
                switching_side_ref,
                &mut state_instruction,
            );
        } else if state.get_side(&switching_side_ref).force_switch {
            cancel_pivot(state, switching_side_ref, &mut state_instruction);
        }
        state.reverse_instructions(&state_instruction.instruction_list);
        after_move_finish(state, state_instructions_vec);
        state_instructions_vec.push(state_instruction);
        i += 1;
    }

    for state_instruction in state_instructions_vec.iter_mut() {
        state.apply_instructions(&state_instruction.instruction_list);
        add_end_of_turn_instructions(state, state_instruction, &pursuiting_side_ref);
        state.reverse_instructions(&state_instruction.instruction_list);
    }
}

pub fn calculate_damage_rolls(
    mut state: State,
    attacking_side_ref: &SideReference,
    mut choice: Choice,
    mut defending_choice: &Choice,
) -> Option<Vec<i16>> {
    let mut incoming_instructions = StateInstructions::default();
    #[cfg(feature = "doubles")]
    let is_doubles = is_doubles_state(&state);
    #[cfg(not(feature = "doubles"))]
    let is_doubles = false;

    if choice.flags.charge {
        choice.flags.charge = false;
    }
    if choice.move_id == Choices::FAKEOUT || choice.move_id == Choices::FIRSTIMPRESSION {
        state.get_side(attacking_side_ref).last_used_move = LastUsedMove::Switch(PokemonIndex::P0);
    }

    let attacker_active = state
        .get_side_immutable(attacking_side_ref)
        .get_active_immutable();
    let defender_active = state
        .get_side_immutable(&attacking_side_ref.get_other_side())
        .get_active_immutable();
    match choice.move_id {
        Choices::SEISMICTOSS => {
            if type_effectiveness_modifier(&PokemonType::NORMAL, &defender_active) == 0.0 {
                return None;
            }
            return Some(vec![attacker_active.level as i16]);
        }
        Choices::NIGHTSHADE => {
            if type_effectiveness_modifier(&PokemonType::GHOST, &defender_active) == 0.0 {
                return None;
            }
            return Some(vec![attacker_active.level as i16]);
        }
        Choices::FINALGAMBIT => {
            if type_effectiveness_modifier(&PokemonType::GHOST, &defender_active) == 0.0 {
                return None;
            }
            return Some(vec![attacker_active.hp]);
        }
        Choices::ENDEAVOR => {
            if type_effectiveness_modifier(&PokemonType::GHOST, &defender_active) == 0.0
                || defender_active.hp <= attacker_active.hp
            {
                return None;
            }
            return Some(vec![defender_active.hp - attacker_active.hp]);
        }
        Choices::PAINSPLIT => {
            if type_effectiveness_modifier(&PokemonType::GHOST, &defender_active) == 0.0
                || defender_active.hp <= attacker_active.hp
            {
                return None;
            }
            return Some(vec![
                defender_active.hp - (attacker_active.hp + defender_active.hp) / 2,
            ]);
        }
        Choices::SUPERFANG
            if type_effectiveness_modifier(&PokemonType::NORMAL, &defender_active) == 0.0 =>
        {
            return None;
        }
        Choices::SUPERFANG | Choices::NATURESMADNESS | Choices::RUINATION => {
            return Some(vec![defender_active.hp / 2]);
        }
        Choices::SUCKERPUNCH | Choices::THUNDERCLAP => {
            defending_choice = MOVES.get(&Choices::TACKLE).unwrap();
        }
        Choices::PURSUIT if !is_doubles && defending_choice.category == MoveCategory::Switch => {
            choice.base_power *= 2.0;
            defending_choice = MOVES.get(&Choices::NONE).unwrap();
        }

        _ => {}
    }

    let move_id = choice.move_id;
    if matches!(move_id, Choices::FUTURESIGHT | Choices::DOOMDESIRE) {
        choice.move_id = Choices::NONE;
    }
    before_move::<false>(
        &mut state,
        &mut choice,
        defending_choice,
        attacking_side_ref,
        &mut incoming_instructions,
    );
    choice.move_id = move_id;

    if forme_absorbs_hit(&state, &choice, attacking_side_ref) {
        let defender = state
            .get_side_immutable(&attacking_side_ref.get_other_side())
            .get_active_immutable();
        return (defender.id != PokemonName::EISCUE).then(|| vec![0, 0]);
    }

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

#[cfg(test)]
mod tests {
    use super::super::abilities::Abilities;
    use super::super::state::{PokemonVolatileStatus, Terrain, Weather};
    use super::*;
    use crate::choices::{Choices, MOVES};
    use crate::instruction::{
        ApplyVolatileStatusInstruction, BoostInstruction, ChangeItemInstruction,
        ChangeStatusInstruction, ChangeSubsituteHealthInstruction, ChangeTerrain,
        DamageInstruction, EnableMoveInstruction, SwitchInstruction,
    };
    use crate::state::{
        Move, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonSideCondition,
        PokemonStatus, SideReference, State,
    };

    #[test]
    fn body_slam_checks_minimize_before_rolling_accuracy() {
        let mut state = State::default();
        let user = SideReference::SideOne;
        let choice = &MOVES[&Choices::BODYSLAM];
        state.side_two.evasion_boost = 2;
        assert_eq!(move_hit_probability(&state, choice, &user), 0.6);
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::MINIMIZE);
        let expected = if cfg!(any(feature = "gen4", feature = "gen5")) {
            0.6
        } else {
            1.0
        };
        assert_eq!(move_hit_probability(&state, choice, &user), expected);
    }

    #[test]
    fn wide_lens_skips_ohko_and_guaranteed_accuracy() {
        let mut state = State::default();
        let user = SideReference::SideOne;
        state.side_one.get_active().item = Items::WIDELENS;
        for (move_id, probability) in [
            (Choices::FISSURE, 0.30),
            (Choices::TACKLE, 1.0),
            (Choices::AERIALACE, 1.0),
        ] {
            assert_eq!(
                move_hit_probability(&state, &MOVES[&move_id], &user),
                probability
            );
        }
        state.side_one.accuracy_boost = -6;
        state.side_two.evasion_boost = 6;
        assert_eq!(
            move_hit_probability(&state, &MOVES[&Choices::FISSURE], &user),
            0.30
        );
        assert_eq!(
            move_hit_probability(&state, &MOVES[&Choices::AERIALACE], &user),
            1.0
        );
    }

    #[test]
    fn test_drag_move_as_second_move_exits_early_if_opponent_used_drag_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::DRAGONTAIL).unwrap().to_owned();
        choice.first_move = false;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::DRAGONTAIL).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );
        assert_eq!(instructions, vec![StateInstructions::default()])
    }

    #[test]
    fn test_electric_move_does_nothing_versus_ground_type() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::THUNDERBOLT).unwrap().to_owned();
        state.side_two.get_active().types = (PokemonType::GROUND, PokemonType::TYPELESS);
        choice.first_move = false;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );
        assert_eq!(instructions, vec![StateInstructions::default()])
    }

    #[test]
    fn test_grass_type_cannot_have_powder_move_used_against_it() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::SPORE).unwrap().to_owned();
        state.side_two.get_active().types = (PokemonType::GRASS, PokemonType::TYPELESS);
        choice.first_move = false;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        #[cfg(any(
            feature = "gen6",
            feature = "gen7",
            feature = "gen8",
            feature = "gen9",
            feature = "champions"
        ))]
        let expected_instructions = vec![StateInstructions::default()];

        #[cfg(any(feature = "gen4", feature = "gen5"))]
        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideTwo,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::SLEEP,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_spikes_sets_first_layer() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::SPIKES).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: 1,
                },
            )],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_spikes_layers_cannot_exceed_3() {
        let mut state: State = State::default();
        state.side_two.side_conditions.spikes = 3;
        let mut choice = MOVES.get(&Choices::SPIKES).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_aurora_veil_works_in_hail() {
        let mut state: State = State::default();
        state.weather.weather_type = Weather::HAIL;
        let mut choice = MOVES.get(&Choices::AURORAVEIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::AuroraVeil,
                    amount: 5,
                },
            )],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_auroa_veil_fails_outside_hail() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::AURORAVEIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_auroa_veil_fails_outside_of_hail() {
        let mut state: State = State::default();
        state.weather.weather_type = Weather::NONE;
        let mut choice = MOVES.get(&Choices::AURORAVEIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_stealthrock_cannot_exceed_1_layer() {
        let mut state: State = State::default();
        state.side_two.side_conditions.stealth_rock = 1;
        let mut choice = MOVES.get(&Choices::STEALTHROCK).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_stoneaxe_damage_and_stealthrock_setting() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::STONEAXE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.000002,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 51,
                    }),
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref: SideReference::SideTwo,
                        side_condition: PokemonSideCondition::Stealthrock,
                        amount: 1,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_ceaselessedge_damage_and_stealthrock_setting() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::CEASELESSEDGE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.000002,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 51,
                    }),
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref: SideReference::SideTwo,
                        side_condition: PokemonSideCondition::Spikes,
                        amount: 1,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_100_percent_secondary_volatilestatus() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::CHATTER).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 51,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::CONFUSION,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_possible_secondary_volatilestatus() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::CONFUSION).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 40,
                })],
            },
            StateInstructions {
                percentage: 10.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 40,
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_possible_secondary_volatilestatus_with_possible_accuracy() {
        let mut state: State = State::default();
        state.side_two.get_active().hp = 400;
        state.side_two.get_active().maxhp = 400;
        let mut choice = MOVES.get(&Choices::AXEKICK).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.000002,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 50,
                })],
            },
            StateInstructions {
                percentage: 63.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 188,
                })],
            },
            StateInstructions {
                percentage: 27.0000019,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 188,
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_volatile_status_applied_to_self() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::AQUARING).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::AQUARING,
                },
            )],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_volatile_status_applied_to_opponent() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::ATTRACT).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::ATTRACT,
                },
            )],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_cannot_apply_volatile_status_twice() {
        let mut state: State = State::default();
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::ATTRACT);
        let mut choice = MOVES.get(&Choices::ATTRACT).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_substitute_failing_if_user_has_less_than_25_percent_hp() {
        let mut state: State = State::default();
        state.side_one.get_active().hp = 25;
        let mut choice = MOVES.get(&Choices::SUBSTITUTE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_shedtail_failing_if_user_has_less_than_50_percent_hp() {
        let mut state: State = State::default();
        state.side_one.get_active().hp = 50;
        let mut choice = MOVES.get(&Choices::SHEDTAIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_drag_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::WHIRLWIND).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 20.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                })],
            },
            StateInstructions {
                percentage: 20.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P2,
                })],
            },
            StateInstructions {
                percentage: 20.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P3,
                })],
            },
            StateInstructions {
                percentage: 20.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P4,
                })],
            },
            StateInstructions {
                percentage: 20.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P5,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_drag_move_with_fainted_reserve() {
        let mut state: State = State::default();
        state.side_two.pokemon[PokemonIndex::P1].hp = 0;
        state.side_two.pokemon[PokemonIndex::P3].hp = 0;
        let mut choice = MOVES.get(&Choices::WHIRLWIND).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 33.333336,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P2,
                })],
            },
            StateInstructions {
                percentage: 33.333336,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P4,
                })],
            },
            StateInstructions {
                percentage: 33.333336,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P5,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_damaging_drag_move_with_fainted_reserve() {
        let mut state: State = State::default();
        state.side_two.pokemon[PokemonIndex::P1].hp = 0;
        state.side_two.pokemon[PokemonIndex::P3].hp = 0;
        let mut choice = MOVES.get(&Choices::DRAGONTAIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.0000019,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 30.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 48,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P2,
                    }),
                ],
            },
            StateInstructions {
                percentage: 30.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 48,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P4,
                    }),
                ],
            },
            StateInstructions {
                percentage: 30.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 48,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P5,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_damaging_drag_that_knocks_out_defender() {
        let mut state: State = State::default();
        state.side_two.pokemon[PokemonIndex::P1].hp = 0;
        state.side_two.pokemon[PokemonIndex::P3].hp = 0;
        state.side_two.get_active().hp = 5;
        let mut choice = MOVES.get(&Choices::DRAGONTAIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.0000019,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 5,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_drag_versus_no_alive_reserved() {
        let mut state: State = State::default();
        state.side_two.pokemon[PokemonIndex::P1].hp = 0;
        state.side_two.pokemon[PokemonIndex::P2].hp = 0;
        state.side_two.pokemon[PokemonIndex::P3].hp = 0;
        state.side_two.pokemon[PokemonIndex::P4].hp = 0;
        state.side_two.pokemon[PokemonIndex::P5].hp = 0;
        let mut choice = MOVES.get(&Choices::WHIRLWIND).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_drag_move_with_fainted_reserve_and_prior_instruction() {
        let mut state: State = State::default();
        state.side_two.pokemon[PokemonIndex::P1].hp = 0;
        state.side_two.pokemon[PokemonIndex::P3].hp = 0;
        let mut choice = MOVES.get(&Choices::WHIRLWIND).unwrap().to_owned();

        let previous_instruction = StateInstructions {
            percentage: 50.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 5,
            })],
        };

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            previous_instruction,
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 16.666668,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideOne,
                        damage_amount: 5,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P2,
                    }),
                ],
            },
            StateInstructions {
                percentage: 16.666668,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideOne,
                        damage_amount: 5,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P4,
                    }),
                ],
            },
            StateInstructions {
                percentage: 16.666668,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideOne,
                        damage_amount: 5,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P5,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen9", feature = "champions"))]
    fn test_basic_status_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::GLARE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideTwo,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::PARALYZE,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen9", feature = "champions"))]
    fn test_status_move_that_can_miss() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::THUNDERWAVE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.000002,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::PARALYZE,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_status_move_that_can_miss_but_is_blocked_by_ability() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::LIMBER;
        let mut choice = MOVES.get(&Choices::THUNDERWAVE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flamebody_conditional_burn_on_contact() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 70.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 48,
                })],
            },
            StateInstructions {
                percentage: 30.0000019,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 48,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideOne,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_protectivepads_stops_flamebody() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        state.side_one.get_active().item = Items::PROTECTIVEPADS;
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 48,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flamebody_versus_noncontact_move() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        let mut choice = MOVES.get(&Choices::WATERGUN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 32,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flamebody_versus_fire_type() {
        let mut state: State = State::default();
        state.side_one.get_active().types.0 = PokemonType::FIRE;
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        let mut choice = MOVES.get(&Choices::WATERGUN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 32,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_move_with_multiple_secondaries() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::FIREFANG).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 5.00000095,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 76.9499969,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 51,
                })],
            },
            StateInstructions {
                percentage: 8.55000019,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 51,
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        volatile_status: PokemonVolatileStatus::FLINCH,
                    }),
                ],
            },
            StateInstructions {
                percentage: 8.55000019,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 51,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
            StateInstructions {
                percentage: 0.949999988,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 51,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        volatile_status: PokemonVolatileStatus::FLINCH,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flamebody() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 70.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 48,
                })],
            },
            StateInstructions {
                percentage: 30.000002,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 48,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideOne,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flamebody_creating_a_move_with_multiple_secondaries() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        let mut choice = MOVES.get(&Choices::FIREPUNCH).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 63.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 60,
                })],
            },
            StateInstructions {
                percentage: 27.0000019,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 60,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideOne,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
            StateInstructions {
                percentage: 7.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 60,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
            StateInstructions {
                percentage: 3.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 60,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideOne,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
        ];
        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_substitute_does_not_block_rest() {
        let mut state: State = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_one.get_active().hp = state.side_one.get_active().maxhp - 1;
        let mut choice = MOVES.get(&Choices::REST).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::SLEEP,
                }),
                Instruction::SetRestTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 3,
                    previous_turns: 0,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 1,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_heal_move() {
        let mut state: State = State::default();
        state.side_one.get_active().hp = 1;
        let mut choice = MOVES.get(&Choices::RECOVER).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 50,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_heal_move_generates_no_instruction_at_maxhp() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::RECOVER).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_negative_heal_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::EXPLOSION).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 100,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 100,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_negative_heal_move_does_not_overkill() {
        let mut state: State = State::default();
        state.side_one.get_active().hp = 1;
        let mut choice = MOVES.get(&Choices::EXPLOSION).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 100,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_heal_move_does_not_overheal() {
        let mut state: State = State::default();
        state.side_one.get_active().hp = 55;
        let mut choice = MOVES.get(&Choices::RECOVER).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 45,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_boosting_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::SWORDSDANCE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Attack,
                amount: 2,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_does_not_overboost() {
        let mut state: State = State::default();
        state.side_one.attack_boost = 5;
        let mut choice = MOVES.get(&Choices::SWORDSDANCE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Attack,
                amount: 1,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_no_instruction_when_boosting_at_max() {
        let mut state: State = State::default();
        state.side_one.attack_boost = 6;
        let mut choice = MOVES.get(&Choices::SWORDSDANCE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_boost_lowering_that_can_miss() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::KINESIS).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 19.999998,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 80.0,
                instruction_list: vec![Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideTwo,
                    stat: PokemonBoostableStat::Accuracy,
                    amount: -1,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_boost_lowering() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::CHARM).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideTwo,
                stat: PokemonBoostableStat::Attack,
                amount: -2,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_cannot_boost_lower_than_negative_6() {
        let mut state: State = State::default();
        state.side_two.attack_boost = -5;
        let mut choice = MOVES.get(&Choices::CHARM).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideTwo,
                stat: PokemonBoostableStat::Attack,
                amount: -1,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_no_boost_when_already_at_minimum() {
        let mut state: State = State::default();
        state.side_two.attack_boost = -6;
        let mut choice = MOVES.get(&Choices::CHARM).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_clearbody_blocks_stat_lowering() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::CLEARBODY;
        let mut choice = MOVES.get(&Choices::CHARM).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_clearbody_does_not_block_self_stat_lowering() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::CLEARBODY;
        let mut choice = MOVES.get(&Choices::SHELLSMASH).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: 2,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Defense,
                    amount: -1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::SpecialAttack,
                    amount: 2,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::SpecialDefense,
                    amount: -1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: 2,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_defog_does_not_change_terrain_if_terrain_is_none() {
        let mut state: State = State::default();

        let mut choice = MOVES.get(&Choices::DEFOG).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideTwo,
                stat: PokemonBoostableStat::Evasion,
                amount: -1,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_defog_clears_terrain() {
        let mut state: State = State::default();
        state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
        state.terrain.turns_remaining = 1;

        let mut choice = MOVES.get(&Choices::DEFOG).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideTwo,
                    stat: PokemonBoostableStat::Evasion,
                    amount: -1,
                }),
                Instruction::ChangeTerrain(ChangeTerrain {
                    new_terrain: Terrain::NONE,
                    new_terrain_turns_remaining: 0,
                    previous_terrain: Terrain::ELECTRICTERRAIN,
                    previous_terrain_turns_remaining: 1,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_defog_clears_terrain_and_side_conditions() {
        let mut state: State = State::default();
        state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
        state.terrain.turns_remaining = 1;
        state.side_one.side_conditions.reflect = 1;
        state.side_two.side_conditions.reflect = 1;

        let mut choice = MOVES.get(&Choices::DEFOG).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideTwo,
                    stat: PokemonBoostableStat::Evasion,
                    amount: -1,
                }),
                Instruction::ChangeTerrain(ChangeTerrain {
                    new_terrain: Terrain::NONE,
                    new_terrain_turns_remaining: 0,
                    previous_terrain: Terrain::ELECTRICTERRAIN,
                    previous_terrain_turns_remaining: 1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Reflect,
                    amount: -1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Reflect,
                    amount: -1,
                }),
            ],
        }];
        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_electric_terrain_sets_terrain() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::ELECTRICTERRAIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::ELECTRICTERRAIN,
                new_terrain_turns_remaining: 5,
                previous_terrain: Terrain::NONE,
                previous_terrain_turns_remaining: 0,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_electric_terrain_fails_if_already_active() {
        let mut state: State = State::default();
        state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
        state.terrain.turns_remaining = 3;
        let mut choice = MOVES.get(&Choices::ELECTRICTERRAIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_grassy_terrain_replaces_other_terrain() {
        let mut state: State = State::default();
        state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
        state.terrain.turns_remaining = 2;
        let mut choice = MOVES.get(&Choices::GRASSYTERRAIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::GRASSYTERRAIN,
                new_terrain_turns_remaining: 5,
                previous_terrain: Terrain::ELECTRICTERRAIN,
                previous_terrain_turns_remaining: 2,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_psychic_terrain_sets_terrain() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::PSYCHICTERRAIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::PSYCHICTERRAIN,
                new_terrain_turns_remaining: 5,
                previous_terrain: Terrain::NONE,
                previous_terrain_turns_remaining: 0,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_misty_terrain_sets_terrain() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::MISTYTERRAIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::MISTYTERRAIN,
                new_terrain_turns_remaining: 5,
                previous_terrain: Terrain::NONE,
                previous_terrain_turns_remaining: 0,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_tidyup_clears_side_conditions_and_substitutes() {
        let mut state: State = State::default();
        state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_one.substitute_health = 10;
        state.side_two.substitute_health = 25;
        state.terrain.turns_remaining = 1;
        state.side_one.side_conditions.spikes = 2;
        state.side_two.side_conditions.stealth_rock = 1;

        let mut choice = MOVES.get(&Choices::TIDYUP).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: -2,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: -1,
                }),
                Instruction::ChangeSubstituteHealth(ChangeSubsituteHealthInstruction {
                    side_ref: SideReference::SideOne,
                    health_change: -10,
                }),
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                }),
                Instruction::ChangeSubstituteHealth(ChangeSubsituteHealthInstruction {
                    side_ref: SideReference::SideTwo,
                    health_change: -25,
                }),
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: 1,
                }),
            ],
        }];
        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    fn test_rapidspin_clears_hazards() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;

        let mut choice = MOVES.get(&Choices::RAPIDSPIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 61,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: -1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    amount: 1,
                    stat: PokemonBoostableStat::Speed,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_missing_rapidspin_does_not_clear_hazards() {
        let mut state: State = State::default();
        state.side_two.get_active().types = (PokemonType::GHOST, PokemonType::NORMAL);
        state.side_one.side_conditions.stealth_rock = 1;

        let mut choice = MOVES.get(&Choices::RAPIDSPIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];
        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_acid_into_steel_type() {
        let mut state: State = State::default();
        state.side_two.get_active().types = (PokemonType::STEEL, PokemonType::NORMAL);

        let mut choice = MOVES.get(&Choices::ACID).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];
        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    fn test_rapidspin_clears_multiple_hazards() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_one.side_conditions.toxic_spikes = 2;
        state.side_one.side_conditions.spikes = 3;
        state.side_one.side_conditions.sticky_web = 1;

        let mut choice = MOVES.get(&Choices::RAPIDSPIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 61,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: -1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: -3,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicSpikes,
                    amount: -2,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::StickyWeb,
                    amount: -1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    amount: 1,
                    stat: PokemonBoostableStat::Speed,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    fn test_rapidspin_does_not_clear_opponent_hazards() {
        let mut state: State = State::default();
        state.side_two.side_conditions.stealth_rock = 1;
        state.side_two.side_conditions.toxic_spikes = 2;
        state.side_two.side_conditions.spikes = 3;
        state.side_two.side_conditions.sticky_web = 1;

        let mut choice = MOVES.get(&Choices::RAPIDSPIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 61,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    amount: 1,
                    stat: PokemonBoostableStat::Speed,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_courtchange_basic_swap() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;

        let mut choice = MOVES.get(&Choices::COURTCHANGE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: -1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: 1,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_courtchange_complicated_swap() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_two.side_conditions.toxic_spikes = 2;
        state.side_two.side_conditions.spikes = 3;
        state.side_two.side_conditions.sticky_web = 1;

        let mut choice = MOVES.get(&Choices::COURTCHANGE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: -1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: 1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: -3,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: 3,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::ToxicSpikes,
                    amount: -2,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicSpikes,
                    amount: 2,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::StickyWeb,
                    amount: -1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::StickyWeb,
                    amount: 1,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_stoneaxe_does_not_set_stealthrock_if_already_set() {
        let mut state: State = State::default();
        state.side_two.side_conditions.stealth_rock = 1;
        let mut choice = MOVES.get(&Choices::STONEAXE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.000002,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 51,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flinched_pokemon_cannot_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::FLINCH);

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );
        assert_eq!(instructions, vec![StateInstructions::default()])
    }

    #[test]
    fn test_dead_pokemon_moving_second_does_nothing() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        choice.first_move = false;
        state.side_one.get_active().hp = 0;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );
        assert_eq!(instructions, vec![StateInstructions::default()])
    }

    fn assert_survival_move(
        state: &mut State,
        move_id: Choices,
        expected: &[Instruction],
    ) -> State {
        let before = format!("{state:?}");
        let mut choice = MOVES.get(&move_id).unwrap().to_owned();
        let mut instructions = vec![];
        generate_instructions_from_move(
            state,
            &mut choice,
            &Choice::default(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );
        assert_eq!(
            instructions,
            [StateInstructions {
                percentage: 100.0,
                instruction_list: expected.to_vec(),
            }]
        );
        assert_eq!(format!("{state:?}"), before);
        state.apply_instructions(&instructions[0].instruction_list);
        let after = state.clone();
        state.reverse_instructions(&instructions[0].instruction_list);
        assert_eq!(format!("{state:?}"), before);
        after
    }

    fn survival_damage(damage_amount: i16) -> Instruction {
        Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideTwo,
            damage_amount,
        })
    }

    fn used_focus_sash() -> Instruction {
        Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: SideReference::SideTwo,
            current_item: Items::FOCUSSASH,
            new_item: Items::NONE,
        })
    }

    #[test]
    fn singles_unburden_tracks_item_loss_and_turn_order() {
        let rival = SideReference::SideOne;
        let holder = SideReference::SideTwo;
        let splash = MoveChoice::Move(PokemonMoveIndex::M0);
        let unburden = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: holder,
            volatile_status: PokemonVolatileStatus::UNBURDEN,
        });
        let splash_data = MOVES.get(&Choices::SPLASH).unwrap();
        let check_order = |state: &State, expected| {
            assert!(
                moves_first(
                    state,
                    splash_data,
                    splash_data,
                    (None, None),
                    &mut StateInstructions::default(),
                ) == expected
            );
        };

        for (item, rival_move) in [
            (Items::LEFTOVERS, Choices::KNOCKOFF),
            (Items::LEFTOVERS, Choices::TRICK),
            (Items::SITRUSBERRY, Choices::SPLASH),
            (Items::WHITEHERB, Choices::SPLASH),
            (Items::FOCUSSASH, Choices::SEISMICTOSS),
            (Items::GRASSYSEED, Choices::GRASSYTERRAIN),
        ] {
            let mut state = State::default();
            let attacker = state.side_one.get_active();
            attacker.level = 100;
            attacker.speed = 100;
            attacker.item = Items::NONE;
            attacker.replace_move(PokemonMoveIndex::M0, rival_move);
            let pokemon = state.side_two.get_active();
            pokemon.ability = Abilities::UNBURDEN;
            pokemon.base_ability = Abilities::UNBURDEN;
            pokemon.item = item;
            pokemon.speed = 80;
            pokemon.maxhp = 96;
            pokemon.hp = if item == Items::SITRUSBERRY { 20 } else { 96 };
            pokemon.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
            if item == Items::WHITEHERB {
                state.side_two.attack_boost = -1;
            }
            let before = format!("{state:?}");
            check_order(&state, SideMovesFirst::SideOne);
            let branches =
                generate_instructions_from_move_pair(&mut state, &splash, &splash, false);
            assert_eq!(format!("{state:?}"), before);
            assert!(!branches.is_empty());
            for branch in branches {
                assert!(
                    branch.instruction_list.windows(2).any(|pair| pair
                        == [
                            Instruction::ChangeItem(ChangeItemInstruction {
                                side_ref: holder,
                                current_item: item,
                                new_item: Items::NONE,
                            }),
                            unburden.clone(),
                        ]),
                    "{item:?}: {branch:?}"
                );
                state.apply_instructions(&branch.instruction_list);
                check_order(&state, SideMovesFirst::SideTwo);
                state.reverse_instructions(&branch.instruction_list);
                assert_eq!(format!("{state:?}"), before);
            }
            if rival_move != Choices::TRICK {
                continue;
            }

            let branches =
                generate_instructions_from_move_pair(&mut state, &splash, &splash, false);
            state.apply_instructions(&branches[0].instruction_list);
            let mut switched = state.clone();
            let before_switch = format!("{switched:?}");
            let switches = generate_instructions_from_move_pair(
                &mut switched,
                &MoveChoice::None,
                &MoveChoice::Switch(PokemonIndex::P1),
                false,
            );
            let remove = Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: holder,
                volatile_status: PokemonVolatileStatus::UNBURDEN,
            });
            assert!(switches[0].instruction_list.contains(&remove));
            switched.apply_instructions(&switches[0].instruction_list);
            assert!(!switched
                .side_two
                .volatile_statuses
                .contains(&PokemonVolatileStatus::UNBURDEN));
            switched.reverse_instructions(&switches[0].instruction_list);
            assert_eq!(format!("{switched:?}"), before_switch);

            let before_recovery = format!("{state:?}");
            let recovered =
                generate_instructions_from_move_pair(&mut state, &splash, &splash, false);
            state.apply_instructions(&recovered[0].instruction_list);
            assert_eq!(state.side_two.get_active_immutable().item, Items::LEFTOVERS);
            check_order(&state, SideMovesFirst::SideOne);
            state.reverse_instructions(&recovered[0].instruction_list);
            assert_eq!(format!("{state:?}"), before_recovery);

            state
                .side_one
                .get_active()
                .replace_move(PokemonMoveIndex::M0, Choices::GASTROACID);
            let before_suppression = format!("{state:?}");
            let suppression =
                generate_instructions_from_move_pair(&mut state, &splash, &splash, false);
            let gastro_acid = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: holder,
                volatile_status: PokemonVolatileStatus::GASTROACID,
            });
            assert!(suppression[0]
                .instruction_list
                .windows(2)
                .any(|pair| pair == [gastro_acid.clone(), remove.clone()]));
            state.apply_instructions(&suppression[0].instruction_list);
            check_order(&state, SideMovesFirst::SideOne);
            state.reverse_instructions(&suppression[0].instruction_list);
            assert_eq!(format!("{state:?}"), before_suppression);
        }

        let mut state = State::default();
        state.get_side(&rival).get_active().speed = 100;
        let pokemon = state.get_side(&holder).get_active();
        pokemon.speed = 80;
        pokemon.ability = Abilities::UNBURDEN;
        pokemon.item = Items::NONE;
        check_order(&state, SideMovesFirst::SideOne);
    }

    #[test]
    fn survival_effects_leave_nonlethal_damage_unchanged() {
        for (ability, item, endure) in [
            (Abilities::NONE, Items::NONE, false),
            (Abilities::STURDY, Items::NONE, false),
            (Abilities::NONE, Items::FOCUSSASH, false),
            (Abilities::NONE, Items::NONE, true),
        ] {
            let mut state = State::default();
            state.side_one.get_active().level = 32;
            state.side_two.get_active().ability = ability;
            state.side_two.get_active().item = item;
            if endure {
                state
                    .side_two
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::ENDURE);
            }
            assert_survival_move(&mut state, Choices::SEISMICTOSS, &[survival_damage(32)]);
        }
    }

    #[test]
    fn sturdy_survives_lethal_damage_from_gen5_unless_suppressed() {
        for (attacker, suppressed) in [
            (Abilities::NONE, false),
            (Abilities::MOLDBREAKER, false),
            (Abilities::NEUTRALIZINGGAS, false),
            (Abilities::NONE, true),
        ] {
            let mut state = State::default();
            state.side_one.get_active().ability = attacker;
            state.side_two.get_active().ability = Abilities::STURDY;
            if suppressed {
                state
                    .side_two
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::GASTROACID);
            }
            let survives = !cfg!(feature = "gen4") && attacker == Abilities::NONE && !suppressed;
            assert_survival_move(
                &mut state,
                Choices::SEISMICTOSS,
                &[survival_damage(if survives { 99 } else { 100 })],
            );
        }
    }

    #[test]
    fn focus_sash_is_used_only_when_active_and_needed() {
        for (ability, volatile, consumed) in [
            (Abilities::NONE, None, true),
            (Abilities::KLUTZ, None, false),
            (Abilities::NONE, Some(PokemonVolatileStatus::EMBARGO), false),
            (
                Abilities::KLUTZ,
                Some(PokemonVolatileStatus::GASTROACID),
                true,
            ),
            (Abilities::STURDY, None, cfg!(feature = "gen4")),
            (
                Abilities::NONE,
                Some(PokemonVolatileStatus::ENDURE),
                cfg!(feature = "gen4"),
            ),
        ] {
            let mut state = State::default();
            state.side_two.get_active().ability = ability;
            state.side_two.get_active().item = Items::FOCUSSASH;
            if let Some(volatile) = volatile {
                state.side_two.volatile_statuses.insert(volatile);
            }
            let expected = if consumed {
                if cfg!(feature = "gen4") {
                    vec![survival_damage(99), used_focus_sash()]
                } else {
                    vec![used_focus_sash(), survival_damage(99)]
                }
            } else if ability == Abilities::STURDY
                || volatile == Some(PokemonVolatileStatus::ENDURE)
            {
                vec![survival_damage(99)]
            } else {
                vec![survival_damage(100)]
            };
            assert_survival_move(&mut state, Choices::SEISMICTOSS, &expected);
        }
    }

    #[test]
    fn double_kick_consumes_focus_sash_and_faints_on_second_hit_from_gen5() {
        let mut state = State::default();
        state.side_one.get_active().attack = 900;
        state.side_two.get_active().item = Items::FOCUSSASH;
        let expected = if cfg!(feature = "gen4") {
            vec![survival_damage(99), survival_damage(0), used_focus_sash()]
        } else {
            vec![used_focus_sash(), survival_damage(99), survival_damage(1)]
        };
        assert_survival_move(&mut state, Choices::DOUBLEKICK, &expected);
    }

    #[test]
    fn shedinja_spends_focus_sash_and_faints_on_the_next_attack() {
        let mut state = State::default();
        let shedinja = state.side_two.get_active();
        shedinja.id = crate::pokemon::PokemonName::SHEDINJA;
        shedinja.types = (PokemonType::BUG, PokemonType::GHOST);
        shedinja.ability = Abilities::WONDERGUARD;
        shedinja.hp = 1;
        shedinja.maxhp = 1;
        shedinja.item = Items::FOCUSSASH;
        let expected = if cfg!(feature = "gen4") {
            vec![survival_damage(0), used_focus_sash()]
        } else {
            vec![used_focus_sash(), survival_damage(0)]
        };
        let mut after = assert_survival_move(&mut state, Choices::KNOCKOFF, &expected);
        assert_eq!(after.side_two.get_active_immutable().hp, 1);
        assert_eq!(after.side_two.get_active_immutable().item, Items::NONE);
        assert_survival_move(&mut after, Choices::KNOCKOFF, &[survival_damage(1)]);
    }

    #[test]
    fn test_sturdy_does_not_affect_non_ohko_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::EARTHQUAKE).unwrap().to_owned();
        state.side_two.get_active().ability = Abilities::STURDY;
        state.side_two.get_active().hp = 45;
        state.side_two.get_active().maxhp = 50;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 45,
            })],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_beastboost_boosts_on_kill() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().ability = Abilities::BEASTBOOST;
        state.side_one.get_active().attack = 500;
        state.side_two.get_active().hp = 1;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: 1,
                }),
            ],
        };
        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_beastboost_boosts_different_stat_on_kill() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().ability = Abilities::BEASTBOOST;
        state.side_one.get_active().defense = 500;
        state.side_two.get_active().hp = 1;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Defense,
                    amount: 1,
                }),
            ],
        };
        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_beastboost_does_not_overboost() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().ability = Abilities::BEASTBOOST;
        state.side_one.get_active().attack = 500;
        state.side_one.attack_boost = 6;
        state.side_two.get_active().hp = 1;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 1,
            })],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_beastboost_does_not_boost_without_kill() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().ability = Abilities::BEASTBOOST;
        state.side_one.get_active().attack = 150;
        state.side_two.get_active().hp = 100;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 72,
            })],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_drain_move_heals() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::ABSORB).unwrap().to_owned();
        state.side_one.get_active().hp = 100;
        state.side_one.get_active().maxhp = 200;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 16,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 8,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_drain_move_does_not_overheal() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::ABSORB).unwrap().to_owned();
        state.side_one.get_active().hp = 100;
        state.side_one.get_active().maxhp = 105;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 16,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 5,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_recoil_damage() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::BRAVEBIRD).unwrap().to_owned();
        state.side_one.get_active().hp = 105;
        state.side_one.get_active().maxhp = 105;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 94,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 31,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_recoil_cannot_overkill() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::BRAVEBIRD).unwrap().to_owned();
        state.side_one.get_active().hp = 5;
        state.side_one.get_active().maxhp = 105;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 94,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 5,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_drain_and_recoil_together() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::ABSORB).unwrap().to_owned();
        choice.recoil = Some(0.33);
        state.side_one.get_active().hp = 1;
        state.side_one.get_active().maxhp = 105;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 16,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 8,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 5,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_crash_move_missing() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::JUMPKICK).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: Vec<StateInstructions> = vec![
            StateInstructions {
                percentage: 5.000001,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 50,
                })],
            },
            StateInstructions {
                percentage: 95.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 100,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_crash_move_missing_versus_ghost_type() {
        let mut state: State = State::default();
        state.side_two.get_active().types.0 = PokemonType::GHOST;
        let mut choice = MOVES.get(&Choices::JUMPKICK).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: Vec<StateInstructions> = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 50,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_crash_move_missing_cannot_overkill() {
        let mut state: State = State::default();
        state.get_side(&SideReference::SideOne).get_active().hp = 5;
        let mut choice = MOVES.get(&Choices::JUMPKICK).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: Vec<StateInstructions> = vec![
            StateInstructions {
                percentage: 5.000001,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 5,
                })],
            },
            StateInstructions {
                percentage: 95.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 100,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen9", feature = "champions"))]
    fn test_knockoff_removing_item() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::KNOCKOFF).unwrap().to_owned();
        state.get_side(&SideReference::SideTwo).get_active().item = Items::HEAVYDUTYBOOTS;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 76,
                }),
                Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideTwo,
                    current_item: Items::HEAVYDUTYBOOTS,
                    new_item: Items::NONE,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_blunderpolicy_boost() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::CROSSCHOP).unwrap().to_owned();
        state.get_side(&SideReference::SideOne).get_active().item = Items::BLUNDERPOLICY;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: Vec<StateInstructions> = vec![
            StateInstructions {
                percentage: 19.999998,
                instruction_list: vec![
                    Instruction::Boost(BoostInstruction {
                        side_ref: SideReference::SideOne,
                        stat: PokemonBoostableStat::Speed,
                        amount: 2,
                    }),
                    Instruction::ChangeItem(ChangeItemInstruction {
                        side_ref: SideReference::SideOne,
                        current_item: Items::BLUNDERPOLICY,
                        new_item: Items::NONE,
                    }),
                ],
            },
            StateInstructions {
                percentage: 80.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 100,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions);
    }

    #[test]
    fn test_basic_switch_functionality_with_no_prior_instructions() {
        let mut state: State = State::default();
        let mut choice = Choice {
            ..Default::default()
        };

        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_with_volatile_statuses() {
        let mut state: State = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::LEECHSEED,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_with_toxic_count() {
        let mut state: State = State::default();
        state.side_one.side_conditions.toxic_count = 2;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicCount,
                    amount: -2,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_with_boost() {
        let mut state: State = State::default();
        state.side_one.attack_boost = 2;
        state.side_one.speed_boost = 5;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: -2,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: -5,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_with_disabled_move() {
        let mut state: State = State::default();
        state.side_one.get_active().moves.m0 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m1 = Move {
            id: Choices::NONE,
            disabled: false,
            pp: 32,
            ..Default::default()
        };

        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M0,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_with_multiple_disabled_moves() {
        let mut state: State = State::default();
        state.side_one.get_active().moves.m0 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m1 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m2 = Move {
            id: Choices::NONE,
            disabled: false,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m3 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M0,
                }),
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M1,
                }),
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M3,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_functionality_with_a_prior_instruction() {
        let mut state: State = State::default();
        let mut incoming_instructions = StateInstructions::default();
        let mut choice = Choice {
            ..Default::default()
        };

        choice.switch_id = PokemonIndex::P1;
        incoming_instructions
            .instruction_list
            .push(Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 1,
            }));

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switch_with_regenerator() {
        let mut state: State = State::default();
        state.side_one.get_active().hp -= 10;
        state.side_one.get_active().ability = Abilities::REGENERATOR;
        state.side_one.get_active().base_ability = Abilities::REGENERATOR;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 10,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switch_with_regenerator_plus_move_enabling() {
        let mut state: State = State::default();
        state.side_one.get_active().moves.m0 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m1 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m2 = Move {
            id: Choices::NONE,
            disabled: false,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m3 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().hp -= 10;
        state.side_one.get_active().ability = Abilities::REGENERATOR;
        state.side_one.get_active().base_ability = Abilities::REGENERATOR;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M0,
                }),
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M1,
                }),
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M3,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 10,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switch_with_regenerator_but_no_damage_taken() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::REGENERATOR;
        state.side_one.get_active().base_ability = Abilities::REGENERATOR;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_fainted_pokemon_with_regenerator_does_not_heal() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::REGENERATOR;
        state.side_one.get_active().base_ability = Abilities::REGENERATOR;
        state.side_one.get_active().hp = 0;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_regenerator_only_heals_one_third() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::REGENERATOR;
        state.side_one.get_active().base_ability = Abilities::REGENERATOR;
        state.side_one.get_active().hp = 3;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 33,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_naturalcure() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::NATURALCURE;
        state.side_one.get_active().base_ability = Abilities::NATURALCURE;
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::PARALYZE,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_naturalcure_with_no_status() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::NATURALCURE;
        state.side_one.get_active().base_ability = Abilities::NATURALCURE;
        state.side_one.get_active().status = PokemonStatus::NONE;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stealthrock() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: state.side_one.get_active().hp / 8,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_resisted_stealthrock() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_one.pokemon[PokemonIndex::P1].types = (PokemonType::GROUND, PokemonType::NORMAL);
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: state.side_one.get_active().hp / 16,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stealthrock_does_not_overkill() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_one.pokemon[PokemonIndex::P1].hp = 5;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 5,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stickyweb() {
        let mut state: State = State::default();
        state.side_one.side_conditions.sticky_web = 1;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: -1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stickyweb_with_heavydutyboots() {
        let mut state: State = State::default();
        state.side_one.side_conditions.sticky_web = 1;
        state.side_one.pokemon[PokemonIndex::P1].item = Items::HEAVYDUTYBOOTS;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stickyweb_with_contrary() {
        let mut state: State = State::default();
        state.side_one.side_conditions.sticky_web = 1;
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::CONTRARY;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: 1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_single_layer_toxicspikes() {
        let mut state: State = State::default();
        state.side_one.side_conditions.toxic_spikes = 1;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P1,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::POISON,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_double_layer_toxicspikes() {
        let mut state: State = State::default();
        state.side_one.side_conditions.toxic_spikes = 2;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P1,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::TOXIC,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_double_layer_toxicspikes_as_flying_type() {
        let mut state: State = State::default();
        state.side_one.side_conditions.toxic_spikes = 2;
        state.side_one.pokemon[PokemonIndex::P1].types.0 = PokemonType::FLYING;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_double_layer_toxicspikes_as_poison_and_flying_type() {
        let mut state: State = State::default();
        state.side_one.side_conditions.toxic_spikes = 2;
        state.side_one.pokemon[PokemonIndex::P1].types.0 = PokemonType::FLYING;
        state.side_one.pokemon[PokemonIndex::P1].types.1 = PokemonType::POISON;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_in_with_intimidate() {
        let mut state: State = State::default();
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideTwo,
                    stat: PokemonBoostableStat::Attack,
                    amount: -1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_in_with_intimidate_when_opponent_is_already_lowest_atk_boost() {
        let mut state: State = State::default();
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
        state.side_two.attack_boost = -6;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_in_with_intimidate_versus_clearbody() {
        let mut state: State = State::default();
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
        state.side_two.get_active().ability = Abilities::CLEARBODY;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_double_layer_toxicspikes_as_poison_type() {
        let mut state: State = State::default();
        state.side_one.pokemon[PokemonIndex::P1].types.0 = PokemonType::POISON;
        state.side_one.side_conditions.toxic_spikes = 2;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicSpikes,
                    amount: -2,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stealthrock_and_spikes_does_not_overkill() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_one.side_conditions.spikes = 1;
        state.side_one.pokemon[PokemonIndex::P1].hp = 15;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 12,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 3,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stealthrock_and_multiple_layers_of_spikes_does_not_overkill() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_one.side_conditions.spikes = 3;
        state.side_one.pokemon[PokemonIndex::P1].hp = 25;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 12,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 13,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_two_layers_of_spikes() {
        let mut state: State = State::default();
        state.side_one.side_conditions.spikes = 2;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 16,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_three_layers_of_spikes() {
        let mut state: State = State::default();
        state.side_one.side_conditions.spikes = 3;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 25,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_healthy_pokemon_with_no_prior_instructions() {
        let mut state = State::default();
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions::default();

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            &mut vec![],
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_rest_turns_at_3_with_no_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().rest_turns = 3;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::DecrementRestTurns(
                DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                },
            )],
        };

        let expected_frozen_instructions: &mut Vec<StateInstructions> = &mut vec![];

        let frozen_instructions = &mut vec![];
        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_rest_turns_at_2_with_no_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().rest_turns = 2;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::DecrementRestTurns(
                DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                },
            )],
        };

        let expected_frozen_instructions: &mut Vec<StateInstructions> = &mut vec![];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_paralyzed_pokemon_with_no_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: (1.0 - FULLY_PARALYZED_CHANCE) * 100.0,
            instruction_list: vec![],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: FULLY_PARALYZED_CHANCE * 100.0,
            instruction_list: vec![],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_confused_pokemon_with_no_prior_instructions() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0 * (1.0 - HIT_SELF_IN_CONFUSION_CHANCE),
            instruction_list: vec![Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::CONFUSION,
                    amount: 1,
                },
            )],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: 100.0 * (HIT_SELF_IN_CONFUSION_CHANCE),
            instruction_list: vec![
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 32,
                }),
            ],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_confused_pokemon_with_prior_instruction() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);
        let mut incoming_instructions = StateInstructions::default();
        incoming_instructions.instruction_list = vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideOne,
            damage_amount: 1,
        })];

        let expected_instructions = StateInstructions {
            percentage: 100.0 * (1.0 - HIT_SELF_IN_CONFUSION_CHANCE),
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
            ],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: 100.0 * HIT_SELF_IN_CONFUSION_CHANCE,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 32,
                }),
            ],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_confused_pokemon_with_prior_instruction_does_not_overkill() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);
        let mut incoming_instructions = StateInstructions::default();
        state.side_one.get_active().hp = 2;
        incoming_instructions.instruction_list = vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideOne,
            damage_amount: 1,
        })];

        let expected_instructions = StateInstructions {
            percentage: 100.0 * (1.0 - HIT_SELF_IN_CONFUSION_CHANCE),
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
            ],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: 100.0 * HIT_SELF_IN_CONFUSION_CHANCE,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 2,
                }),
            ],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_frozen_pokemon_with_no_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::FREEZE;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: THAW_CHANCE * 100.0,
            instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: state.side_one.active_index,
                old_status: PokemonStatus::FREEZE,
                new_status: PokemonStatus::NONE,
            })],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: (1.0 - THAW_CHANCE) * 100.0,
            instruction_list: vec![],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_asleep_pokemon_with_no_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().sleep_turns = MAX_SLEEP_TURNS;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: state.side_one.active_index,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 0,
                    previous_turns: MAX_SLEEP_TURNS,
                }),
            ],
        };

        let expected_frozen_instructions: &mut Vec<StateInstructions> = &mut vec![];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_asleep_waking_up_and_confused() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().sleep_turns = MAX_SLEEP_TURNS;
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0 * (1.0 - HIT_SELF_IN_CONFUSION_CHANCE),
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: state.side_one.active_index,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 0,
                    previous_turns: MAX_SLEEP_TURNS,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
            ],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: 100.0 * HIT_SELF_IN_CONFUSION_CHANCE,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: state.side_one.active_index,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 0,
                    previous_turns: MAX_SLEEP_TURNS,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 32,
                }),
            ],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_asleep_pokemon_waking_up_with_1_rest_turn() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().rest_turns = 1;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: state.side_one.active_index,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                }),
            ],
        };

        let expected_frozen_instructions: &mut Vec<StateInstructions> = &mut vec![];
        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_asleep_pokemon_staying_asleep_with_two_rest_turns() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().rest_turns = 1;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: state.side_one.active_index,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                }),
            ],
        };

        let expected_frozen_instructions: &mut Vec<StateInstructions> = &mut vec![];
        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_paralyzed_pokemon_preserves_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        let mut incoming_instructions = StateInstructions::default();
        incoming_instructions.instruction_list = vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideOne,
            damage_amount: 1,
        })];

        let expected_instructions = StateInstructions {
            percentage: (1.0 - FULLY_PARALYZED_CHANCE) * 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 1,
            })],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: FULLY_PARALYZED_CHANCE * 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 1,
            })],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_basic_side_two_moves_first() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_custap_berry_when_less_than_25_percent_activates() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().item = Items::CUSTAPBERRY;
        state.side_one.get_active().hp = 24;
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_quarkdrivespe_boost_works() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::QUARKDRIVESPE);
        state.side_one.get_active().hp = 24;
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_protosynthesisspe_boost_works() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::PROTOSYNTHESISSPE);
        state.side_one.get_active().hp = 24;
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_custap_berry_when_greater_than_25_percent_does_not_activate() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().item = Items::CUSTAPBERRY;
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_custap_berry_does_not_matter_when_opponent_uses_increased_priority_move() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        state.side_one.get_active().item = Items::CUSTAPBERRY;
        state.side_one.get_active().hp = 24;
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_slowstart_halves_effective_speed() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SLOWSTART);

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_basic_side_one_moves_first() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().speed = 101;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_paralysis_reduces_effective_speed() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();

        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        state.side_one.get_active().speed = 101;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    #[cfg(any(
        feature = "gen7",
        feature = "gen8",
        feature = "gen9",
        feature = "champions"
    ))]
    fn test_later_gen_speed_cutting_in_half() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        state.side_one.get_active().speed = 100;

        assert_eq!(50, get_effective_speed(&state, &SideReference::SideOne))
    }

    #[test]
    #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
    fn test_earlier_gen_speed_cutting_by_75_percent() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        state.side_one.get_active().speed = 100;

        assert_eq!(25, get_effective_speed(&state, &SideReference::SideOne))
    }

    #[test]
    fn test_choicescarf_multiplying_speed() {
        let mut state = State::default();
        state.side_one.get_active().speed = 100;
        state.side_one.get_active().item = Items::CHOICESCARF;

        assert_eq!(150, get_effective_speed(&state, &SideReference::SideOne))
    }

    #[test]
    fn test_iron_ball_halving_speed() {
        let mut state = State::default();
        state.side_one.get_active().speed = 100;
        state.side_one.get_active().item = Items::IRONBALL;

        assert_eq!(50, get_effective_speed(&state, &SideReference::SideOne))
    }

    #[test]
    fn test_speed_tie_goes_to_side_two() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SpeedTie,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_higher_priority_ignores_speed_diff() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_side_two_higher_priority_ignores_speed_diff() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        state.side_one.get_active().speed = 101;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_both_higher_priority_defaults_back_to_speed() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        state.side_one.get_active().speed = 101;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_switch_always_goes_first() {
        let mut state = State::default();
        let mut side_one_choice = MOVES.get(&Choices::SPLASH).unwrap().to_owned();
        side_one_choice.category = MoveCategory::Switch;
        let side_two_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        state.side_one.get_active().speed = 99;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_double_switch_checks_higher_speed() {
        let mut state = State::default();
        let mut side_one_choice = MOVES.get(&Choices::SPLASH).unwrap().to_owned();
        side_one_choice.category = MoveCategory::Switch;
        let mut side_two_choice = MOVES.get(&Choices::SPLASH).unwrap().to_owned();
        side_two_choice.category = MoveCategory::Switch;

        state.side_one.get_active().speed = 99;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_pursuit_goes_before_switch() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::PURSUIT).unwrap().to_owned();
        let mut side_two_choice = MOVES.get(&Choices::SPLASH).unwrap().to_owned();
        side_two_choice.category = MoveCategory::Switch;

        state.side_one.get_active().speed = 50;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                (None, None),
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_end_of_turn_hail_damage() {
        let mut state = State::default();
        state.weather.weather_type = Weather::HAIL;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 6,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 6,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_end_of_turn_hail_damage_against_ice_type() {
        let mut state = State::default();
        state.weather.weather_type = Weather::HAIL;
        state.side_two.get_active().types.0 = PokemonType::ICE;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 6,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_end_of_turn_sand_damage() {
        let mut state = State::default();
        state.weather.weather_type = Weather::SAND;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 6,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 6,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_end_of_turn_sand_damage_against_ground_type() {
        let mut state = State::default();
        state.weather.weather_type = Weather::SAND;
        state.side_two.get_active().types.0 = PokemonType::GROUND;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,

            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 6,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_hail_does_not_overkill() {
        let mut state = State::default();
        state.weather.weather_type = Weather::HAIL;
        state.side_one.get_active().hp = 3;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 6,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 3,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_fainted_pkmn_does_not_take_hail_dmg() {
        let mut state = State::default();
        state.weather.weather_type = Weather::HAIL;
        state.side_one.get_active().hp = 0;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 6,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    #[cfg(not(feature = "gen4"))]
    fn test_wished_pokemon_gets_healed() {
        let mut state = State::default();
        state.side_one.wish = (1, 5);
        state.side_one.get_active().hp = 50;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 5,
                }),
                Instruction::DecrementWish(DecrementWishInstruction {
                    side_ref: SideReference::SideOne,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_wish_does_not_overheal() {
        let mut state = State::default();
        state.side_one.wish = (1, 50);
        state.side_one.get_active().hp = 95;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 5,
                }),
                Instruction::DecrementWish(DecrementWishInstruction {
                    side_ref: SideReference::SideOne,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_wish_does_nothing_when_maxhp() {
        let mut state = State::default();
        state.side_one.wish = (1, 50);
        state.side_one.get_active().hp = 100;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::DecrementWish(DecrementWishInstruction {
                side_ref: SideReference::SideOne,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_wish_does_nothing_when_fainted() {
        let mut state = State::default();
        state.side_one.wish = (1, 50);
        state.side_one.get_active().hp = 0;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::DecrementWish(DecrementWishInstruction {
                side_ref: SideReference::SideOne,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_wish_at_2_does_not_heal() {
        let mut state = State::default();
        state.side_one.wish = (2, 50);
        state.side_one.get_active().hp = 95;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::DecrementWish(DecrementWishInstruction {
                side_ref: SideReference::SideOne,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leftovers_heals_at_end_of_turn() {
        let mut state = State::default();
        state.side_one.get_active().hp = 50;
        state.side_one.get_active().item = Items::LEFTOVERS;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 6,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leftovers_does_not_overheal() {
        let mut state = State::default();
        state.side_one.get_active().hp = 99;
        state.side_one.get_active().item = Items::LEFTOVERS;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 1,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leftovers_generates_no_instruction_at_maxhp() {
        let mut state = State::default();
        state.side_one.get_active().hp = 100;
        state.side_one.get_active().item = Items::LEFTOVERS;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leftovers_generates_no_instruction_when_fainted() {
        let mut state = State::default();
        state.side_one.get_active().hp = 0;
        state.side_one.get_active().item = Items::LEFTOVERS;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_blacksludge_heal_as_poison_type() {
        let mut state = State::default();
        state.side_one.get_active().hp = 50;
        state.side_one.get_active().item = Items::BLACKSLUDGE;
        state.side_one.get_active().types.0 = PokemonType::POISON;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 6,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_blacksludge_damage_as_non_poison_type() {
        let mut state = State::default();
        state.side_one.get_active().hp = 50;
        state.side_one.get_active().item = Items::BLACKSLUDGE;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_blacksludge_does_not_overheal() {
        let mut state = State::default();
        state.side_one.get_active().hp = 99;
        state.side_one.get_active().item = Items::BLACKSLUDGE;
        state.side_one.get_active().types.0 = PokemonType::POISON;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 1,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_flameorb_end_of_turn_burn() {
        let mut state = State::default();
        state.side_one.get_active().item = Items::FLAMEORB;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::BURN,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_fire_type_cannot_be_burned_by_flameorb() {
        let mut state = State::default();
        state.side_one.get_active().item = Items::FLAMEORB;
        state.side_one.get_active().types.0 = PokemonType::FIRE;
        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_toxicorb_applies_status() {
        let mut state = State::default();
        state.side_one.get_active().item = Items::TOXICORB;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::TOXIC,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_toxicorb_does_not_apply_to_poison_type() {
        let mut state = State::default();
        state.side_one.get_active().item = Items::TOXICORB;
        state.side_one.get_active().types.0 = PokemonType::POISON;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_poisonheal_heals_at_end_of_turn() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::POISONHEAL;
        state.side_one.get_active().status = PokemonStatus::POISON;
        state.side_one.get_active().hp = 50;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_poisonheal_while_toxiced_still_increases_toxic_count() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::POISONHEAL;
        state.side_one.get_active().status = PokemonStatus::TOXIC;
        state.side_one.get_active().hp = 50;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicCount,
                    amount: 1,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 12,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_poisonheal_does_not_overheal() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::POISONHEAL;
        state.side_one.get_active().status = PokemonStatus::POISON;
        state.side_one.get_active().hp = 99;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 1,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_poisonheal_does_nothing_at_maxhp() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::POISONHEAL;
        state.side_one.get_active().status = PokemonStatus::POISON;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_speedboost() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::SPEEDBOOST;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Speed,
                amount: 1,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_speedboost_does_not_boost_beyond_6() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::SPEEDBOOST;
        state.side_one.speed_boost = 6;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_end_of_turn_poison_damage() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::POISON;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_poison_damage_does_not_overkill() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::POISON;
        state.side_one.get_active().hp = 5;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 5,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    #[cfg(any(
        feature = "gen9",
        feature = "gen8",
        feature = "gen7",
        feature = "champions"
    ))]
    fn test_end_of_turn_burn_damage() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::BURN;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 6,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
    fn test_early_generation_burn_one_eigth() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::BURN;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_burn_damage_does_not_overkill() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::BURN;
        state.side_one.get_active().hp = 5;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 5,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_burn_damage_ignored_if_has_magicguard() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::BURN;
        state.side_one.get_active().ability = Abilities::MAGICGUARD;
        state.side_one.get_active().hp = 5;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_first_toxic_damage() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::TOXIC;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 6,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicCount,
                    amount: 1,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leechseed_sap() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
        state.side_one.get_active().hp = 50;
        state.side_two.get_active().hp = 50;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 12,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideTwo,
                    heal_amount: 12,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leechseed_sap_does_not_heal_if_receiving_side_is_maxhp() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
        state.side_one.get_active().hp = 50;
        state.side_two.get_active().hp = 100;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leechseed_sap_does_not_overkill() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
        state.side_one.get_active().hp = 5;
        state.side_two.get_active().hp = 50;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 5,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideTwo,
                    heal_amount: 5,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leechseed_sap_does_not_overheal() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
        state.side_one.get_active().hp = 50;
        state.side_two.get_active().hp = 95;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 12,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideTwo,
                    heal_amount: 5,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_protect_volatile_being_removed() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::PROTECT);

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::PROTECT,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Protect,
                    amount: 1,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_protect_side_condition_being_removed() {
        let mut state = State::default();
        state.side_one.side_conditions.protect = 2;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Protect,
                    amount: -2,
                },
            )],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_roost_vs_removal() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::ROOST);

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::ROOST,
                },
            )],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn timed_disable_blocks_the_recorded_move_and_expires() {
        let mut state = State::default();
        let mut ins = StateInstructions::default();
        let index = PokemonMoveIndex::M1;
        state.side_two.get_active().moves[&index].id = Choices::TACKLE;
        state.side_two.get_active().moves[&index].pp = 10;
        state.side_two.last_used_move = LastUsedMove::Move(index);
        let mut disable = MOVES[&Choices::DISABLE].clone();
        disable.first_move = true;
        get_instructions_from_volatile_statuses(
            &mut state,
            &disable,
            &VolatileStatus {
                target: MoveTarget::Opponent,
                volatile_status: PokemonVolatileStatus::DISABLE,
            },
            &SideReference::SideOne,
            &mut ins,
        );
        assert!(state
            .side_two
            .volatile_statuses
            .contains(&PokemonVolatileStatus::DISABLE));
        let mut tackle = MOVES[&Choices::TACKLE].clone();
        tackle.move_index = index;
        assert!(actor_cannot_move(&state.side_two, &tackle));
        assert_eq!(state.side_two.volatile_status_durations.timed[0], 0x14);
        for _ in 0..4 {
            tick_timed_volatiles(&mut state.side_two, SideReference::SideTwo, &mut ins);
        }
        assert!(!actor_cannot_move(&state.side_two, &tackle));
        assert!(!state
            .side_two
            .volatile_statuses
            .contains(&PokemonVolatileStatus::DISABLE));
        state.reverse_instructions(&ins.instruction_list);
        assert_eq!(state.side_two.volatile_status_durations.timed[0], 0);
    }

    #[test]
    fn timed_healing_sound_and_field_volatiles_expire() {
        for (move_id, status, duration) in [
            (Choices::PSYCHICNOISE, PokemonVolatileStatus::HEALBLOCK, 2),
            (Choices::HEALBLOCK, PokemonVolatileStatus::HEALBLOCK, 5),
            (Choices::THROATCHOP, PokemonVolatileStatus::THROATCHOP, 2),
            (Choices::MAGNETRISE, PokemonVolatileStatus::MAGNETRISE, 5),
            (Choices::EMBARGO, PokemonVolatileStatus::EMBARGO, 5),
        ] {
            let mut state = State::default();
            let mut ins = StateInstructions::default();
            let choice = MOVES[&move_id].clone();
            get_instructions_from_volatile_statuses(
                &mut state,
                &choice,
                &VolatileStatus {
                    target: MoveTarget::Opponent,
                    volatile_status: status,
                },
                &SideReference::SideOne,
                &mut ins,
            );
            for _ in 0..duration {
                assert!(state.side_two.volatile_statuses.contains(&status));
                tick_timed_volatiles(&mut state.side_two, SideReference::SideTwo, &mut ins);
            }
            assert!(!state.side_two.volatile_statuses.contains(&status));
            state.reverse_instructions(&ins.instruction_list);
            assert!(!state.side_two.volatile_statuses.contains(&status));
        }
    }

    #[test]
    fn timed_trap_branches_and_expires_before_damage() {
        let mut state = State::default();
        let mut ins = StateInstructions::default();
        let choice = MOVES[&Choices::FIRESPIN].clone();
        get_instructions_from_volatile_statuses(
            &mut state,
            &choice,
            &VolatileStatus {
                target: MoveTarget::Opponent,
                volatile_status: PokemonVolatileStatus::PARTIALLYTRAPPED,
            },
            &SideReference::SideOne,
            &mut ins,
        );
        let branches = expand_random_volatile_durations(vec![ins.clone()]);
        assert_eq!(branches.len(), if cfg!(feature = "gen4") { 4 } else { 2 });
        state.reverse_instructions(&ins.instruction_list);
        state.apply_instructions(&branches[0].instruction_list);
        let turns = state.side_two.volatile_status_durations.timed[5];
        let mut residual = StateInstructions::default();
        for _ in 0..turns - 1 {
            tick_timed_volatile(
                &mut state.side_two,
                SideReference::SideTwo,
                PokemonVolatileStatus::PARTIALLYTRAPPED,
                &mut residual,
            );
        }
        assert!(state
            .side_two
            .volatile_statuses
            .contains(&PokemonVolatileStatus::PARTIALLYTRAPPED));
        tick_timed_volatile(
            &mut state.side_two,
            SideReference::SideTwo,
            PokemonVolatileStatus::PARTIALLYTRAPPED,
            &mut residual,
        );
        assert!(!state
            .side_two
            .volatile_statuses
            .contains(&PokemonVolatileStatus::PARTIALLYTRAPPED));
    }

    #[test]
    fn test_partiallytrapped_damage() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::PARTIALLYTRAPPED);

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        #[cfg(any(feature = "gen4", feature = "gen5"))]
        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 6,
            })],
        };

        #[cfg(any(
            feature = "gen6",
            feature = "gen7",
            feature = "gen8",
            feature = "gen9",
            feature = "champions"
        ))]
        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_saltcure_on_water_type_damage() {
        let mut state = State::default();
        state.side_one.get_active().types.0 = PokemonType::WATER;
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::SALTCURE);

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_damage = (2.0 * (100.0 / SALT_CURE_DAMAGE_DIVISOR)) as i16;
        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: expected_damage,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_chance_to_wake_up_with_no_turns_asleep_is_0() {
        assert_eq!(0.0, chance_to_wake_up(0));
    }

    #[test]
    #[cfg(any(feature = "gen4"))]
    fn test_gen4_25_percent_to_wake_after_1_sleep_turn() {
        assert_eq!(0.25, chance_to_wake_up(1));
    }

    #[test]
    #[cfg(any(feature = "gen4"))]
    fn test_gen4_100_percent_to_wake_after_4_sleep_turn() {
        assert_eq!(1.0, chance_to_wake_up(4));
    }
}
