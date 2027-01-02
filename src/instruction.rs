use crate::choices::{Choices, MoveCategory};
use crate::engine::items::Items;
use crate::engine::state::{PokemonVolatileStatus, Terrain, Weather};
#[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
use crate::pokemon::PokemonName;
#[cfg(feature = "gen1")]
use crate::state::PartialTrapLock;
use crate::state::{
    LastUsedMove, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonSideCondition,
    PokemonStatus, PokemonType, SideReference,
};
use std::fmt;
use std::fmt::Formatter;

#[derive(PartialEq, Clone)]
pub struct StateInstructions {
    pub percentage: f32,
    pub instruction_list: Vec<Instruction>,
}

impl Default for StateInstructions {
    fn default() -> StateInstructions {
        StateInstructions {
            percentage: 100.0,
            instruction_list: Vec::with_capacity(4),
        }
    }
}

impl fmt::Debug for StateInstructions {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        let mut final_string = format!("\n\tPercentage: {}\n\tInstructions:", self.percentage);
        for i in self.instruction_list.iter() {
            final_string.push_str(format!("\n\t\t{:?}", i).as_str());
        }
        write!(f, "{}\n", final_string)
    }
}

impl StateInstructions {
    #[cfg(feature = "doubles")]
    pub(crate) fn mark_set_boosts(&mut self, start: usize) {
        for instruction in &mut self.instruction_list[start..] {
            if let Instruction::Boost(boost) = instruction {
                *instruction = Instruction::SetBoost(boost.clone());
            }
        }
    }

    pub fn update_percentage(&mut self, modifier: f32) {
        self.percentage *= modifier;
    }
}

#[derive(PartialEq, Clone)]
pub enum Instruction {
    Switch(SwitchInstruction),
    ApplyVolatileStatus(ApplyVolatileStatusInstruction),
    RemoveVolatileStatus(RemoveVolatileStatusInstruction),
    ChangeStatus(ChangeStatusInstruction),
    Heal(HealInstruction),
    Damage(DamageInstruction),
    Boost(BoostInstruction),
    #[cfg(feature = "doubles")]
    SetBoost(BoostInstruction),
    ChangeSideCondition(ChangeSideConditionInstruction),
    ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction),
    ChangeWeather(ChangeWeather),
    DecrementWeatherTurnsRemaining,
    ChangeTerrain(ChangeTerrain),
    DecrementTerrainTurnsRemaining,
    #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
    Transform(Box<TransformInstruction>),
    ChangeType(ChangeType),
    ChangeAbility(ChangeAbilityInstruction),
    ChangeBaseAbility(ChangeAbilityInstruction),
    ChangeItem(ChangeItemInstruction),
    ChangeAttack(ChangeStatInstruction),
    ChangeDefense(ChangeStatInstruction),
    ChangeSpecialAttack(ChangeStatInstruction),
    ChangeSpecialDefense(ChangeStatInstruction),
    ChangeSpeed(ChangeStatInstruction),
    DisableMove(DisableMoveInstruction),
    EnableMove(EnableMoveInstruction),
    ChangeWish(ChangeWishInstruction),
    DecrementWish(DecrementWishInstruction),
    SetFutureSight(SetFutureSightInstruction),
    DecrementFutureSight(DecrementFutureSightInstruction),
    DamageSubstitute(DamageInstruction),
    DecrementRestTurns(DecrementRestTurnsInstruction),
    SetRestTurns(SetSleepTurnsInstruction),
    SetSleepTurns(SetSleepTurnsInstruction),
    ChangeSubstituteHealth(ChangeSubsituteHealthInstruction),
    FormeChange(FormeChangeInstruction),
    SetSideOneMoveSecondSwitchOutMove(SetSecondMoveSwitchOutMoveInstruction),
    SetSideTwoMoveSecondSwitchOutMove(SetSecondMoveSwitchOutMoveInstruction),
    ToggleBatonPassing(ToggleBatonPassingInstruction),
    ToggleShedTailing(ToggleShedTailingInstruction),
    SetLastUsedMove(SetLastUsedMoveInstruction),
    ChangeDamageDealtDamage(ChangeDamageDealtDamageInstruction),
    ChangeDamageDealtMoveCatagory(ChangeDamageDealtMoveCategoryInstruction),
    ToggleDamageDealtHitSubstitute(ToggleDamageDealtHitSubstituteInstruction),
    DecrementPP(DecrementPPInstruction),
    ToggleTrickRoom(ToggleTrickRoomInstruction),
    DecrementTrickRoomTurnsRemaining,
    ToggleSideOneForceSwitch,
    ToggleSideTwoForceSwitch,
    ToggleTerastallized(ToggleTerastallizedInstruction),
    ToggleMegaEvolved(ToggleMegaEvolvedInstruction),
    #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
    TeamPreviewFaintIndex(SideReference, PokemonIndex, PokemonName, i16),
    ToggleTeamPreview,
    #[cfg(any(feature = "gen2", feature = "gen3"))]
    ToggleEndOfTurnPending,
    #[cfg(feature = "gen1")]
    ChangePartialTrapLock(ChangePartialTrapLockInstruction),
    #[cfg(feature = "doubles")]
    ChangeSideOneDamageReceived([u16; 2]),
    #[cfg(feature = "doubles")]
    ChangeSideTwoDamageReceived([u16; 2]),
    #[cfg(feature = "doubles")]
    SwapSlots(SideReference),
    #[cfg(feature = "doubles")]
    SetSavedMoveTarget(SetSavedMoveTargetInstruction),
}

impl fmt::Debug for Instruction {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            Instruction::Switch(s) => {
                write!(
                    f,
                    "Switch {:?}: {:?} -> {:?}",
                    s.side_ref, s.previous_index, s.next_index
                )
            }
            Instruction::ApplyVolatileStatus(a) => {
                write!(
                    f,
                    "ApplyVolatileStatus {:?}: {:?}",
                    a.side_ref, a.volatile_status
                )
            }
            Instruction::RemoveVolatileStatus(r) => {
                write!(
                    f,
                    "RemoveVolatileStatus {:?}: {:?}",
                    r.side_ref, r.volatile_status
                )
            }
            Instruction::ChangeStatus(c) => {
                write!(
                    f,
                    "ChangeStatus {:?}-{:?}: {:?} -> {:?}",
                    c.side_ref, c.pokemon_index, c.old_status, c.new_status
                )
            }
            Instruction::Heal(h) => {
                write!(f, "Heal {:?}: {:?}", h.side_ref, h.heal_amount)
            }
            Instruction::Damage(d) => {
                write!(f, "Damage {:?}: {}", d.side_ref, d.damage_amount)
            }
            #[cfg(feature = "doubles")]
            Instruction::SetBoost(b) => Instruction::Boost(b.clone()).fmt(f),
            Instruction::Boost(b) => {
                write!(f, "Boost {:?} {:?}: {:?}", b.side_ref, b.stat, b.amount)
            }
            Instruction::ChangeSideCondition(c) => {
                write!(
                    f,
                    "ChangeSideCondition {:?} {:?}: {:?}",
                    c.side_ref, c.side_condition, c.amount
                )
            }
            Instruction::ChangeVolatileStatusDuration(c) => {
                write!(
                    f,
                    "ChangeVolatileStatusDuration {:?} {:?}: {:?}",
                    c.side_ref, c.volatile_status, c.amount
                )
            }
            Instruction::ChangeWeather(c) => {
                write!(
                    f,
                    "ChangeWeather: {:?},{:?} -> {:?},{:?}",
                    c.previous_weather,
                    c.previous_weather_turns_remaining,
                    c.new_weather,
                    c.new_weather_turns_remaining
                )
            }
            Instruction::DecrementWeatherTurnsRemaining => {
                write!(f, "DecrementWeatherTurnsRemaining",)
            }
            Instruction::ChangeTerrain(c) => {
                write!(
                    f,
                    "ChangeTerrain: {:?},{:?} -> {:?},{:?}",
                    c.previous_terrain,
                    c.previous_terrain_turns_remaining,
                    c.new_terrain,
                    c.new_terrain_turns_remaining
                )
            }
            Instruction::DecrementTerrainTurnsRemaining => {
                write!(f, "DecrementTerrainTurnsRemaining",)
            }
            #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
            Instruction::Transform(t) => {
                write!(
                    f,
                    "Transform {:?}: {:?} -> {:?}",
                    t.side_ref, t.old.id, t.new.id
                )
            }
            Instruction::ChangeType(c) => {
                write!(
                    f,
                    "ChangeType {:?}: {:?} -> {:?}",
                    c.side_ref, c.old_types, c.new_types
                )
            }
            Instruction::ChangeAbility(c) => {
                write!(f, "ChangeAbility {:?}: {:?}", c.side_ref, c.ability_change)
            }
            Instruction::ChangeBaseAbility(c) => {
                write!(
                    f,
                    "ChangeBaseAbility {:?}: {:?}",
                    c.side_ref, c.ability_change
                )
            }
            Instruction::ChangeItem(c) => {
                write!(
                    f,
                    "ChangeItem {:?}: {:?} -> {:?}",
                    c.side_ref, c.current_item, c.new_item
                )
            }
            Instruction::ChangeAttack(c) => {
                write!(f, "ChangeAttack {:?}: {}", c.side_ref, c.amount)
            }
            Instruction::ChangeDefense(c) => {
                write!(f, "ChangeDefense {:?}: {}", c.side_ref, c.amount)
            }
            Instruction::ChangeSpecialAttack(c) => {
                write!(f, "ChangeSpecialAttack {:?}: {}", c.side_ref, c.amount)
            }
            Instruction::ChangeSpecialDefense(c) => {
                write!(f, "ChangeSpecialDefense {:?}: {}", c.side_ref, c.amount)
            }
            Instruction::ChangeSpeed(c) => {
                write!(f, "ChangeSpeed {:?}: {}", c.side_ref, c.amount)
            }
            Instruction::DisableMove(d) => {
                write!(f, "DisableMove {:?}: {:?}", d.side_ref, d.move_index)
            }
            Instruction::EnableMove(e) => {
                write!(f, "EnableMove {:?}: {:?}", e.side_ref, e.move_index)
            }
            Instruction::ChangeWish(s) => {
                write!(f, "SetWish {:?}: {:?}", s.side_ref, s.wish_amount_change)
            }
            Instruction::DecrementWish(d) => {
                write!(f, "DecrementWish {:?}", d.side_ref)
            }
            Instruction::SetFutureSight(s) => {
                write!(
                    f,
                    "SetFutureSight {:?}: {:?} -> {:?}",
                    s.side_ref, s.previous_pokemon_index, s.pokemon_index
                )
            }
            Instruction::DecrementFutureSight(d) => {
                write!(f, "DecrementFutureSight {:?}", d.side_ref)
            }
            Instruction::DamageSubstitute(d) => {
                write!(
                    f,
                    "DamageSubstitute {:?}: {:?}",
                    d.side_ref, d.damage_amount
                )
            }
            Instruction::DecrementRestTurns(d) => {
                write!(f, "DecrementRestTurns {:?}", d.side_ref)
            }
            Instruction::SetRestTurns(s) => {
                write!(
                    f,
                    "SetRestTurns {:?}-{:?}: {:?} -> {:?}",
                    s.side_ref, s.pokemon_index, s.previous_turns, s.new_turns
                )
            }
            Instruction::SetSleepTurns(s) => {
                write!(
                    f,
                    "SetSleepTurns {:?}-{:?}: {:?} -> {:?}",
                    s.side_ref, s.pokemon_index, s.previous_turns, s.new_turns
                )
            }
            Instruction::ChangeSubstituteHealth(s) => {
                write!(
                    f,
                    "ChangeSubstituteHealth {:?}: {:?}",
                    s.side_ref, s.health_change,
                )
            }
            Instruction::FormeChange(s) => {
                write!(f, "FormeChange {:?} {}", s.side_ref, s.name_change)
            }
            Instruction::SetSideOneMoveSecondSwitchOutMove(s) => {
                write!(
                    f,
                    "SideOneMoveSecondSwitchOutMove: {:?} -> {:?}",
                    s.previous_choice, s.new_choice
                )
            }
            Instruction::SetSideTwoMoveSecondSwitchOutMove(s) => {
                write!(
                    f,
                    "SideTwoMoveSecondSwitchOutMove: {:?} -> {:?}",
                    s.previous_choice, s.new_choice
                )
            }
            Instruction::ToggleBatonPassing(s) => {
                write!(f, "ToggleBatonPassing {:?}", s.side_ref)
            }
            Instruction::ToggleShedTailing(s) => {
                write!(f, "ToggleShedTailing {:?}", s.side_ref)
            }
            Instruction::ToggleTerastallized(s) => {
                write!(f, "ToggleTerastallized {:?}", s.side_ref)
            }
            Instruction::ToggleMegaEvolved(s) => {
                write!(f, "ToggleMegaEvolved {:?}", s.side_ref)
            }
            Instruction::SetLastUsedMove(s) => {
                write!(
                    f,
                    "SetLastUsedMove {:?}: {:?} -> {:?}",
                    s.side_ref, s.previous_last_used_move, s.last_used_move
                )
            }
            Instruction::ChangeDamageDealtDamage(s) => {
                write!(
                    f,
                    "ChangeDamageDealtDamage {:?}: {:?}",
                    s.side_ref, s.damage_change
                )
            }
            Instruction::ChangeDamageDealtMoveCatagory(s) => {
                write!(
                    f,
                    "ChangeDamageDealtMoveCatagory {:?}: {:?} -> {:?}",
                    s.side_ref, s.previous_move_category, s.move_category
                )
            }
            Instruction::ToggleDamageDealtHitSubstitute(s) => {
                write!(f, "ToggleDamageDealtHitSubstitute {:?}", s.side_ref)
            }
            Instruction::DecrementPP(s) => {
                write!(
                    f,
                    "DecrementPP {:?}: {:?} {}",
                    s.side_ref, s.move_index, s.amount
                )
            }
            Instruction::ToggleTrickRoom(i) => {
                write!(
                    f,
                    "ToggleTrickRoom: {:?},{:?} -> {:?},{:?}",
                    i.currently_active,
                    i.previous_trickroom_turns_remaining,
                    !i.currently_active,
                    i.new_trickroom_turns_remaining,
                )
            }
            Instruction::DecrementTrickRoomTurnsRemaining => {
                write!(f, "DecrementTrickRoomTurnsRemaining")
            }
            Instruction::ToggleSideOneForceSwitch => {
                write!(f, "ToggleSideOneForceSwitch")
            }
            Instruction::ToggleSideTwoForceSwitch => {
                write!(f, "ToggleSideTwoForceSwitch")
            }
            #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
            Instruction::TeamPreviewFaintIndex(side_ref, index, previous_id, previous_hp) => {
                write!(
                    f,
                    "TeamPreviewFaintIndex: {:?}, {:?}, {:?}, {}",
                    side_ref, index, previous_id, previous_hp
                )
            }
            Instruction::ToggleTeamPreview => {
                write!(f, "ToggleTeamPreview")
            }
            #[cfg(any(feature = "gen2", feature = "gen3"))]
            Instruction::ToggleEndOfTurnPending => write!(f, "ToggleEndOfTurnPending"),
            #[cfg(feature = "gen1")]
            Instruction::ChangePartialTrapLock(c) => {
                write!(
                    f,
                    "ChangePartialTrapLock {:?}: slot and uses {}, damage {}",
                    c.side_ref, c.slot_and_uses_change, c.damage_change
                )
            }
            #[cfg(feature = "doubles")]
            Instruction::ChangeSideOneDamageReceived(change) => {
                write!(f, "ChangeDamageReceived SideOne {:?}", change)
            }
            #[cfg(feature = "doubles")]
            Instruction::ChangeSideTwoDamageReceived(change) => {
                write!(f, "ChangeDamageReceived SideTwo {:?}", change)
            }
            #[cfg(feature = "doubles")]
            Instruction::SwapSlots(side_ref) => {
                write!(f, "SwapSlots {:?}", side_ref)
            }
            #[cfg(feature = "doubles")]
            Instruction::SetSavedMoveTarget(s) => {
                write!(
                    f,
                    "{} {:?}: {:?} -> {:?}",
                    if s.last_used {
                        "SetLastMoveTarget"
                    } else {
                        "SetSavedMoveTarget"
                    },
                    s.side_ref,
                    s.previous_target,
                    s.new_target
                )
            }
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeDamageDealtDamageInstruction {
    pub side_ref: SideReference,
    pub damage_change: i16,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeDamageDealtMoveCategoryInstruction {
    pub side_ref: SideReference,
    pub move_category: MoveCategory,
    pub previous_move_category: MoveCategory,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ToggleDamageDealtHitSubstituteInstruction {
    pub side_ref: SideReference,
}

#[derive(Debug, PartialEq, Clone)]
pub struct DecrementPPInstruction {
    pub side_ref: SideReference,
    pub move_index: PokemonMoveIndex,
    pub amount: i8,
}

#[derive(Debug, PartialEq, Clone)]
pub struct SetLastUsedMoveInstruction {
    pub side_ref: SideReference,
    pub last_used_move: LastUsedMove,
    pub previous_last_used_move: LastUsedMove,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ToggleBatonPassingInstruction {
    pub side_ref: SideReference,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ToggleShedTailingInstruction {
    pub side_ref: SideReference,
}

#[derive(Debug, PartialEq, Clone)]
pub struct DecrementRestTurnsInstruction {
    pub side_ref: SideReference,
}

#[derive(Debug, PartialEq, Clone)]
pub struct SetSleepTurnsInstruction {
    pub side_ref: SideReference,
    pub pokemon_index: PokemonIndex,
    pub new_turns: i8,
    pub previous_turns: i8,
}

#[cfg(feature = "gen1")]
#[derive(Debug, PartialEq, Clone)]
pub struct ChangePartialTrapLockInstruction {
    pub side_ref: SideReference,
    pub slot_and_uses_change: i8,
    pub damage_change: i16,
}

#[cfg(feature = "gen1")]
impl ChangePartialTrapLockInstruction {
    pub fn between(
        side_ref: SideReference,
        previous_lock: Option<PartialTrapLock>,
        new_lock: Option<PartialTrapLock>,
    ) -> ChangePartialTrapLockInstruction {
        let (previous_slot_and_uses, previous_damage) = PartialTrapLock::pack(previous_lock);
        let (new_slot_and_uses, new_damage) = PartialTrapLock::pack(new_lock);
        ChangePartialTrapLockInstruction {
            side_ref,
            slot_and_uses_change: new_slot_and_uses - previous_slot_and_uses,
            damage_change: new_damage - previous_damage,
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct SetSecondMoveSwitchOutMoveInstruction {
    pub new_choice: Choices,
    pub previous_choice: Choices,
}

#[cfg(feature = "doubles")]
#[derive(Debug, PartialEq, Clone)]
pub struct SetSavedMoveTargetInstruction {
    pub side_ref: SideReference,
    pub last_used: bool,
    pub new_target: i8,
    pub previous_target: i8,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeWishInstruction {
    pub side_ref: SideReference,
    pub wish_amount_change: i16,
}

#[derive(Debug, PartialEq, Clone)]
pub struct DecrementWishInstruction {
    pub side_ref: SideReference,
}

#[derive(Debug, PartialEq, Clone)]
pub struct SetFutureSightInstruction {
    pub side_ref: SideReference,
    pub pokemon_index: PokemonIndex,
    pub previous_pokemon_index: PokemonIndex,
}

#[derive(Debug, PartialEq, Clone)]
pub struct DecrementFutureSightInstruction {
    pub side_ref: SideReference,
}

#[derive(Debug, PartialEq, Clone)]
pub struct EnableMoveInstruction {
    pub side_ref: SideReference,
    pub move_index: PokemonMoveIndex,
}

#[derive(Debug, PartialEq, Clone)]
pub struct DisableMoveInstruction {
    pub side_ref: SideReference,
    pub move_index: PokemonMoveIndex,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeItemInstruction {
    pub side_ref: SideReference,
    pub current_item: Items,
    pub new_item: Items,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeStatInstruction {
    pub side_ref: SideReference,
    pub amount: i16,
}

#[derive(Debug, PartialEq, Clone)]
pub struct HealInstruction {
    pub side_ref: SideReference,
    pub heal_amount: i16,
}

#[derive(Debug, PartialEq, Clone)]
pub struct DamageInstruction {
    pub side_ref: SideReference,
    pub damage_amount: i16,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeSubsituteHealthInstruction {
    pub side_ref: SideReference,
    pub health_change: i16,
}

#[derive(Debug, PartialEq, Clone)]
pub struct FormeChangeInstruction {
    pub side_ref: SideReference,

    pub name_change: i16,
}

#[derive(Debug, PartialEq, Clone)]
pub struct SwitchInstruction {
    pub side_ref: SideReference,
    pub previous_index: PokemonIndex,
    pub next_index: PokemonIndex,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeStatusInstruction {
    pub side_ref: SideReference,
    pub pokemon_index: PokemonIndex,
    pub old_status: PokemonStatus,
    pub new_status: PokemonStatus,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ApplyVolatileStatusInstruction {
    pub side_ref: SideReference,
    pub volatile_status: PokemonVolatileStatus,
}

#[derive(Debug, PartialEq, Clone)]
pub struct RemoveVolatileStatusInstruction {
    pub side_ref: SideReference,
    pub volatile_status: PokemonVolatileStatus,
}

#[derive(Debug, PartialEq, Clone)]
pub struct BoostInstruction {
    pub side_ref: SideReference,
    pub stat: PokemonBoostableStat,
    pub amount: i8,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeSideConditionInstruction {
    pub side_ref: SideReference,
    pub side_condition: PokemonSideCondition,
    pub amount: i8,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeVolatileStatusDurationInstruction {
    pub side_ref: SideReference,
    pub volatile_status: PokemonVolatileStatus,
    pub amount: i8,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeWeather {
    pub new_weather: Weather,
    pub new_weather_turns_remaining: i8,
    pub previous_weather: Weather,
    pub previous_weather_turns_remaining: i8,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeTerrain {
    pub new_terrain: Terrain,
    pub new_terrain_turns_remaining: i8,
    pub previous_terrain: Terrain,
    pub previous_terrain_turns_remaining: i8,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ToggleTrickRoomInstruction {
    pub currently_active: bool,
    pub new_trickroom_turns_remaining: i8,
    pub previous_trickroom_turns_remaining: i8,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ToggleTerastallizedInstruction {
    pub side_ref: SideReference,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ToggleMegaEvolvedInstruction {
    pub side_ref: SideReference,
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeType {
    pub side_ref: SideReference,
    pub new_types: (PokemonType, PokemonType),
    pub old_types: (PokemonType, PokemonType),
}

#[derive(Debug, PartialEq, Clone)]
pub struct ChangeAbilityInstruction {
    pub side_ref: SideReference,

    pub ability_change: i16,
}

#[cfg(test)]
mod test {
    use super::Instruction;

    #[test]
    fn test_instruction_size() {
        #[cfg(any(feature = "gen1", feature = "gen2", feature = "gen3"))]
        {
            assert_eq!(size_of::<Instruction>(), 6);
            assert_eq!(align_of::<Instruction>(), 2);
        }
        #[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
        {
            assert_eq!(size_of::<Instruction>(), 2 * size_of::<usize>());
            assert_eq!(align_of::<Instruction>(), align_of::<usize>());
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct TransformInstruction {
    pub side_ref: SideReference,
    pub old: crate::state::TransformData,
    pub new: crate::state::TransformData,
    pub old_original: Option<Box<crate::state::TransformData>>,
    pub new_original: Option<Box<crate::state::TransformData>>,
}

#[cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]
impl TransformInstruction {
    pub fn starts_ability(&self) -> bool {
        use crate::engine::abilities::Abilities;

        !matches!(
            self.new.ability,
            Abilities::NONE | Abilities::NOABILITY | Abilities::IMPOSTER
        ) && (cfg!(feature = "gen4") || self.old.ability != self.new.ability)
    }
}
