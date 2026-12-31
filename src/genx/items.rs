#![allow(unused_variables)]
use super::abilities::Abilities;
use super::damage_calc::type_effectiveness_modifier;
use super::generate_instructions::{apply_boost_instruction, immune_to_status};
use super::state::{PokemonVolatileStatus, Terrain};
use crate::choices::{Choice, Choices, Effect, MoveCategory, MoveTarget, Secondary, StatBoosts};
use crate::engine::generate_instructions::add_remove_status_instructions;
use crate::instruction::{
    ChangeItemInstruction, ChangeStatusInstruction, DamageInstruction, DisableMoveInstruction,
    HealInstruction, Instruction, StateInstructions,
};
use crate::pokemon::PokemonName;
#[cfg(feature = "doubles")]
use crate::state::{is_doubles_state, BattlePosition};
use crate::state::{
    Pokemon, PokemonBoostableStat, PokemonStatus, PokemonType, Side, SideReference, State,
};
use std::cmp;

macro_rules! define_items {
    () => {
    define_items! { @items
        NONE,
        UNKNOWNITEM,
        ABSORBBULB,
        ADRENALINEORB,
        ADAMANTORB,
        ADAMANTCRYSTAL,
        AIRBALLOON,
        ASSAULTVEST,
        BABIRIBERRY,
        BLACKBELT,
        BLACKSLUDGE,
        BLACKGLASSES,
        BLANKPLATE,
        BOOSTERENERGY,
        CELLBATTERY,
        CHARCOAL,
        CHARTIBERRY,
        CHILANBERRY,
        CHOICEBAND,
        CHOICESPECS,
        CHOICESCARF,
        CHOPLEBERRY,
        COBABERRY,
        COLBURBERRY,
        COVERTCLOAK,
        CUSTAPBERRY,
        DRAGONFANG,
        DRAGONSCALE,
        DREADPLATE,
        EARTHPLATE,
        ELECTRICSEED,
        EXPERTBELT,
        EVIOLITE,
        FAIRYFEATHER,
        FISTPLATE,
        FLAMEORB,
        GRASSYSEED,
        HABANBERRY,
        KASIBBERRY,
        KEBIABERRY,
        LEFTOVERS,
        LIFEORB,
        LUSTROUSORB,
        LUSTROUSGLOBE,
        METALCOAT,
        MISTYSEED,
        MUSCLEBAND,
        MYSTICWATER,
        NEVERMELTICE,
        PINKBOW,
        POLKADOTBOW,
        OCCABERRY,
        ODDINCENSE,
        PASSHOBERRY,
        PAYAPABERRY,
        POISONBARB,
        POWERHERB,
        PSYCHICSEED,
        PUNCHINGGLOVE,
        RINDOBERRY,
        ROSELIBERRY,
        ROCKYHELMET,
        SEAINCENSE,
        SHARPBEAK,
        SPELLTAG,
        MIRACLESEED,
        SHELLBELL,
        SHUCABERRY,
        SILKSCARF,
        SILVERPOWDER,
        SKYPLATE,
        SOFTSAND,
        SOULDEW,
        GRISEOUSORB,
        GRISEOUSCORE,
        TANGABERRY,
        THROATSPRAY,
        THICKCLUB,
        TOXICORB,
        TOXICPLATE,
        TWISTEDSPOON,
        HARDSTONE,
        METALPOWDER,
        WACANBERRY,
        WAVEINCENSE,
        MAGNET,
        WEAKNESSPOLICY,
        WISEGLASSES,
        BLUNDERPOLICY,
        HEAVYDUTYBOOTS,
        CLEARAMULET,
        PROTECTIVEPADS,
        SHEDSHELL,
        YACHEBERRY,
        STONEPLATE,
        INSECTPLATE,
        SPOOKYPLATE,
        IRONBALL,
        IRONPLATE,
        FLAMEPLATE,
        SPLASHPLATE,
        MEADOWPLATE,
        ZAPPLATE,
        MINDPLATE,
        ICICLEPLATE,
        DRACOPLATE,
        PIXIEPLATE,
        LIGHTBALL,
        FOCUSSASH,
        ASPEARBERRY,
        CHERIBERRY,
        CHESTOBERRY,
        LUMBERRY,
        PECHABERRY,
        RAWSTBERRY,
        SITRUSBERRY,
        PETAYABERRY,
        SALACBERRY,
        LIECHIBERRY,
        NORMALGEM,
        BUGGEM,
        ELECTRICGEM,
        FIGHTINGGEM,
        GHOSTGEM,
        PSYCHICGEM,
        FLYINGGEM,
        STEELGEM,
        ICEGEM,
        POISONGEM,
        FIREGEM,
        DRAGONGEM,
        GROUNDGEM,
        WATERGEM,
        DARKGEM,
        ROCKGEM,
        GRASSGEM,
        FAIRYGEM,
        BUGMEMORY,
        FIGHTINGMEMORY,
        GHOSTMEMORY,
        PSYCHICMEMORY,
        FLYINGMEMORY,
        STEELMEMORY,
        ICEMEMORY,
        POISONMEMORY,
        FIREMEMORY,
        DRAGONMEMORY,
        GROUNDMEMORY,
        WATERMEMORY,
        DARKMEMORY,
        ROCKMEMORY,
        GRASSMEMORY,
        FAIRYMEMORY,
        ELECTRICMEMORY,
        WELLSPRINGMASK,
        HEARTHFLAMEMASK,
        CORNERSTONEMASK,
        WIDELENS,
        LOADEDDICE,
        RUSTEDSWORD,
        RUSTEDSHIELD,
        WHITEHERB,

        VENUSAURITE,
        CHARIZARDITEX,
        CHARIZARDITEY,
        BLASTOISINITE,
        BEEDRILLITE,
        PIDGEOTITE,
        ALAKAZITE,
        SLOWBRONITE,
        GENGARITE,
        KANGASKHANITE,
        PINSIRITE,
        GYARADOSITE,
        AERODACTYLITE,
        MEWTWONITEX,
        MEWTWONITEY,
        AMPHAROSITE,
        STEELIXITE,
        SCIZORITE,
        HERACRONITE,
        HOUNDOOMINITE,
        TYRANITARITE,
        SCEPTILITE,
        BLAZIKENITE,
        SWAMPERTITE,
        GARDEVOIRITE,
        SABLENITE,
        MAWILITE,
        AGGRONITE,
        MEDICHAMITE,
        MANECTITE,
        SHARPEDONITE,
        CAMERUPTITE,
        ALTARIANITE,
        BANETTITE,
        ABSOLITE,
        GLALITITE,
        SALAMENCITE,
        METAGROSSITE,
        LATIASITE,
        LATIOSITE,
        LOPUNNITE,
        GARCHOMPITE,
        LUCARIONITE,
        ABOMASITE,
        GALLADITE,
        AUDINITE,
        DIANCITE,
        DRAGONINITE,
        CLEFABLITE,
        MEGANIUMITE,
        FERALIGITE,
        EMBOARITE,
        CHESNAUGHTITE,
        DELPHOXITE,
        GRENINJITE,
        CRABOMINITE,
        GOLURKITE,
        SCOVILLAINITE,
        GLIMMORANITE,
        FLOETTITE,
        VICTREEBELITE,
        STARMINITE,
        HAWLUCHANITE,
        SKARMORITE,
        MEOWSTICITE,
        FROSLASSITE,
        EXCADRITE,
        DRAMPANITE,
        CHIMECHITE,
        CHANDELURITE,
        STARAPTITE,
        SCOLIPITE,
        SCRAFTINITE,
        EELEKTROSSITE,
        PYROARITE,
        MALAMARITE,
        BARBARACITE,
        DRAGALGITE,
        FALINKSITE,
        RAICHUNITEX,
        RAICHUNITEY,
        DARKRANITE,
        GOLISOPITE,
        HEATRANITE,
        ABSOLITEZ,
        BAXCALIBRITE,
        GARCHOMPITEZ,
        LUCARIONITEZ,
        MAGEARNITE,
        TATSUGIRINITE,
        ZERAORITE,
        ZYGARDITE,
    } };
    (@items $($item:ident),+ $(,)?) => {
        #[cfg(not(feature = "doubles"))]
        crate::define_enum_with_from_str! {
            #[repr(u8)]
            #[derive(Debug, PartialEq, Clone, Copy)]
            Items { $($item),+ },
            default = UNKNOWNITEM
        }
        #[cfg(feature = "doubles")]
        define_items! {
            @doubles $($item),+,
            ABILITYSHIELD, EJECTBUTTON, EJECTPACK, MENTALHERB, MIRRORHERB,
            QUICKCLAW, REDCARD, ROOMSERVICE, SAFETYGOGGLES
        }
    };
    (@doubles $($item:ident),+) => {
        mod item_ids {
            crate::define_enum_with_from_str! {
                #[repr(u16)]
                #[derive(Debug, Clone, Copy)]
                ItemId { $($item),+ },
                default = UNKNOWNITEM
            }
        }
        use item_ids::ItemId;

        #[derive(PartialEq, Clone, Copy)]
        pub struct Items([u8; 2]);

        impl Items {
            $(pub const $item: Self = Self((ItemId::$item as u16).to_le_bytes());)+

            pub fn try_from_str(input: &str) -> Option<Self> {
                ItemId::try_from_str(input).map(Self::from_id)
            }

            fn from_id(id: ItemId) -> Self {
                Self((id as u16).to_le_bytes())
            }
        }

        impl std::str::FromStr for Items {
            type Err = ();

            fn from_str(input: &str) -> Result<Self, Self::Err> {
                input.parse::<ItemId>().map(Self::from_id)
            }
        }

        impl From<u8> for Items {
            fn from(id: u8) -> Self {
                Self::from_id(ItemId::from(u16::from(id)))
            }
        }

        impl std::fmt::Debug for Items {
            fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                std::fmt::Debug::fmt(&ItemId::from(u16::from_le_bytes(self.0)), formatter)
            }
        }

        impl std::fmt::Display for Items {
            fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                std::fmt::Debug::fmt(self, formatter)
            }
        }
    };
}

define_items!();

impl Items {
    pub(crate) fn is_choice(self) -> bool {
        matches!(
            self,
            Items::CHOICEBAND | Items::CHOICESPECS | Items::CHOICESCARF
        )
    }
}

#[cfg(feature = "doubles")]
pub use doubles::*;

#[cfg(feature = "doubles")]
mod doubles {
    use super::*;
    use crate::engine::abilities::{
        ability_on_ally_use_item, ability_opportunist_on_boosts, effective_ability_at,
        foe_has_unnerve, is_commanded, is_commanding, protosynthesis_volatile_from_side,
        quarkdrive_volatile_from_side, slot_volatiles,
    };
    use crate::engine::generate_instructions::{
        apply_boost_focused, doubles_item_active, get_active_protosynthesis, get_active_quarkdrive,
        get_effective_speed, push_and_apply,
    };
    use crate::engine::state::Weather;
    use crate::instruction::{
        ApplyVolatileStatusInstruction, ChangeVolatileStatusDurationInstruction,
        RemoveVolatileStatusInstruction,
    };
    use crate::state::VolatileStatusBitset;

    fn focused<T>(
        state: &mut State,
        position: &BattlePosition,
        ins: &mut StateInstructions,
        effect: impl FnOnce(&mut State, SideReference, &mut StateInstructions) -> T,
    ) -> T {
        let swaps = state.focus_instructions(position);
        let start = ins.instruction_list.len();
        state.apply_instructions(&swaps);
        ins.instruction_list.extend(swaps.iter().cloned());
        let result = effect(state, position.side, ins);
        state.reverse_instructions(&swaps);
        if ins.instruction_list.len() == start + swaps.len() {
            ins.instruction_list.truncate(start);
        } else {
            ins.instruction_list.extend(swaps.into_iter().rev());
        }
        result
    }

    fn slot(side: SideReference) -> BattlePosition {
        BattlePosition { side, slot: 0 }
    }

    pub(crate) fn ability_shield_active(pokemon: &Pokemon, vols: &VolatileStatusBitset) -> bool {
        !cfg!(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8"
        )) && pokemon.item == Items::ABILITYSHIELD
            && !vols.contains(&PokemonVolatileStatus::EMBARGO)
    }

    pub fn has_ability_shield(state: &State, position: &BattlePosition) -> bool {
        let side = state.get_side_immutable(&position.side);
        state.active_at(position).is_some_and(|pokemon| {
            slot_volatiles(side, position.slot)
                .is_some_and(|vols| ability_shield_active(pokemon, vols))
        })
    }

    pub fn has_active_item(state: &State, position: &BattlePosition, item: Items) -> bool {
        state
            .active_at(position)
            .is_some_and(|pokemon| pokemon.item == item)
            && if item == Items::ABILITYSHIELD {
                has_ability_shield(state, position)
            } else {
                doubles_item_active(state, *position)
            }
    }

    pub(super) fn focused_item_active(state: &State, side: SideReference) -> bool {
        doubles_item_active(state, slot(side))
    }

    pub fn safety_goggles_applies(state: &State, position: &BattlePosition) -> bool {
        !cfg!(any(feature = "gen4", feature = "gen5"))
            && has_active_item(state, position, Items::SAFETYGOGGLES)
    }

    pub fn item_blocks_move(
        state: &State,
        actor: &BattlePosition,
        target: &BattlePosition,
        choice: &Choice,
    ) -> bool {
        if actor == target {
            return false;
        }
        (choice.flags.powder && safety_goggles_applies(state, target))
            || (choice.move_id == Choices::GASTROACID && has_ability_shield(state, target))
            || (choice.move_id == Choices::SKILLSWAP
                && (has_ability_shield(state, target) || has_ability_shield(state, actor)))
    }

    pub fn covert_cloak_filters(
        state: &State,
        target: &BattlePosition,
        secondary: &Secondary,
    ) -> bool {
        !cfg!(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8"
        )) && secondary.target == MoveTarget::Opponent
            && has_active_item(state, target, Items::COVERTCLOAK)
    }

    pub fn punching_glove_applies(state: &State, actor: &BattlePosition, choice: &Choice) -> bool {
        !cfg!(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8"
        )) && choice.flags.punch
            && has_active_item(state, actor, Items::PUNCHINGGLOVE)
    }

    fn fractional_item_allowed(
        state: &State,
        actor: &BattlePosition,
        choice: &Choice,
        has_other_move: bool,
    ) -> bool {
        if matches!(choice.category, MoveCategory::Switch) || choice.move_id == Choices::NONE {
            return false;
        }
        if cfg!(feature = "gen4") {
            return has_other_move;
        }
        !(choice.category == MoveCategory::Status
            && effective_ability_at(state, actor) == Abilities::MYCELIUMMIGHT)
    }

    pub fn quick_claw_probability(
        state: &State,
        actor: &BattlePosition,
        choice: &Choice,
        has_other_move: bool,
    ) -> f32 {
        if has_active_item(state, actor, Items::QUICKCLAW)
            && fractional_item_allowed(state, actor, choice, has_other_move)
        {
            0.2
        } else {
            0.0
        }
    }

    pub fn custap_can_activate(
        state: &State,
        actor: &BattlePosition,
        choice: &Choice,
        has_other_move: bool,
    ) -> bool {
        has_active_item(state, actor, Items::CUSTAPBERRY)
            && fractional_item_allowed(state, actor, choice, has_other_move)
            && !foe_has_unnerve(state, &actor.side)
            && state.active_at(actor).is_some_and(|pokemon| {
                pokemon.hp <= pokemon.maxhp / 4
                    || (pokemon.hp <= pokemon.maxhp / 2
                        && effective_ability_at(state, actor) == Abilities::GLUTTONY)
            })
    }

    pub fn item_consumed(
        state: &mut State,
        position: &BattlePosition,
        ins: &mut StateInstructions,
    ) {
        ability_on_ally_use_item(state, position, ins);
    }

    fn consume_focused(state: &mut State, side: SideReference, ins: &mut StateInstructions) {
        let current_item = state.get_side_immutable(&side).get_active_immutable().item;
        push_and_apply(
            state,
            ins,
            Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: side,
                current_item,
                new_item: Items::NONE,
            }),
        );
        item_consumed(state, &slot(side), ins);
    }

    pub fn consume_custap(
        state: &mut State,
        actor: &BattlePosition,
        ins: &mut StateInstructions,
    ) -> bool {
        if has_active_item(state, actor, Items::CUSTAPBERRY) && !foe_has_unnerve(state, &actor.side)
        {
            focused(state, actor, ins, consume_focused);
            true
        } else {
            false
        }
    }

    pub(super) fn is_update_berry(item: Items) -> bool {
        matches!(
            item,
            Items::LUMBERRY
                | Items::SITRUSBERRY
                | Items::ASPEARBERRY
                | Items::CHERIBERRY
                | Items::CHESTOBERRY
                | Items::PECHABERRY
                | Items::RAWSTBERRY
                | Items::PETAYABERRY
                | Items::LIECHIBERRY
                | Items::SALACBERRY
        )
    }

    pub fn update_doubles_item(
        state: &mut State,
        position: &BattlePosition,
        ins: &mut StateInstructions,
    ) {
        let Some(pokemon) = state.active_at(position) else {
            return;
        };
        if (pokemon.item == Items::MENTALHERB || is_update_berry(pokemon.item))
            && doubles_item_active(state, *position)
        {
            focused(state, position, ins, update_focused_item);
        }
    }

    fn update_focused_item(state: &mut State, side: SideReference, ins: &mut StateInstructions) {
        let target = state.get_side_immutable(&side);
        let pokemon = target.get_active_immutable();
        if pokemon.item == Items::MENTALHERB {
            cure_mental_volatiles(state, side, ins);
            return;
        }
        if foe_has_unnerve(state, &side) {
            return;
        }
        let status = pokemon.status;
        let cure_status = match pokemon.item {
            Items::LUMBERRY => status != PokemonStatus::NONE,
            Items::ASPEARBERRY => status == PokemonStatus::FREEZE,
            Items::CHERIBERRY => status == PokemonStatus::PARALYZE,
            Items::CHESTOBERRY => status == PokemonStatus::SLEEP,
            Items::PECHABERRY => matches!(status, PokemonStatus::POISON | PokemonStatus::TOXIC),
            Items::RAWSTBERRY => status == PokemonStatus::BURN,
            _ => false,
        };
        let cure_confusion = pokemon.item == Items::LUMBERRY
            && target
                .volatile_statuses
                .contains(&PokemonVolatileStatus::CONFUSION);
        if cure_status || cure_confusion {
            if cure_status {
                let target = state.get_side(&side);
                add_remove_status_instructions(ins, target.active_index, side, target);
            }
            if cure_confusion {
                remove_item_volatile(state, side, PokemonVolatileStatus::CONFUSION, ins);
            }
            consume_focused(state, side, ins);
        } else if pokemon.item == Items::SITRUSBERRY
            && pokemon.hp <= pokemon.maxhp / 2
            && !target
                .volatile_statuses
                .contains(&PokemonVolatileStatus::HEALBLOCK)
        {
            let heal_amount = (pokemon.maxhp / 4).max(1).min(pokemon.maxhp - pokemon.hp);
            push_and_apply(
                state,
                ins,
                Instruction::Heal(HealInstruction {
                    side_ref: side,
                    heal_amount,
                }),
            );
            consume_focused(state, side, ins);
        } else if pokemon.hp <= pokemon.maxhp / 4
            || (pokemon.hp <= pokemon.maxhp / 2
                && effective_ability_at(state, &slot(side)) == Abilities::GLUTTONY)
        {
            let stat = match pokemon.item {
                Items::PETAYABERRY => PokemonBoostableStat::SpecialAttack,
                Items::LIECHIBERRY => PokemonBoostableStat::Attack,
                Items::SALACBERRY => PokemonBoostableStat::Speed,
                _ => return,
            };
            apply_boost_focused(state, &stat, &1, &side, &side, ins);
            consume_focused(state, side, ins);
        }
    }

    fn cure_mental_volatiles(state: &mut State, side: SideReference, ins: &mut StateInstructions) {
        use PokemonVolatileStatus::*;
        let conditions: &[PokemonVolatileStatus] = if cfg!(feature = "gen4") {
            &[ATTRACT]
        } else {
            &[ATTRACT, TAUNT, ENCORE, TORMENT, DISABLE, HEALBLOCK]
        };
        let start = ins.instruction_list.len();
        for &volatile_status in conditions {
            remove_item_volatile(state, side, volatile_status, ins);
        }
        if ins.instruction_list.len() != start {
            consume_focused(state, side, ins);
        }
    }

    fn remove_item_volatile(
        state: &mut State,
        side: SideReference,
        volatile_status: PokemonVolatileStatus,
        ins: &mut StateInstructions,
    ) {
        let target = state.get_side_immutable(&side);
        if !target.volatile_statuses.contains(&volatile_status) {
            return;
        }
        let duration = match volatile_status {
            PokemonVolatileStatus::CONFUSION => target.volatile_status_durations.confusion,
            PokemonVolatileStatus::TAUNT => target.volatile_status_durations.taunt,
            PokemonVolatileStatus::ENCORE => target.volatile_status_durations.encore,
            _ => volatile_status
                .timed_index()
                .map_or(0, |index| target.volatile_status_durations.timed[index]),
        };
        if duration != 0 {
            push_and_apply(
                state,
                ins,
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: side,
                        volatile_status,
                        amount: -duration,
                    },
                ),
            );
        }
        push_and_apply(
            state,
            ins,
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: side,
                volatile_status,
            }),
        );
    }

    pub fn activate_white_herb(
        state: &mut State,
        position: &BattlePosition,
        ins: &mut StateInstructions,
    ) {
        if has_active_item(state, position, Items::WHITEHERB) {
            focused(state, position, ins, |state, side, ins| {
                if state.get_side(&side).reset_negative_boosts(side, ins) {
                    consume_focused(state, side, ins);
                }
            });
        }
    }

    pub fn activate_room_service(
        state: &mut State,
        position: &BattlePosition,
        ins: &mut StateInstructions,
    ) {
        if !cfg!(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7"
        )) && state.trick_room.active
            && has_active_item(state, position, Items::ROOMSERVICE)
        {
            focused(state, position, ins, |state, side, ins| {
                apply_boost_focused(state, &PokemonBoostableStat::Speed, &-1, &side, &side, ins);
                consume_focused(state, side, ins);
            });
        }
    }

    pub fn activate_terrain_seed(
        state: &mut State,
        position: &BattlePosition,
        ins: &mut StateInstructions,
    ) {
        let stat = match (
            state.active_at(position).map(|p| p.item),
            state.get_terrain(),
        ) {
            (Some(Items::ELECTRICSEED), Terrain::ELECTRICTERRAIN)
            | (Some(Items::GRASSYSEED), Terrain::GRASSYTERRAIN) => PokemonBoostableStat::Defense,
            (Some(Items::MISTYSEED), Terrain::MISTYTERRAIN)
            | (Some(Items::PSYCHICSEED), Terrain::PSYCHICTERRAIN) => {
                PokemonBoostableStat::SpecialDefense
            }
            _ => return,
        };
        if doubles_item_active(state, *position) {
            focused(state, position, ins, |state, side, ins| {
                let boosted = apply_boost_focused(state, &stat, &1, &side, &side, ins);
                consume_focused(state, side, ins);
                if effective_ability_at(state, &slot(side)) == Abilities::UNBURDEN
                    && !state
                        .get_side_immutable(&side)
                        .volatile_statuses
                        .contains(&PokemonVolatileStatus::UNBURDEN)
                {
                    push_and_apply(
                        state,
                        ins,
                        Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                            side_ref: side,
                            volatile_status: PokemonVolatileStatus::UNBURDEN,
                        }),
                    );
                }
                if boosted {
                    ability_opportunist_on_boosts(state, &side, &[(stat, 1)], ins);
                }
            });
        }
    }

    pub fn activate_mirror_herb(
        state: &mut State,
        position: &BattlePosition,
        foe_boosts: &[(PokemonBoostableStat, i8)],
        ins: &mut StateInstructions,
    ) {
        if cfg!(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8"
        )) || !has_active_item(state, position, Items::MIRRORHERB)
            || !foe_boosts.iter().any(|(_, amount)| *amount > 0)
        {
            return;
        }
        focused(state, position, ins, |state, side, ins| {
            for (stat, amount) in foe_boosts.iter().filter(|(_, amount)| *amount > 0) {
                apply_boost_focused(state, stat, amount, &side, &side, ins);
            }
            consume_focused(state, side, ins);
        });
    }

    pub fn activate_booster_energy(
        state: &mut State,
        position: &BattlePosition,
        ins: &mut StateInstructions,
    ) -> bool {
        if cfg!(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8"
        )) || !has_active_item(state, position, Items::BOOSTERENERGY)
        {
            return false;
        }
        let ability = effective_ability_at(state, position);
        focused(state, position, ins, |state, side, ins| {
            let target = state.get_side_immutable(&side);
            let vols = &target.volatile_statuses;
            if vols.contains(&PokemonVolatileStatus::TRANSFORMED) {
                return false;
            }
            let volatile_status = match ability {
                Abilities::PROTOSYNTHESIS
                    if state.get_weather() != Weather::SUN
                        && get_active_protosynthesis(vols).is_none() =>
                {
                    protosynthesis_volatile_from_side(target)
                }
                Abilities::QUARKDRIVE
                    if state.get_terrain() != Terrain::ELECTRICTERRAIN
                        && get_active_quarkdrive(vols).is_none() =>
                {
                    quarkdrive_volatile_from_side(target)
                }
                _ => return false,
            };
            consume_focused(state, side, ins);
            push_and_apply(
                state,
                ins,
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: side,
                    volatile_status,
                }),
            );
            true
        })
    }

    fn force_switch(state: &State, position: &BattlePosition) -> bool {
        let side = state.get_side_immutable(&position.side);
        if position.slot == 0 {
            side.force_switch
        } else {
            side.slot_b.as_ref().is_some_and(|slot| slot.force_switch)
        }
    }

    fn set_force_switch(state: &mut State, side: SideReference, ins: &mut StateInstructions) {
        let toggle = match side {
            SideReference::SideOne => Instruction::ToggleSideOneForceSwitch,
            SideReference::SideTwo => Instruction::ToggleSideTwoForceSwitch,
        };
        push_and_apply(state, ins, toggle);
    }

    fn can_eject(state: &State, position: &BattlePosition, pivot: Option<BattlePosition>) -> bool {
        state.get_side_immutable(&position.side).has_alive_reserve()
            && !is_commanded(state, position)
            && !is_commanding(state, position)
            && !state
                .live_active_positions()
                .iter()
                .any(|pos| Some(*pos) != pivot && force_switch(state, pos))
    }

    fn eject_pack_recipients(
        state: &State,
        boost_event: &[Instruction],
        pivot: Option<BattlePosition>,
    ) -> Vec<BattlePosition> {
        let mut focus = [0; 2];
        let mut targets = Vec::new();
        let mut holders = state.live_active_positions();
        holders.retain(|pos| {
            has_active_item(state, pos, Items::EJECTPACK) && can_eject(state, pos, pivot)
        });
        for instruction in boost_event.iter().rev() {
            let (side, lowered) = match instruction {
                Instruction::SwapSlots(side) => {
                    focus[*side as usize] ^= 1;
                    continue;
                }
                Instruction::Boost(boost) if boost.amount < 0 => (boost.side_ref, true),
                Instruction::ChangeItem(item) => (item.side_ref, false),
                Instruction::Switch(switch) => (switch.side_ref, false),
                _ => continue,
            };
            let pos = BattlePosition {
                side,
                slot: focus[side as usize],
            };
            if let Some(index) = holders.iter().position(|holder| *holder == pos) {
                holders.remove(index);
                if lowered {
                    targets.push(pos);
                }
            }
        }
        targets
    }

    pub fn after_boost_switch_items(
        state: &mut State,
        boost_event: &[Instruction],
        choice: Option<Choices>,
        pivot: Option<BattlePosition>,
    ) -> Vec<StateInstructions> {
        if cfg!(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7"
        )) || choice == Some(Choices::PARTINGSHOT)
        {
            return vec![StateInstructions::default()];
        }
        let mut candidates: Vec<_> = eject_pack_recipients(state, boost_event, pivot)
            .into_iter()
            .map(|pos| (event_speed(state, &pos), pos))
            .collect();
        let Some(speed) = candidates.iter().map(|(speed, _)| *speed).max() else {
            return vec![StateInstructions::default()];
        };
        candidates.retain(|(candidate_speed, _)| *candidate_speed == speed);
        let chance = 100.0 / candidates.len() as f32;
        candidates
            .into_iter()
            .map(|(_, pos)| {
                let mut effect = StateInstructions {
                    percentage: chance,
                    ..StateInstructions::default()
                };
                focused(state, &pos, &mut effect, eject_focused);
                state.reverse_instructions(&effect.instruction_list);
                effect
            })
            .collect()
    }

    pub fn eject_pack_branches(
        state: &mut State,
        ins: &StateInstructions,
        start: usize,
        choice: Option<Choices>,
        pivot: Option<BattlePosition>,
        mut then: impl FnMut(&mut State, &mut StateInstructions),
    ) -> Vec<StateInstructions> {
        let applied = ins.instruction_list.len();
        after_boost_switch_items(state, &ins.instruction_list[start..], choice, pivot)
            .into_iter()
            .map(|eject| {
                let mut next = ins.clone();
                next.update_percentage(eject.percentage / 100.0);
                for instruction in &eject.instruction_list {
                    state.apply_one_instruction(instruction);
                }
                next.instruction_list.extend(eject.instruction_list);
                then(state, &mut next);
                for instruction in next.instruction_list[applied..].iter().rev() {
                    state.reverse_one_instruction(instruction);
                }
                next
            })
            .collect()
    }

    fn eject_focused(state: &mut State, side: SideReference, ins: &mut StateInstructions) {
        if !state.get_side_immutable(&side).force_switch {
            set_force_switch(state, side, ins);
        }
        consume_focused(state, side, ins);
    }

    #[derive(Clone, Debug)]
    pub struct AfterHitItemBranch {
        pub instructions: StateInstructions,
        pub drag: Option<BattlePosition>,
    }

    fn event_speed(state: &mut State, position: &BattlePosition) -> i16 {
        let swaps = state.focus_instructions(position);
        state.apply_instructions(&swaps);
        let speed = get_effective_speed(state, &position.side);
        state.reverse_instructions(&swaps);
        if cfg!(feature = "champions") {
            return if state.trick_room.active {
                -speed
            } else {
                speed
            };
        }
        let speed = speed.min(10000);
        (if state.trick_room.active {
            10000 - speed
        } else {
            speed
        }) & 0x1fff
    }

    pub fn after_hit_switch_items(
        state: &mut State,
        attacker: BattlePosition,
        targets: &[BattlePosition],
        move_drags: &[BattlePosition],
        pivot: bool,
    ) -> Vec<AfterHitItemBranch> {
        let mut candidates = Vec::new();
        if !cfg!(feature = "gen4") {
            for &target in targets {
                if attacker == target || move_drags.contains(&target) {
                    continue;
                }
                let priority = if has_active_item(state, &target, Items::EJECTBUTTON) {
                    2
                } else if has_active_item(state, &target, Items::REDCARD) {
                    0
                } else {
                    continue;
                };
                candidates.push(((priority, event_speed(state, &target)), target));
            }
        }
        let mut results = Vec::new();
        resolve_after_hit_items(
            state,
            attacker,
            &candidates,
            move_drags.contains(&attacker),
            pivot,
            AfterHitItemBranch {
                instructions: StateInstructions::default(),
                drag: None,
            },
            &mut results,
        );
        results
    }

    fn resolve_after_hit_items(
        state: &mut State,
        attacker: BattlePosition,
        candidates: &[((i8, i16), BattlePosition)],
        attacker_already_dragged: bool,
        pivot: bool,
        branch: AfterHitItemBranch,
        results: &mut Vec<AfterHitItemBranch>,
    ) {
        let Some(best) = candidates.iter().map(|(key, _)| *key).max() else {
            results.push(branch);
            return;
        };
        let tied = candidates.iter().filter(|(key, _)| *key == best).count();
        for (index, &(_, target)) in candidates
            .iter()
            .enumerate()
            .filter(|(_, (key, _))| *key == best)
        {
            let mut next = branch.clone();
            next.instructions.update_percentage(1.0 / tied as f32);
            let start = next.instructions.instruction_list.len();
            if best.0 == 2
                && has_active_item(state, &target, Items::EJECTBUTTON)
                && can_eject(state, &target, pivot.then_some(attacker))
            {
                focused(state, &target, &mut next.instructions, eject_focused);
                if pivot && !cfg!(feature = "champions") && force_switch(state, &attacker) {
                    focused(state, &attacker, &mut next.instructions, set_force_switch);
                }
            } else if best.0 == 0
                && !attacker_already_dragged
                && next.drag.is_none()
                && has_active_item(state, &target, Items::REDCARD)
                && state.active_at(&attacker).is_some()
                && state.get_side_immutable(&attacker.side).has_alive_reserve()
            {
                focused(state, &target, &mut next.instructions, consume_focused);
                let anchored =
                    slot_volatiles(state.get_side_immutable(&attacker.side), attacker.slot)
                        .is_some_and(|vols| vols.contains(&PokemonVolatileStatus::INGRAIN));
                if !anchored
                    && !is_commanded(state, &attacker)
                    && !is_commanding(state, &attacker)
                    && !matches!(
                        effective_ability_at(state, &attacker),
                        Abilities::SUCTIONCUPS | Abilities::GUARDDOG
                    )
                {
                    next.drag = Some(attacker);
                }
            }
            let mut remaining = candidates.to_vec();
            remaining.remove(index);
            let suffix = next.instructions.instruction_list[start..].to_vec();
            resolve_after_hit_items(
                state,
                attacker,
                &remaining,
                attacker_already_dragged,
                pivot,
                next,
                results,
            );
            state.reverse_instructions(&suffix);
        }
    }
}

pub fn get_choice_move_disable_instructions(
    pkmn: &Pokemon,
    side_ref: &SideReference,
    move_name: &Choices,
) -> Vec<Instruction> {
    let mut moves_to_disable = vec![];
    let mut iter = pkmn.moves.into_iter();
    while let Some(p) = iter.next() {
        if &p.id != move_name && p.disabled == false {
            moves_to_disable.push(Instruction::DisableMove(DisableMoveInstruction {
                side_ref: *side_ref,
                move_index: iter.pokemon_move_index,
            }));
        }
    }
    moves_to_disable
}

fn apply_choice_lock(
    state: &mut State,
    side_ref: &SideReference,
    move_id: Choices,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side_immutable(side_ref);
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::EMBARGO)
    {
        return;
    }
    let lock =
        get_choice_move_disable_instructions(side.get_active_immutable(), side_ref, &move_id);
    for instruction in lock {
        state.apply_one_instruction(&instruction);
        instructions.instruction_list.push(instruction);
    }
}

pub(crate) fn release_choice_lock(
    state: &mut State,
    side_ref: &SideReference,
    lost_item: Items,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side_immutable(side_ref);
    if !lost_item.is_choice()
        || side.has_rampage_or_gorilla_lock()
        || cfg!(feature = "gen4") && side.get_active_immutable().item.is_choice()
    {
        return;
    }
    state.re_enable_disabled_moves(side_ref, &mut instructions.instruction_list);
}

pub(crate) fn lock_received_choice_item(
    state: &mut State,
    side_ref: &SideReference,
    choice: &Choice,
    instructions: &mut StateInstructions,
) {
    let move_id = if choice.sleep_talk_move {
        Choices::SLEEPTALK
    } else {
        choice.move_id
    };
    let active = state.get_side_immutable(side_ref).get_active_immutable();
    if cfg!(feature = "gen4")
        && active.item.is_choice()
        && active.ability != Abilities::KLUTZ
        && active.moves.into_iter().any(|known| known.id == move_id)
    {
        apply_choice_lock(state, side_ref, move_id, instructions);
    }
}

fn damage_reduction_berry(
    defending_pkmn: &mut Pokemon,
    attacking_side_ref: &SideReference,
    choice: &mut Choice,
    berry: Items,
    pkmn_type: &PokemonType,
    instructions: &mut StateInstructions,
) {
    if &choice.move_type == pkmn_type
        && type_effectiveness_modifier(pkmn_type, &defending_pkmn) > 1.0
    {
        instructions
            .instruction_list
            .push(Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: attacking_side_ref.get_other_side(),
                current_item: berry,
                new_item: Items::NONE,
            }));
        defending_pkmn.item = Items::NONE;
        choice.base_power /= 2.0;
    }
}

fn power_up_gem(
    attacking_side_ref: &SideReference,
    attacking_pkmn: &mut Pokemon,
    choice: &mut Choice,
    gem_type: PokemonType,
    instructions: &mut StateInstructions,
) {
    if &choice.move_type == &gem_type {
        #[cfg(feature = "gen5")]
        {
            choice.base_power *= 1.5;
        }
        #[cfg(not(feature = "gen5"))]
        {
            choice.base_power *= 1.3;
        }

        instructions
            .instruction_list
            .push(Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: *attacking_side_ref,
                current_item: attacking_pkmn.item,
                new_item: Items::NONE,
            }));
        attacking_pkmn.item = Items::NONE;
    }
}

fn lum_berry(
    side_ref: &SideReference,
    attacking_side: &mut Side,
    instructions: &mut StateInstructions,
) {
    let active_index = attacking_side.active_index;
    let active_pkmn = attacking_side.get_active();
    instructions
        .instruction_list
        .push(Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: *side_ref,
            pokemon_index: active_index,
            new_status: PokemonStatus::NONE,
            old_status: active_pkmn.status,
        }));
    active_pkmn.status = PokemonStatus::NONE;
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            current_item: Items::LUMBERRY,
            new_item: Items::NONE,
        }));
    active_pkmn.item = Items::NONE;
}

fn sitrus_berry(
    side_ref: &SideReference,
    attacking_side: &mut Side,
    instructions: &mut StateInstructions,
) {
    let active_pkmn = attacking_side.get_active();
    let heal_amount = cmp::min(active_pkmn.maxhp / 4, active_pkmn.maxhp - active_pkmn.hp);
    instructions
        .instruction_list
        .push(Instruction::Heal(HealInstruction {
            side_ref: *side_ref,
            heal_amount: heal_amount,
        }));
    active_pkmn.hp += heal_amount;
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            current_item: Items::SITRUSBERRY,
            new_item: Items::NONE,
        }));
    active_pkmn.item = Items::NONE;
}

fn status_cure_berry(
    berry: Items,
    side_ref: &SideReference,
    attacking_side: &mut Side,
    instructions: &mut StateInstructions,
) {
    let active_index = attacking_side.active_index;
    let active_pkmn = attacking_side.get_active();
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            current_item: berry,
            new_item: Items::NONE,
        }));
    active_pkmn.item = Items::NONE;
    add_remove_status_instructions(instructions, active_index, *side_ref, attacking_side);
}

fn boost_berry(
    side_ref: &SideReference,
    state: &mut State,
    stat: PokemonBoostableStat,
    instructions: &mut StateInstructions,
) {
    apply_boost_instruction(
        state.get_side(side_ref),
        &stat,
        &1,
        side_ref,
        side_ref,
        instructions,
    );
    let attacker = state.get_side(side_ref).get_active();
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            current_item: attacker.item,
            new_item: Items::NONE,
        }));
    attacker.item = Items::NONE;
}

pub fn item_before_move(
    state: &mut State,
    choice: &mut Choice,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    item_before_move_against(state, choice, side_ref, instructions);
    item_before_move_user(state, choice, side_ref, instructions);
}

pub(crate) fn item_before_move_against(
    state: &mut State,
    choice: &mut Choice,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let defender = side_ref.get_other_side();
    #[cfg(feature = "doubles")]
    let doubles = is_doubles_state(state);
    #[cfg(feature = "doubles")]
    if doubles
        && (!focused_item_active(state, defender)
            || super::abilities::foe_has_unnerve(state, &defender))
    {
        return;
    }
    let defending_pkmn = state.get_side(&defender).get_active();
    let item = defending_pkmn.item;
    match item {
        Items::CHOPLEBERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::CHOPLEBERRY,
            &PokemonType::FIGHTING,
            instructions,
        ),
        Items::BABIRIBERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::BABIRIBERRY,
            &PokemonType::STEEL,
            instructions,
        ),
        Items::CHARTIBERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::CHARTIBERRY,
            &PokemonType::ROCK,
            instructions,
        ),
        Items::CHILANBERRY => {
            if &choice.move_type == &PokemonType::NORMAL {
                instructions.instruction_list.push(Instruction::ChangeItem(
                    ChangeItemInstruction {
                        side_ref: side_ref.get_other_side(),
                        current_item: Items::CHILANBERRY,
                        new_item: Items::NONE,
                    },
                ));
                defending_pkmn.item = Items::NONE;
                choice.base_power /= 2.0;
            }
        }
        Items::COBABERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::COBABERRY,
            &PokemonType::FLYING,
            instructions,
        ),
        Items::COLBURBERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::COLBURBERRY,
            &PokemonType::DARK,
            instructions,
        ),
        Items::HABANBERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::HABANBERRY,
            &PokemonType::DRAGON,
            instructions,
        ),
        Items::KASIBBERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::KASIBBERRY,
            &PokemonType::GHOST,
            instructions,
        ),
        Items::KEBIABERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::KEBIABERRY,
            &PokemonType::POISON,
            instructions,
        ),
        Items::OCCABERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::OCCABERRY,
            &PokemonType::FIRE,
            instructions,
        ),
        Items::PASSHOBERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::PASSHOBERRY,
            &PokemonType::WATER,
            instructions,
        ),
        Items::PAYAPABERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::PAYAPABERRY,
            &PokemonType::PSYCHIC,
            instructions,
        ),
        Items::RINDOBERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::RINDOBERRY,
            &PokemonType::GRASS,
            instructions,
        ),
        Items::ROSELIBERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::ROSELIBERRY,
            &PokemonType::FAIRY,
            instructions,
        ),
        Items::SHUCABERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::SHUCABERRY,
            &PokemonType::GROUND,
            instructions,
        ),
        Items::TANGABERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::TANGABERRY,
            &PokemonType::BUG,
            instructions,
        ),
        Items::WACANBERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::WACANBERRY,
            &PokemonType::ELECTRIC,
            instructions,
        ),
        Items::YACHEBERRY => damage_reduction_berry(
            defending_pkmn,
            side_ref,
            choice,
            Items::YACHEBERRY,
            &PokemonType::ICE,
            instructions,
        ),
        _ => {}
    }
    #[cfg(feature = "doubles")]
    if doubles && item != Items::NONE && defending_pkmn.item == Items::NONE {
        item_consumed(
            state,
            &BattlePosition {
                side: defender,
                slot: 0,
            },
            instructions,
        );
    }
}

pub(crate) fn item_before_move_user(
    state: &mut State,
    choice: &mut Choice,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    let doubles = is_doubles_state(state);
    #[cfg(feature = "doubles")]
    if doubles {
        let position = BattlePosition {
            side: *side_ref,
            slot: 0,
        };
        update_doubles_item(state, &position, instructions);
        if punching_glove_applies(state, &position, choice) {
            choice.flags.contact = false;
        }
        if !focused_item_active(state, *side_ref)
            || is_update_berry(
                state
                    .get_side_immutable(side_ref)
                    .get_active_immutable()
                    .item,
            )
        {
            return;
        }
    }
    #[cfg(feature = "doubles")]
    let item_start = instructions.instruction_list.len();
    let attacking_side = state.get_side(side_ref);
    let active_pkmn = attacking_side.get_active();
    match active_pkmn.item {
        Items::NORMALGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::NORMAL,
            instructions,
        ),
        Items::BUGGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::BUG,
            instructions,
        ),
        Items::ELECTRICGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::ELECTRIC,
            instructions,
        ),
        Items::FIGHTINGGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::FIGHTING,
            instructions,
        ),
        Items::GHOSTGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::GHOST,
            instructions,
        ),
        Items::PSYCHICGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::PSYCHIC,
            instructions,
        ),
        Items::FLYINGGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::FLYING,
            instructions,
        ),
        Items::STEELGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::STEEL,
            instructions,
        ),
        Items::ICEGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::ICE,
            instructions,
        ),
        Items::POISONGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::POISON,
            instructions,
        ),
        Items::FIREGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::FIRE,
            instructions,
        ),
        Items::DRAGONGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::DRAGON,
            instructions,
        ),
        Items::GROUNDGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::GROUND,
            instructions,
        ),
        Items::WATERGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::WATER,
            instructions,
        ),
        Items::DARKGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::DARK,
            instructions,
        ),
        Items::ROCKGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::ROCK,
            instructions,
        ),
        Items::GRASSGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::GRASS,
            instructions,
        ),
        Items::FAIRYGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::FAIRY,
            instructions,
        ),
        Items::LUMBERRY if active_pkmn.status != PokemonStatus::NONE => {
            lum_berry(side_ref, attacking_side, instructions)
        }
        Items::SITRUSBERRY
            if active_pkmn.ability == Abilities::GLUTTONY
                && active_pkmn.hp <= active_pkmn.maxhp / 2 =>
        {
            sitrus_berry(side_ref, attacking_side, instructions)
        }
        Items::SITRUSBERRY if active_pkmn.hp <= active_pkmn.maxhp / 4 => {
            sitrus_berry(side_ref, attacking_side, instructions)
        }
        Items::ASPEARBERRY if active_pkmn.status == PokemonStatus::FREEZE => {
            status_cure_berry(Items::ASPEARBERRY, side_ref, attacking_side, instructions)
        }
        Items::CHERIBERRY if active_pkmn.status == PokemonStatus::PARALYZE => {
            status_cure_berry(Items::CHERIBERRY, side_ref, attacking_side, instructions)
        }
        Items::CHESTOBERRY if active_pkmn.status == PokemonStatus::SLEEP => {
            status_cure_berry(Items::CHESTOBERRY, side_ref, attacking_side, instructions)
        }
        Items::PECHABERRY
            if active_pkmn.status == PokemonStatus::POISON
                || active_pkmn.status == PokemonStatus::TOXIC =>
        {
            status_cure_berry(Items::PECHABERRY, side_ref, attacking_side, instructions)
        }
        Items::RAWSTBERRY if active_pkmn.status == PokemonStatus::BURN => {
            status_cure_berry(Items::RAWSTBERRY, side_ref, attacking_side, instructions)
        }
        Items::PETAYABERRY if active_pkmn.hp <= active_pkmn.maxhp / 4 => boost_berry(
            side_ref,
            state,
            PokemonBoostableStat::SpecialAttack,
            instructions,
        ),
        Items::LIECHIBERRY if active_pkmn.hp <= active_pkmn.maxhp / 4 => {
            boost_berry(side_ref, state, PokemonBoostableStat::Attack, instructions)
        }
        Items::SALACBERRY if active_pkmn.hp <= active_pkmn.maxhp / 4 => {
            boost_berry(side_ref, state, PokemonBoostableStat::Speed, instructions)
        }
        Items::CHOICESPECS | Items::CHOICEBAND | Items::CHOICESCARF => {
            apply_choice_lock(state, side_ref, choice.move_id, instructions)
        }
        Items::PROTECTIVEPADS => {
            #[cfg(feature = "champions")]
            {
                choice.pads_contact = choice.flags.contact;
            }
            choice.flags.contact = false;
        }
        _ => {}
    }
    #[cfg(feature = "doubles")]
    if doubles
        && instructions.instruction_list[item_start..]
            .iter()
            .any(|ins| matches!(ins, Instruction::ChangeItem(item) if item.new_item == Items::NONE))
    {
        item_consumed(
            state,
            &BattlePosition {
                side: *side_ref,
                slot: 0,
            },
            instructions,
        );
    }
}

pub fn item_on_switch_in(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    let doubles = is_doubles_state(state);
    #[cfg(feature = "doubles")]
    if doubles {
        for active in state.live_active_positions() {
            activate_white_herb(state, &active, instructions);
        }
        if !focused_item_active(state, *side_ref) {
            return;
        }
    }
    let active_terrain = state.get_terrain();
    let switching_in_side = state.get_side(side_ref);
    let switching_in_pkmn = switching_in_side.get_active_immutable();
    let item = switching_in_pkmn.item;
    match item {
        Items::ELECTRICSEED => {
            if active_terrain == Terrain::ELECTRICTERRAIN {
                if apply_boost_instruction(
                    switching_in_side,
                    &PokemonBoostableStat::Defense,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                ) {
                    state.get_side(side_ref).get_active().item = Items::NONE;
                    instructions.instruction_list.push(Instruction::ChangeItem(
                        ChangeItemInstruction {
                            side_ref: side_ref.clone(),
                            current_item: Items::ELECTRICSEED,
                            new_item: Items::NONE,
                        },
                    ));
                }
            }
        }
        Items::GRASSYSEED => {
            if active_terrain == Terrain::GRASSYTERRAIN {
                if apply_boost_instruction(
                    switching_in_side,
                    &PokemonBoostableStat::Defense,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                ) {
                    state.get_side(side_ref).get_active().item = Items::NONE;
                    instructions.instruction_list.push(Instruction::ChangeItem(
                        ChangeItemInstruction {
                            side_ref: side_ref.clone(),
                            current_item: Items::GRASSYSEED,
                            new_item: Items::NONE,
                        },
                    ));
                }
            }
        }
        Items::MISTYSEED => {
            if active_terrain == Terrain::MISTYTERRAIN {
                if apply_boost_instruction(
                    switching_in_side,
                    &PokemonBoostableStat::SpecialDefense,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                ) {
                    state.get_side(side_ref).get_active().item = Items::NONE;
                    instructions.instruction_list.push(Instruction::ChangeItem(
                        ChangeItemInstruction {
                            side_ref: side_ref.clone(),
                            current_item: Items::MISTYSEED,
                            new_item: Items::NONE,
                        },
                    ));
                }
            }
        }
        Items::PSYCHICSEED => {
            if active_terrain == Terrain::PSYCHICTERRAIN {
                if apply_boost_instruction(
                    switching_in_side,
                    &PokemonBoostableStat::SpecialDefense,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                ) {
                    state.get_side(side_ref).get_active().item = Items::NONE;
                    instructions.instruction_list.push(Instruction::ChangeItem(
                        ChangeItemInstruction {
                            side_ref: side_ref.clone(),
                            current_item: Items::PSYCHICSEED,
                            new_item: Items::NONE,
                        },
                    ));
                }
            }
        }
        _ => {}
    }
    #[cfg(feature = "doubles")]
    if doubles {
        let position = BattlePosition {
            side: *side_ref,
            slot: 0,
        };
        let new_item = state
            .get_side_immutable(side_ref)
            .get_active_immutable()
            .item;
        if new_item == Items::NONE
            && matches!(
                item,
                Items::ELECTRICSEED | Items::GRASSYSEED | Items::MISTYSEED | Items::PSYCHICSEED
            )
        {
            item_consumed(state, &position, instructions);
        }
        activate_room_service(state, &position, instructions);
        update_doubles_item(state, &position, instructions);
    }
}

pub fn item_end_of_turn(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        let position = BattlePosition {
            side: *side_ref,
            slot: 0,
        };
        update_doubles_item(state, &position, instructions);
        if !focused_item_active(state, *side_ref)
            || is_update_berry(
                state
                    .get_side_immutable(side_ref)
                    .get_active_immutable()
                    .item,
            )
        {
            return;
        }
    }
    let attacking_side = state.get_side(side_ref);
    let active_pkmn = attacking_side.get_active();
    match active_pkmn.item {
        Items::LUMBERRY if active_pkmn.status != PokemonStatus::NONE => {
            lum_berry(side_ref, attacking_side, instructions)
        }
        Items::SITRUSBERRY if active_pkmn.hp <= active_pkmn.maxhp / 2 => {
            sitrus_berry(side_ref, attacking_side, instructions)
        }
        Items::ASPEARBERRY if active_pkmn.status == PokemonStatus::FREEZE => {
            status_cure_berry(Items::ASPEARBERRY, side_ref, attacking_side, instructions)
        }
        Items::CHERIBERRY if active_pkmn.status == PokemonStatus::PARALYZE => {
            status_cure_berry(Items::CHERIBERRY, side_ref, attacking_side, instructions)
        }
        Items::CHESTOBERRY if active_pkmn.status == PokemonStatus::SLEEP => {
            status_cure_berry(Items::CHESTOBERRY, side_ref, attacking_side, instructions)
        }
        Items::PECHABERRY
            if active_pkmn.status == PokemonStatus::POISON
                || active_pkmn.status == PokemonStatus::TOXIC =>
        {
            status_cure_berry(Items::PECHABERRY, side_ref, attacking_side, instructions)
        }
        Items::RAWSTBERRY if active_pkmn.status == PokemonStatus::BURN => {
            status_cure_berry(Items::RAWSTBERRY, side_ref, attacking_side, instructions)
        }
        Items::BLACKSLUDGE => {
            if active_pkmn.has_type(&PokemonType::POISON) {
                if active_pkmn.hp < active_pkmn.maxhp {
                    let heal_amount =
                        cmp::min(active_pkmn.maxhp / 16, active_pkmn.maxhp - active_pkmn.hp);
                    let ins = Instruction::Heal(HealInstruction {
                        side_ref: side_ref.clone(),
                        heal_amount: heal_amount,
                    });
                    active_pkmn.hp += heal_amount;
                    instructions.instruction_list.push(ins);
                }
            } else if active_pkmn.ability != Abilities::MAGICGUARD {
                let damage_amount = cmp::min(active_pkmn.maxhp / 8, active_pkmn.hp);
                let ins = Instruction::Damage(DamageInstruction {
                    side_ref: side_ref.clone(),
                    damage_amount: damage_amount,
                });
                active_pkmn.hp -= damage_amount;
                instructions.instruction_list.push(ins);
            }
        }
        Items::FLAMEORB => {
            if !immune_to_status(state, &MoveTarget::User, side_ref, &PokemonStatus::BURN) {
                let side = state.get_side(side_ref);
                let ins = Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: side_ref.clone(),
                    pokemon_index: side.active_index,
                    new_status: PokemonStatus::BURN,
                    old_status: side.get_active_immutable().status,
                });
                side.get_active().status = PokemonStatus::BURN;
                instructions.instruction_list.push(ins);
            }
        }
        Items::LEFTOVERS => {
            let attacker = state.get_side(side_ref).get_active();
            if attacker.hp < attacker.maxhp {
                let heal_amount = cmp::min(attacker.maxhp / 16, attacker.maxhp - attacker.hp);
                let ins = Instruction::Heal(HealInstruction {
                    side_ref: side_ref.clone(),
                    heal_amount: heal_amount,
                });
                attacker.hp += heal_amount;
                instructions.instruction_list.push(ins);
            }
        }
        Items::TOXICORB => {
            if !immune_to_status(state, &MoveTarget::User, side_ref, &PokemonStatus::TOXIC) {
                let side = state.get_side(side_ref);
                let ins = Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: side_ref.clone(),
                    pokemon_index: side.active_index,
                    new_status: PokemonStatus::TOXIC,
                    old_status: side.get_active_immutable().status,
                });
                side.get_active().status = PokemonStatus::TOXIC;
                instructions.instruction_list.push(ins);
            }
        }
        _ => {}
    }
}

pub fn item_modify_attack_against(
    state: &State,
    attacking_choice: &mut Choice,
    attacking_side_ref: &SideReference,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    #[cfg(feature = "doubles")]
    let is_doubles = is_doubles_state(state);
    #[cfg(not(feature = "doubles"))]
    let is_doubles = false;
    match defending_side.get_active_immutable().item {
        Items::ABSORBBULB => {
            if attacking_choice.move_type == PokemonType::WATER {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 1,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                    }),
                    target: MoveTarget::Opponent,
                });
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::RemoveItem,
                    target: MoveTarget::Opponent,
                });
            }
        }
        Items::AIRBALLOON => {
            if attacking_choice.move_type == PokemonType::GROUND
                && attacking_choice.move_id != Choices::THOUSANDARROWS
            {
                attacking_choice.base_power = 0.0;
            } else if attacking_choice.target == MoveTarget::Opponent
                && attacking_choice.category != MoveCategory::Status
            {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::RemoveItem,
                    target: MoveTarget::Opponent,
                });
            }
        }
        Items::ASSAULTVEST if !is_doubles => {
            if attacking_choice.targets_special_defense() {
                attacking_choice.base_power /= 1.5;
            }
        }
        Items::METALPOWDER
            if !is_doubles && attacking_side.get_active_immutable().id == PokemonName::DITTO =>
        {
            attacking_choice.base_power /= 1.5;
        }
        Items::CELLBATTERY => {
            if attacking_choice.move_type == PokemonType::ELECTRIC {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::Boost(StatBoosts {
                        attack: 1,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                    }),
                    target: MoveTarget::Opponent,
                });
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::RemoveItem,
                    target: MoveTarget::Opponent,
                });
            }
        }
        Items::EVIOLITE if !is_doubles => {
            attacking_choice.base_power /= 1.5;
        }
        Items::ROCKYHELMET => {
            if attacking_choice.flags.contact {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::Heal(-0.166),
                    target: MoveTarget::User,
                })
            }
        }
        Items::WEAKNESSPOLICY => {
            if attacking_choice.category != MoveCategory::Status
                && type_effectiveness_modifier(
                    &attacking_choice.move_type,
                    &defending_side.get_active_immutable(),
                ) > 1.0
            {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::Boost(StatBoosts {
                        attack: 2,
                        defense: 0,
                        special_attack: 2,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                    }),
                    target: MoveTarget::Opponent,
                });
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::RemoveItem,
                    target: MoveTarget::Opponent,
                });
            }
        }
        Items::SOULDEW if !is_doubles => {
            if defending_side.get_active_immutable().id == PokemonName::LATIOS
                || defending_side.get_active_immutable().id == PokemonName::LATIAS
            {
                #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
                if attacking_choice.category == MoveCategory::Special {
                    attacking_choice.base_power /= 1.5;
                }
            }
        }
        _ => {}
    }
}

fn plate_type(item: Items) -> Option<PokemonType> {
    match item {
        Items::FISTPLATE => Some(PokemonType::FIGHTING),
        Items::SKYPLATE => Some(PokemonType::FLYING),
        Items::TOXICPLATE => Some(PokemonType::POISON),
        Items::EARTHPLATE => Some(PokemonType::GROUND),
        Items::STONEPLATE => Some(PokemonType::ROCK),
        Items::INSECTPLATE => Some(PokemonType::BUG),
        Items::SPOOKYPLATE => Some(PokemonType::GHOST),
        Items::IRONPLATE => Some(PokemonType::STEEL),
        Items::FLAMEPLATE => Some(PokemonType::FIRE),
        Items::SPLASHPLATE => Some(PokemonType::WATER),
        Items::MEADOWPLATE => Some(PokemonType::GRASS),
        Items::ZAPPLATE => Some(PokemonType::ELECTRIC),
        Items::MINDPLATE => Some(PokemonType::PSYCHIC),
        Items::ICICLEPLATE => Some(PokemonType::ICE),
        Items::DRACOPLATE => Some(PokemonType::DRAGON),
        Items::DREADPLATE => Some(PokemonType::DARK),
        Items::PIXIEPLATE => Some(PokemonType::FAIRY),
        _ => None,
    }
}

pub(crate) fn type_boost_item_multiplier(
    attacker: &Pokemon,
    move_type: &PokemonType,
) -> Option<(f32, i32)> {
    if let Some(pt) = plate_type(attacker.item) {
        return (*move_type == pt).then_some((1.2, 4915));
    }
    let boost_1_2 = match attacker.item {
        Items::BLACKBELT => *move_type == PokemonType::FIGHTING,
        Items::BLACKGLASSES => *move_type == PokemonType::DARK,
        Items::CHARCOAL => *move_type == PokemonType::FIRE,
        Items::DRAGONFANG | Items::DRAGONSCALE => *move_type == PokemonType::DRAGON,
        Items::FAIRYFEATHER => *move_type == PokemonType::FAIRY,
        Items::METALCOAT => *move_type == PokemonType::STEEL,
        Items::MYSTICWATER | Items::SEAINCENSE | Items::WAVEINCENSE => {
            *move_type == PokemonType::WATER
        }
        Items::NEVERMELTICE => *move_type == PokemonType::ICE,
        Items::ODDINCENSE | Items::TWISTEDSPOON => *move_type == PokemonType::PSYCHIC,
        Items::POISONBARB => *move_type == PokemonType::POISON,
        Items::SHARPBEAK => *move_type == PokemonType::FLYING,
        Items::SILKSCARF => *move_type == PokemonType::NORMAL,
        Items::SILVERPOWDER => *move_type == PokemonType::BUG,
        Items::SOFTSAND => *move_type == PokemonType::GROUND,
        Items::SPELLTAG => *move_type == PokemonType::GHOST,
        Items::MIRACLESEED => *move_type == PokemonType::GRASS,
        Items::HARDSTONE => *move_type == PokemonType::ROCK,
        Items::MAGNET => *move_type == PokemonType::ELECTRIC,
        Items::WELLSPRINGMASK => matches!(
            attacker.id,
            PokemonName::OGERPONWELLSPRING | PokemonName::OGERPONWELLSPRINGTERA
        ),
        Items::HEARTHFLAMEMASK => matches!(
            attacker.id,
            PokemonName::OGERPONHEARTHFLAME | PokemonName::OGERPONHEARTHFLAMETERA
        ),
        Items::CORNERSTONEMASK => matches!(
            attacker.id,
            PokemonName::OGERPONCORNERSTONE | PokemonName::OGERPONCORNERSTONETERA
        ),
        Items::GRISEOUSORB | Items::GRISEOUSCORE => {
            matches!(
                attacker.id,
                PokemonName::GIRATINAORIGIN | PokemonName::GIRATINA
            ) && matches!(move_type, PokemonType::DRAGON | PokemonType::GHOST)
        }
        Items::LUSTROUSORB | Items::LUSTROUSGLOBE => {
            matches!(attacker.id, PokemonName::PALKIAORIGIN | PokemonName::PALKIA)
                && matches!(move_type, PokemonType::DRAGON | PokemonType::WATER)
        }
        Items::ADAMANTORB | Items::ADAMANTCRYSTAL => {
            matches!(attacker.id, PokemonName::DIALGAORIGIN | PokemonName::DIALGA)
                && matches!(move_type, PokemonType::DRAGON | PokemonType::STEEL)
        }
        #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
        Items::SOULDEW => {
            matches!(attacker.id, PokemonName::LATIOS | PokemonName::LATIAS)
                && matches!(move_type, PokemonType::DRAGON | PokemonType::PSYCHIC)
        }
        Items::PINKBOW | Items::POLKADOTBOW => {
            return (*move_type == PokemonType::NORMAL).then_some((1.1, 4505));
        }
        _ => false,
    };
    boost_1_2.then_some((1.2, 4915))
}

pub fn item_modify_attack_being_used(
    state: &State,
    attacking_choice: &mut Choice,
    attacking_side_ref: &SideReference,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    #[cfg(feature = "doubles")]
    let is_doubles = is_doubles_state(state);
    #[cfg(not(feature = "doubles"))]
    let is_doubles = false;
    let attacker = attacking_side.get_active_immutable();
    if attacking_choice.move_id == Choices::JUDGMENT {
        if let Some(pt) = plate_type(attacker.item) {
            attacking_choice.move_type = pt;
        }
    }
    if !is_doubles {
        if let Some((mult, _)) = type_boost_item_multiplier(attacker, &attacking_choice.move_type) {
            attacking_choice.base_power *= mult;
        }
    }
    match attacker.item {
        Items::CHOICEBAND if !is_doubles => {
            if attacking_choice.category == MoveCategory::Physical {
                attacking_choice.base_power *= 1.5;
            }
        }
        Items::CHOICESPECS if !is_doubles => {
            if attacking_choice.category == MoveCategory::Special {
                attacking_choice.base_power *= 1.5;
            }
        }
        Items::EXPERTBELT if !is_doubles => {
            if type_effectiveness_modifier(
                &attacking_choice.move_type,
                &defending_side.get_active_immutable(),
            ) > 1.0
            {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::LIFEORB => {
            if attacking_choice.category != MoveCategory::Status {
                if !is_doubles {
                    attacking_choice.base_power *= 1.3;
                }

                #[cfg(feature = "gen4")]
                if !defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SUBSTITUTE)
                    && attacker.ability != Abilities::MAGICGUARD
                {
                    attacking_choice.add_or_create_secondaries(Secondary {
                        chance: 100.0,
                        effect: Effect::Heal(-0.1),
                        target: MoveTarget::User,
                    });
                }

                #[cfg(not(feature = "gen4"))]
                if attacker.ability != Abilities::MAGICGUARD {
                    attacking_choice.add_or_create_secondaries(Secondary {
                        chance: 100.0,
                        effect: Effect::Heal(-0.1),
                        target: MoveTarget::User,
                    });
                }
            }
        }
        Items::MUSCLEBAND if !is_doubles => {
            if attacking_choice.category == MoveCategory::Physical {
                attacking_choice.base_power *= 1.1;
            }
        }
        Items::PUNCHINGGLOVE => {
            if attacking_choice.flags.punch {
                if !is_doubles {
                    attacking_choice.base_power *= 1.1;
                }
                attacking_choice.flags.contact = false
            }
        }
        Items::SHELLBELL if !(is_doubles && attacking_choice.move_id == Choices::FLING) => {
            attacking_choice.drain = Some(0.125);
        }
        #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
        Items::SOULDEW if !is_doubles => {
            if (attacker.id == PokemonName::LATIOS || attacker.id == PokemonName::LATIAS)
                && attacking_choice.category == MoveCategory::Special
            {
                attacking_choice.base_power *= 1.5;
            }
        }
        Items::THROATSPRAY => {
            if attacking_choice.flags.sound {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 1,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                    }),
                    target: MoveTarget::User,
                });
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::RemoveItem,
                    target: MoveTarget::User,
                });
            }
        }
        Items::THICKCLUB if !is_doubles => match attacker.id {
            PokemonName::CUBONE
            | PokemonName::MAROWAK
            | PokemonName::MAROWAKALOLA
            | PokemonName::MAROWAKALOLATOTEM => {
                attacking_choice.base_power *= 2.0;
            }
            _ => {}
        },
        Items::WISEGLASSES if !is_doubles => {
            if attacking_choice.category == MoveCategory::Special {
                attacking_choice.base_power *= 1.1;
            }
        }
        Items::LIGHTBALL if !is_doubles => {
            if attacker.id.is_pikachu_variant() {
                attacking_choice.base_power *= 2.0;
            }
        }
        _ => {}
    }
}
