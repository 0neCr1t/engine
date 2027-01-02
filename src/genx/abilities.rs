#![allow(unused_variables)]
use super::choice_effects::starts_charging;
use super::damage_calc::type_effectiveness_modifier;
#[cfg(feature = "doubles")]
use super::generate_instructions::{
    activate_entry_terrain_seeds, combine_duplicate_instructions, get_effective_speed,
};
use super::generate_instructions::{
    add_remove_status_instructions, apply_boost_focused, apply_boost_instruction,
    get_active_protosynthesis, get_active_quarkdrive, push_and_apply, set_terrain_from,
    set_weather, set_weather_from,
};
#[cfg(feature = "doubles")]
use super::items::{
    ability_shield_active, activate_mirror_herb, activate_terrain_seed, has_ability_shield,
};
use super::items::{change_held_item, get_choice_move_disable_instructions, Items};
use super::state::{PokemonVolatileStatus, Terrain, Weather};
use crate::choices::{
    Boost, Choice, Choices, Effect, Heal, MoveCategory, MoveTarget, Secondary, StatBoosts,
    VolatileStatus, MOVES,
};
use crate::define_enum_with_from_str;
use crate::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeAbilityInstruction,
    ChangeItemInstruction, ChangeSideConditionInstruction, ChangeStatusInstruction, ChangeType,
    ChangeVolatileStatusDurationInstruction, DamageInstruction, FormeChangeInstruction,
    HealInstruction, Instruction, RemoveVolatileStatusInstruction, StateInstructions,
    TransformInstruction,
};
use crate::pokemon::PokemonName;
#[cfg(feature = "doubles")]
use crate::state::{is_doubles_state, BattlePosition};
use crate::state::{
    Pokemon, PokemonBoostableStat, PokemonIndex, PokemonSideCondition, PokemonStatus, PokemonType,
    Side, SideReference, State, VolatileStatusBitset, DISABLE_TIMER,
};
use std::cmp;

#[cfg(any(feature = "gen4", feature = "gen5"))]
pub const WEATHER_ABILITY_TURNS: i8 = -1;

#[cfg(any(
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const WEATHER_ABILITY_TURNS: i8 = 5;

define_enum_with_from_str! {
    #[repr(i16)]
    #[derive(PartialEq, Debug, Clone, Copy)]
    Abilities {
        NONE,
        ARMORTAIL,
        RIPEN,
        TANGLEDFEET,
        DRAGONSMAW,
        CLEARBODY,
        GALVANIZE,
        VITALSPIRIT,
        AERILATE,
        DEFIANT,
        CUTECHARM,
        NEUROFORCE,
        SOUNDPROOF,
        RKSSYSTEM,
        POISONPOINT,
        STAKEOUT,
        UNNERVE,
        ROCKHEAD,
        AURABREAK,
        MIMICRY,
        BULLETPROOF,
        POWEROFALCHEMY,
        TECHNICIAN,
        MULTISCALE,
        ARENATRAP,
        BATTLEBOND,
        DISGUISE,
        EARLYBIRD,
        LIGHTNINGROD,
        MAGICIAN,
        REFRIGERATE,
        FRIENDGUARD,
        NOABILITY,
        GULPMISSILE,
        POWERCONSTRUCT,
        FORECAST,
        PRANKSTER,
        PROTEAN,
        ASONEGLASTRIER,
        SHADOWTAG,
        SHARPNESS,
        WINDRIDER,
        SKILLLINK,
        INTREPIDSWORD,
        SOULHEART,
        SWIFTSWIM,
        EARTHEATER,
        SUPERLUCK,
        SUPREMEOVERLORD,
        INSOMNIA,
        DANCER,
        STEAMENGINE,
        ANGERPOINT,
        CONTRARY,
        MAGMAARMOR,
        HUNGERSWITCH,
        RECEIVER,
        ZENMODE,
        EMERGENCYEXIT,
        ILLUSION,
        WEAKARMOR,
        DROUGHT,
        INNARDSOUT,
        SHIELDSDOWN,
        ADAPTABILITY,
        CORROSION,
        LONGREACH,
        PUREPOWER,
        TINTEDLENS,
        QUEENLYMAJESTY,
        DESOLATELAND,
        MOXIE,
        SAPSIPPER,
        SLUSHRUSH,
        BIGPECKS,
        STALL,
        WHITESMOKE,
        FLAREBOOST,
        SHADOWSHIELD,
        LIQUIDVOICE,
        MISTYSURGE,
        MULTITYPE,
        NOGUARD,
        TORRENT,
        DELTASTREAM,
        KLUTZ,
        LIBERO,
        SERENEGRACE,
        CURSEDBODY,
        UNAWARE,
        LIGHTMETAL,
        MARVELSCALE,
        TELEPATHY,
        QUICKDRAW,
        HYPERCUTTER,
        SYMBIOSIS,
        PLUS,
        MIRRORARMOR,
        PASTELVEIL,
        TOUGHCLAWS,
        EFFECTSPORE,
        MUMMY,
        BADDREAMS,
        MAGICGUARD,
        SANDSTREAM,
        POWERSPOT,
        FLAMEBODY,
        RECKLESS,
        PRESSURE,
        GOOEY,
        IMMUNITY,
        LEAFGUARD,
        HUGEPOWER,
        SOLARPOWER,
        SCHOOLING,
        MOTORDRIVE,
        ANTICIPATION,
        MERCILESS,
        TRACE,
        NATURALCURE,
        HARVEST,
        SUCTIONCUPS,
        ICEFACE,
        ROUGHSKIN,
        WONDERGUARD,
        WATERVEIL,
        FAIRYAURA,
        SANDSPIT,
        SEEDSOWER,
        TOXICDEBRIS,
        INTIMIDATE,
        DAUNTLESSSHIELD,
        AROMAVEIL,
        AIRLOCK,
        NORMALIZE,
        DARKAURA,
        VICTORYSTAR,
        GRASSYSURGE,
        STURDY,
        PICKPOCKET,
        ELECTRICSURGE,
        HADRONENGINE,
        ORICHALCUMPULSE,
        RUNAWAY,
        OBLIVIOUS,
        SURGESURFER,
        LEVITATE,
        ASONESPECTRIER,
        PICKUP,
        ICEBODY,
        CURIOUSMEDICINE,
        FLOWERVEIL,
        STATIC,
        WONDERSKIN,
        OVERGROW,
        PROPELLERTAIL,
        THICKFAT,
        GLUTTONY,
        KEENEYE,
        MOUNTAINEER,
        FLASHFIRE,
        COMPOUNDEYES,
        STEELWORKER,
        COMATOSE,
        BALLFETCH,
        DAZZLING,
        DOWNLOAD,
        TRANSISTOR,
        MOLDBREAKER,
        MYCELIUMMIGHT,
        LIQUIDOOZE,
        POISONHEAL,
        PRISMARMOR,
        SNIPER,
        STENCH,
        COMPETITIVE,
        SWARM,
        STALWART,
        ILLUMINATE,
        TURBOBLAZE,
        GORILLATACTICS,
        SPEEDBOOST,
        GUARDDOG,
        HEATPROOF,
        SNOWCLOAK,
        TERAVOLT,
        CHILLINGNEIGH,
        SHIELDDUST,
        RIVALRY,
        PRIMORDIALSEA,
        SCREENCLEANER,
        MAGNETPULL,
        HONEYGATHER,
        COTTONDOWN,
        GRASSPELT,
        BATTLEARMOR,
        BEASTBOOST,
        BERSERK,
        MINUS,
        RAINDISH,
        SYNCHRONIZE,
        FILTER,
        TRUANT,
        FURCOAT,
        FULLMETALBODY,
        REGENERATOR,
        FOREWARN,
        IRONBARBS,
        STAMINA,
        SANDRUSH,
        COLORCHANGE,
        BLAZE,
        ANALYTIC,
        TANGLINGHAIR,
        CLOUDNINE,
        STEELYSPIRIT,
        QUICKFEET,
        MAGICBOUNCE,
        MEGALAUNCHER,
        HEAVYMETAL,
        STORMDRAIN,
        PIXILATE,
        WATERCOMPACTION,
        JUSTIFIED,
        SLOWSTART,
        SNOWWARNING,
        FLOWERGIFT,
        SHEDSKIN,
        WIMPOUT,
        ICESCALES,
        INFILTRATOR,
        LIMBER,
        PSYCHICSURGE,
        DEFEATIST,
        WATERABSORB,
        IMPOSTER,
        DRYSKIN,
        FLUFFY,
        UNBURDEN,
        CHEEKPOUCH,
        STANCECHANGE,
        MOODY,
        ROCKYPAYLOAD,
        PUNKROCK,
        SANDVEIL,
        PARENTALBOND,
        STRONGJAW,
        BATTERY,
        HEALER,
        STEADFAST,
        DAMP,
        PERISHBODY,
        TRIAGE,
        SHEERFORCE,
        OWNTEMPO,
        FRISK,
        VOLTABSORB,
        GALEWINGS,
        AFTERMATH,
        STICKYHOLD,
        GRIMNEIGH,
        IRONFIST,
        REBOUND,
        UNSEENFIST,
        SOLIDROCK,
        HUSTLE,
        HYDRATION,
        SCRAPPY,
        MINDSEYE,
        OVERCOAT,
        NEUTRALIZINGGAS,
        SWEETVEIL,
        DRIZZLE,
        INNERFOCUS,
        POISONTOUCH,
        WANDERINGSPIRIT,
        GUTS,
        SHELLARMOR,
        RATTLED,
        WATERBUBBLE,
        SANDFORCE,
        TOXICBOOST,
        PERSISTENT,
        CHLOROPHYLL,
        SIMPLE,
        PURIFYINGSALT,
        EMBODYASPECTWELLSPRING,
        EMBODYASPECTCORNERSTONE,
        EMBODYASPECTHEARTHFLAME,
        EMBODYASPECTTEAL,
        ANGERSHELL,
        BEADSOFRUIN,
        COMMANDER,
        COSTAR,
        CUDCHEW,
        ELECTROMORPHOSIS,
        EMBODYASPECT,
        GOODASGOLD,
        HOSPITALITY,
        LINGERINGAROMA,
        OPPORTUNIST,
        POISONPUPPETEER,
        PROTOSYNTHESIS,
        QUARKDRIVE,
        SUPERSWEETSYRUP,
        SWORDOFRUIN,
        TABLETSOFRUIN,
        TERASHELL,
        TERASHIFT,
        TERAFORMZERO,
        THERMALEXCHANGE,
        TOXICCHAIN,
        VESSELOFRUIN,
        WELLBAKEDBODY,
        WINDPOWER,
        ZEROTOHERO,
        MEGASOL,
        DRAGONIZE,
        SPICYSPRAY,
        PIERCINGDRILL,
        EELEVATE,
        FIREMANE,
        AURAGUARD,
        SPECIALORDER,
    },
    default = NONE
}

pub fn ignores_target_ability(
    attacking_pkmn: &Pokemon,
    choice: &Choice,
    target_ability: &Abilities,
) -> bool {
    ignores_target_ability_with(attacking_pkmn.ability, choice, target_ability)
}

pub(crate) fn ignores_target_ability_with(
    attacking_ability: Abilities,
    choice: &Choice,
    target_ability: &Abilities,
) -> bool {
    (attacking_ability == Abilities::MOLDBREAKER
        || choice.move_id == Choices::MOONGEISTBEAM
        || choice.move_id == Choices::PHOTONGEYSER
        || choice.move_id == Choices::SUNSTEELSTRIKE
        || (attacking_ability == Abilities::MYCELIUMMIGHT
            && choice.category == MoveCategory::Status)
        || attacking_ability == Abilities::TERAVOLT
        || attacking_ability == Abilities::TURBOBLAZE)
        && mold_breaker_ignores(target_ability)
}

fn mold_breaker_ignores(ability: &Abilities) -> bool {
    match ability {
        Abilities::BATTLEARMOR
        | Abilities::CLEARBODY
        | Abilities::ARMORTAIL
        | Abilities::EARTHEATER
        | Abilities::GUARDDOG
        | Abilities::GOODASGOLD
        | Abilities::ILLUMINATE
        | Abilities::MINDSEYE
        | Abilities::PURIFYINGSALT
        | Abilities::TERASHELL
        | Abilities::THERMALEXCHANGE
        | Abilities::WELLBAKEDBODY
        | Abilities::DAMP
        | Abilities::DRYSKIN
        | Abilities::FILTER
        | Abilities::FLASHFIRE
        | Abilities::FLOWERGIFT
        | Abilities::HEATPROOF
        | Abilities::HYPERCUTTER
        | Abilities::IMMUNITY
        | Abilities::INNERFOCUS
        | Abilities::INSOMNIA
        | Abilities::KEENEYE
        | Abilities::LEAFGUARD
        | Abilities::LEVITATE
        | Abilities::EELEVATE
        | Abilities::LIGHTNINGROD
        | Abilities::LIMBER
        | Abilities::MAGMAARMOR
        | Abilities::MARVELSCALE
        | Abilities::MOTORDRIVE
        | Abilities::WINDRIDER
        | Abilities::OBLIVIOUS
        | Abilities::OWNTEMPO
        | Abilities::SANDVEIL
        | Abilities::SHELLARMOR
        | Abilities::SHIELDDUST
        | Abilities::SIMPLE
        | Abilities::SNOWCLOAK
        | Abilities::SOLIDROCK
        | Abilities::SOUNDPROOF
        | Abilities::STICKYHOLD
        | Abilities::STORMDRAIN
        | Abilities::STURDY
        | Abilities::SUCTIONCUPS
        | Abilities::TANGLEDFEET
        | Abilities::THICKFAT
        | Abilities::UNAWARE
        | Abilities::VITALSPIRIT
        | Abilities::VOLTABSORB
        | Abilities::WATERABSORB
        | Abilities::WATERVEIL
        | Abilities::WHITESMOKE
        | Abilities::WONDERGUARD
        | Abilities::BIGPECKS
        | Abilities::CONTRARY
        | Abilities::FRIENDGUARD
        | Abilities::HEAVYMETAL
        | Abilities::LIGHTMETAL
        | Abilities::MAGICBOUNCE
        | Abilities::MULTISCALE
        | Abilities::SAPSIPPER
        | Abilities::TELEPATHY
        | Abilities::WONDERSKIN
        | Abilities::AURABREAK
        | Abilities::AURAGUARD
        | Abilities::AROMAVEIL
        | Abilities::BULLETPROOF
        | Abilities::FLOWERVEIL
        | Abilities::FURCOAT
        | Abilities::OVERCOAT
        | Abilities::SWEETVEIL
        | Abilities::DAZZLING
        | Abilities::DISGUISE
        | Abilities::FLUFFY
        | Abilities::QUEENLYMAJESTY
        | Abilities::WATERBUBBLE
        | Abilities::ICESCALES
        | Abilities::ICEFACE
        | Abilities::MIRRORARMOR
        | Abilities::PASTELVEIL
        | Abilities::PUNKROCK
        | Abilities::GRASSPELT => true,
        #[cfg(any(feature = "gen6", feature = "gen7"))]
        Abilities::DARKAURA | Abilities::FAIRYAURA => true,
        _ => false,
    }
}

fn protosynthesus_or_quarkdrive_on_switch_in(
    thing_is_active: bool,
    volatile: PokemonVolatileStatus,
    instructions: &mut StateInstructions,
    attacking_side: &mut Side,
    side_ref: &SideReference,
) {
    let active_pkmn = attacking_side.get_active();
    if thing_is_active {
        instructions
            .instruction_list
            .push(Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: volatile,
                },
            ));
        attacking_side.volatile_statuses.insert(volatile);
    } else if active_pkmn.item == Items::BOOSTERENERGY {
        instructions
            .instruction_list
            .push(Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: *side_ref,
                current_item: Items::BOOSTERENERGY,
                new_item: Items::NONE,
            }));
        instructions
            .instruction_list
            .push(Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: volatile,
                },
            ));
        active_pkmn.item = Items::NONE;
        attacking_side.volatile_statuses.insert(volatile);
    }
}

pub(crate) fn protosynthesis_volatile_from_side(side: &Side) -> PokemonVolatileStatus {
    match side.calculate_highest_stat() {
        PokemonBoostableStat::Attack => PokemonVolatileStatus::PROTOSYNTHESISATK,
        PokemonBoostableStat::Defense => PokemonVolatileStatus::PROTOSYNTHESISDEF,
        PokemonBoostableStat::SpecialAttack => PokemonVolatileStatus::PROTOSYNTHESISSPA,
        PokemonBoostableStat::SpecialDefense => PokemonVolatileStatus::PROTOSYNTHESISSPD,
        PokemonBoostableStat::Speed => PokemonVolatileStatus::PROTOSYNTHESISSPE,
        _ => panic!("Invalid stat for protosynthesis"),
    }
}

pub(crate) fn quarkdrive_volatile_from_side(side: &Side) -> PokemonVolatileStatus {
    match side.calculate_highest_stat() {
        PokemonBoostableStat::Attack => PokemonVolatileStatus::QUARKDRIVEATK,
        PokemonBoostableStat::Defense => PokemonVolatileStatus::QUARKDRIVEDEF,
        PokemonBoostableStat::SpecialAttack => PokemonVolatileStatus::QUARKDRIVESPA,
        PokemonBoostableStat::SpecialDefense => PokemonVolatileStatus::QUARKDRIVESPD,
        PokemonBoostableStat::Speed => PokemonVolatileStatus::QUARKDRIVESPE,
        _ => panic!("Invalid stat for quarkdrive"),
    }
}

pub(super) fn remove_unburden(
    side: &mut Side,
    side_ref: SideReference,
    ins: &mut StateInstructions,
) {
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::UNBURDEN)
    {
        side.volatile_statuses
            .remove(&PokemonVolatileStatus::UNBURDEN);
        ins.instruction_list.push(Instruction::RemoveVolatileStatus(
            RemoveVolatileStatusInstruction {
                side_ref,
                volatile_status: PokemonVolatileStatus::UNBURDEN,
            },
        ));
    }
}

pub(crate) fn supreme_overlord_fallen(side: &Side) -> usize {
    PokemonVolatileStatus::FALLEN
        .iter()
        .position(|status| side.volatile_statuses.contains(status))
        .unwrap_or_else(|| fainted_teammates(side))
}

fn fainted_teammates(side: &Side) -> usize {
    let active = side.get_active_immutable();
    let own = i8::from(active.hp == 0 && active.id != PokemonName::NONE);
    (side.num_fainted_pkmn() - own).clamp(0, 5) as usize
}

pub(crate) fn record_supreme_overlord_fallen(
    side: &mut Side,
    side_ref: SideReference,
    started: bool,
    ins: &mut StateInstructions,
) {
    let fallen = if started { fainted_teammates(side) } else { 0 };
    let status = PokemonVolatileStatus::FALLEN[fallen];
    if side.volatile_statuses.contains(&status) {
        return;
    }
    forget_supreme_overlord_fallen(side, side_ref, ins);
    side.volatile_statuses.insert(status);
    ins.instruction_list.push(Instruction::ApplyVolatileStatus(
        ApplyVolatileStatusInstruction {
            side_ref,
            volatile_status: status,
        },
    ));
}

pub(crate) fn forget_supreme_overlord_fallen(
    side: &mut Side,
    side_ref: SideReference,
    ins: &mut StateInstructions,
) {
    for status in PokemonVolatileStatus::FALLEN {
        if side.volatile_statuses.remove_with_check(&status) {
            ins.instruction_list.push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref,
                    volatile_status: status,
                },
            ));
        }
    }
}

pub(crate) fn usable_ability(pkmn: &Pokemon) -> Abilities {
    if pkmn.transform_original.is_some() && ability_no_transform(pkmn.ability) {
        Abilities::NONE
    } else {
        pkmn.ability
    }
}

pub fn focused_abilities(
    state: &State,
    side_ref: &SideReference,
) -> (Abilities, Option<Abilities>, Abilities) {
    #[cfg(feature = "doubles")]
    let partner = is_doubles_state(state).then(|| effective_partner_ability(state, side_ref));
    #[cfg(not(feature = "doubles"))]
    let partner = None;
    (
        effective_ability_focused(state, side_ref),
        partner,
        effective_ability_focused(state, &side_ref.get_other_side()),
    )
}

fn hook_abilities(state: &State, side_ref: &SideReference) -> (Abilities, Abilities) {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        let (own, _, foe) = focused_abilities(state, side_ref);
        return (own, foe);
    }
    move_modifier_abilities(state, side_ref)
}

#[cfg(feature = "doubles")]
#[cfg(feature = "champions")]
pub const HEALER_CHANCE: f32 = 0.5;

#[cfg(feature = "doubles")]
#[cfg(not(feature = "champions"))]
pub const HEALER_CHANCE: f32 = 0.3;

pub fn ability_cant_suppress(ability: Abilities) -> bool {
    matches!(
        ability,
        Abilities::ASONEGLASTRIER
            | Abilities::ASONESPECTRIER
            | Abilities::BATTLEBOND
            | Abilities::COMATOSE
            | Abilities::DISGUISE
            | Abilities::GULPMISSILE
            | Abilities::ICEFACE
            | Abilities::MULTITYPE
            | Abilities::POWERCONSTRUCT
            | Abilities::RKSSYSTEM
            | Abilities::SCHOOLING
            | Abilities::SHIELDSDOWN
            | Abilities::STANCECHANGE
            | Abilities::TERASHIFT
            | Abilities::ZENMODE
            | Abilities::ZEROTOHERO
    )
}

#[cfg(feature = "doubles")]
pub fn ability_no_trace(ability: Abilities) -> bool {
    matches!(
        ability,
        Abilities::NONE
            | Abilities::NOABILITY
            | Abilities::ASONEGLASTRIER
            | Abilities::ASONESPECTRIER
            | Abilities::BATTLEBOND
            | Abilities::COMATOSE
            | Abilities::COMMANDER
            | Abilities::DISGUISE
            | Abilities::EMBODYASPECT
            | Abilities::EMBODYASPECTCORNERSTONE
            | Abilities::EMBODYASPECTHEARTHFLAME
            | Abilities::EMBODYASPECTTEAL
            | Abilities::EMBODYASPECTWELLSPRING
            | Abilities::FLOWERGIFT
            | Abilities::FORECAST
            | Abilities::HUNGERSWITCH
            | Abilities::ICEFACE
            | Abilities::ILLUSION
            | Abilities::IMPOSTER
            | Abilities::MULTITYPE
            | Abilities::NEUTRALIZINGGAS
            | Abilities::POISONPUPPETEER
            | Abilities::POWERCONSTRUCT
            | Abilities::POWEROFALCHEMY
            | Abilities::PROTOSYNTHESIS
            | Abilities::QUARKDRIVE
            | Abilities::RECEIVER
            | Abilities::RKSSYSTEM
            | Abilities::SCHOOLING
            | Abilities::SHIELDSDOWN
            | Abilities::STANCECHANGE
            | Abilities::TERAFORMZERO
            | Abilities::TERASHELL
            | Abilities::TERASHIFT
            | Abilities::TRACE
            | Abilities::ZENMODE
            | Abilities::ZEROTOHERO
    )
}

#[cfg(feature = "doubles")]
pub fn ability_no_receiver(ability: Abilities) -> bool {
    ability_no_trace(ability) || ability == Abilities::WONDERGUARD
}

fn ability_no_transform(ability: Abilities) -> bool {
    matches!(
        ability,
        Abilities::BATTLEBOND
            | Abilities::DISGUISE
            | Abilities::EMBODYASPECT
            | Abilities::EMBODYASPECTCORNERSTONE
            | Abilities::EMBODYASPECTHEARTHFLAME
            | Abilities::EMBODYASPECTTEAL
            | Abilities::EMBODYASPECTWELLSPRING
            | Abilities::GULPMISSILE
            | Abilities::HUNGERSWITCH
            | Abilities::ICEFACE
            | Abilities::NEUTRALIZINGGAS
            | Abilities::PROTOSYNTHESIS
            | Abilities::QUARKDRIVE
            | Abilities::SCHOOLING
            | Abilities::SHIELDSDOWN
            | Abilities::TERASHIFT
            | Abilities::ZEROTOHERO
    )
}

fn is_transformed(state: &State, pkmn: &Pokemon, volatiles: &VolatileStatusBitset) -> bool {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) && volatiles.contains(&PokemonVolatileStatus::TRANSFORMED) {
        return true;
    }
    pkmn.transform_original.is_some()
}

fn singles_ability(side: &Side, gas_suppresses: bool) -> Abilities {
    let ability = usable_ability(side.get_active_immutable());
    let suppressed = side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::GASTROACID)
        || (gas_suppresses && ability != Abilities::NEUTRALIZINGGAS);
    if suppressed && !ability_cant_suppress(ability) {
        Abilities::NONE
    } else {
        ability
    }
}

fn holds_neutralizing_gas(side: &Side) -> bool {
    side.get_active_immutable().ability == Abilities::NEUTRALIZINGGAS
        && singles_ability(side, false) == Abilities::NEUTRALIZINGGAS
}

fn holds_living_neutralizing_gas(side: &Side) -> bool {
    side.get_active_immutable().hp > 0 && holds_neutralizing_gas(side)
}

pub(crate) fn singles_field_ability(side: &Side, foe: &Side) -> Abilities {
    singles_ability(side, holds_living_neutralizing_gas(foe))
}

#[cfg(feature = "doubles")]
pub fn slot_volatiles(side: &Side, slot: usize) -> Option<&VolatileStatusBitset> {
    match slot {
        0 => Some(&side.volatile_statuses),
        1 => side.slot_b.as_ref().map(|s| &s.volatile_statuses),
        _ => None,
    }
}

#[cfg(feature = "doubles")]
fn neutralizing_gas_active_excluding(
    state: &State,
    excluded: Option<(SideReference, PokemonIndex)>,
) -> bool {
    for pos in ACTIVE_POSITIONS {
        let side = state.get_side_immutable(&pos.side);
        let idx = match side.active_index_of(pos.slot) {
            Some(i) => i,
            None => continue,
        };
        let pkmn = &side.pokemon[idx];
        if pkmn.ability != Abilities::NEUTRALIZINGGAS
            || pkmn.hp <= 0
            || excluded == Some((pos.side, idx))
        {
            continue;
        }
        let volatiles = match slot_volatiles(side, pos.slot) {
            Some(v) => v,
            None => continue,
        };
        if !volatiles.contains(&PokemonVolatileStatus::GASTROACID)
            && !is_transformed(state, pkmn, volatiles)
        {
            return true;
        }
    }
    state
        .ally_view_foes
        .is_some_and(|foes| foes.contains(&Abilities::NEUTRALIZINGGAS))
}

#[cfg(feature = "doubles")]
pub fn neutralizing_gas_active(state: &State) -> bool {
    neutralizing_gas_active_excluding(state, None)
}

#[cfg(feature = "doubles")]
fn effective_ability(
    state: &State,
    pkmn: &Pokemon,
    volatiles: &VolatileStatusBitset,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
) -> Abilities {
    if pkmn.ability == Abilities::NONE {
        return Abilities::NONE;
    }
    if is_transformed(state, pkmn, volatiles) && ability_no_transform(pkmn.ability) {
        return Abilities::NONE;
    }
    if ability_cant_suppress(pkmn.ability) {
        return pkmn.ability;
    }
    if volatiles.contains(&PokemonVolatileStatus::GASTROACID) {
        return Abilities::NONE;
    }
    if pkmn.ability == Abilities::NEUTRALIZINGGAS
        || volatiles.contains(&PokemonVolatileStatus::COMMANDING)
        || ability_shield_active(pkmn, volatiles)
    {
        return pkmn.ability;
    }
    if neutralizing_gas_active_excluding(state, excluded_gas) {
        Abilities::NONE
    } else {
        pkmn.ability
    }
}

#[cfg(feature = "doubles")]
fn effective_ability_at_excluding(
    state: &State,
    position: &BattlePosition,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
) -> Abilities {
    let Some(pkmn) = state.active_at(position) else {
        return Abilities::NONE;
    };
    let side = state.get_side_immutable(&position.side);
    slot_volatiles(side, position.slot).map_or(Abilities::NONE, |volatiles| {
        effective_ability(state, pkmn, volatiles, excluded_gas)
    })
}

#[cfg(feature = "doubles")]
pub fn effective_ability_at(state: &State, position: &BattlePosition) -> Abilities {
    effective_ability_at_excluding(state, position, None)
}

pub fn effective_ability_focused(state: &State, side_ref: &SideReference) -> Abilities {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return effective_ability_at(
            state,
            &BattlePosition {
                side: *side_ref,
                slot: 0,
            },
        );
    }
    let (side, foe) = state.get_both_sides_immutable(side_ref);
    singles_field_ability(side, foe)
}

pub(crate) fn ability_unless_singles_suppressed(
    state: &State,
    side_ref: &SideReference,
) -> Abilities {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return state
            .get_side_immutable(side_ref)
            .get_active_immutable()
            .ability;
    }
    effective_ability_focused(state, side_ref)
}

#[cfg(feature = "doubles")]
pub(crate) fn effective_move_user_ability(state: &State, side_ref: &SideReference) -> Abilities {
    let side = state.get_side_immutable(side_ref);
    effective_ability(
        state,
        side.get_active_immutable(),
        &side.volatile_statuses,
        None,
    )
}

pub(crate) fn move_modifier_abilities(
    state: &State,
    side_ref: &SideReference,
) -> (Abilities, Abilities) {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return (
            effective_move_user_ability(state, side_ref),
            effective_ability_focused(state, &side_ref.get_other_side()),
        );
    }
    let (user, target) = state.get_both_sides_immutable(side_ref);
    (
        singles_field_ability(user, target),
        singles_ability(target, holds_neutralizing_gas(user)),
    )
}

#[cfg(feature = "doubles")]
pub fn effective_partner_ability(state: &State, side_ref: &SideReference) -> Abilities {
    effective_ability_at(
        state,
        &BattlePosition {
            side: *side_ref,
            slot: 1,
        },
    )
}

#[cfg(feature = "doubles")]
const ACTIVE_POSITIONS: [BattlePosition; 4] = [
    BattlePosition {
        side: SideReference::SideOne,
        slot: 0,
    },
    BattlePosition {
        side: SideReference::SideOne,
        slot: 1,
    },
    BattlePosition {
        side: SideReference::SideTwo,
        slot: 0,
    },
    BattlePosition {
        side: SideReference::SideTwo,
        slot: 1,
    },
];

#[cfg(feature = "doubles")]
pub fn weather_suppressed(state: &State) -> bool {
    ACTIVE_POSITIONS.iter().any(|pos| {
        state
            .active_at(pos)
            .is_some_and(|p| matches!(p.ability, Abilities::AIRLOCK | Abilities::CLOUDNINE))
            && effective_ability_at(state, pos) != Abilities::NONE
    }) || state
        .ally_view_foes
        .iter()
        .flatten()
        .any(|a| matches!(a, Abilities::AIRLOCK | Abilities::CLOUDNINE))
}

#[cfg(feature = "doubles")]
pub fn any_active_has_ability(state: &State, ability: Abilities) -> bool {
    ACTIVE_POSITIONS
        .iter()
        .any(|pos| effective_ability_at(state, pos) == ability)
        || state
            .ally_view_foes
            .is_some_and(|foes| foes.contains(&ability))
}

#[cfg(feature = "doubles")]
pub fn any_other_active_has_ability(
    state: &State,
    excluded: &BattlePosition,
    ability: Abilities,
) -> bool {
    ACTIVE_POSITIONS
        .iter()
        .any(|pos| pos != excluded && effective_ability_at(state, pos) == ability)
}

#[cfg(feature = "doubles")]
pub fn any_active_has_damp(state: &State, attacker: &BattlePosition, choice: &Choice) -> bool {
    !ignores_target_ability_with(
        effective_ability_at(state, attacker),
        choice,
        &Abilities::DAMP,
    ) && any_active_has_ability(state, Abilities::DAMP)
}

#[cfg(feature = "doubles")]
pub fn foe_has_unnerve(state: &State, side_ref: &SideReference) -> bool {
    let foes = state.ally_view_foes.unwrap_or_else(|| {
        let side = side_ref.get_other_side();
        [0, 1].map(|slot| effective_ability_at(state, &BattlePosition { side, slot }))
    });
    IntoIterator::into_iter(foes).any(|ability| {
        matches!(
            ability,
            Abilities::UNNERVE | Abilities::ASONEGLASTRIER | Abilities::ASONESPECTRIER
        )
    })
}

#[cfg(feature = "doubles")]
pub fn side_has_aroma_veil(state: &State, side_ref: &SideReference) -> bool {
    (0..2).any(|slot| {
        effective_ability_at(
            state,
            &BattlePosition {
                side: *side_ref,
                slot,
            },
        ) == Abilities::AROMAVEIL
    })
}

#[cfg(feature = "doubles")]
pub fn veil_blocks_volatile(
    state: &State,
    side_ref: &SideReference,
    volatile: PokemonVolatileStatus,
) -> bool {
    match volatile {
        PokemonVolatileStatus::ATTRACT
        | PokemonVolatileStatus::DISABLE
        | PokemonVolatileStatus::ENCORE
        | PokemonVolatileStatus::HEALBLOCK
        | PokemonVolatileStatus::TAUNT
        | PokemonVolatileStatus::TORMENT => side_has_aroma_veil(state, side_ref),
        PokemonVolatileStatus::YAWN => {
            let sweet_veil = (0..2).any(|slot| {
                effective_ability_at(
                    state,
                    &BattlePosition {
                        side: *side_ref,
                        slot,
                    },
                ) == Abilities::SWEETVEIL
            });
            #[cfg(not(any(feature = "gen4", feature = "gen5")))]
            let flower_veil = state
                .get_side_immutable(side_ref)
                .get_active_immutable()
                .has_type(&PokemonType::GRASS)
                && (0..2).any(|slot| {
                    effective_ability_at(
                        state,
                        &BattlePosition {
                            side: *side_ref,
                            slot,
                        },
                    ) == Abilities::FLOWERVEIL
                });
            #[cfg(any(feature = "gen4", feature = "gen5"))]
            let flower_veil = false;
            sweet_veil || flower_veil
        }
        _ => false,
    }
}

#[cfg(feature = "doubles")]
pub fn extra_pressure_pp(
    state: &State,
    attacker: &BattlePosition,
    targets: &[BattlePosition],
    choice: &Choice,
) -> i8 {
    let must_pressure = matches!(
        choice.move_id,
        Choices::IMPRISON
            | Choices::SNATCH
            | Choices::SPIKES
            | Choices::STEALTHROCK
            | Choices::TERABLAST
            | Choices::TOXICSPIKES
    );
    if must_pressure {
        let foe_side = attacker.side.get_other_side();
        return (0..2)
            .filter(|&slot| {
                effective_ability_at(
                    state,
                    &BattlePosition {
                        side: foe_side,
                        slot,
                    },
                ) == Abilities::PRESSURE
            })
            .count() as i8;
    }
    targets
        .iter()
        .filter(|target| {
            #[cfg(feature = "gen4")]
            let eligible = *target != attacker;
            #[cfg(not(feature = "gen4"))]
            let eligible = target.side != attacker.side;
            eligible && effective_ability_at(state, target) == Abilities::PRESSURE
        })
        .count() as i8
}

#[cfg(feature = "doubles")]
pub fn absorbs_type_with_spa_boost(ability: Abilities, move_type: PokemonType) -> bool {
    #[cfg(feature = "gen4")]
    return false;
    #[cfg(not(feature = "gen4"))]
    matches!(
        (ability, move_type),
        (Abilities::LIGHTNINGROD, PokemonType::ELECTRIC)
            | (Abilities::STORMDRAIN, PokemonType::WATER)
    )
}

#[cfg(feature = "doubles")]
pub fn lightning_rod_or_storm_drain_absorbs(
    state: &State,
    attacker: &BattlePosition,
    target: &BattlePosition,
    choice: &Choice,
) -> bool {
    if attacker == target {
        return false;
    }
    let atk_pkmn = match state.active_at(attacker) {
        Some(p) => p,
        None => return false,
    };
    let target_ability = effective_ability_at(state, target);
    absorbs_type_with_spa_boost(target_ability, choice.move_type)
        && !ignores_target_ability(atk_pkmn, choice, &target_ability)
}

#[cfg(feature = "doubles")]
pub fn is_tatsugiri(id: PokemonName) -> bool {
    matches!(
        id,
        PokemonName::TATSUGIRI
            | PokemonName::TATSUGIRIDROOPY
            | PokemonName::TATSUGIRISTRETCHY
            | PokemonName::TATSUGIRICURLYMEGA
            | PokemonName::TATSUGIRIDROOPYMEGA
            | PokemonName::TATSUGIRISTRETCHYMEGA
    )
}

#[cfg(feature = "doubles")]
pub fn is_dondozo(id: PokemonName) -> bool {
    id == PokemonName::DONDOZO
}

#[cfg(feature = "doubles")]
pub fn is_commanding(state: &State, position: &BattlePosition) -> bool {
    state.active_at(position).is_some()
        && slot_volatiles(state.get_side_immutable(&position.side), position.slot)
            .map_or(false, |v| v.contains(&PokemonVolatileStatus::COMMANDING))
}

#[cfg(feature = "doubles")]
pub fn is_commanded(state: &State, position: &BattlePosition) -> bool {
    state.active_at(position).is_some()
        && slot_volatiles(state.get_side_immutable(&position.side), position.slot)
            .map_or(false, |v| v.contains(&PokemonVolatileStatus::COMMANDED))
}

#[cfg(feature = "doubles")]
pub fn order_up_boost_stat(
    state: &State,
    side_ref: &SideReference,
) -> Option<PokemonBoostableStat> {
    let side = state.get_side_immutable(side_ref);
    if !side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::COMMANDED)
    {
        return None;
    }
    #[cfg(feature = "champions")]
    let tatsu = side.partner().filter(|p| is_tatsugiri(p.id))?;
    #[cfg(not(feature = "champions"))]
    let tatsu = side
        .active_index_of(1)
        .map(|idx| &side.pokemon[idx])
        .filter(|p| is_tatsugiri(p.id))?;
    Some(match tatsu.id {
        PokemonName::TATSUGIRIDROOPY | PokemonName::TATSUGIRIDROOPYMEGA => {
            PokemonBoostableStat::Defense
        }
        PokemonName::TATSUGIRISTRETCHY | PokemonName::TATSUGIRISTRETCHYMEGA => {
            PokemonBoostableStat::Speed
        }
        _ => PokemonBoostableStat::Attack,
    })
}

#[cfg(feature = "doubles")]
pub fn is_dance_move(move_id: Choices) -> bool {
    matches!(
        move_id,
        Choices::AQUASTEP
            | Choices::CLANGOROUSSOUL
            | Choices::DRAGONDANCE
            | Choices::FEATHERDANCE
            | Choices::FIERYDANCE
            | Choices::LUNARDANCE
            | Choices::PETALDANCE
            | Choices::QUIVERDANCE
            | Choices::REVELATIONDANCE
            | Choices::SWORDSDANCE
            | Choices::TEETERDANCE
            | Choices::VICTORYDANCE
    )
}

#[cfg(feature = "doubles")]
#[derive(Debug, PartialEq, Copy, Clone)]
pub struct DancerActivation {
    pub dancer: BattlePosition,
    pub target: BattlePosition,
}

#[cfg(feature = "doubles")]
fn dancer_cannot_move(volatiles: &VolatileStatusBitset) -> bool {
    is_semi_invulnerable_for_bounce(volatiles)
        || volatiles.contains(&PokemonVolatileStatus::COMMANDING)
}

#[cfg(feature = "doubles")]
pub fn collect_dancer_activations(
    state: &State,
    original_actor: &BattlePosition,
    original_target: &BattlePosition,
    choice: &Choice,
) -> Vec<DancerActivation> {
    if !is_dance_move(choice.move_id) {
        return Vec::new();
    }
    let mut dancers: Vec<(i16, BattlePosition)> = Vec::new();
    for pos in state.live_active_positions() {
        if pos == *original_actor {
            continue;
        }
        if effective_ability_at(state, &pos) != Abilities::DANCER {
            continue;
        }
        let side = state.get_side_immutable(&pos.side);
        if slot_volatiles(side, pos.slot).map_or(true, dancer_cannot_move) {
            continue;
        }
        if let Some(pkmn) = state.active_at(&pos) {
            dancers.push((pkmn.speed, pos));
        }
    }
    dancers.sort_by_key(|(spe, _)| *spe);
    dancers
        .into_iter()
        .map(|(_, dancer)| {
            let target =
                if original_actor.side == dancer.side && original_target.side != dancer.side {
                    *original_target
                } else {
                    *original_actor
                };
            DancerActivation { dancer, target }
        })
        .collect()
}

#[cfg(feature = "doubles")]
fn run_with_side_swapped(
    state: &mut State,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
    f: impl FnOnce(&mut State, &mut StateInstructions),
) {
    if state.get_side_immutable(&side_ref).slot_b.is_none() {
        return;
    }
    let swap = Instruction::SwapSlots(side_ref);
    let start = instructions.instruction_list.len();
    push_and_apply(state, instructions, swap.clone());
    let after_swap = instructions.instruction_list.len();
    f(state, instructions);
    if instructions.instruction_list.len() == after_swap {
        instructions.instruction_list.truncate(start);
        state.reverse_one_instruction(&swap);
    } else {
        push_and_apply(state, instructions, swap);
    }
}

#[cfg(feature = "doubles")]
fn run_focused_pos(
    state: &mut State,
    pos: &BattlePosition,
    instructions: &mut StateInstructions,
    f: impl FnOnce(&mut State, &mut StateInstructions),
) {
    if pos.slot == 1 {
        run_with_side_swapped(state, pos.side, instructions, f);
    } else {
        f(state, instructions);
    }
}

fn set_boost_direct(
    side: &mut Side,
    side_ref: SideReference,
    stat: PokemonBoostableStat,
    target_val: i8,
    instructions: &mut StateInstructions,
) {
    let cur = side.get_boost_from_boost_enum(&stat);
    let delta = target_val - cur;
    if delta == 0 {
        return;
    }
    match stat {
        PokemonBoostableStat::Attack => side.attack_boost = target_val,
        PokemonBoostableStat::Defense => side.defense_boost = target_val,
        PokemonBoostableStat::SpecialAttack => side.special_attack_boost = target_val,
        PokemonBoostableStat::SpecialDefense => side.special_defense_boost = target_val,
        PokemonBoostableStat::Speed => side.speed_boost = target_val,
        PokemonBoostableStat::Accuracy => side.accuracy_boost = target_val,
        PokemonBoostableStat::Evasion => side.evasion_boost = target_val,
    }
    instructions
        .instruction_list
        .push(Instruction::Boost(BoostInstruction {
            side_ref,
            stat,
            amount: delta,
        }));
}

const ALL_BOOST_STATS: [PokemonBoostableStat; 7] = [
    PokemonBoostableStat::Attack,
    PokemonBoostableStat::Defense,
    PokemonBoostableStat::SpecialAttack,
    PokemonBoostableStat::SpecialDefense,
    PokemonBoostableStat::Speed,
    PokemonBoostableStat::Accuracy,
    PokemonBoostableStat::Evasion,
];

#[cfg(feature = "doubles")]
fn slot_boosts(side: &Side, slot: usize) -> [i8; 7] {
    match side.slot_b.as_ref().filter(|_| slot == 1) {
        Some(sb) => [
            sb.attack_boost,
            sb.defense_boost,
            sb.special_attack_boost,
            sb.special_defense_boost,
            sb.speed_boost,
            sb.accuracy_boost,
            sb.evasion_boost,
        ],
        None => side_boosts(side),
    }
}

fn side_boosts(side: &Side) -> [i8; 7] {
    [
        side.attack_boost,
        side.defense_boost,
        side.special_attack_boost,
        side.special_defense_boost,
        side.speed_boost,
        side.accuracy_boost,
        side.evasion_boost,
    ]
}

const CRIT_VOLATILES: &[PokemonVolatileStatus] = &[
    PokemonVolatileStatus::FOCUSENERGY,
    PokemonVolatileStatus::LASERFOCUS,
    #[cfg(feature = "doubles")]
    PokemonVolatileStatus::DRAGONCHEER1,
    #[cfg(feature = "doubles")]
    PokemonVolatileStatus::DRAGONCHEER2,
];

fn copy_boosts(
    side: &mut Side,
    side_ref: &SideReference,
    boosts: [i8; 7],
    instructions: &mut StateInstructions,
) {
    for (stat, val) in ALL_BOOST_STATS.iter().zip(boosts.iter()) {
        set_boost_direct(side, *side_ref, *stat, *val, instructions);
    }
}

fn copy_crit_volatiles(
    side: &mut Side,
    side_ref: &SideReference,
    source: &VolatileStatusBitset,
    instructions: &mut StateInstructions,
) {
    for &vol in CRIT_VOLATILES {
        let present = source.contains(&vol);
        if present && !side.volatile_statuses.contains(&vol) {
            side.volatile_statuses.insert(vol);
            instructions
                .instruction_list
                .push(Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: vol,
                    },
                ));
        } else if !present && side.volatile_statuses.remove_with_check(&vol) {
            instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: vol,
                    },
                ));
        }
    }
}

#[cfg(feature = "doubles")]
pub fn ability_opportunist_on_boosts(
    state: &mut State,
    boosted_side_ref: &SideReference,
    boosts: &[(PokemonBoostableStat, i8)],
    instructions: &mut StateInstructions,
) {
    ability_opportunist_on_boosts_excluding(state, boosted_side_ref, boosts, instructions, None);
}

#[cfg(feature = "doubles")]
fn ability_opportunist_on_boosts_excluding(
    state: &mut State,
    boosted_side_ref: &SideReference,
    boosts: &[(PokemonBoostableStat, i8)],
    instructions: &mut StateInstructions,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
) {
    let positive: Vec<(PokemonBoostableStat, i8)> =
        boosts.iter().copied().filter(|(_, amt)| *amt > 0).collect();
    if positive.is_empty() {
        return;
    }
    let opp_side_ref = boosted_side_ref.get_other_side();
    for slot in 0..2 {
        let pos = BattlePosition {
            side: opp_side_ref,
            slot,
        };
        if effective_ability_at_excluding(state, &pos, excluded_gas) != Abilities::OPPORTUNIST {
            continue;
        }
        run_focused_pos(state, &pos, instructions, |state, ins| {
            for (stat, amt) in &positive {
                apply_boost_focused(state, stat, amt, &opp_side_ref, &opp_side_ref, ins);
            }
        });
    }
    for slot in 0..2 {
        let pos = BattlePosition {
            side: opp_side_ref,
            slot,
        };
        activate_mirror_herb(state, &pos, &positive, instructions);
    }
}

#[cfg(feature = "doubles")]
pub fn ability_on_side_condition_start(
    state: &mut State,
    side_ref: &SideReference,
    condition: PokemonSideCondition,
    instructions: &mut StateInstructions,
) {
    if condition != PokemonSideCondition::Tailwind {
        return;
    }
    let mut gained_boosts: Vec<(PokemonBoostableStat, i8)> = Vec::new();
    for slot in 0..2 {
        let pos = BattlePosition {
            side: *side_ref,
            slot,
        };
        match effective_ability_at(state, &pos) {
            Abilities::WINDRIDER => {
                run_focused_pos(state, &pos, instructions, |state, ins| {
                    let pre = state.get_side_immutable(side_ref).attack_boost;
                    if apply_boost_focused(
                        state,
                        &PokemonBoostableStat::Attack,
                        &1,
                        side_ref,
                        side_ref,
                        ins,
                    ) {
                        let diff = state.get_side_immutable(side_ref).attack_boost - pre;
                        if diff > 0 {
                            gained_boosts.push((PokemonBoostableStat::Attack, diff));
                        }
                    }
                });
            }
            Abilities::WINDPOWER => {
                run_focused_pos(state, &pos, instructions, |state, ins| {
                    let side = state.get_side(side_ref);
                    if !side
                        .volatile_statuses
                        .contains(&PokemonVolatileStatus::CHARGE)
                    {
                        ins.instruction_list.push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status: PokemonVolatileStatus::CHARGE,
                            },
                        ));
                        side.volatile_statuses.insert(PokemonVolatileStatus::CHARGE);
                    }
                });
            }
            _ => {}
        }
    }
    if !gained_boosts.is_empty() {
        ability_opportunist_on_boosts(state, side_ref, &gained_boosts, instructions);
    }
}

#[cfg(feature = "doubles")]
pub fn ability_on_ally_use_item(
    state: &mut State,
    consumer: &BattlePosition,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side_immutable(&consumer.side);
    if side.slot_b.is_none() || !side.slot_alive(consumer.slot) {
        return;
    }
    if !state
        .active_at(consumer)
        .is_some_and(|p| p.item == Items::NONE)
    {
        return;
    }
    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    {
        let consumer_switching = if consumer.slot == 0 {
            side.force_switch
        } else {
            side.slot_b.as_ref().map_or(false, |sb| sb.force_switch)
        };
        if consumer_switching {
            return;
        }
    }
    let partner_pos = BattlePosition {
        side: consumer.side,
        slot: 1 - consumer.slot,
    };
    if effective_ability_at(state, &partner_pos) != Abilities::SYMBIOSIS {
        return;
    }
    let transfer_item = match state.active_at(&partner_pos) {
        Some(p)
            if p.item != Items::NONE && p.item != Items::UNKNOWNITEM && p.item_can_be_removed() =>
        {
            p.item
        }
        _ => return,
    };
    run_focused_pos(state, &partner_pos, instructions, |state, ins| {
        change_held_item(state, partner_pos.side, Items::NONE, ins);
    });
    run_focused_pos(state, consumer, instructions, |state, ins| {
        change_held_item(state, consumer.side, transfer_item, ins);
    });
}

#[cfg(feature = "doubles")]
pub fn ability_on_ally_faint(
    state: &mut State,
    fainted: &BattlePosition,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side_immutable(&fainted.side);
    if side.slot_b.is_none() {
        return;
    }
    let fainted_ability = match side.active_index_of(fainted.slot) {
        Some(idx) => side.pokemon[idx].ability,
        None => return,
    };
    if ability_no_receiver(fainted_ability) {
        return;
    }
    let partner_pos = BattlePosition {
        side: fainted.side,
        slot: 1 - fainted.slot,
    };
    if !matches!(
        effective_ability_at(state, &partner_pos),
        Abilities::RECEIVER | Abilities::POWEROFALCHEMY
    ) {
        return;
    }
    run_focused_pos(state, &partner_pos, instructions, |state, ins| {
        let partner = state.get_side(&partner_pos.side).get_active();
        let old = partner.ability;
        ins.instruction_list
            .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref: partner_pos.side,
                ability_change: fainted_ability as i16 - old as i16,
            }));
        partner.ability = fainted_ability;
        ability_on_switch_in_doubles(state, &partner_pos.side, ins, None, None, None);
    });
}

#[cfg(feature = "doubles")]
fn clear_commanding_partner(
    state: &mut State,
    side_ref: SideReference,
    partner_slot: usize,
    instructions: &mut StateInstructions,
) {
    let partner_pos = BattlePosition {
        side: side_ref,
        slot: partner_slot,
    };
    let has_commanding = slot_volatiles(state.get_side_immutable(&side_ref), partner_slot)
        .map_or(false, |v| v.contains(&PokemonVolatileStatus::COMMANDING));
    if has_commanding {
        run_focused_pos(state, &partner_pos, instructions, |state, ins| {
            let side = state.get_side(&side_ref);
            if side
                .volatile_statuses
                .remove_with_check(&PokemonVolatileStatus::COMMANDING)
            {
                ins.instruction_list.push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref,
                        volatile_status: PokemonVolatileStatus::COMMANDING,
                    },
                ));
            }
        });
    }
}

#[cfg(all(feature = "doubles", not(feature = "gen4")))]
fn any_active_suppresses_weather_excluding(
    state: &State,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
    excluded_suppressor: Option<(SideReference, PokemonIndex)>,
) -> bool {
    for pos in state.live_active_positions() {
        let side = state.get_side_immutable(&pos.side);
        let idx = match side.active_index_of(pos.slot) {
            Some(i) => i,
            None => continue,
        };
        if excluded_suppressor == Some((pos.side, idx)) {
            continue;
        }
        if matches!(
            effective_ability_at_excluding(state, &pos, excluded_gas),
            Abilities::AIRLOCK | Abilities::CLOUDNINE
        ) {
            return true;
        }
    }
    false
}

#[cfg(feature = "doubles")]
fn sync_protosynthesis_with_weather(
    state: &mut State,
    instructions: &mut StateInstructions,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
    excluded_suppressor: Option<(SideReference, PokemonIndex)>,
) {
    #[cfg(not(feature = "gen4"))]
    {
        let sun_active = state.weather.turns_remaining != 0
            && state.weather.weather_type == Weather::SUN
            && !any_active_suppresses_weather_excluding(state, excluded_gas, excluded_suppressor);
        let positions = state.live_active_positions();
        for pos in positions {
            if effective_ability_at_excluding(state, &pos, excluded_gas)
                != Abilities::PROTOSYNTHESIS
            {
                continue;
            }
            run_focused_pos(state, &pos, instructions, |state, ins| {
                let side = state.get_side(&pos.side);
                if sun_active {
                    if get_active_protosynthesis(&side.volatile_statuses).is_none() {
                        let volatile = protosynthesis_volatile_from_side(side);
                        side.volatile_statuses.insert(volatile);
                        ins.instruction_list.push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: pos.side,
                                volatile_status: volatile,
                            },
                        ));
                    }
                } else if let Some(volatile) = get_active_protosynthesis(&side.volatile_statuses) {
                    let active = side.get_active();
                    if active.item == Items::BOOSTERENERGY {
                        active.item = Items::NONE;
                        ins.instruction_list
                            .push(Instruction::ChangeItem(ChangeItemInstruction {
                                side_ref: pos.side,
                                current_item: Items::BOOSTERENERGY,
                                new_item: Items::NONE,
                            }));
                    } else {
                        side.volatile_statuses.remove(&volatile);
                        ins.instruction_list.push(Instruction::RemoveVolatileStatus(
                            RemoveVolatileStatusInstruction {
                                side_ref: pos.side,
                                volatile_status: volatile,
                            },
                        ));
                    }
                }
            });
        }
    }
}

#[cfg(feature = "doubles")]
fn neutralizing_gas_on_enter(state: &mut State, instructions: &mut StateInstructions) {
    let positions = state.live_active_positions();
    let mut clear_strong_weather = false;
    for pos in &positions {
        let side = state.get_side_immutable(&pos.side);
        let volatiles = match slot_volatiles(side, pos.slot) {
            Some(v) => v,
            None => continue,
        };
        if volatiles.contains(&PokemonVolatileStatus::COMMANDING) || has_ability_shield(state, pos)
        {
            continue;
        }
        if volatiles.contains(&PokemonVolatileStatus::SLOWSTART) {
            run_focused_pos(state, pos, instructions, |state, ins| {
                remove_slow_start(state.get_side(&pos.side), pos.side, ins);
            });
        }
        clear_strong_weather |= state
            .active_at(pos)
            .is_some_and(|p| strong_weather_of(p.ability) == Some(state.weather.weather_type));
    }
    if clear_strong_weather {
        set_weather(state, Weather::NONE, -1, instructions);
    }
    sync_protosynthesis_with_weather(state, instructions, None, None);
}

#[cfg(feature = "doubles")]
pub fn neutralizing_gas_on_end(
    state: &mut State,
    leaver: &BattlePosition,
    instructions: &mut StateInstructions,
) {
    restart_abilities_after_neutralizing_gas(state, leaver, instructions, None);
}

#[cfg(feature = "doubles")]
fn restart_abilities_after_neutralizing_gas(
    state: &mut State,
    leaver: &BattlePosition,
    instructions: &mut StateInstructions,
    entry_order: Option<&[BattlePosition]>,
) {
    let leaver_idx = match state
        .get_side_immutable(&leaver.side)
        .active_index_of(leaver.slot)
    {
        Some(idx) => idx,
        None => return,
    };
    let leaver_id = (leaver.side, leaver_idx);
    if neutralizing_gas_active_excluding(state, Some(leaver_id)) {
        return;
    }
    let mut others: Vec<(i16, BattlePosition)> = Vec::new();
    for pos in state.live_active_positions() {
        let side = state.get_side_immutable(&pos.side);
        let idx = match side.active_index_of(pos.slot) {
            Some(i) => i,
            None => continue,
        };
        if (pos.side, idx) == leaver_id {
            continue;
        }
        let pkmn = &side.pokemon[idx];
        if ability_cant_suppress(pkmn.ability) || has_ability_shield(state, &pos) {
            continue;
        }
        let spe = if pos.slot == 1 {
            let swap = Instruction::SwapSlots(pos.side);
            state.apply_one_instruction(&swap);
            let s = get_effective_speed(state, &pos.side);
            state.reverse_one_instruction(&swap);
            s
        } else {
            get_effective_speed(state, &pos.side)
        };
        others.push((spe, pos));
    }
    if state.trick_room.active {
        others.sort_by_key(|(spe, _)| *spe);
    } else {
        others.sort_by_key(|(spe, _)| std::cmp::Reverse(*spe));
    }
    let saved_leaver_ability = {
        let side = state.get_side(&leaver.side);
        let ab = side.pokemon[leaver_idx].ability;
        side.pokemon[leaver_idx].ability = Abilities::NONE;
        ab
    };
    for (_, pos) in others {
        if state.active_at(&pos).is_none() {
            continue;
        }
        let previous_terrain = state.terrain.terrain_type;
        run_focused_pos(state, &pos, instructions, |state, ins| {
            ability_on_switch_in_doubles(state, &pos.side, ins, None, Some(leaver_id), None);
        });
        if state.terrain.terrain_type != previous_terrain {
            if let Some(order) = entry_order {
                activate_entry_terrain_seeds(state, instructions, order);
            } else {
                for holder in state.live_active_positions() {
                    activate_terrain_seed(state, &holder, instructions);
                }
            }
        }
    }
    state.get_side(&leaver.side).pokemon[leaver_idx].ability = saved_leaver_ability;
}

fn remove_slow_start(
    side: &mut Side,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    if side
        .volatile_statuses
        .remove_with_check(&PokemonVolatileStatus::SLOWSTART)
    {
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref,
                    volatile_status: PokemonVolatileStatus::SLOWSTART,
                },
            ));
    }
    if side.volatile_status_durations.slowstart != 0 {
        let delta = -side.volatile_status_durations.slowstart;
        side.volatile_status_durations.slowstart = 0;
        instructions
            .instruction_list
            .push(Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref,
                    volatile_status: PokemonVolatileStatus::SLOWSTART,
                    amount: delta,
                },
            ));
    }
}

fn reset_slow_start_counter(
    side: &mut Side,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    instructions
        .instruction_list
        .push(Instruction::ChangeVolatileStatusDuration(
            ChangeVolatileStatusDurationInstruction {
                side_ref,
                volatile_status: PokemonVolatileStatus::SLOWSTART,
                amount: 6 - side.volatile_status_durations.slowstart,
            },
        ));
    side.volatile_status_durations.slowstart = 6;
}

fn neutralizing_gas_on_start(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let foe_side_ref = side_ref.get_other_side();
    remove_slow_start(state.get_side(&foe_side_ref), foe_side_ref, instructions);
    let foe_ability = state
        .get_side_immutable(&foe_side_ref)
        .get_active_immutable()
        .ability;
    end_strong_weather(state, &foe_side_ref, 0, foe_ability, instructions);
}

fn starts_once_per_battle(ability: Abilities) -> bool {
    matches!(
        ability,
        Abilities::EMBODYASPECTTEAL
            | Abilities::EMBODYASPECTWELLSPRING
            | Abilities::EMBODYASPECTCORNERSTONE
            | Abilities::EMBODYASPECTHEARTHFLAME
    ) || (cfg!(any(feature = "gen9", feature = "champions"))
        && matches!(
            ability,
            Abilities::INTREPIDSWORD | Abilities::DAUNTLESSSHIELD
        ))
}

fn entry_volatile_is_active(side: &Side) -> bool {
    let volatiles = &side.volatile_statuses;
    match side.get_active_immutable().ability {
        Abilities::PROTOSYNTHESIS => get_active_protosynthesis(volatiles).is_some(),
        Abilities::QUARKDRIVE => get_active_quarkdrive(volatiles).is_some(),
        _ => false,
    }
}

fn end_neutralizing_gas(
    state: &mut State,
    holder_side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    let foe_side_ref = holder_side_ref.get_other_side();
    let foe_side = state.get_side_immutable(&foe_side_ref);
    let foe = foe_side.get_active_immutable();
    if foe.hp == 0
        || holds_neutralizing_gas(foe_side)
        || ability_cant_suppress(foe.ability)
        || starts_once_per_battle(foe.ability)
        || entry_volatile_is_active(foe_side)
    {
        return;
    }
    let holder_ability = std::mem::replace(
        &mut state.get_side(&holder_side_ref).get_active().ability,
        Abilities::NONE,
    );
    singles_ability_start(state, &foe_side_ref, instructions);
    state.get_side(&holder_side_ref).get_active().ability = holder_ability;
}

pub(crate) fn neutralizing_gas_switches_out(
    state: &mut State,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    if holds_living_neutralizing_gas(state.get_side_immutable(&side_ref)) {
        end_neutralizing_gas(state, side_ref, instructions);
    }
}

pub(crate) fn neutralizing_gas_faints_on_entry(
    state: &mut State,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return;
    }
    if holds_neutralizing_gas(state.get_side_immutable(&side_ref)) {
        neutralizing_gas_on_start(state, &side_ref, instructions);
        end_neutralizing_gas(state, side_ref, instructions);
    }
}

pub(crate) fn living_neutralizing_gas_holders(state: &State) -> [Option<PokemonIndex>; 2] {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return [None, None];
    }
    let holder = |side: &Side| holds_living_neutralizing_gas(side).then(|| side.active_index);
    [holder(&state.side_one), holder(&state.side_two)]
}

pub(crate) fn living_neutralizing_gas_holders_after(
    state: &mut State,
    instructions: &StateInstructions,
) -> [Option<PokemonIndex>; 2] {
    if ![&state.side_one, &state.side_two].iter().any(|side| {
        side.pokemon
            .pkmn
            .iter()
            .any(|pkmn| pkmn.ability == Abilities::NEUTRALIZINGGAS)
    }) {
        return [None, None];
    }
    state.apply_instructions(&instructions.instruction_list);
    let holders = living_neutralizing_gas_holders(state);
    state.reverse_instructions(&instructions.instruction_list);
    holders
}

pub(crate) fn end_fainted_neutralizing_gas(
    state: &mut State,
    holders_before: [Option<PokemonIndex>; 2],
    instructions: &mut StateInstructions,
) {
    for (holder, &side_ref) in holders_before
        .iter()
        .zip(&[SideReference::SideOne, SideReference::SideTwo])
    {
        let side = state.get_side_immutable(&side_ref);
        if *holder == Some(side.active_index) && side.get_active_immutable().hp == 0 {
            end_neutralizing_gas(state, side_ref, instructions);
        }
    }
}

pub(crate) fn singles_gastro_acid_fails(state: &State, side_ref: &SideReference) -> bool {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return false;
    }
    ability_cant_suppress(
        state
            .get_side_immutable(side_ref)
            .get_active_immutable()
            .ability,
    )
}

pub(crate) fn end_gastro_acid_target_ability(
    state: &mut State,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return;
    }
    let ability = usable_ability(state.get_side_immutable(&side_ref).get_active_immutable());
    if ability == Abilities::NEUTRALIZINGGAS {
        end_neutralizing_gas(state, side_ref, instructions);
    } else {
        end_strong_weather(state, &side_ref, 0, ability, instructions);
    }
}

fn strong_weather_of(ability: Abilities) -> Option<Weather> {
    match ability {
        Abilities::DESOLATELAND => Some(Weather::HARSHSUN),
        Abilities::PRIMORDIALSEA => Some(Weather::HEAVYRAIN),
        Abilities::DELTASTREAM => Some(Weather::DELTASTREAM),
        _ => None,
    }
}

fn end_strong_weather(
    state: &mut State,
    side_ref: &SideReference,
    slot: usize,
    ability: Abilities,
    instructions: &mut StateInstructions,
) {
    if strong_weather_of(ability) != Some(state.weather.weather_type) {
        return;
    }
    #[cfg(feature = "doubles")]
    if is_doubles_state(state)
        && any_other_active_has_ability(
            state,
            &BattlePosition {
                side: *side_ref,
                slot,
            },
            ability,
        )
    {
        return;
    }
    let rival_ref = side_ref.get_other_side();
    if state
        .get_side_immutable(&rival_ref)
        .get_active_immutable()
        .hp
        > 0
        && ability_unless_singles_suppressed(state, &rival_ref) == ability
    {
        return;
    }
    set_weather(state, Weather::NONE, -1, instructions);
}

#[inline]
pub(crate) fn end_fainted_strong_weather(state: &mut State, instructions: &mut StateInstructions) {
    if !matches!(
        state.weather.weather_type,
        Weather::HARSHSUN | Weather::HEAVYRAIN | Weather::DELTASTREAM
    ) {
        return;
    }
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        return;
    }
    for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
        let holder = state.get_side_immutable(&side_ref).get_active_immutable();
        let ability = holder.ability;
        if holder.hp == 0 {
            end_strong_weather(state, &side_ref, 0, ability, instructions);
        }
    }
}

#[cfg(feature = "doubles")]
pub fn ability_on_faint(
    state: &mut State,
    fainted: &BattlePosition,
    instructions: &mut StateInstructions,
) {
    ability_on_faint_with_entry_order(state, fainted, instructions, None);
}

#[cfg(feature = "doubles")]
pub(super) fn ability_on_faint_with_entry_order(
    state: &mut State,
    fainted: &BattlePosition,
    instructions: &mut StateInstructions,
    entry_order: Option<&[BattlePosition]>,
) {
    let side = state.get_side_immutable(&fainted.side);
    let idx = match side.active_index_of(fainted.slot) {
        Some(i) => i,
        None => return,
    };
    let fainted_ability = side.pokemon[idx].ability;
    let was_commanded = slot_volatiles(side, fainted.slot)
        .map_or(false, |v| v.contains(&PokemonVolatileStatus::COMMANDED));
    let was_transformed = slot_volatiles(side, fainted.slot)
        .map_or(false, |v| is_transformed(state, &side.pokemon[idx], v));

    if was_commanded {
        clear_commanding_partner(state, fainted.side, 1 - fainted.slot, instructions);
    }
    end_strong_weather(
        state,
        &fainted.side,
        fainted.slot,
        fainted_ability,
        instructions,
    );
    match fainted_ability {
        Abilities::AIRLOCK | Abilities::CLOUDNINE => {
            sync_protosynthesis_with_weather(state, instructions, None, Some((fainted.side, idx)));
        }
        Abilities::NEUTRALIZINGGAS if !was_transformed => {
            restart_abilities_after_neutralizing_gas(state, fainted, instructions, entry_order);
        }
        _ => {}
    }
    let previous_terrain = state.terrain.terrain_type;
    ability_on_ally_faint(state, fainted, instructions);
    if let Some(order) = entry_order {
        if state.terrain.terrain_type != previous_terrain {
            activate_entry_terrain_seeds(state, instructions, order);
        }
    }
}

#[cfg(feature = "doubles")]
fn try_activate_commander(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
) {
    let side = state.get_side_immutable(side_ref);
    if side.slot_b.is_none() || !side.slot_alive(0) || !side.slot_alive(1) {
        return;
    }
    let sb = match side.slot_b.as_ref() {
        Some(s) => s,
        None => return,
    };
    if side.force_switch || sb.force_switch {
        return;
    }
    let p0 = side.get_active_immutable();
    let p1 = &side.pokemon[sb.active_index];
    let pos0 = BattlePosition {
        side: *side_ref,
        slot: 0,
    };
    let pos1 = BattlePosition {
        side: *side_ref,
        slot: 1,
    };
    let (tatsu_slot, dozo_slot) = if is_tatsugiri(p0.id)
        && effective_ability_at_excluding(state, &pos0, excluded_gas) == Abilities::COMMANDER
        && is_dondozo(p1.id)
    {
        (0usize, 1usize)
    } else if is_tatsugiri(p1.id)
        && effective_ability_at_excluding(state, &pos1, excluded_gas) == Abilities::COMMANDER
        && is_dondozo(p0.id)
    {
        (1usize, 0usize)
    } else {
        return;
    };
    let tatsu_vol = match slot_volatiles(side, tatsu_slot) {
        Some(v) => v,
        None => return,
    };
    let dozo_vol = match slot_volatiles(side, dozo_slot) {
        Some(v) => v,
        None => return,
    };
    if tatsu_vol.contains(&PokemonVolatileStatus::COMMANDING)
        || dozo_vol.contains(&PokemonVolatileStatus::COMMANDED)
    {
        return;
    }

    let tatsu_pos = BattlePosition {
        side: *side_ref,
        slot: tatsu_slot,
    };
    let dozo_pos = BattlePosition {
        side: *side_ref,
        slot: dozo_slot,
    };
    run_focused_pos(state, &tatsu_pos, instructions, |state, ins| {
        let side = state.get_side(side_ref);
        side.volatile_statuses
            .insert(PokemonVolatileStatus::COMMANDING);
        ins.instruction_list.push(Instruction::ApplyVolatileStatus(
            ApplyVolatileStatusInstruction {
                side_ref: *side_ref,
                volatile_status: PokemonVolatileStatus::COMMANDING,
            },
        ));
    });
    let mut gained_boosts: Vec<(PokemonBoostableStat, i8)> = Vec::with_capacity(5);
    run_focused_pos(state, &dozo_pos, instructions, |state, ins| {
        let side = state.get_side(side_ref);
        side.volatile_statuses
            .insert(PokemonVolatileStatus::COMMANDED);
        ins.instruction_list.push(Instruction::ApplyVolatileStatus(
            ApplyVolatileStatusInstruction {
                side_ref: *side_ref,
                volatile_status: PokemonVolatileStatus::COMMANDED,
            },
        ));
        for stat in [
            PokemonBoostableStat::Attack,
            PokemonBoostableStat::Defense,
            PokemonBoostableStat::SpecialAttack,
            PokemonBoostableStat::SpecialDefense,
            PokemonBoostableStat::Speed,
        ] {
            let pre = side.get_boost_from_boost_enum(&stat);
            if apply_boost_instruction(side, &stat, &2, side_ref, side_ref, ins) {
                let diff = side.get_boost_from_boost_enum(&stat) - pre;
                if diff > 0 {
                    gained_boosts.push((stat, diff));
                }
            }
        }
    });
    if !gained_boosts.is_empty() {
        ability_opportunist_on_boosts_excluding(
            state,
            side_ref,
            &gained_boosts,
            instructions,
            excluded_gas,
        );
    }
}

#[cfg(feature = "doubles")]
fn apply_intimidate_to_focused_foe(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
    foe_gained_boosts: &mut Vec<(PokemonBoostableStat, i8)>,
) {
    let foe_side_ref = side_ref.get_other_side();
    let foe_pos = BattlePosition {
        side: foe_side_ref,
        slot: 0,
    };
    let (foe_alive, foe_has_sub, foe_item, foe_has_embargo, foe_is_grass, foe_pre_atk, foe_pre_spa) = {
        let foe_side = state.get_side_immutable(&foe_side_ref);
        let foe = foe_side.get_active_immutable();
        (
            foe.hp > 0,
            foe_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE),
            foe.item,
            foe_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::EMBARGO),
            foe.has_type(&PokemonType::GRASS),
            foe_side.attack_boost,
            foe_side.special_attack_boost,
        )
    };
    if !foe_alive || foe_has_sub {
        return;
    }
    let def_ability = effective_ability_at_excluding(state, &foe_pos, excluded_gas);
    let partner_ability = effective_ability_at_excluding(
        state,
        &BattlePosition {
            side: foe_side_ref,
            slot: 1,
        },
        excluded_gas,
    );
    let item_active = def_ability != Abilities::KLUTZ && !foe_has_embargo;
    let adrenaline_can_trigger = if def_ability == Abilities::GUARDDOG {
        if apply_boost_focused(
            state,
            &PokemonBoostableStat::Attack,
            &1,
            &foe_side_ref,
            &foe_side_ref,
            instructions,
        ) {
            let diff = state.get_side_immutable(&foe_side_ref).attack_boost - foe_pre_atk;
            if diff > 0 {
                foe_gained_boosts.push((PokemonBoostableStat::Attack, diff));
            }
        }
        true
    } else if item_active && foe_item == Items::CLEARAMULET {
        true
    } else if def_ability == Abilities::MIRRORARMOR {
        if foe_pre_atk != -6 && state.get_side_immutable(side_ref).get_active_immutable().hp > 0 {
            let atk_side = state.get_side_immutable(side_ref);
            let pre_atk = atk_side.attack_boost;
            let pre_spa = atk_side.special_attack_boost;
            apply_boost_focused(
                state,
                &PokemonBoostableStat::Attack,
                &-1,
                &foe_side_ref,
                side_ref,
                instructions,
            );
            let atk_side = state.get_side_immutable(side_ref);
            let mut self_gained = Vec::new();
            if atk_side.attack_boost > pre_atk {
                self_gained.push((
                    PokemonBoostableStat::Attack,
                    atk_side.attack_boost - pre_atk,
                ));
            }
            if atk_side.special_attack_boost > pre_spa {
                self_gained.push((
                    PokemonBoostableStat::SpecialAttack,
                    atk_side.special_attack_boost - pre_spa,
                ));
            }
            if !self_gained.is_empty() {
                ability_opportunist_on_boosts_excluding(
                    state,
                    side_ref,
                    &self_gained,
                    instructions,
                    excluded_gas,
                );
            }
        }
        foe_pre_atk != -6
    } else {
        #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
        let blocked_gen8_intimidate = matches!(
            def_ability,
            Abilities::OWNTEMPO | Abilities::OBLIVIOUS | Abilities::INNERFOCUS | Abilities::SCRAPPY
        );
        #[cfg(not(any(feature = "gen8", feature = "gen9", feature = "champions")))]
        let blocked_gen8_intimidate = false;

        #[cfg(not(any(feature = "gen4", feature = "gen5")))]
        let blocked_flower_veil = foe_is_grass
            && (def_ability == Abilities::FLOWERVEIL || partner_ability == Abilities::FLOWERVEIL);
        #[cfg(any(feature = "gen4", feature = "gen5"))]
        let blocked_flower_veil = false;

        let blocked_clear = matches!(
            def_ability,
            Abilities::CLEARBODY
                | Abilities::WHITESMOKE
                | Abilities::FULLMETALBODY
                | Abilities::HYPERCUTTER
        ) || (item_active && foe_item == Items::CLEARAMULET)
            || blocked_gen8_intimidate
            || blocked_flower_veil;

        let has_contrary = def_ability == Abilities::CONTRARY;
        let clamped_to_zero =
            (!has_contrary && foe_pre_atk == -6) || (has_contrary && foe_pre_atk == 6);
        if !blocked_clear && !clamped_to_zero {
            let applied = apply_boost_focused(
                state,
                &PokemonBoostableStat::Attack,
                &-1,
                side_ref,
                &foe_side_ref,
                instructions,
            );
            let foe_side = state.get_side_immutable(&foe_side_ref);
            if foe_side.attack_boost > foe_pre_atk {
                foe_gained_boosts.push((
                    PokemonBoostableStat::Attack,
                    foe_side.attack_boost - foe_pre_atk,
                ));
            }
            if foe_side.special_attack_boost > foe_pre_spa {
                foe_gained_boosts.push((
                    PokemonBoostableStat::SpecialAttack,
                    foe_side.special_attack_boost - foe_pre_spa,
                ));
            }
            #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
            if applied && def_ability == Abilities::RATTLED {
                let pre_r = foe_side.speed_boost;
                if apply_boost_focused(
                    state,
                    &PokemonBoostableStat::Speed,
                    &1,
                    &foe_side_ref,
                    &foe_side_ref,
                    instructions,
                ) {
                    let diff = state.get_side_immutable(&foe_side_ref).speed_boost - pre_r;
                    if diff > 0 {
                        foe_gained_boosts.push((PokemonBoostableStat::Speed, diff));
                    }
                }
            }
        }
        blocked_clear || !clamped_to_zero
    };

    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    if adrenaline_can_trigger && item_active && foe_item == Items::ADRENALINEORB {
        let pre = state.get_side_immutable(&foe_side_ref).speed_boost;
        if pre < 6 {
            if apply_boost_focused(
                state,
                &PokemonBoostableStat::Speed,
                &1,
                &foe_side_ref,
                &foe_side_ref,
                instructions,
            ) {
                let diff = state.get_side_immutable(&foe_side_ref).speed_boost - pre;
                if diff > 0 {
                    foe_gained_boosts.push((PokemonBoostableStat::Speed, diff));
                }
                change_held_item(state, foe_side_ref, Items::NONE, instructions);
            }
        }
    }
}

#[cfg(feature = "doubles")]
fn apply_supersweet_syrup_to_focused_foe(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
    foe_gained_boosts: &mut Vec<(PokemonBoostableStat, i8)>,
) {
    let foe_side_ref = side_ref.get_other_side();
    let foe_pos = BattlePosition {
        side: foe_side_ref,
        slot: 0,
    };
    let (foe_alive, foe_has_sub, foe_item, foe_has_embargo, pre_eva, pre_atk, pre_spa) = {
        let foe_side = state.get_side_immutable(&foe_side_ref);
        let foe = foe_side.get_active_immutable();
        (
            foe.hp > 0,
            foe_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE),
            foe.item,
            foe_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::EMBARGO),
            foe_side.evasion_boost,
            foe_side.attack_boost,
            foe_side.special_attack_boost,
        )
    };
    if !foe_alive || foe_has_sub {
        return;
    }
    let def_ability = effective_ability_at_excluding(state, &foe_pos, excluded_gas);
    let item_active = def_ability != Abilities::KLUTZ && !foe_has_embargo;
    if item_active && foe_item == Items::CLEARAMULET {
        return;
    }
    if def_ability == Abilities::MIRRORARMOR && pre_eva > -6 {
        if state.get_side_immutable(side_ref).get_active_immutable().hp > 0 {
            apply_boost_focused(
                state,
                &PokemonBoostableStat::Evasion,
                &-1,
                &foe_side_ref,
                side_ref,
                instructions,
            );
        }
        return;
    }
    apply_boost_focused(
        state,
        &PokemonBoostableStat::Evasion,
        &-1,
        side_ref,
        &foe_side_ref,
        instructions,
    );
    let foe_side = state.get_side_immutable(&foe_side_ref);
    if foe_side.evasion_boost > pre_eva {
        foe_gained_boosts.push((
            PokemonBoostableStat::Evasion,
            foe_side.evasion_boost - pre_eva,
        ));
    }
    if foe_side.attack_boost > pre_atk {
        foe_gained_boosts.push((
            PokemonBoostableStat::Attack,
            foe_side.attack_boost - pre_atk,
        ));
    }
    if foe_side.special_attack_boost > pre_spa {
        foe_gained_boosts.push((
            PokemonBoostableStat::SpecialAttack,
            foe_side.special_attack_boost - pre_spa,
        ));
    }
}

fn follow_disabled_move(
    side: &mut Side,
    side_ref: &SideReference,
    disabled_move: Choices,
    instructions: &mut StateInstructions,
) {
    let turns = side.volatile_status_durations.timed[DISABLE_TIMER] & 15;
    let copied_slot = side
        .get_active_immutable()
        .moves
        .into_iter()
        .position(|copied| copied.id == disabled_move);
    if copied_slot.is_none() {
        side.volatile_statuses
            .remove(&PokemonVolatileStatus::DISABLE);
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::DISABLE,
                },
            ));
    }
    side.set_timed_volatile(
        PokemonVolatileStatus::DISABLE,
        copied_slot.map_or(0, |slot| ((slot as i8) << 4) | turns),
        *side_ref,
        &mut instructions.instruction_list,
    );
}

fn transform_into(
    state: &mut State,
    side_ref: &SideReference,
    target: &Pokemon,
    target_boosts: [i8; 7],
    target_volatiles: &VolatileStatusBitset,
    instructions: &mut StateInstructions,
) -> bool {
    let side = state.get_side_immutable(side_ref);
    let active = side.get_active_immutable();
    if active.hp <= 0 || target.hp <= 0 || is_transformed(state, target, target_volatiles) {
        return false;
    }
    #[cfg(not(feature = "gen4"))]
    if is_transformed(state, active, &side.volatile_statuses)
        || target_volatiles.contains(&PokemonVolatileStatus::SUBSTITUTE)
    {
        return false;
    }
    let old = active.transform_data();
    let original = active.transform_original.clone().unwrap_or_else(|| {
        let mut original = old.clone();
        if side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TYPECHANGE)
        {
            original.types = active.base_types;
        }
        Box::new(original)
    });
    let transform = TransformInstruction {
        side_ref: *side_ref,
        old,
        new: target.transform_data().copied(),
        old_original: active.transform_original.clone(),
        new_original: Some(original),
    };
    let starts_ability = transform.starts_ability();
    let had_unburden = transform.old.ability == Abilities::UNBURDEN;
    let disabled_move = side.disabled_move();
    push_and_apply(
        state,
        instructions,
        Instruction::Transform(Box::new(transform)),
    );
    let side = state.get_side(side_ref);
    if had_unburden {
        remove_unburden(side, *side_ref, instructions);
    }
    forget_supreme_overlord_fallen(side, *side_ref, instructions);
    copy_boosts(side, side_ref, target_boosts, instructions);
    if !cfg!(any(feature = "gen4", feature = "gen5")) {
        copy_crit_volatiles(side, side_ref, target_volatiles, instructions);
    }
    if let Some(disabled_move) = disabled_move {
        follow_disabled_move(side, side_ref, disabled_move, instructions);
    }
    #[cfg(feature = "doubles")]
    if is_doubles_state(state)
        && !state
            .get_side_immutable(side_ref)
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TRANSFORMED)
    {
        push_and_apply(
            state,
            instructions,
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: *side_ref,
                volatile_status: PokemonVolatileStatus::TRANSFORMED,
            }),
        );
    }
    starts_ability
}

pub fn transform_focused(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        imposter_transform_focused(state, side_ref, 0, instructions, None, false);
        return;
    }
    let foe_side = state.get_side_immutable(&side_ref.get_other_side());
    let target = foe_side.get_active_immutable().clone();
    let boosts = side_boosts(foe_side);
    let volatiles = foe_side.volatile_statuses.clone();
    if transform_into(state, side_ref, &target, boosts, &volatiles, instructions) {
        ability_on_switch_in(state, side_ref, instructions);
    }
}

#[cfg(feature = "doubles")]
fn imposter_transform_focused(
    state: &mut State,
    side_ref: &SideReference,
    foe_slot: usize,
    instructions: &mut StateInstructions,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
    start_ability: bool,
) {
    let foe_side = state.get_side_immutable(&side_ref.get_other_side());
    let (Some(target_idx), Some(volatiles)) = (
        foe_side.active_index_of(foe_slot),
        slot_volatiles(foe_side, foe_slot).cloned(),
    ) else {
        return;
    };
    let target = foe_side.pokemon[target_idx].clone();
    let boosts = slot_boosts(foe_side, foe_slot);
    if transform_into(state, side_ref, &target, boosts, &volatiles, instructions) && start_ability {
        ability_on_switch_in_doubles(state, side_ref, instructions, None, excluded_gas, None);
    }
}

#[cfg(feature = "doubles")]
fn apply_to_both_foes(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
    effect: fn(
        &mut State,
        &SideReference,
        &mut StateInstructions,
        Option<(SideReference, PokemonIndex)>,
        &mut Vec<(PokemonBoostableStat, i8)>,
    ),
) {
    let foe_side_ref = side_ref.get_other_side();
    let mut foe_gained_boosts = Vec::new();
    effect(
        state,
        side_ref,
        instructions,
        excluded_gas,
        &mut foe_gained_boosts,
    );
    if state.get_side_immutable(&foe_side_ref).slot_alive(1) {
        run_with_side_swapped(state, foe_side_ref, instructions, |state, ins| {
            effect(state, side_ref, ins, excluded_gas, &mut foe_gained_boosts)
        });
    }
    if !foe_gained_boosts.is_empty() {
        ability_opportunist_on_boosts_excluding(
            state,
            &foe_side_ref,
            &foe_gained_boosts,
            instructions,
            excluded_gas,
        );
    }
}

#[cfg(feature = "doubles")]
fn opposite_foe_slot(state: &State, side_ref: &SideReference, slot: usize) -> usize {
    if state
        .get_side_immutable(&side_ref.get_other_side())
        .slot_b
        .is_some()
    {
        1 - slot
    } else {
        0
    }
}

#[cfg(feature = "doubles")]
fn pastel_veil_cure_focused(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side(side_ref);
    if matches!(
        side.get_active_immutable().status,
        PokemonStatus::POISON | PokemonStatus::TOXIC
    ) {
        let idx = side.active_index;
        add_remove_status_instructions(instructions, idx, *side_ref, side);
    }
}

#[cfg(feature = "doubles")]
fn ability_on_switch_in_doubles(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
    imposter_foe_slot: Option<usize>,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
    traced: Option<Abilities>,
) {
    let partner_pos = BattlePosition {
        side: *side_ref,
        slot: 1,
    };
    if effective_ability_at_excluding(state, &partner_pos, excluded_gas) == Abilities::PASTELVEIL {
        pastel_veil_cure_focused(state, side_ref, instructions);
    }
    if let Some(new_ab) = traced {
        let active = state.get_side(side_ref).get_active();
        instructions
            .instruction_list
            .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref: *side_ref,
                ability_change: new_ab as i16 - active.ability as i16,
            }));
        active.ability = new_ab;
    }
    let active_ability = effective_ability_at_excluding(
        state,
        &BattlePosition {
            side: *side_ref,
            slot: 0,
        },
        excluded_gas,
    );
    if active_ability == Abilities::NONE && excluded_gas.is_none() {
        let side = state.get_side(side_ref);
        if side.get_active_immutable().ability == Abilities::SUPREMEOVERLORD {
            record_supreme_overlord_fallen(side, *side_ref, false, instructions);
        }
    }
    ability_on_switch_in_doubles_dispatch(
        state,
        side_ref,
        active_ability,
        instructions,
        imposter_foe_slot,
        excluded_gas,
    );
    try_activate_commander(state, side_ref, instructions, excluded_gas);
}

#[cfg(feature = "doubles")]
fn ability_on_switch_in_doubles_dispatch(
    state: &mut State,
    side_ref: &SideReference,
    active_ability: Abilities,
    instructions: &mut StateInstructions,
    imposter_foe_slot: Option<usize>,
    excluded_gas: Option<(SideReference, PokemonIndex)>,
) {
    match active_ability {
        Abilities::NEUTRALIZINGGAS => {
            let side = state.get_side_immutable(side_ref);
            if !side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::TRANSFORMED)
                && !side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::GASTROACID)
            {
                neutralizing_gas_on_enter(state, instructions);
            }
        }
        Abilities::AIRLOCK | Abilities::CLOUDNINE => {
            sync_protosynthesis_with_weather(state, instructions, excluded_gas, None);
        }
        Abilities::IMPOSTER => {
            if let Some(foe_slot) = imposter_foe_slot {
                imposter_transform_focused(
                    state,
                    side_ref,
                    foe_slot,
                    instructions,
                    excluded_gas,
                    true,
                );
            }
        }
        Abilities::INTIMIDATE => {
            #[cfg(feature = "gen4")]
            {
                let foe_side = state.get_side_immutable(&side_ref.get_other_side());
                let any_without_sub = (0..2).any(|slot| {
                    foe_side.slot_alive(slot)
                        && slot_volatiles(foe_side, slot)
                            .map_or(false, |v| !v.contains(&PokemonVolatileStatus::SUBSTITUTE))
                });
                if !any_without_sub {
                    return;
                }
            }
            apply_to_both_foes(
                state,
                side_ref,
                instructions,
                excluded_gas,
                apply_intimidate_to_focused_foe,
            );
        }
        Abilities::SUPERSWEETSYRUP => {
            apply_to_both_foes(
                state,
                side_ref,
                instructions,
                excluded_gas,
                apply_supersweet_syrup_to_focused_foe,
            );
        }
        Abilities::DOWNLOAD => {
            let foe_side_ref = side_ref.get_other_side();
            let mut total_def: i32 = 0;
            let mut total_spd: i32 = 0;
            let foe_side = state.get_side(&foe_side_ref);
            for slot in 0..2 {
                if !foe_side.slot_alive(slot) {
                    continue;
                }
                if slot == 1 {
                    foe_side.swap_slots();
                }
                #[cfg(feature = "gen4")]
                let skip = foe_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SUBSTITUTE);
                #[cfg(not(feature = "gen4"))]
                let skip = false;
                if !skip {
                    total_def +=
                        foe_side.calculate_boosted_stat(PokemonBoostableStat::Defense) as i32;
                    total_spd += foe_side
                        .calculate_boosted_stat(PokemonBoostableStat::SpecialDefense)
                        as i32;
                }
                if slot == 1 {
                    foe_side.swap_slots();
                }
            }
            let stat = if total_def > 0 && total_def >= total_spd {
                Some(PokemonBoostableStat::SpecialAttack)
            } else if total_spd > 0 {
                Some(PokemonBoostableStat::Attack)
            } else {
                None
            };
            if let Some(stat) = stat {
                let pre = state
                    .get_side_immutable(side_ref)
                    .get_boost_from_boost_enum(&stat);
                if apply_boost_focused(state, &stat, &1, side_ref, side_ref, instructions) {
                    let diff = state
                        .get_side_immutable(side_ref)
                        .get_boost_from_boost_enum(&stat)
                        - pre;
                    if diff > 0 {
                        ability_opportunist_on_boosts_excluding(
                            state,
                            side_ref,
                            &[(stat, diff)],
                            instructions,
                            excluded_gas,
                        );
                    }
                }
            }
        }
        Abilities::FRISK => {}
        Abilities::COSTAR => {
            let side = state.get_side(side_ref);
            if side.slot_alive(1) {
                let partner_boosts = slot_boosts(side, 1);
                let partner_volatiles = side.slot_b.as_ref().unwrap().volatile_statuses.clone();
                copy_boosts(side, side_ref, partner_boosts, instructions);
                copy_crit_volatiles(side, side_ref, &partner_volatiles, instructions);
            }
        }
        Abilities::HOSPITALITY => {
            if state.get_side_immutable(side_ref).slot_alive(1) {
                run_with_side_swapped(state, *side_ref, instructions, |state, ins| {
                    let side = state.get_side(side_ref);
                    if side
                        .volatile_statuses
                        .contains(&PokemonVolatileStatus::HEALBLOCK)
                    {
                        return;
                    }
                    let ally = side.get_active();
                    if ally.hp > 0 && ally.hp < ally.maxhp {
                        let heal_amount =
                            cmp::min(cmp::max(1, ally.maxhp / 4), ally.maxhp - ally.hp);
                        ally.hp += heal_amount;
                        ins.instruction_list
                            .push(Instruction::Heal(HealInstruction {
                                side_ref: *side_ref,
                                heal_amount,
                            }));
                    }
                });
            }
        }
        Abilities::CURIOUSMEDICINE => {
            if state.get_side_immutable(side_ref).slot_alive(1) {
                run_with_side_swapped(state, *side_ref, instructions, |state, ins| {
                    let side = state.get_side(side_ref);
                    for stat in ALL_BOOST_STATS {
                        set_boost_direct(side, *side_ref, stat, 0, ins);
                    }
                });
            }
        }
        Abilities::PASTELVEIL => {
            pastel_veil_cure_focused(state, side_ref, instructions);
            if state.get_side_immutable(side_ref).slot_alive(1) {
                run_with_side_swapped(state, *side_ref, instructions, |state, ins| {
                    pastel_veil_cure_focused(state, side_ref, ins)
                });
            }
        }
        Abilities::WINDRIDER => {
            let atk_side = state.get_side_immutable(side_ref);
            if atk_side.side_conditions.tailwind > 0 {
                let pre = atk_side.attack_boost;
                if apply_boost_focused(
                    state,
                    &PokemonBoostableStat::Attack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                ) {
                    let diff = state.get_side_immutable(side_ref).attack_boost - pre;
                    if diff > 0 {
                        ability_opportunist_on_boosts_excluding(
                            state,
                            side_ref,
                            &[(PokemonBoostableStat::Attack, diff)],
                            instructions,
                            excluded_gas,
                        );
                    }
                }
            }
        }
        Abilities::EMBODYASPECTTEAL
        | Abilities::EMBODYASPECTWELLSPRING
        | Abilities::EMBODYASPECTCORNERSTONE
        | Abilities::EMBODYASPECTHEARTHFLAME
        | Abilities::INTREPIDSWORD
        | Abilities::DAUNTLESSSHIELD
        | Abilities::SPECIALORDER => {
            let stat = match active_ability {
                Abilities::EMBODYASPECTTEAL => PokemonBoostableStat::Speed,
                Abilities::EMBODYASPECTWELLSPRING => PokemonBoostableStat::SpecialDefense,
                Abilities::EMBODYASPECTCORNERSTONE | Abilities::DAUNTLESSSHIELD => {
                    PokemonBoostableStat::Defense
                }
                Abilities::SPECIALORDER => PokemonBoostableStat::SpecialAttack,
                _ => PokemonBoostableStat::Attack,
            };
            let pre = state
                .get_side_immutable(side_ref)
                .get_boost_from_boost_enum(&stat);
            if apply_boost_focused(state, &stat, &1, side_ref, side_ref, instructions) {
                let diff = state
                    .get_side_immutable(side_ref)
                    .get_boost_from_boost_enum(&stat)
                    - pre;
                if diff > 0 {
                    ability_opportunist_on_boosts_excluding(
                        state,
                        side_ref,
                        &[(stat, diff)],
                        instructions,
                        excluded_gas,
                    );
                }
            }
        }
        other => ability_on_switch_in_common(state, side_ref, other, instructions),
    }
}

#[cfg(feature = "doubles")]
pub fn ability_on_switch_in_branches(
    state: &mut State,
    side_ref: &SideReference,
    base: &StateInstructions,
) -> Vec<StateInstructions> {
    let imposter_foe_slot = opposite_foe_slot(state, side_ref, 0);
    ability_on_switch_in_branches_inner(state, side_ref, base, imposter_foe_slot)
}

#[cfg(feature = "doubles")]
pub fn ability_on_switch_in_at_branches(
    state: &mut State,
    position: &BattlePosition,
    base: &StateInstructions,
) -> Vec<StateInstructions> {
    let imposter_foe_slot = opposite_foe_slot(state, &position.side, position.slot);
    if position.slot == 1 && state.get_side_immutable(&position.side).slot_b.is_some() {
        let swap = Instruction::SwapSlots(position.side);
        let mut focused_base = base.clone();
        let start = focused_base.instruction_list.len();
        push_and_apply(state, &mut focused_base, swap.clone());
        let after_swap = focused_base.instruction_list.len();
        let mut branches = ability_on_switch_in_branches_inner(
            state,
            &position.side,
            &focused_base,
            imposter_foe_slot,
        );
        state.reverse_one_instruction(&swap);
        for branch in &mut branches {
            if branch.instruction_list.len() == after_swap {
                branch.instruction_list.truncate(start);
            } else {
                branch.instruction_list.push(swap.clone());
            }
        }
        combine_duplicate_instructions(&mut branches);
        branches
    } else {
        ability_on_switch_in_branches_inner(state, &position.side, base, imposter_foe_slot)
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn trace_candidates(
    state: &State,
    trace_user: &BattlePosition,
) -> Vec<Option<Abilities>> {
    if effective_ability_at(state, trace_user) != Abilities::TRACE
        || has_ability_shield(state, trace_user)
    {
        return Vec::new();
    }
    let foe_side = state.get_side_immutable(&trace_user.side.get_other_side());
    let living_foes: Vec<Abilities> = (0..2)
        .filter_map(|slot| {
            if !foe_side.slot_alive(slot) {
                return None;
            }
            Some(foe_side.pokemon[foe_side.active_index_of(slot)?].ability)
        })
        .collect();
    if living_foes.contains(&Abilities::NOABILITY) {
        return Vec::new();
    }
    living_foes
        .into_iter()
        .filter(|ab| !ability_no_trace(*ab))
        .map(Some)
        .collect()
}

#[cfg(feature = "doubles")]
fn ability_on_switch_in_branches_inner(
    state: &mut State,
    side_ref: &SideReference,
    base: &StateInstructions,
    imposter_foe_slot: usize,
) -> Vec<StateInstructions> {
    if !is_doubles_state(state) {
        let mut branch = base.clone();
        let start = branch.instruction_list.len();
        ability_on_switch_in(state, side_ref, &mut branch);
        for ins in branch.instruction_list[start..].iter().rev() {
            state.reverse_one_instruction(ins);
        }
        return vec![branch];
    }

    let mut candidates = trace_candidates(
        state,
        &BattlePosition {
            side: *side_ref,
            slot: 0,
        },
    );
    if candidates.is_empty() {
        candidates.push(None);
    }

    let weight = base.percentage / candidates.len() as f32;
    let mut branches = Vec::with_capacity(candidates.len());
    for traced in candidates {
        let mut branch = StateInstructions {
            percentage: weight,
            instruction_list: base.instruction_list.clone(),
        };
        let start = branch.instruction_list.len();
        ability_on_switch_in_doubles(
            state,
            side_ref,
            &mut branch,
            Some(imposter_foe_slot),
            None,
            traced,
        );
        for ins in branch.instruction_list[start..].iter().rev() {
            state.reverse_one_instruction(ins);
        }
        branches.push(branch);
    }
    combine_duplicate_instructions(&mut branches);
    branches
}

#[cfg(feature = "doubles")]
pub fn ability_end_of_turn_branches(
    state: &mut State,
    side_ref: &SideReference,
    base: &StateInstructions,
) -> Vec<StateInstructions> {
    if is_doubles_state(state) && effective_ability_focused(state, side_ref) == Abilities::HEALER {
        let partner_has_status = state
            .get_side_immutable(side_ref)
            .partner()
            .map_or(false, |p| p.status != PokemonStatus::NONE);
        if partner_has_status {
            let mut cured = StateInstructions {
                percentage: base.percentage * HEALER_CHANCE,
                instruction_list: base.instruction_list.clone(),
            };
            let start = cured.instruction_list.len();
            run_with_side_swapped(state, *side_ref, &mut cured, |state, ins| {
                let side = state.get_side(side_ref);
                let idx = side.active_index;
                add_remove_status_instructions(ins, idx, *side_ref, side);
            });
            for ins in cured.instruction_list[start..].iter().rev() {
                state.reverse_one_instruction(ins);
            }
            let uncured = StateInstructions {
                percentage: base.percentage * (1.0 - HEALER_CHANCE),
                instruction_list: base.instruction_list.clone(),
            };
            return vec![cured, uncured];
        }
    }
    let mut branch = base.clone();
    let start = branch.instruction_list.len();
    ability_end_of_turn(state, side_ref, &mut branch);
    for ins in branch.instruction_list[start..].iter().rev() {
        state.reverse_one_instruction(ins);
    }
    vec![branch]
}

fn ability_on_switch_in_common(
    state: &mut State,
    side_ref: &SideReference,
    active_ability: Abilities,
    instructions: &mut StateInstructions,
) {
    let attacking_side = state.get_side(side_ref);
    let active_pkmn = attacking_side.get_active();
    match active_ability {
        Abilities::ICEFACE => {
            if active_pkmn.id == PokemonName::EISCUENOICE && state.hail_or_snow_is_active() {
                let active_pkmn = state.get_side(side_ref).get_active();
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::EISCUE as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::EISCUE;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
        }
        Abilities::PROTOSYNTHESIS => {
            let sun_is_active = state.weather_is_active(&Weather::SUN);
            let attacking_side = state.get_side(side_ref);
            #[cfg(feature = "doubles")]
            if attacking_side.slot_b.is_some()
                && get_active_protosynthesis(&attacking_side.volatile_statuses).is_some()
            {
                return;
            }
            let volatile = protosynthesis_volatile_from_side(&attacking_side);
            protosynthesus_or_quarkdrive_on_switch_in(
                sun_is_active,
                volatile,
                instructions,
                attacking_side,
                side_ref,
            );
        }
        Abilities::QUARKDRIVE => {
            let electric_terrain_is_active = state.terrain_is_active(&Terrain::ELECTRICTERRAIN);
            let attacking_side = state.get_side(side_ref);
            #[cfg(feature = "doubles")]
            if attacking_side.slot_b.is_some()
                && get_active_quarkdrive(&attacking_side.volatile_statuses).is_some()
            {
                return;
            }
            let volatile = quarkdrive_volatile_from_side(&attacking_side);
            protosynthesus_or_quarkdrive_on_switch_in(
                electric_terrain_is_active,
                volatile,
                instructions,
                attacking_side,
                side_ref,
            );
        }
        Abilities::SLOWSTART => {
            instructions
                .instruction_list
                .push(Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::SLOWSTART,
                    },
                ));
            attacking_side
                .volatile_statuses
                .insert(PokemonVolatileStatus::SLOWSTART);
            reset_slow_start_counter(attacking_side, *side_ref, instructions);
        }
        Abilities::DROUGHT | Abilities::ORICHALCUMPULSE => {
            if state.weather.weather_type != Weather::SUN
                && !state.weather.strong_winds_block_weather()
            {
                set_weather_from(
                    state,
                    Weather::SUN,
                    WEATHER_ABILITY_TURNS,
                    *side_ref,
                    instructions,
                );
            }
        }
        Abilities::DELTASTREAM => {
            if state.weather.weather_type != Weather::DELTASTREAM {
                set_weather(state, Weather::DELTASTREAM, -1, instructions);
            }
        }
        Abilities::DESOLATELAND => {
            if state.weather.weather_type != Weather::HARSHSUN {
                set_weather(state, Weather::HARSHSUN, -1, instructions);
            }
        }
        Abilities::MISTYSURGE => {
            if state.terrain.terrain_type != Terrain::MISTYTERRAIN {
                set_terrain_from(state, Terrain::MISTYTERRAIN, *side_ref, instructions);
            }
        }
        Abilities::SANDSTREAM => {
            if state.weather.weather_type != Weather::SAND
                && !state.weather.strong_winds_block_weather()
            {
                set_weather_from(
                    state,
                    Weather::SAND,
                    WEATHER_ABILITY_TURNS,
                    *side_ref,
                    instructions,
                );
            }
        }
        Abilities::GRASSYSURGE => {
            if state.terrain.terrain_type != Terrain::GRASSYTERRAIN {
                set_terrain_from(state, Terrain::GRASSYTERRAIN, *side_ref, instructions);
            }
        }
        Abilities::ELECTRICSURGE | Abilities::HADRONENGINE => {
            if state.terrain.terrain_type != Terrain::ELECTRICTERRAIN {
                set_terrain_from(state, Terrain::ELECTRICTERRAIN, *side_ref, instructions);
            }
        }
        Abilities::PRIMORDIALSEA => {
            if state.weather.weather_type != Weather::HEAVYRAIN {
                set_weather(state, Weather::HEAVYRAIN, -1, instructions);
            }
        }
        Abilities::SCREENCLEANER => {
            if state.side_one.side_conditions.reflect > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideOne,
                            side_condition: PokemonSideCondition::Reflect,
                            amount: -1 * state.side_one.side_conditions.reflect,
                        },
                    ));
                state.side_one.side_conditions.reflect = 0;
            }
            if state.side_two.side_conditions.reflect > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideTwo,
                            side_condition: PokemonSideCondition::Reflect,
                            amount: -1 * state.side_two.side_conditions.reflect,
                        },
                    ));
                state.side_two.side_conditions.reflect = 0;
            }
            if state.side_one.side_conditions.light_screen > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideOne,
                            side_condition: PokemonSideCondition::LightScreen,
                            amount: -1 * state.side_one.side_conditions.light_screen,
                        },
                    ));
                state.side_one.side_conditions.light_screen = 0;
            }
            if state.side_two.side_conditions.light_screen > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideTwo,
                            side_condition: PokemonSideCondition::LightScreen,
                            amount: -1 * state.side_two.side_conditions.light_screen,
                        },
                    ));
                state.side_two.side_conditions.light_screen = 0;
            }
            if state.side_one.side_conditions.aurora_veil > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideOne,
                            side_condition: PokemonSideCondition::AuroraVeil,
                            amount: -1 * state.side_one.side_conditions.aurora_veil,
                        },
                    ));
                state.side_one.side_conditions.aurora_veil = 0;
            }
            if state.side_two.side_conditions.aurora_veil > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideTwo,
                            side_condition: PokemonSideCondition::AuroraVeil,
                            amount: -1 * state.side_two.side_conditions.aurora_veil,
                        },
                    ));
                state.side_two.side_conditions.aurora_veil = 0;
            }
        }
        Abilities::SNOWWARNING => {
            #[cfg(any(feature = "gen9", feature = "champions"))]
            let weather_type = Weather::SNOW;
            #[cfg(not(any(feature = "gen9", feature = "champions")))]
            let weather_type = Weather::HAIL;

            if state.weather.weather_type != weather_type
                && !state.weather.strong_winds_block_weather()
            {
                set_weather_from(
                    state,
                    weather_type,
                    WEATHER_ABILITY_TURNS,
                    *side_ref,
                    instructions,
                );
            }
        }
        Abilities::PSYCHICSURGE => {
            if state.terrain.terrain_type != Terrain::PSYCHICTERRAIN {
                set_terrain_from(state, Terrain::PSYCHICTERRAIN, *side_ref, instructions);
            }
        }
        Abilities::DRIZZLE => {
            if state.weather.weather_type != Weather::RAIN
                && !state.weather.strong_winds_block_weather()
            {
                set_weather_from(
                    state,
                    Weather::RAIN,
                    WEATHER_ABILITY_TURNS,
                    *side_ref,
                    instructions,
                );
            }
        }
        Abilities::SUPREMEOVERLORD => {
            record_supreme_overlord_fallen(attacking_side, *side_ref, true, instructions);
        }
        _ => {}
    }
}

pub(crate) fn apply_stance_change(
    state: &mut State,
    choice: &Choice,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    if choice.move_id == Choices::NONE || choice.category == MoveCategory::Switch {
        return;
    }
    if effective_ability_focused(state, side_ref) != Abilities::STANCECHANGE {
        return;
    }
    let category = MOVES
        .get(&choice.move_id)
        .map_or(choice.category, |move_data| move_data.category);
    let target_forme = if choice.move_id == Choices::KINGSSHIELD {
        PokemonName::AEGISLASH
    } else if matches!(category, MoveCategory::Physical | MoveCategory::Special) {
        PokemonName::AEGISLASHBLADE
    } else {
        return;
    };
    let attacking_side = state.get_side_immutable(side_ref);
    let active_pkmn = attacking_side.get_active_immutable();
    if !matches!(
        active_pkmn.id,
        PokemonName::AEGISLASH | PokemonName::AEGISLASHBLADE
    ) || is_transformed(state, active_pkmn, &attacking_side.volatile_statuses)
        || active_pkmn.id == target_forme
    {
        return;
    }
    let attacking_side = state.get_side(side_ref);
    let active_pkmn = attacking_side.get_active();
    instructions
        .instruction_list
        .push(Instruction::FormeChange(FormeChangeInstruction {
            side_ref: *side_ref,
            name_change: target_forme as i16 - active_pkmn.id as i16,
        }));
    active_pkmn.id = target_forme;
    let forme_types = (PokemonType::STEEL, PokemonType::GHOST);
    if active_pkmn.types != forme_types {
        instructions
            .instruction_list
            .push(Instruction::ChangeType(ChangeType {
                side_ref: *side_ref,
                new_types: forme_types,
                old_types: active_pkmn.types,
            }));
        active_pkmn.types = forme_types;
    }
    if attacking_side
        .volatile_statuses
        .remove_with_check(&PokemonVolatileStatus::TYPECHANGE)
    {
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::TYPECHANGE,
                },
            ));
    }
    attacking_side
        .get_active()
        .recalculate_stats(side_ref, instructions);
}

pub fn ability_before_move(
    state: &mut State,
    choice: &mut Choice,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    ability_before_move_impl(state, choice, side_ref, instructions, false);
}

#[cfg(feature = "doubles")]
const VICTORY_STAR_ACCURACY_MODIFIER: f32 = 4506.0 / 4096.0;

#[cfg(feature = "doubles")]
pub(crate) fn ability_before_doubles_move(
    state: &mut State,
    choice: &mut Choice,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    ability_before_move_impl(state, choice, side_ref, instructions, true);
}

fn ability_before_move_impl(
    state: &mut State,
    choice: &mut Choice,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
    actor_only: bool,
) {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state)
        && effective_partner_ability(state, side_ref) == Abilities::VICTORYSTAR
    {
        choice.accuracy *= VICTORY_STAR_ACCURACY_MODIFIER;
    }
    let (atk_ability, def_ability) = if actor_only {
        (focused_abilities(state, side_ref).0, Abilities::NONE)
    } else {
        hook_abilities(state, side_ref)
    };
    if !actor_only {
        ability_before_move_against(state, choice, side_ref, atk_ability, def_ability);
    }

    let attacking_side = state.get_side(side_ref);
    let active_pkmn = attacking_side.get_active();
    match atk_ability {
        Abilities::GULPMISSILE => {
            if active_pkmn.id == PokemonName::CRAMORANT
                && (choice.move_id == Choices::SURF || choice.move_id == Choices::DIVE)
            {
                let new_forme = if active_pkmn.hp > active_pkmn.maxhp / 2 {
                    PokemonName::CRAMORANTGULPING
                } else {
                    PokemonName::CRAMORANTGORGING
                };
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: new_forme as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = new_forme;
            }
        }
        #[cfg(any(feature = "gen9", feature = "champions"))]
        Abilities::PROTEAN | Abilities::LIBERO => {
            if !attacking_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::TYPECHANGE)
            {
                let active_pkmn = attacking_side.get_active();
                if !active_pkmn.has_type(&choice.move_type) && !active_pkmn.terastallized {
                    instructions
                        .instruction_list
                        .push(Instruction::ChangeType(ChangeType {
                            side_ref: *side_ref,
                            new_types: (choice.move_type, PokemonType::TYPELESS),
                            old_types: active_pkmn.types,
                        }));
                    active_pkmn.types = (choice.move_type, PokemonType::TYPELESS);

                    instructions
                        .instruction_list
                        .push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status: PokemonVolatileStatus::TYPECHANGE,
                            },
                        ));
                    attacking_side
                        .volatile_statuses
                        .insert(PokemonVolatileStatus::TYPECHANGE);
                }
            }
        }
        #[cfg(any(feature = "gen6", feature = "gen7", feature = "gen8"))]
        Abilities::PROTEAN | Abilities::LIBERO => {
            if !active_pkmn.has_type(&choice.move_type) && !active_pkmn.terastallized {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeType(ChangeType {
                        side_ref: *side_ref,
                        new_types: (choice.move_type, PokemonType::TYPELESS),
                        old_types: active_pkmn.types,
                    }));
                active_pkmn.types = (choice.move_type, PokemonType::TYPELESS);
                if !attacking_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::TYPECHANGE)
                {
                    instructions
                        .instruction_list
                        .push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status: PokemonVolatileStatus::TYPECHANGE,
                            },
                        ));
                    attacking_side
                        .volatile_statuses
                        .insert(PokemonVolatileStatus::TYPECHANGE);
                }
            }
        }
        Abilities::GORILLATACTICS => {
            let ins = get_choice_move_disable_instructions(active_pkmn, side_ref, &choice.move_id);
            for i in ins {
                state.apply_one_instruction(&i);
                instructions.instruction_list.push(i);
            }
        }
        _ => {}
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn ability_before_doubles_recipient(
    state: &State,
    choice: &mut Choice,
    side_ref: &SideReference,
) {
    let defending_side = state.get_side_immutable(&side_ref.get_other_side());
    if !matches!(
        defending_side.get_active_immutable().ability,
        Abilities::ICEFACE | Abilities::DISGUISE
    ) {
        return;
    }
    let (atk_ability, def_ability) = move_modifier_abilities(state, side_ref);
    ability_before_move_against(state, choice, side_ref, atk_ability, def_ability);
}

fn ability_before_move_against(
    state: &State,
    choice: &mut Choice,
    side_ref: &SideReference,
    atk_ability: Abilities,
    def_ability: Abilities,
) {
    let defending_pkmn = state
        .get_side_immutable(&side_ref.get_other_side())
        .get_active_immutable();
    if matches!(
        (def_ability, defending_pkmn.id),
        (Abilities::ICEFACE, PokemonName::EISCUE)
            | (
                Abilities::DISGUISE,
                PokemonName::MIMIKYU | PokemonName::MIMIKYUTOTEM
            )
    ) && matches!(
        choice.category,
        MoveCategory::Physical | MoveCategory::Special
    ) && !ignores_target_ability_with(atk_ability, choice, &def_ability)
    {
        choice.blocked_by_forme = true;
    }
}

pub(crate) fn break_blocking_forme(
    state: &mut State,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let target_ref = attacking_side_ref.get_other_side();
    let target = state.get_side(&target_ref).get_active();
    let eiscue = target.id == PokemonName::EISCUE;
    let broken = match target.id {
        PokemonName::EISCUE => PokemonName::EISCUENOICE,
        PokemonName::MIMIKYUTOTEM => PokemonName::MIMIKYUBUSTEDTOTEM,
        _ => PokemonName::MIMIKYUBUSTED,
    };
    instructions
        .instruction_list
        .push(Instruction::FormeChange(FormeChangeInstruction {
            side_ref: target_ref,
            name_change: broken as i16 - target.id as i16,
        }));
    target.id = broken;
    if eiscue {
        target.recalculate_stats(&target_ref, instructions);
    } else if cfg!(any(
        feature = "gen8",
        feature = "gen9",
        feature = "champions"
    )) {
        let damage_amount = cmp::min(target.hp, target.maxhp / 8);
        instructions
            .instruction_list
            .push(Instruction::Damage(DamageInstruction {
                side_ref: target_ref,
                damage_amount,
            }));
        target.hp -= damage_amount;
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn cotton_down_on_foes(
    state: &mut State,
    source: SideReference,
    instructions: &mut StateInstructions,
) {
    let foe = source.get_other_side();
    for slot in 0..2 {
        let recipient = BattlePosition { side: foe, slot };
        if state.active_at(&recipient).is_some() {
            run_focused_pos(state, &recipient, instructions, |state, ins| {
                apply_boost_focused(state, &PokemonBoostableStat::Speed, &-1, &source, &foe, ins);
            });
        }
    }
}

#[cfg(feature = "doubles")]
fn cotton_down_on_ally(
    state: &mut State,
    recipient: BattlePosition,
    instructions: &mut StateInstructions,
) {
    if state.active_at(&recipient).is_none() {
        return;
    }
    run_focused_pos(state, &recipient, instructions, |state, ins| {
        let (ability, partner, _) = focused_abilities(state, &recipient.side);
        let side = state.get_side_immutable(&recipient.side);
        let pokemon = side.get_active_immutable();
        let item_active = ability != Abilities::KLUTZ
            && !side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::EMBARGO);
        let protected_by_flower_veil = !cfg!(any(feature = "gen4", feature = "gen5"))
            && pokemon.has_type(&PokemonType::GRASS)
            && (ability == Abilities::FLOWERVEIL || partner == Some(Abilities::FLOWERVEIL));
        if !protected_by_flower_veil
            && !pokemon.immune_to_stats_lowered_by_opponent(
                &PokemonBoostableStat::Speed,
                &side.volatile_statuses,
                ability,
                item_active,
            )
        {
            apply_boost_focused(
                state,
                &PokemonBoostableStat::Speed,
                &-1,
                &recipient.side,
                &recipient.side,
                ins,
            );
        }
    });
}

pub fn ability_after_damage_hit(
    state: &mut State,
    choice: &mut Choice,
    side_ref: &SideReference,
    damage_dealt: i16,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    let doubles_mode = is_doubles_state(state);
    let (atk_ability, def_ability) = hook_abilities(state, side_ref);
    let defender_ability = ability_unless_singles_suppressed(state, &side_ref.get_other_side());
    #[cfg(feature = "doubles")]
    let def_ability = if doubles_mode {
        effective_move_user_ability(state, &side_ref.get_other_side())
    } else {
        def_ability
    };
    #[cfg(feature = "doubles")]
    let magic_guard = doubles_mode && atk_ability == Abilities::MAGICGUARD;
    #[cfg(not(feature = "doubles"))]
    let magic_guard = false;
    #[cfg(feature = "doubles")]
    let ability_locked = doubles_mode && {
        let side = state.get_side_immutable(side_ref);
        let attacker = side.get_active_immutable();
        ability_cant_suppress(attacker.ability)
            || ability_shield_active(attacker, &side.volatile_statuses)
    };
    #[cfg(not(feature = "doubles"))]
    let ability_locked = false;
    let replaces_ability = choice.flags.contact
        && !ability_locked
        && matches!(
            def_ability,
            Abilities::MUMMY | Abilities::LINGERINGAROMA | Abilities::WANDERINGSPIRIT
        );
    #[cfg(feature = "doubles")]
    let atk_ability = if choice.user_destiny_bonded || (doubles_mode && replaces_ability) {
        Abilities::NONE
    } else {
        atk_ability
    };

    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let active_pkmn = attacking_side.get_active();
    match atk_ability {
        Abilities::BATTLEBOND => {
            if damage_dealt > 0 && defending_side.get_active_immutable().hp == 0 {
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::Attack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::SpecialAttack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::Speed,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            }
        }
        Abilities::MAGICIAN | Abilities::PICKPOCKET => {
            let defending_pkmn = defending_side.get_active();
            if damage_dealt > 0
                && defending_pkmn.item_can_be_removed_with(defender_ability)
                && active_pkmn.item == Items::NONE
            {
                let item = defending_pkmn.item;
                change_held_item(state, *side_ref, item, instructions);
                change_held_item(state, side_ref.get_other_side(), Items::NONE, instructions);
            }
        }
        Abilities::MOXIE | Abilities::CHILLINGNEIGH | Abilities::ASONEGLASTRIER => {
            if damage_dealt > 0 && defending_side.get_active_immutable().hp == 0 {
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::Attack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            }
        }
        Abilities::GRIMNEIGH | Abilities::ASONESPECTRIER => {
            if damage_dealt > 0 && defending_side.get_active_immutable().hp == 0 {
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::SpecialAttack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            }
        }
        Abilities::BEASTBOOST | Abilities::EELEVATE => {
            if damage_dealt > 0 && defending_side.get_active_immutable().hp == 0 {
                let highest_stat = &attacking_side.calculate_highest_stat();
                apply_boost_instruction(
                    attacking_side,
                    highest_stat,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            }
        }
        _ => {}
    }
    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let attacking_pkmn = attacking_side.get_active();
    let defending_pkmn = defending_side.get_active();
    match def_ability {
        Abilities::MUMMY | Abilities::LINGERINGAROMA | Abilities::WANDERINGSPIRIT => {
            if replaces_ability {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
                        side_ref: *side_ref,
                        ability_change: Abilities::MUMMY as i16 - attacking_pkmn.ability as i16,
                    }));
                let had_unburden = attacking_pkmn.ability == Abilities::UNBURDEN;
                attacking_pkmn.ability = Abilities::MUMMY;
                if had_unburden {
                    remove_unburden(attacking_side, *side_ref, instructions);
                }
                forget_supreme_overlord_fallen(attacking_side, *side_ref, instructions);
            }
        }
        Abilities::GULPMISSILE => {
            if damage_dealt > 0
                && [PokemonName::CRAMORANTGORGING, PokemonName::CRAMORANTGULPING]
                    .contains(&defending_pkmn.id)
            {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: side_ref.get_other_side(),
                        name_change: PokemonName::CRAMORANT as i16 - defending_pkmn.id as i16,
                    },
                ));

                if !magic_guard {
                    let damage_dealt = cmp::min(attacking_pkmn.maxhp / 4, attacking_pkmn.hp);
                    instructions
                        .instruction_list
                        .push(Instruction::Damage(DamageInstruction {
                            side_ref: *side_ref,
                            damage_amount: damage_dealt,
                        }));
                    attacking_pkmn.hp -= damage_dealt;
                }

                if defending_pkmn.id == PokemonName::CRAMORANTGULPING {
                    defending_pkmn.id = PokemonName::CRAMORANT;
                    apply_boost_focused(
                        state,
                        &PokemonBoostableStat::Defense,
                        &-1,
                        &side_ref.get_other_side(),
                        side_ref,
                        instructions,
                    );
                } else if defending_pkmn.id == PokemonName::CRAMORANTGORGING {
                    defending_pkmn.id = PokemonName::CRAMORANT;
                    choice.add_or_create_secondaries(Secondary {
                        chance: 100.0,
                        target: MoveTarget::User,
                        effect: Effect::Status(PokemonStatus::PARALYZE),
                    })
                }
            }
        }
        Abilities::COLORCHANGE => {
            if damage_dealt > 0
                && defending_pkmn.hp != 0
                && !defending_pkmn.has_type(&choice.move_type)
            {
                let change_type_instruction = Instruction::ChangeType(ChangeType {
                    side_ref: side_ref.get_other_side(),
                    new_types: (choice.move_type, PokemonType::TYPELESS),
                    old_types: defending_pkmn.types,
                });
                defending_pkmn.types = (choice.move_type, PokemonType::TYPELESS);
                instructions.instruction_list.push(change_type_instruction);
            }
        }
        Abilities::STAMINA => {
            if damage_dealt > 0 && defending_pkmn.hp != 0 {
                apply_boost_instruction(
                    defending_side,
                    &PokemonBoostableStat::Defense,
                    &1,
                    side_ref,
                    &side_ref.get_other_side(),
                    instructions,
                );
            }
        }
        Abilities::COTTONDOWN => {
            if damage_dealt > 0 {
                let def_side_ref = side_ref.get_other_side();
                #[cfg(feature = "doubles")]
                if doubles_mode {
                    if choice.ally_target {
                        cotton_down_on_ally(
                            state,
                            BattlePosition {
                                side: *side_ref,
                                slot: 0,
                            },
                            instructions,
                        );
                    } else {
                        cotton_down_on_foes(state, def_side_ref, instructions);
                        cotton_down_on_ally(
                            state,
                            BattlePosition {
                                side: def_side_ref,
                                slot: 1,
                            },
                            instructions,
                        );
                    }
                    return;
                }
                apply_boost_focused(
                    state,
                    &PokemonBoostableStat::Speed,
                    &-1,
                    &def_side_ref,
                    side_ref,
                    instructions,
                );
            }
        }
        Abilities::SANDSPIT => {
            if damage_dealt > 0
                && state.weather.weather_type != Weather::SAND
                && !state.weather.strong_winds_block_weather()
            {
                set_weather_from(
                    state,
                    Weather::SAND,
                    WEATHER_ABILITY_TURNS,
                    side_ref.get_other_side(),
                    instructions,
                );
            }
        }
        Abilities::SEEDSOWER => {
            if damage_dealt > 0 && state.terrain.terrain_type != Terrain::GRASSYTERRAIN {
                set_terrain_from(
                    state,
                    Terrain::GRASSYTERRAIN,
                    side_ref.get_other_side(),
                    instructions,
                );
            }
        }
        Abilities::TOXICDEBRIS => {
            let (hazard_side, hazard_ref) = (attacking_side, *side_ref);
            #[cfg(feature = "doubles")]
            let (hazard_side, hazard_ref) = if choice.ally_target {
                (defending_side, side_ref.get_other_side())
            } else {
                (hazard_side, hazard_ref)
            };
            #[cfg(feature = "doubles")]
            let defer_layer_limit = choice.ally_target;
            #[cfg(not(feature = "doubles"))]
            let defer_layer_limit = false;
            if damage_dealt > 0
                && choice.category == MoveCategory::Physical
                && (defer_layer_limit || hazard_side.side_conditions.toxic_spikes < 2)
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: hazard_ref,
                            side_condition: PokemonSideCondition::ToxicSpikes,
                            amount: 1,
                        },
                    ));
                hazard_side.side_conditions.toxic_spikes += 1;
            }
        }
        Abilities::BERSERK => {
            if damage_dealt > 0
                && defending_pkmn.hp < defending_pkmn.maxhp / 2
                && defending_pkmn.hp + damage_dealt >= defending_pkmn.maxhp / 2
            {
                apply_boost_instruction(
                    defending_side,
                    &PokemonBoostableStat::SpecialAttack,
                    &1,
                    &side_ref.get_other_side(),
                    &side_ref.get_other_side(),
                    instructions,
                );
            }
        }
        Abilities::ROUGHSKIN | Abilities::IRONBARBS => {
            if damage_dealt > 0 && choice.flags.contact {
                let damage_dealt = cmp::min(attacking_pkmn.maxhp / 8, attacking_pkmn.hp);

                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: *side_ref,
                        damage_amount: damage_dealt,
                    }));
                attacking_pkmn.hp -= damage_dealt;
            }
        }
        Abilities::AFTERMATH => {
            #[cfg(feature = "doubles")]
            let damp_active = doubles_mode
                && any_active_has_damp(
                    state,
                    &BattlePosition {
                        side: *side_ref,
                        slot: 0,
                    },
                    choice,
                );
            #[cfg(not(feature = "doubles"))]
            let damp_active = false;
            if !damp_active
                && !magic_guard
                && damage_dealt > 0
                && state
                    .get_side_immutable(&side_ref.get_other_side())
                    .get_active_immutable()
                    .hp
                    == 0
                && choice.flags.contact
            {
                let attacking_pkmn = state.get_side(side_ref).get_active();
                let damage_dealt = cmp::min(attacking_pkmn.maxhp / 4, attacking_pkmn.hp);
                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: *side_ref,
                        damage_amount: damage_dealt,
                    }));
                attacking_pkmn.hp -= damage_dealt;
            }
        }
        Abilities::INNARDSOUT => {
            if !magic_guard && damage_dealt > 0 && defending_side.get_active_immutable().hp == 0 {
                #[cfg(feature = "doubles")]
                let damage_dealt = damage_dealt + choice.earlier_hits_damage;
                let damage_dealt = cmp::min(damage_dealt, attacking_pkmn.hp);
                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: *side_ref,
                        damage_amount: damage_dealt,
                    }));
                attacking_pkmn.hp -= damage_dealt;
            }
        }
        #[cfg(feature = "doubles")]
        Abilities::WINDPOWER if doubles_mode => {
            if damage_dealt > 0
                && choice.flags.wind
                && defending_pkmn.hp > 0
                && !defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::CHARGE)
            {
                instructions
                    .instruction_list
                    .push(Instruction::ApplyVolatileStatus(
                        ApplyVolatileStatusInstruction {
                            side_ref: side_ref.get_other_side(),
                            volatile_status: PokemonVolatileStatus::CHARGE,
                        },
                    ));
                defending_side
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::CHARGE);
            }
        }
        Abilities::PERISHBODY => {
            if damage_dealt > 0 && choice.flags.contact {
                #[cfg(feature = "doubles")]
                if doubles_mode {
                    let has_perish = |s: &Side| {
                        s.volatile_statuses
                            .contains(&PokemonVolatileStatus::PERISH4)
                            || s.volatile_statuses
                                .contains(&PokemonVolatileStatus::PERISH3)
                            || s.volatile_statuses
                                .contains(&PokemonVolatileStatus::PERISH2)
                            || s.volatile_statuses
                                .contains(&PokemonVolatileStatus::PERISH1)
                    };
                    if has_perish(state.get_side_immutable(side_ref)) {
                        return;
                    }
                    for s_ref in [SideReference::SideOne, SideReference::SideTwo] {
                        let side = state.get_side(&s_ref);
                        if side.get_active_immutable().hp != 0 && !has_perish(side) {
                            instructions
                                .instruction_list
                                .push(Instruction::ApplyVolatileStatus(
                                    ApplyVolatileStatusInstruction {
                                        side_ref: s_ref,
                                        volatile_status: PokemonVolatileStatus::PERISH4,
                                    },
                                ));
                            side.volatile_statuses
                                .insert(PokemonVolatileStatus::PERISH4);
                        }
                    }
                    return;
                }
                for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
                    let soundproof =
                        effective_ability_focused(state, &side_ref) == Abilities::SOUNDPROOF;
                    let side = state.get_side(&side_ref);
                    let pkmn = side.get_active();
                    if pkmn.hp != 0
                        && !soundproof
                        && !(side
                            .volatile_statuses
                            .contains(&PokemonVolatileStatus::PERISH4)
                            || side
                                .volatile_statuses
                                .contains(&PokemonVolatileStatus::PERISH3)
                            || side
                                .volatile_statuses
                                .contains(&PokemonVolatileStatus::PERISH2)
                            || side
                                .volatile_statuses
                                .contains(&PokemonVolatileStatus::PERISH1))
                    {
                        instructions
                            .instruction_list
                            .push(Instruction::ApplyVolatileStatus(
                                ApplyVolatileStatusInstruction {
                                    side_ref: side_ref,
                                    volatile_status: PokemonVolatileStatus::PERISH4,
                                },
                            ));
                        side.volatile_statuses
                            .insert(PokemonVolatileStatus::PERISH4);
                    }
                }
            }
        }
        _ => {}
    }
}

fn restore_transform(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) -> bool {
    let active = state.get_side_immutable(side_ref).get_active_immutable();
    let Some(original) = active.transform_original.clone() else {
        return false;
    };
    let restore = TransformInstruction {
        side_ref: *side_ref,
        old: active.transform_data(),
        new: original.with_enabled_moves(),
        old_original: Some(original),
        new_original: None,
    };
    push_and_apply(
        state,
        instructions,
        Instruction::Transform(Box::new(restore)),
    );
    true
}

pub fn ability_on_switch_out(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    let doubles = is_doubles_state(state);
    #[cfg(feature = "doubles")]
    let (leaver_idx, was_transformed) = {
        let side = state.get_side_immutable(side_ref);
        if doubles
            && side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::COMMANDED)
        {
            clear_commanding_partner(state, *side_ref, 1, instructions);
        }
        let side = state.get_side_immutable(side_ref);
        (
            side.active_index,
            doubles && is_transformed(state, side.get_active_immutable(), &side.volatile_statuses),
        )
    };
    let (ability, _) = hook_abilities(state, side_ref);
    let attacking_side = state.get_side(side_ref);
    let active_index = attacking_side.active_index;
    let active_pkmn = attacking_side.get_active();
    match ability {
        Abilities::GULPMISSILE if active_pkmn.base_ability == Abilities::GULPMISSILE => {
            if active_pkmn.id != PokemonName::CRAMORANT {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::CRAMORANT as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::CRAMORANT;
            }
        }
        Abilities::ZEROTOHERO => {
            if active_pkmn.id == PokemonName::PALAFIN {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::PALAFINHERO as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::PALAFINHERO;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
        }
        Abilities::HUNGERSWITCH => {
            if active_pkmn.id == PokemonName::MORPEKOHANGRY && !active_pkmn.terastallized {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::MORPEKO as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::MORPEKO;
            }
        }
        Abilities::NATURALCURE => {
            if active_pkmn.status != PokemonStatus::NONE {
                let status = active_pkmn.status.clone();
                active_pkmn.status = PokemonStatus::NONE;
                instructions
                    .instruction_list
                    .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: *side_ref,
                        pokemon_index: active_index,
                        old_status: status,
                        new_status: PokemonStatus::NONE,
                    }));
            }
        }
        Abilities::REGENERATOR => {
            let hp_recovered = cmp::min(active_pkmn.maxhp / 3, active_pkmn.maxhp - active_pkmn.hp);

            if hp_recovered > 0 && active_pkmn.hp > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::Heal(HealInstruction {
                        side_ref: *side_ref,
                        heal_amount: hp_recovered,
                    }));
                active_pkmn.hp += hp_recovered;
            }
        }
        Abilities::PRIMORDIALSEA | Abilities::DESOLATELAND | Abilities::DELTASTREAM => {
            end_strong_weather(state, side_ref, 0, ability, instructions);
        }
        #[cfg(feature = "doubles")]
        Abilities::AIRLOCK | Abilities::CLOUDNINE if doubles => {
            sync_protosynthesis_with_weather(
                state,
                instructions,
                None,
                Some((*side_ref, leaver_idx)),
            );
        }
        #[cfg(feature = "doubles")]
        Abilities::NEUTRALIZINGGAS if doubles && !was_transformed => {
            neutralizing_gas_on_end(
                state,
                &BattlePosition {
                    side: *side_ref,
                    slot: 0,
                },
                instructions,
            );
        }
        _ => {}
    }

    let restored = restore_transform(state, side_ref, instructions);
    #[cfg(feature = "doubles")]
    if was_transformed && !restored {
        let active_pkmn = state.get_side(side_ref).get_active();
        if active_pkmn.types != active_pkmn.base_types {
            instructions
                .instruction_list
                .push(Instruction::ChangeType(ChangeType {
                    side_ref: *side_ref,
                    new_types: active_pkmn.base_types,
                    old_types: active_pkmn.types,
                }));
            active_pkmn.types = active_pkmn.base_types;
        }
        if active_pkmn.base_ability == Abilities::IMPOSTER && active_pkmn.id != PokemonName::DITTO {
            instructions
                .instruction_list
                .push(Instruction::FormeChange(FormeChangeInstruction {
                    side_ref: *side_ref,
                    name_change: PokemonName::DITTO as i16 - active_pkmn.id as i16,
                }));
            active_pkmn.id = PokemonName::DITTO;
            active_pkmn.recalculate_stats(side_ref, instructions);
        }
    }

    #[cfg(feature = "doubles")]
    let revert_aegislash = !was_transformed || restored;
    #[cfg(not(feature = "doubles"))]
    let revert_aegislash = true;
    let active_pkmn = state.get_side(side_ref).get_active();
    if revert_aegislash && active_pkmn.id == PokemonName::AEGISLASHBLADE {
        instructions
            .instruction_list
            .push(Instruction::FormeChange(FormeChangeInstruction {
                side_ref: *side_ref,
                name_change: PokemonName::AEGISLASH as i16 - active_pkmn.id as i16,
            }));
        active_pkmn.id = PokemonName::AEGISLASH;
        active_pkmn.recalculate_stats(side_ref, instructions);
    }

    let active_pkmn = state.get_side(side_ref).get_active();
    if active_pkmn.ability != active_pkmn.base_ability {
        instructions
            .instruction_list
            .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref: *side_ref,
                ability_change: active_pkmn.base_ability as i16 - active_pkmn.ability as i16,
            }));
        active_pkmn.ability = active_pkmn.base_ability;
    }
}

pub fn ability_end_of_turn(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (eff_ability, _) = hook_abilities(state, side_ref);

    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let active_pkmn = attacking_side.get_active();
    match eff_ability {
        Abilities::HUNGERSWITCH => {
            if active_pkmn.id == PokemonName::MORPEKO && !active_pkmn.terastallized {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::MORPEKOHANGRY as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::MORPEKOHANGRY;
            } else if active_pkmn.id == PokemonName::MORPEKOHANGRY && !active_pkmn.terastallized {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::MORPEKO as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::MORPEKO;
            }
        }
        Abilities::SHIELDSDOWN => {
            if active_pkmn.hp <= active_pkmn.maxhp / 2
                && active_pkmn.id == PokemonName::MINIORMETEOR
            {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::MINIOR as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::MINIOR;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
            if active_pkmn.hp > active_pkmn.maxhp / 2 && active_pkmn.id != PokemonName::MINIORMETEOR
            {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::MINIORMETEOR as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::MINIORMETEOR;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
        }
        Abilities::SCHOOLING => {
            if active_pkmn.hp <= active_pkmn.maxhp / 4
                && active_pkmn.id == PokemonName::WISHIWASHISCHOOL
            {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::WISHIWASHI as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::WISHIWASHI;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
            if active_pkmn.hp > active_pkmn.maxhp / 4 && active_pkmn.id == PokemonName::WISHIWASHI {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::WISHIWASHISCHOOL as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::WISHIWASHISCHOOL;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
        }
        Abilities::BADDREAMS => {
            let other_side_ref = side_ref.get_other_side();
            let defender = defending_side.get_active();
            if defender.status == PokemonStatus::SLEEP {
                let damage_dealt = cmp::min(defender.maxhp / 8, defender.hp);
                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: other_side_ref,
                        damage_amount: damage_dealt,
                    }));
                defender.hp -= damage_dealt;
            }
            #[cfg(feature = "doubles")]
            if let Some(other_idx) = defending_side.active_index_of(1) {
                let other = &defending_side.pokemon[other_idx];
                if other.hp > 0 && other.status == PokemonStatus::SLEEP {
                    let swap = Instruction::SwapSlots(other_side_ref);
                    defending_side.swap_slots();
                    instructions.instruction_list.push(swap.clone());
                    let defender = defending_side.get_active();
                    let damage_dealt = cmp::min(defender.maxhp / 8, defender.hp);
                    instructions
                        .instruction_list
                        .push(Instruction::Damage(DamageInstruction {
                            side_ref: other_side_ref,
                            damage_amount: damage_dealt,
                        }));
                    defender.hp -= damage_dealt;
                    defending_side.swap_slots();
                    instructions.instruction_list.push(swap);
                }
            }
        }
        Abilities::SOLARPOWER | Abilities::DRYSKIN => {
            if state.weather_is_active(&Weather::HARSHSUN) || state.weather_is_active(&Weather::SUN)
            {
                let active_pkmn = state.get_side(side_ref).get_active();
                let damage_dealt = cmp::min(active_pkmn.maxhp / 8, active_pkmn.hp);
                if damage_dealt > 0 {
                    instructions
                        .instruction_list
                        .push(Instruction::Damage(DamageInstruction {
                            side_ref: *side_ref,
                            damage_amount: damage_dealt,
                        }));
                    active_pkmn.hp -= damage_dealt;
                }
            } else if eff_ability == Abilities::DRYSKIN
                && (state.weather_is_active(&Weather::RAIN)
                    || state.weather_is_active(&Weather::HEAVYRAIN))
            {
                let active_pkmn = state.get_side(side_ref).get_active();
                if active_pkmn.hp < active_pkmn.maxhp {
                    let heal_amount =
                        cmp::min(active_pkmn.maxhp / 8, active_pkmn.maxhp - active_pkmn.hp);
                    let ins = Instruction::Heal(HealInstruction {
                        side_ref: side_ref.clone(),
                        heal_amount: heal_amount,
                    });
                    active_pkmn.hp += heal_amount;
                    instructions.instruction_list.push(ins);
                }
            }
        }
        Abilities::ICEBODY => {
            if state.hail_or_snow_is_active() {
                let active_pkmn = state.get_side(side_ref).get_active();
                let health_recovered =
                    cmp::min(active_pkmn.maxhp / 16, active_pkmn.maxhp - active_pkmn.hp);
                if health_recovered > 0 {
                    instructions
                        .instruction_list
                        .push(Instruction::Heal(HealInstruction {
                            side_ref: *side_ref,
                            heal_amount: health_recovered,
                        }));
                    active_pkmn.hp += health_recovered;
                }
            }
        }
        Abilities::POISONHEAL => {
            if active_pkmn.hp < active_pkmn.maxhp
                && (active_pkmn.status == PokemonStatus::POISON
                    || active_pkmn.status == PokemonStatus::TOXIC)
            {
                let heal_amount =
                    cmp::min(active_pkmn.maxhp / 8, active_pkmn.maxhp - active_pkmn.hp);
                let ins = Instruction::Heal(HealInstruction {
                    side_ref: side_ref.clone(),
                    heal_amount: heal_amount,
                });
                active_pkmn.hp += heal_amount;
                instructions.instruction_list.push(ins);
            }
        }
        Abilities::SPEEDBOOST => {
            if attacking_side.speed_boost < 6
                && !attacking_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::NEWLYSWITCHED)
            {
                let ins = Instruction::Boost(BoostInstruction {
                    side_ref: side_ref.clone(),
                    stat: PokemonBoostableStat::Speed,
                    amount: 1,
                });
                attacking_side.speed_boost += 1;
                instructions.instruction_list.push(ins);
            }
        }
        Abilities::RAINDISH => {
            if state.weather_is_active(&Weather::RAIN)
                || state.weather_is_active(&Weather::HEAVYRAIN)
            {
                let active_pkmn = state.get_side(side_ref).get_active();
                let health_recovered =
                    cmp::min(active_pkmn.maxhp / 16, active_pkmn.maxhp - active_pkmn.hp);
                if health_recovered > 0 {
                    instructions
                        .instruction_list
                        .push(Instruction::Heal(HealInstruction {
                            side_ref: *side_ref,
                            heal_amount: health_recovered,
                        }));
                    active_pkmn.hp += health_recovered;
                }
            }
        }
        Abilities::HYDRATION => {
            if active_pkmn.status != PokemonStatus::NONE
                && (state.weather_is_active(&Weather::RAIN)
                    || state.weather_is_active(&Weather::HEAVYRAIN))
            {
                let attacking_side = state.get_side(side_ref);
                let active_index = attacking_side.active_index;
                let active_pkmn = attacking_side.get_active();

                add_remove_status_instructions(
                    instructions,
                    active_index,
                    *side_ref,
                    attacking_side,
                );
            }
        }
        Abilities::SHEDSKIN => {
            if active_pkmn.status != PokemonStatus::NONE {
                let attacking_side = state.get_side(side_ref);
                let active_index = attacking_side.active_index;
                let active_pkmn = attacking_side.get_active();

                add_remove_status_instructions(
                    instructions,
                    active_index,
                    *side_ref,
                    attacking_side,
                );
            }
        }
        _ => {}
    }
}

pub fn ability_on_switch_in(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        let foe_slot = opposite_foe_slot(state, side_ref, 0);
        ability_on_switch_in_doubles(state, side_ref, instructions, Some(foe_slot), None, None);
        return;
    }

    let ability = effective_ability_focused(state, side_ref);
    if ability == Abilities::NONE {
        let side = state.get_side(side_ref);
        if side.get_active_immutable().ability == Abilities::SUPREMEOVERLORD {
            record_supreme_overlord_fallen(side, *side_ref, false, instructions);
        }
        return;
    }

    if ability == Abilities::IMPOSTER {
        transform_focused(state, side_ref, instructions);
        return;
    }

    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let active_pkmn = attacking_side.get_active();
    let defending_pkmn = defending_side.get_active_immutable();
    if ability == Abilities::TRACE
        && active_pkmn.ability != defending_pkmn.ability
        && defending_pkmn.ability != Abilities::NEUTRALIZINGGAS
    {
        instructions
            .instruction_list
            .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref: *side_ref,
                ability_change: defending_pkmn.ability as i16 - active_pkmn.ability as i16,
            }));
        active_pkmn.ability = defending_pkmn.ability;
    }
    singles_ability_start(state, side_ref, instructions);
}

fn singles_ability_start(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let ability = effective_ability_focused(state, side_ref);
    let foe_ability = effective_ability_focused(state, &side_ref.get_other_side());
    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let active_pkmn = attacking_side.get_active();
    match ability {
        Abilities::EMBODYASPECTTEAL => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::Speed,
                &1,
                side_ref,
                side_ref,
                instructions,
            );
        }
        Abilities::EMBODYASPECTWELLSPRING => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::SpecialDefense,
                &1,
                side_ref,
                side_ref,
                instructions,
            );
        }
        Abilities::EMBODYASPECTCORNERSTONE => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::Defense,
                &1,
                side_ref,
                side_ref,
                instructions,
            );
        }
        Abilities::EMBODYASPECTHEARTHFLAME => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::Attack,
                &1,
                side_ref,
                side_ref,
                instructions,
            );
        }
        Abilities::SPECIALORDER => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::SpecialAttack,
                &1,
                side_ref,
                side_ref,
                instructions,
            );
        }
        Abilities::INTREPIDSWORD if active_pkmn.transform_original.is_none() => {
            attacking_side.attack_boost += 1;
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref: *side_ref,
                    stat: PokemonBoostableStat::Attack,
                    amount: 1,
                }));
        }
        Abilities::INTREPIDSWORD => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::Attack,
                &1,
                side_ref,
                side_ref,
                instructions,
            );
        }
        Abilities::INTIMIDATE => {
            if !(foe_ability == Abilities::OWNTEMPO
                || foe_ability == Abilities::OBLIVIOUS
                || foe_ability == Abilities::INNERFOCUS
                || foe_ability == Abilities::SCRAPPY
                || defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SUBSTITUTE))
            {
                if apply_boost_focused(
                    state,
                    &PokemonBoostableStat::Attack,
                    &-1,
                    side_ref,
                    &side_ref.get_other_side(),
                    instructions,
                ) {
                    let defender = state
                        .get_side_immutable(&side_ref.get_other_side())
                        .get_active_immutable();
                    if defender.item == Items::ADRENALINEORB {
                        if apply_boost_focused(
                            state,
                            &PokemonBoostableStat::Speed,
                            &1,
                            &side_ref.get_other_side(),
                            &side_ref.get_other_side(),
                            instructions,
                        ) {
                            change_held_item(
                                state,
                                side_ref.get_other_side(),
                                Items::NONE,
                                instructions,
                            );
                        }
                    }
                }
            }
        }
        Abilities::DAUNTLESSSHIELD if active_pkmn.transform_original.is_none() => {
            attacking_side.defense_boost += 1;
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref: *side_ref,
                    stat: PokemonBoostableStat::Defense,
                    amount: 1,
                }));
        }
        Abilities::DAUNTLESSSHIELD => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::Defense,
                &1,
                side_ref,
                side_ref,
                instructions,
            );
        }
        Abilities::DOWNLOAD if defending_side.get_active_immutable().hp > 0 => {
            if defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense)
                < defending_side.calculate_boosted_stat(PokemonBoostableStat::SpecialDefense)
            {
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::Attack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            } else {
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::SpecialAttack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            }
        }
        Abilities::NEUTRALIZINGGAS => neutralizing_gas_on_start(state, side_ref, instructions),
        Abilities::SLOWSTART
            if attacking_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SLOWSTART) =>
        {
            reset_slow_start_counter(attacking_side, *side_ref, instructions);
        }
        other => ability_on_switch_in_common(state, side_ref, other, instructions),
    }
}

pub(crate) fn sheer_force_eligible(choice: &Choice) -> bool {
    choice.category != MoveCategory::Status
        && (choice.move_id == Choices::DIRECLAW
            || choice.secondaries.is_some()
            || choice.volatile_status.as_ref().is_some_and(|vs| {
                matches!(
                    vs.volatile_status,
                    PokemonVolatileStatus::HEALBLOCK
                        | PokemonVolatileStatus::SALTCURE
                        | PokemonVolatileStatus::THROATCHOP
                )
            }))
}

#[cfg(feature = "doubles")]
pub fn telepathy_blocks_ally_move(
    state: &State,
    attacker: &BattlePosition,
    target: &BattlePosition,
    choice: &Choice,
) -> bool {
    #[cfg(feature = "gen4")]
    {
        false
    }
    #[cfg(not(feature = "gen4"))]
    {
        choice.category != MoveCategory::Status
            && effective_ability_at(state, target) == Abilities::TELEPATHY
            && !ignores_target_ability_with(
                effective_ability_at(state, attacker),
                choice,
                &Abilities::TELEPATHY,
            )
    }
}

pub(crate) fn is_semi_invulnerable_for_bounce(vs: &crate::state::VolatileStatusBitset) -> bool {
    super::damage_calc::is_semi_invulnerable(vs) || vs.contains(&PokemonVolatileStatus::SKYDROP)
}

#[cfg(feature = "doubles")]
pub(crate) fn is_priority_blocked_by_foe_ability(
    abilities: [Abilities; 2],
    attacking_ability: Abilities,
    choice: &Choice,
) -> bool {
    use super::doubles::targets::{move_target_category, MoveTargetCategory};

    if choice.priority <= 0 {
        return false;
    }
    let eligible_target = if choice.move_id == Choices::NONE {
        choice.target == MoveTarget::Opponent
    } else {
        match move_target_category(choice.move_id) {
            MoveTargetCategory::FoeSide
            | MoveTargetCategory::SelfTarget
            | MoveTargetCategory::AllySide
            | MoveTargetCategory::AllyTeam
            | MoveTargetCategory::Allies
            | MoveTargetCategory::AdjacentAlly
            | MoveTargetCategory::AdjacentAllyOrSelf => false,
            MoveTargetCategory::All => matches!(
                choice.move_id,
                Choices::PERISHSONG | Choices::FLOWERSHIELD | Choices::ROTOTILLER
            ),
            _ => true,
        }
    };
    if !eligible_target {
        return false;
    }
    abilities.iter().any(|ability| {
        matches!(
            ability,
            Abilities::DAZZLING | Abilities::QUEENLYMAJESTY | Abilities::ARMORTAIL
        ) && !ignores_target_ability_with(attacking_ability, choice, ability)
    })
}

pub(crate) fn reflected_move(choice: &Choice) -> Choice {
    let mut reflected = crate::choices::MOVES[&choice.move_id].clone();
    reflected.has_bounced = true;
    reflected.priority = choice.priority;
    reflected.first_move = false;
    reflected
}

pub(crate) fn magic_bounce_active(
    state: &State,
    attacker: &SideReference,
    choice: &Choice,
    ignore_semi_invulnerable: bool,
) -> bool {
    if !choice.flags.reflectable || choice.has_bounced {
        return false;
    }
    let (source, target) = move_modifier_abilities(state, attacker);
    let defending_side = state.get_side_immutable(&attacker.get_other_side());
    let volatiles = &defending_side.volatile_statuses;
    target == Abilities::MAGICBOUNCE
        && defending_side.get_active_immutable().hp > 0
        && !ignores_target_ability_with(source, choice, &target)
        && (ignore_semi_invulnerable || !is_semi_invulnerable_for_bounce(volatiles))
}

pub(crate) fn dark_type_blocks_prankster(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> bool {
    if cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"))
        || !choice.prankster_boosted
        || !choice.aims_at_opponent()
        || matches!(
            choice.move_id,
            Choices::PERISHSONG | Choices::FLOWERSHIELD | Choices::TEATIME
        )
    {
        return false;
    }
    #[cfg(feature = "doubles")]
    if choice.ally_target {
        return false;
    }
    let (user_ability, _) = move_modifier_abilities(state, attacking_side_ref);
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    user_ability == Abilities::PRANKSTER
        && defending_side
            .get_active_immutable()
            .has_type(&PokemonType::DARK)
        && !(choice.move_id == Choices::CURSE
            && !attacking_side
                .get_active_immutable()
                .has_type(&PokemonType::GHOST))
}

fn absorb_attack(choice: &mut Choice) {
    choice.remove_all_effects();
    choice.prankster_boosted = false;
}

fn targets_defense(choice: &Choice) -> bool {
    matches!(
        choice.category,
        MoveCategory::Physical | MoveCategory::Special
    ) && !choice.targets_special_defense()
}

fn any_unignored_active_has_ability(
    attacking_ability: Abilities,
    active_abilities: &[Abilities],
    choice: &Choice,
    ability: Abilities,
) -> bool {
    active_abilities[0] == ability
        || (active_abilities[1..].contains(&ability)
            && !ignores_target_ability_with(attacking_ability, choice, &ability))
}

pub(crate) fn aura_base_power_modifier(
    attacking_ability: Abilities,
    active_abilities: &[Abilities],
    choice: &Choice,
) -> Option<bool> {
    if choice.category == MoveCategory::Status {
        return None;
    }
    let aura = match choice.move_type {
        PokemonType::FAIRY => Abilities::FAIRYAURA,
        PokemonType::DARK => Abilities::DARKAURA,
        _ => return None,
    };
    if !any_unignored_active_has_ability(attacking_ability, active_abilities, choice, aura) {
        return None;
    }
    Some(any_unignored_active_has_ability(
        attacking_ability,
        active_abilities,
        choice,
        Abilities::AURABREAK,
    ))
}

pub fn ability_modify_attack_being_used(
    state: &State,
    attacker_choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side_ref: &SideReference,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let attacking_pkmn = attacking_side.get_active_immutable();
    #[cfg(feature = "doubles")]
    let is_doubles = is_doubles_state(state);
    #[cfg(not(feature = "doubles"))]
    let is_doubles = false;

    let (attacking_ability, target_ability) = move_modifier_abilities(state, attacking_side_ref);
    match attacking_ability {
        Abilities::BEADSOFRUIN if !is_doubles => {
            if attacking_pkmn.hp > 0
                && attacker_choice.targets_special_defense()
                && target_ability != Abilities::BEADSOFRUIN
            {
                attacker_choice.base_power *= 1.33;
            }
        }
        Abilities::SWORDOFRUIN if !is_doubles => {
            if attacking_pkmn.hp > 0
                && targets_defense(attacker_choice)
                && target_ability != Abilities::SWORDOFRUIN
            {
                attacker_choice.base_power *= 1.33;
            }
        }
        Abilities::SHARPNESS if !is_doubles => {
            if attacker_choice.flags.slicing {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::WATERBUBBLE if !is_doubles => {
            if attacker_choice.move_type == PokemonType::WATER {
                attacker_choice.base_power *= 2.0;
            }
        }
        Abilities::DRAGONSMAW if !is_doubles => {
            if attacker_choice.move_type == PokemonType::DRAGON {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::HADRONENGINE if !is_doubles => {
            if attacker_choice.category == MoveCategory::Special
                && state.terrain.terrain_type == Terrain::ELECTRICTERRAIN
            {
                attacker_choice.base_power *= 1.33;
            }
        }
        Abilities::ORICHALCUMPULSE if !is_doubles => {
            if attacker_choice.category == MoveCategory::Physical
                && (state.weather_is_active(&Weather::SUN)
                    || state.weather_is_active(&Weather::HARSHSUN))
            {
                attacker_choice.base_power *= 1.33;
            }
        }
        Abilities::GALVANIZE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::ELECTRIC;
                if !is_doubles {
                    attacker_choice.base_power *= 1.2;
                }
            }
        }
        #[cfg(any(
            feature = "champions",
            feature = "gen9",
            feature = "gen8",
            feature = "gen7"
        ))]
        Abilities::AERILATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::FLYING;
                if !is_doubles {
                    attacker_choice.base_power *= 1.2;
                }
            }
        }
        #[cfg(any(feature = "gen6", feature = "gen5", feature = "gen4"))]
        Abilities::AERILATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::FLYING;
                if !is_doubles {
                    attacker_choice.base_power *= 1.3;
                }
            }
        }
        Abilities::NEUROFORCE if !is_doubles => {
            if type_effectiveness_modifier(
                &attacker_choice.move_type,
                &defending_side.get_active_immutable(),
            ) > 1.0
            {
                attacker_choice.base_power *= 1.25;
            }
        }
        Abilities::STAKEOUT => {
            if defender_choice.category == MoveCategory::Switch {
                attacker_choice.base_power *= 2.0;
            }
        }
        Abilities::TECHNICIAN if !is_doubles => {
            if attacker_choice.base_power <= 60.0 {
                attacker_choice.base_power *= 1.5;
            }
        }
        #[cfg(any(
            feature = "champions",
            feature = "gen9",
            feature = "gen8",
            feature = "gen7"
        ))]
        Abilities::REFRIGERATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::ICE;
                if !is_doubles {
                    attacker_choice.base_power *= 1.2;
                }
            }
        }
        #[cfg(any(feature = "gen6", feature = "gen5", feature = "gen4"))]
        Abilities::REFRIGERATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::ICE;
                if !is_doubles {
                    attacker_choice.base_power *= 1.3;
                }
            }
        }
        Abilities::SUPREMEOVERLORD if !is_doubles => {
            let mut boost_amount = 1.0;
            boost_amount += 0.1 * supreme_overlord_fallen(attacking_side) as f32;
            attacker_choice.base_power *= boost_amount;
        }
        Abilities::ADAPTABILITY if !is_doubles => {
            if attacking_pkmn.has_type(&attacker_choice.move_type) {
                if attacking_pkmn.terastallized
                    && attacker_choice.move_type == attacking_pkmn.tera_type
                    && (attacking_pkmn.types.0 == attacker_choice.move_type
                        || attacking_pkmn.types.1 == attacker_choice.move_type)
                {
                    attacker_choice.base_power *= 2.25 / 2.0;
                } else {
                    attacker_choice.base_power *= 2.0 / 1.5;
                }
            }
        }
        Abilities::LONGREACH => {
            attacker_choice.flags.contact = false;
        }
        Abilities::PUREPOWER if !is_doubles => {
            if attacker_choice.category == MoveCategory::Physical {
                attacker_choice.base_power *= 2.0;
            }
        }
        Abilities::TINTEDLENS if !is_doubles => {
            if type_effectiveness_modifier(
                &attacker_choice.move_type,
                &defending_side.get_active_immutable(),
            ) < 1.0
            {
                attacker_choice.base_power *= 2.0;
            }
        }
        Abilities::FLAREBOOST if !is_doubles => {
            if attacker_choice.category == MoveCategory::Special
                && attacking_pkmn.status == PokemonStatus::BURN
            {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::LIQUIDVOICE => {
            if attacker_choice.flags.sound {
                attacker_choice.move_type = PokemonType::WATER;
            }
        }
        Abilities::NOGUARD => attacker_choice.accuracy = 100.0,
        Abilities::TORRENT if !is_doubles => {
            if attacker_choice.move_type == PokemonType::WATER
                && attacking_pkmn.hp <= attacking_pkmn.maxhp / 3
            {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::SERENEGRACE => {
            if let Some(secondaries) = &mut attacker_choice.secondaries {
                for secondary in secondaries.iter_mut() {
                    secondary.chance *= 2.0;
                }
            }
        }
        Abilities::TOUGHCLAWS if !is_doubles => {
            if attacker_choice.flags.contact {
                attacker_choice.base_power *= 1.3;
            }
        }
        Abilities::RECKLESS if !is_doubles => {
            if attacker_choice.crash.is_some() || attacker_choice.recoil.is_some() {
                attacker_choice.base_power *= 1.2;
            }
        }
        Abilities::ROCKHEAD => {
            attacker_choice.recoil = None;
        }
        Abilities::HUGEPOWER if !is_doubles => {
            if attacker_choice.category == MoveCategory::Physical {
                attacker_choice.base_power *= 2.0;
            }
        }
        Abilities::SOLARPOWER if !is_doubles => {
            if attacker_choice.category == MoveCategory::Special
                && (state.weather_is_active(&Weather::SUN)
                    || state.weather_is_active(&Weather::HARSHSUN))
            {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::NORMALIZE => {
            attacker_choice.move_type = PokemonType::NORMAL;
        }
        #[cfg(feature = "doubles")]
        Abilities::VICTORYSTAR if is_doubles => {
            attacker_choice.accuracy *= VICTORY_STAR_ACCURACY_MODIFIER;
        }
        Abilities::VICTORYSTAR => {
            attacker_choice.accuracy *= 1.1;
        }
        Abilities::COMPOUNDEYES => {
            attacker_choice.accuracy *= 1.3;
        }
        Abilities::STEELWORKER | Abilities::STEELYSPIRIT if !is_doubles => {
            if attacker_choice.move_type == PokemonType::STEEL {
                attacker_choice.base_power *= 1.5;
            }
        }
        #[cfg(any(feature = "gen9", feature = "champions"))]
        Abilities::TRANSISTOR if !is_doubles => {
            if attacker_choice.move_type == PokemonType::ELECTRIC {
                attacker_choice.base_power *= 1.3;
            }
        }
        #[cfg(any(
            feature = "gen8",
            feature = "gen7",
            feature = "gen6",
            feature = "gen5",
            feature = "gen4"
        ))]
        Abilities::TRANSISTOR if !is_doubles => {
            if attacker_choice.move_type == PokemonType::ELECTRIC {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::FIREMANE if !is_doubles => {
            if attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::STENCH if attacker_choice.category != MoveCategory::Status => {
            let mut already_flinches = false;
            if let Some(secondaries) = &mut attacker_choice.secondaries {
                for secondary in secondaries.iter() {
                    if secondary.effect == Effect::VolatileStatus(PokemonVolatileStatus::FLINCH) {
                        already_flinches = true;
                    }
                }
            }
            if !already_flinches {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 10.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::VolatileStatus(PokemonVolatileStatus::FLINCH),
                })
            }
        }
        Abilities::SWARM if !is_doubles => {
            if attacker_choice.move_type == PokemonType::BUG
                && attacking_pkmn.hp <= attacking_pkmn.maxhp / 3
            {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::GORILLATACTICS if !is_doubles => {
            if attacker_choice.category == MoveCategory::Physical {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::BLAZE if !is_doubles => {
            if attacker_choice.move_type == PokemonType::FIRE
                && attacking_pkmn.hp <= attacking_pkmn.maxhp / 3
            {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::OVERGROW if !is_doubles => {
            if attacker_choice.move_type == PokemonType::GRASS
                && attacking_pkmn.hp <= attacking_pkmn.maxhp / 3
            {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::ANALYTIC if !is_doubles => {
            if !attacker_choice.first_move {
                attacker_choice.base_power *= 1.3;
            }
        }
        Abilities::MEGALAUNCHER if !is_doubles => {
            if attacker_choice.flags.pulse {
                attacker_choice.base_power *= 1.5;
            };
        }
        #[cfg(any(
            feature = "champions",
            feature = "gen9",
            feature = "gen8",
            feature = "gen7"
        ))]
        Abilities::PIXILATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::FAIRY;
                if !is_doubles {
                    attacker_choice.base_power *= 1.2;
                }
            }
        }
        #[cfg(any(feature = "gen6", feature = "gen5", feature = "gen4"))]
        Abilities::PIXILATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::FAIRY;
                if !is_doubles {
                    attacker_choice.base_power *= 1.3;
                }
            }
        }
        Abilities::DRAGONIZE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::DRAGON;
                if !is_doubles {
                    attacker_choice.base_power *= 1.2;
                }
            }
        }
        Abilities::DEFEATIST if !is_doubles => {
            if attacking_pkmn.hp <= attacking_pkmn.maxhp / 2 {
                attacker_choice.base_power *= 0.5;
            }
        }
        Abilities::ROCKYPAYLOAD if !is_doubles => {
            if attacker_choice.move_type == PokemonType::ROCK {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::PUNKROCK if !is_doubles => {
            if attacker_choice.flags.sound {
                attacker_choice.base_power *= 1.3;
            }
        }
        Abilities::STRONGJAW if !is_doubles => {
            if attacker_choice.flags.bite {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::SHEERFORCE => {
            if sheer_force_eligible(attacker_choice) {
                if !is_doubles {
                    attacker_choice.base_power *= 1.3;
                }
                attacker_choice.secondaries = None;
                attacker_choice.volatile_status = None
            }
        }
        Abilities::IRONFIST if !is_doubles => {
            if attacker_choice.flags.punch {
                attacker_choice.base_power *= 1.2;
            }
        }
        #[cfg(feature = "champions")]
        Abilities::UNSEENFIST | Abilities::PIERCINGDRILL => {
            if attacker_choice.flags.contact {
                attacker_choice.flags.protect = false;
            }
        }
        #[cfg(not(feature = "champions"))]
        Abilities::UNSEENFIST => {
            if attacker_choice.flags.contact {
                attacker_choice.flags.protect = false
            }
        }
        Abilities::HUSTLE => {
            if attacker_choice.category == MoveCategory::Physical {
                if !is_doubles {
                    attacker_choice.base_power *= 1.5;
                }
                attacker_choice.accuracy *= 0.80
            }
        }
        Abilities::POISONTOUCH => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 30.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Status(PokemonStatus::POISON),
                })
            }
        }
        Abilities::TOXICCHAIN => {
            if attacker_choice.category != MoveCategory::Status {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 30.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Status(PokemonStatus::TOXIC),
                })
            }
        }
        Abilities::GUTS if !is_doubles => {
            if attacker_choice.category == MoveCategory::Physical
                && attacking_pkmn.status != PokemonStatus::NONE
            {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::SANDFORCE if !is_doubles => {
            if state.weather_is_active(&Weather::SAND)
                && (attacker_choice.move_type == PokemonType::ROCK
                    || attacker_choice.move_type == PokemonType::GROUND
                    || attacker_choice.move_type == PokemonType::STEEL)
            {
                attacker_choice.base_power *= 1.3;
            }
        }
        Abilities::TOXICBOOST if !is_doubles => {
            if attacker_choice.category == MoveCategory::Physical
                && (attacking_pkmn.status == PokemonStatus::POISON
                    || attacking_pkmn.status == PokemonStatus::TOXIC)
            {
                #[cfg(feature = "champions")]
                {
                    attacker_choice.base_power *= 2.0;
                }
                #[cfg(not(feature = "champions"))]
                {
                    attacker_choice.base_power *= 1.5;
                }
            }
        }
        _ => {}
    }

    if !is_doubles && attacker_choice.target != MoveTarget::User {
        let own_field_ability = if attacking_pkmn.hp > 0 {
            attacking_ability
        } else {
            Abilities::NONE
        };
        let foe_field_ability = if defending_side.get_active_immutable().hp > 0 {
            target_ability
        } else {
            Abilities::NONE
        };
        if let Some(aura_break) = aura_base_power_modifier(
            attacking_ability,
            &[own_field_ability, foe_field_ability],
            attacker_choice,
        ) {
            attacker_choice.base_power *= if aura_break { 0.75 } else { 1.33 };
        }
    }
}

pub fn ability_modify_attack_against(
    state: &State,
    attacker_choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side_ref: &SideReference,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let target_pkmn = defending_side.get_active_immutable();
    #[cfg(feature = "doubles")]
    let is_doubles = is_doubles_state(state);
    #[cfg(not(feature = "doubles"))]
    let is_doubles = false;

    let (attacking_ability, target_ability) = move_modifier_abilities(state, attacking_side_ref);
    if attacker_choice.target == MoveTarget::User {
        return;
    }
    if !is_doubles
        && (starts_charging(attacker_choice, attacking_side) || !attacker_choice.aims_at_opponent())
    {
        return;
    }
    #[cfg(feature = "doubles")]
    if is_doubles {
        let defending_side_ref = attacking_side_ref.get_other_side();
        let abilities = [
            target_ability,
            effective_partner_ability(state, &defending_side_ref),
        ];
        if is_priority_blocked_by_foe_ability(abilities, attacking_ability, attacker_choice) {
            attacker_choice.remove_all_effects();
            attacker_choice.move_id = Choices::NONE;
            return;
        }
    }
    if ignores_target_ability_with(attacking_ability, attacker_choice, &target_ability) {
        return;
    }

    match target_ability {
        Abilities::STEAMENGINE
        | Abilities::THERMALEXCHANGE
        | Abilities::SPICYSPRAY
        | Abilities::WATERCOMPACTION
        | Abilities::JUSTIFIED
        | Abilities::RATTLED
            if attacker_choice.category == MoveCategory::Status => {}
        Abilities::TABLETSOFRUIN if !is_doubles => {
            if attacker_choice.category == MoveCategory::Physical
                && attacking_ability != Abilities::TABLETSOFRUIN
            {
                attacker_choice.base_power *= 0.75;
            }
        }
        Abilities::VESSELOFRUIN if !is_doubles => {
            if attacker_choice.category == MoveCategory::Special
                && attacking_ability != Abilities::VESSELOFRUIN
            {
                attacker_choice.base_power *= 0.75;
            }
        }
        Abilities::ARMORTAIL if !is_doubles => {
            if attacker_choice.priority > 0 && attacker_choice.category != MoveCategory::Status {
                attacker_choice.remove_all_effects();
            }
        }
        Abilities::SOUNDPROOF => {
            if attacker_choice.flags.sound {
                attacker_choice.remove_all_effects();
                attacker_choice.accuracy = 0.0;
            }
        }
        Abilities::POISONPOINT => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 33.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::POISON),
                })
            }
        }
        Abilities::BULLETPROOF => {
            if attacker_choice.flags.bullet {
                attacker_choice.remove_all_effects();
                attacker_choice.accuracy = 0.0;
            }
        }
        Abilities::MULTISCALE if !is_doubles => {
            if target_pkmn.hp == target_pkmn.maxhp {
                attacker_choice.base_power /= 2.0;
            }
        }
        #[cfg(not(feature = "gen4"))]
        Abilities::LIGHTNINGROD => {
            if attacker_choice.move_type == PokemonType::ELECTRIC {
                absorb_attack(attacker_choice);
                attacker_choice.accuracy = 100.0;
                attacker_choice.target = MoveTarget::Opponent;
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 1,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::EARTHEATER => {
            if attacker_choice.move_type == PokemonType::GROUND {
                absorb_attack(attacker_choice);
                attacker_choice.base_power = 0.0;
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::Opponent,
                    amount: 0.25,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::STEAMENGINE => {
            if attacker_choice.move_type == PokemonType::WATER
                || attacker_choice.move_type == PokemonType::FIRE
            {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 6,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        Abilities::THERMALEXCHANGE => {
            if attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 1,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        #[cfg(any(
            feature = "champions",
            feature = "gen9",
            feature = "gen8",
            feature = "gen7"
        ))]
        Abilities::WEAKARMOR => {
            if attacker_choice.category == MoveCategory::Physical {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: -1,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 2,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        #[cfg(any(feature = "gen6", feature = "gen5", feature = "gen4"))]
        Abilities::WEAKARMOR => {
            if attacker_choice.category == MoveCategory::Physical {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: -1,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 1,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        Abilities::QUEENLYMAJESTY if !is_doubles => {
            if attacker_choice.priority > 0 {
                attacker_choice.remove_all_effects();
                attacker_choice.accuracy = 0.0;
            }
        }
        Abilities::SAPSIPPER => {
            if attacker_choice.move_type == PokemonType::GRASS {
                absorb_attack(attacker_choice);
                attacker_choice.accuracy = 100.0;
                attacker_choice.target = MoveTarget::Opponent;
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 1,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::SHADOWSHIELD if !is_doubles => {
            if target_pkmn.hp == target_pkmn.maxhp {
                attacker_choice.base_power /= 2.0;
            }
        }
        Abilities::NOGUARD => {
            attacker_choice.accuracy = 100.0;
        }
        Abilities::MARVELSCALE if !is_doubles => {
            if target_pkmn.status != PokemonStatus::NONE && targets_defense(attacker_choice) {
                attacker_choice.base_power /= 1.5;
            }
        }
        Abilities::EFFECTSPORE => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 9.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::POISON),
                });
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 10.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::PARALYZE),
                });
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 11.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::SLEEP),
                });
            }
        }
        Abilities::FLAMEBODY => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 30.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::BURN),
                });
            }
        }
        Abilities::SPICYSPRAY => {
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 100.0,
                target: MoveTarget::User,
                effect: Effect::Status(PokemonStatus::BURN),
            });
        }
        Abilities::GOOEY => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::User,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: -1,
                        accuracy: 0,
                        evasion: 0,
                    }),
                })
            }
        }
        Abilities::MOTORDRIVE => {
            if attacker_choice.move_type == PokemonType::ELECTRIC {
                absorb_attack(attacker_choice);
                attacker_choice.accuracy = 100.0;
                attacker_choice.target = MoveTarget::Opponent;
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 1,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::WINDRIDER => {
            if attacker_choice.flags.wind {
                absorb_attack(attacker_choice);
                attacker_choice.accuracy = 100.0;
                attacker_choice.target = MoveTarget::Opponent;
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 1,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::SUCTIONCUPS => {
            attacker_choice.flags.drag = false;
        }
        Abilities::WONDERGUARD => {
            if !(is_doubles && cfg!(feature = "gen4") && attacker_choice.move_id == Choices::BEATUP)
                && attacker_choice.category != MoveCategory::Status
                && type_effectiveness_modifier(&attacker_choice.move_type, &target_pkmn) <= 1.0
            {
                attacker_choice.remove_all_effects();
                attacker_choice.base_power = 0.0;
            }
        }
        Abilities::LEVITATE | Abilities::EELEVATE => {
            if attacker_choice.move_type == PokemonType::GROUND
                && attacker_choice.target == MoveTarget::Opponent
                && attacker_choice.move_id != Choices::THOUSANDARROWS
            {
                attacker_choice.base_power = 0.0;
            }
        }
        Abilities::STATIC => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 30.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::PARALYZE),
                })
            }
        }
        Abilities::WONDERSKIN => {
            if attacker_choice.category == MoveCategory::Status && attacker_choice.accuracy > 50.0 {
                attacker_choice.accuracy = 50.0;
            }
        }
        Abilities::THICKFAT if !is_doubles => {
            if attacker_choice.move_type == PokemonType::FIRE
                || attacker_choice.move_type == PokemonType::ICE
            {
                attacker_choice.base_power /= 2.0;
            }
        }
        Abilities::FLASHFIRE => {
            if attacker_choice.move_type == PokemonType::FIRE {
                absorb_attack(attacker_choice);
                attacker_choice.volatile_status = Some(VolatileStatus {
                    target: MoveTarget::Opponent,
                    volatile_status: PokemonVolatileStatus::FLASHFIRE,
                });
            }
        }
        Abilities::WELLBAKEDBODY => {
            if attacker_choice.move_type == PokemonType::FIRE {
                absorb_attack(attacker_choice);
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 0,
                        defense: 2,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
            }
        }
        Abilities::DAZZLING if !is_doubles => {
            if attacker_choice.priority > 0 {
                attacker_choice.accuracy = 0.0;
            }
        }
        Abilities::LIQUIDOOZE => {
            if let Some(drain) = attacker_choice.drain {
                attacker_choice.drain = Some(-1.0 * drain);
            }
        }
        Abilities::PRISMARMOR if !is_doubles => {
            if type_effectiveness_modifier(&attacker_choice.move_type, &target_pkmn) > 1.0 {
                attacker_choice.base_power *= 0.75;
            }
        }
        Abilities::HEATPROOF if !is_doubles => {
            if attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.base_power *= 0.5;
            }
        }
        Abilities::SHIELDDUST => {
            if let Some(secondaries) = &mut attacker_choice.secondaries {
                for secondary in secondaries.iter_mut() {
                    if secondary.target == MoveTarget::Opponent {
                        secondary.chance = 0.0;
                    }
                }
            }
        }
        Abilities::GRASSPELT if !is_doubles => {
            if state.terrain_is_active(&Terrain::GRASSYTERRAIN) && targets_defense(attacker_choice)
            {
                attacker_choice.base_power /= 1.5;
            }
        }
        Abilities::FILTER if !is_doubles => {
            if type_effectiveness_modifier(&attacker_choice.move_type, &target_pkmn) > 1.0 {
                attacker_choice.base_power *= 0.75;
            }
        }
        Abilities::FURCOAT if !is_doubles => {
            if targets_defense(attacker_choice) {
                attacker_choice.base_power *= 0.5;
            }
        }
        Abilities::TANGLINGHAIR => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::User,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: -1,
                        accuracy: 0,
                        evasion: 0,
                    }),
                })
            }
        }
        #[cfg(not(feature = "gen4"))]
        Abilities::STORMDRAIN => {
            if attacker_choice.move_type == PokemonType::WATER {
                absorb_attack(attacker_choice);
                attacker_choice.accuracy = 100.0;
                attacker_choice.target = MoveTarget::Opponent;
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 1,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::WATERCOMPACTION => {
            if attacker_choice.move_type == PokemonType::WATER {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 2,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        Abilities::JUSTIFIED => {
            if attacker_choice.move_type == PokemonType::DARK {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 1,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    }),
                })
            }
        }
        Abilities::ICESCALES if !is_doubles => {
            if attacker_choice.category == MoveCategory::Special {
                attacker_choice.base_power *= 0.5;
            }
        }
        Abilities::WATERABSORB => {
            if attacker_choice.move_type == PokemonType::WATER {
                absorb_attack(attacker_choice);
                attacker_choice.base_power = 0.0;
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::Opponent,
                    amount: 0.25,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::DRYSKIN => {
            if attacker_choice.move_type == PokemonType::WATER {
                absorb_attack(attacker_choice);
                attacker_choice.base_power = 0.0;
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::Opponent,
                    amount: 0.25,
                });
                attacker_choice.category = MoveCategory::Status;
            } else if !is_doubles && attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.base_power *= 1.25;
            }
        }
        Abilities::FLUFFY if !is_doubles => {
            if attacker_choice.flags.contact {
                attacker_choice.base_power *= 0.5;
            }
            if attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.base_power *= 2.0;
            }
        }
        Abilities::PUNKROCK if !is_doubles => {
            if attacker_choice.flags.sound {
                attacker_choice.base_power /= 2.0;
            }
        }
        Abilities::DAMP if !is_doubles => {
            if [
                Choices::SELFDESTRUCT,
                Choices::EXPLOSION,
                Choices::MINDBLOWN,
                Choices::MISTYEXPLOSION,
            ]
            .contains(&attacker_choice.move_id)
            {
                attacker_choice.accuracy = 0.0;
                attacker_choice.heal = None;
            }
        }
        Abilities::VOLTABSORB => {
            if attacker_choice.move_type == PokemonType::ELECTRIC {
                absorb_attack(attacker_choice);
                attacker_choice.accuracy = 100.0;
                attacker_choice.base_power = 0.0;
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::Opponent,
                    amount: 0.25,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::SOLIDROCK if !is_doubles => {
            if type_effectiveness_modifier(&attacker_choice.move_type, &target_pkmn) > 1.0 {
                attacker_choice.base_power *= 0.75;
            }
        }
        Abilities::OVERCOAT => {
            if attacker_choice.flags.powder
                && !(attacker_choice.has_bounced && cfg!(feature = "gen5"))
            {
                attacker_choice.remove_all_effects();
                attacker_choice.accuracy = 0.0
            }
        }
        Abilities::GOODASGOLD => {
            if attacker_choice.category == MoveCategory::Status
                && attacker_choice.target == MoveTarget::Opponent
            {
                attacker_choice.remove_all_effects();
            }
        }
        Abilities::RATTLED => {
            if attacker_choice.move_type == PokemonType::BUG
                || attacker_choice.move_type == PokemonType::DARK
                || attacker_choice.move_type == PokemonType::GHOST
            {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 1,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        Abilities::WATERBUBBLE if !is_doubles => {
            if attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.base_power /= 2.0;
            }
        }
        Abilities::PURIFYINGSALT if !is_doubles => {
            if attacker_choice.move_type == PokemonType::GHOST {
                attacker_choice.base_power /= 2.0;
            }
        }
        _ => {}
    }
}
