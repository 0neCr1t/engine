#[cfg(feature = "doubles")]
use super::abilities::{
    aura_base_power_modifier, effective_ability_focused, effective_move_user_ability,
    effective_partner_ability,
};
use super::abilities::{
    ignores_target_ability_with, move_modifier_abilities, singles_field_ability, Abilities,
};
#[cfg(all(feature = "doubles", feature = "champions"))]
use super::doubles::targets::{move_target_category, MoveTargetCategory};
#[cfg(feature = "champions")]
use super::generate_instructions::active_shield;
#[cfg(feature = "doubles")]
use super::items::Items;
use super::state::{PokemonVolatileStatus, Terrain, Weather};
use crate::choices::{Choice, MoveCategory};
use crate::choices::{Choices, MOVES};
#[cfg(feature = "doubles")]
use crate::pokemon::PokemonName;
#[cfg(feature = "doubles")]
use crate::state::is_doubles_state;
use crate::state::{
    Pokemon, PokemonBoostableStat, PokemonIndex, PokemonStatus, PokemonType, Side, SideReference,
    State,
};

#[rustfmt::skip]
#[cfg(any(feature = "champions", feature = "gen9",feature = "gen8",feature = "gen7",feature = "gen6"))]
const TYPE_MATCHUP_DAMAGE_MULTIPICATION: [[f32; 19]; 19] = [
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0, 1.0, 1.0, 0.5, 1.0, 1.0],
 [1.0, 0.5, 0.5, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 2.0, 1.0, 1.0],
 [1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0],
 [1.0, 1.0, 2.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0],
 [1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 1.0, 0.5, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 0.5, 1.0, 1.0],
 [1.0, 0.5, 0.5, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0],
 [2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 0.5, 0.5, 0.5, 2.0, 0.0, 1.0, 2.0, 2.0, 0.5, 1.0],
 [1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 0.0, 2.0, 1.0],
 [1.0, 2.0, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.0, 1.0, 0.5, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0],
 [1.0, 1.0, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 0.0, 0.5, 1.0, 1.0],
 [1.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.5, 0.5, 1.0, 0.5, 2.0, 1.0, 1.0, 0.5, 1.0, 2.0, 0.5, 0.5, 1.0],
 [1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0],
 [0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 0.5, 1.0],
 [1.0, 0.5, 0.5, 0.5, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 0.5, 2.0, 1.0],
 [1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 0.5, 1.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]
];

#[rustfmt::skip]
#[cfg(any(feature = "gen5",feature = "gen4"))]
const TYPE_MATCHUP_DAMAGE_MULTIPICATION: [[f32; 19]; 19] = [
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0, 1.0, 1.0, 0.5, 1.0, 1.0],
 [1.0, 0.5, 0.5, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 2.0, 1.0, 1.0],
 [1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0],
 [1.0, 1.0, 2.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0],
 [1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 1.0, 0.5, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 0.5, 1.0, 1.0],
 [1.0, 0.5, 0.5, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0],
 [2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 0.5, 0.5, 0.5, 2.0, 0.0, 1.0, 2.0, 2.0, 0.5, 1.0],
 [1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 0.0, 2.0, 1.0],
 [1.0, 2.0, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.0, 1.0, 0.5, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0],
 [1.0, 1.0, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 0.0, 0.5, 1.0, 1.0],
 [1.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.5, 0.5, 1.0, 0.5, 2.0, 1.0, 1.0, 0.5, 1.0, 2.0, 0.5, 0.5, 1.0],
 [1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0],
 [0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.5, 1.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.5, 0.5, 1.0],
 [1.0, 0.5, 0.5, 0.5, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 0.5, 2.0, 1.0],
 [1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 0.5, 1.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]
];

#[cfg(any(feature = "gen4", feature = "gen5"))]
pub const CRIT_MULTIPLIER: f32 = 2.0;

#[cfg(any(
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const CRIT_MULTIPLIER: f32 = 1.5;

#[allow(dead_code)]
pub enum DamageRolls {
    Average,
    Min,
    Max,
}

fn type_enum_to_type_matchup_int(type_enum: &PokemonType) -> usize {
    match type_enum {
        PokemonType::NORMAL => 0,
        PokemonType::FIRE => 1,
        PokemonType::WATER => 2,
        PokemonType::ELECTRIC => 3,
        PokemonType::GRASS => 4,
        PokemonType::ICE => 5,
        PokemonType::FIGHTING => 6,
        PokemonType::POISON => 7,
        PokemonType::GROUND => 8,
        PokemonType::FLYING => 9,
        PokemonType::PSYCHIC => 10,
        PokemonType::BUG => 11,
        PokemonType::ROCK => 12,
        PokemonType::GHOST => 13,
        PokemonType::DRAGON => 14,
        PokemonType::DARK => 15,
        PokemonType::STEEL => 16,
        PokemonType::FAIRY => 17,
        PokemonType::TYPELESS => 18,
        PokemonType::STELLAR => 18,
    }
}

pub fn type_effectiveness_modifier(attacking_type: &PokemonType, defender: &Pokemon) -> f32 {
    #[cfg(not(feature = "terastallization"))]
    let defending_types = defender.types;
    #[cfg(feature = "terastallization")]
    let defending_types = if defender.terastallized {
        (defender.tera_type, PokemonType::TYPELESS)
    } else {
        defender.types
    };
    _type_effectiveness_modifier(attacking_type, &defending_types)
}

fn _type_effectiveness_modifier(
    attacking_type: &PokemonType,
    defending_types: &(PokemonType, PokemonType),
) -> f32 {
    let mut modifier = 1.0;
    let attacking_type_index = type_enum_to_type_matchup_int(attacking_type);
    modifier = modifier
        * TYPE_MATCHUP_DAMAGE_MULTIPICATION[attacking_type_index]
            [type_enum_to_type_matchup_int(&defending_types.0)];
    modifier = modifier
        * TYPE_MATCHUP_DAMAGE_MULTIPICATION[attacking_type_index]
            [type_enum_to_type_matchup_int(&defending_types.1)];
    modifier
}

fn strong_winds_type_effectiveness_modifier(
    attacking_type: &PokemonType,
    defending_types: &(PokemonType, PokemonType),
) -> f32 {
    let mut modifier = 1.0;
    let attacking_type_index = type_enum_to_type_matchup_int(attacking_type);
    for defending_type in [&defending_types.0, &defending_types.1] {
        let type_modifier = TYPE_MATCHUP_DAMAGE_MULTIPICATION[attacking_type_index]
            [type_enum_to_type_matchup_int(defending_type)];
        if *defending_type == PokemonType::FLYING && type_modifier > 1.0 {
            continue;
        }
        modifier *= type_modifier;
    }
    modifier
}

pub(crate) fn weather_modifier(attacking_move_type: &PokemonType, weather: &Weather) -> f32 {
    match weather {
        Weather::SUN => match attacking_move_type {
            PokemonType::FIRE => 1.5,
            PokemonType::WATER => 0.5,
            _ => 1.0,
        },
        Weather::RAIN => match attacking_move_type {
            PokemonType::WATER => 1.5,
            PokemonType::FIRE => 0.5,
            _ => 1.0,
        },
        Weather::HARSHSUN => match attacking_move_type {
            PokemonType::FIRE => 1.5,
            PokemonType::WATER => 0.0,
            _ => 1.0,
        },
        Weather::HEAVYRAIN => match attacking_move_type {
            PokemonType::WATER => 1.5,
            PokemonType::FIRE => 0.0,
            _ => 1.0,
        },
        _ => 1.0,
    }
}

fn stab_modifier(attacking_move_type: &PokemonType, active_pkmn: &Pokemon) -> f32 {
    if attacking_move_type == &PokemonType::TYPELESS {
        return 1.0;
    }

    let active_types = active_pkmn.types;
    let move_has_basic_stab =
        attacking_move_type == &active_types.0 || attacking_move_type == &active_types.1;
    if active_pkmn.terastallized {
        if &active_pkmn.tera_type == attacking_move_type && move_has_basic_stab {
            return 2.0;
        } else if &active_pkmn.tera_type == attacking_move_type || move_has_basic_stab {
            return 1.5;
        }
    } else if move_has_basic_stab {
        return 1.5;
    }
    1.0
}

fn burn_modifier(choice: &Choice, attacker: &Pokemon, attacker_ability: Abilities) -> f32 {
    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    if attacker.status == PokemonStatus::BURN
        && choice.category == MoveCategory::Physical
        && attacker_ability != Abilities::GUTS
        && choice.move_id != Choices::FACADE
    {
        return 0.5;
    }

    #[cfg(any(feature = "gen4", feature = "gen5"))]
    if attacker.status == PokemonStatus::BURN
        && choice.category == MoveCategory::Physical
        && attacker_ability != Abilities::GUTS
    {
        return 0.5;
    }

    1.0
}

fn terrain_modifier(
    terrain: &Terrain,
    attacker: &Pokemon,
    attacker_ability: Abilities,
    defender: &Pokemon,
    defender_ability: Abilities,
    choice: &Choice,
) -> f32 {
    #[cfg(any(feature = "champions", feature = "gen9", feature = "gen8"))]
    let terrain_boost = 1.3;

    #[cfg(not(any(feature = "champions", feature = "gen9", feature = "gen8")))]
    let terrain_boost = 1.5;

    match terrain {
        Terrain::ELECTRICTERRAIN => {
            if choice.move_type == PokemonType::ELECTRIC
                && attacker.is_grounded_with(attacker_ability)
            {
                terrain_boost
            } else {
                1.0
            }
        }
        Terrain::GRASSYTERRAIN => {
            if choice.move_type == PokemonType::GRASS && attacker.is_grounded_with(attacker_ability)
            {
                terrain_boost
            } else if choice.move_id == Choices::EARTHQUAKE {
                0.5
            } else {
                1.0
            }
        }
        Terrain::MISTYTERRAIN => {
            if choice.move_type == PokemonType::DRAGON
                && defender.is_grounded_with(defender_ability)
            {
                0.5
            } else {
                1.0
            }
        }
        Terrain::PSYCHICTERRAIN => {
            if choice.move_type == PokemonType::PSYCHIC
                && attacker.is_grounded_with(attacker_ability)
            {
                terrain_boost
            } else {
                1.0
            }
        }
        Terrain::NONE => 1.0,
    }
}

pub(crate) fn is_semi_invulnerable(vs: &crate::state::VolatileStatusBitset) -> bool {
    vs.contains(&PokemonVolatileStatus::PHANTOMFORCE)
        || vs.contains(&PokemonVolatileStatus::SHADOWFORCE)
        || vs.contains(&PokemonVolatileStatus::BOUNCE)
        || vs.contains(&PokemonVolatileStatus::DIG)
        || vs.contains(&PokemonVolatileStatus::DIVE)
        || vs.contains(&PokemonVolatileStatus::FLY)
}

fn volatile_status_modifier(choice: &Choice, attacking_side: &Side, defending_side: &Side) -> f32 {
    let mut modifier = 1.0;
    let atk = &attacking_side.volatile_statuses;
    if atk.contains(&PokemonVolatileStatus::FLASHFIRE) && choice.move_type == PokemonType::FIRE {
        modifier *= 1.5;
    }
    if atk.contains(&PokemonVolatileStatus::SLOWSTART) && choice.category == MoveCategory::Physical
    {
        modifier *= 0.5;
    }
    if atk.contains(&PokemonVolatileStatus::CHARGE) && choice.move_type == PokemonType::ELECTRIC {
        modifier *= 2.0;
    }
    if (atk.contains(&PokemonVolatileStatus::PROTOSYNTHESISATK)
        || atk.contains(&PokemonVolatileStatus::QUARKDRIVEATK))
        && choice.category == MoveCategory::Physical
    {
        modifier *= 1.3;
    }
    if (atk.contains(&PokemonVolatileStatus::PROTOSYNTHESISSPA)
        || atk.contains(&PokemonVolatileStatus::QUARKDRIVESPA))
        && choice.category == MoveCategory::Special
    {
        modifier *= 1.3;
    }

    let def = &defending_side.volatile_statuses;
    if def.contains(&PokemonVolatileStatus::MAGNETRISE)
        && choice.move_type == PokemonType::GROUND
        && choice.move_id != Choices::THOUSANDARROWS
    {
        return 0.0;
    }
    if def.contains(&PokemonVolatileStatus::TARSHOT) && choice.move_type == PokemonType::FIRE {
        modifier *= 2.0;
    }
    if is_semi_invulnerable(def) {
        return 0.0;
    }
    if def.contains(&PokemonVolatileStatus::GLAIVERUSH) {
        modifier *= 2.0;
    }
    if (def.contains(&PokemonVolatileStatus::PROTOSYNTHESISDEF)
        || def.contains(&PokemonVolatileStatus::QUARKDRIVEDEF))
        && !choice.targets_special_defense()
    {
        modifier /= 1.3;
    }
    if (def.contains(&PokemonVolatileStatus::PROTOSYNTHESISSPD)
        || def.contains(&PokemonVolatileStatus::QUARKDRIVESPD))
        && choice.targets_special_defense()
    {
        modifier /= 1.3;
    }

    modifier
}

fn get_defending_types(
    side: &Side,
    defending_pkmn: &Pokemon,
    attacking_ability: Abilities,
    attacking_choice: &Choice,
) -> (PokemonType, PokemonType) {
    let mut defender_types =
        if defending_pkmn.terastallized && !(defending_pkmn.tera_type == PokemonType::STELLAR) {
            (defending_pkmn.tera_type, PokemonType::TYPELESS)
        } else {
            let mut types = defending_pkmn.types;
            if side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::ROOST)
            {
                if types.0 == PokemonType::FLYING {
                    types = (PokemonType::TYPELESS, types.1);
                }
                if types.1 == PokemonType::FLYING {
                    types = (types.0, PokemonType::TYPELESS);
                }
            }
            types
        };
    if (attacking_ability == Abilities::SCRAPPY || attacking_ability == Abilities::MINDSEYE)
        && (attacking_choice.move_type == PokemonType::NORMAL
            || attacking_choice.move_type == PokemonType::FIGHTING)
    {
        if defender_types.0 == PokemonType::GHOST {
            defender_types = (PokemonType::TYPELESS, defender_types.1);
        }
        if defender_types.1 == PokemonType::GHOST {
            defender_types = (defender_types.0, PokemonType::TYPELESS);
        }
    }
    defender_types
}

pub(crate) fn type_chart_immunity(
    attacking_ability: Abilities,
    defending_side: &Side,
    choice: &Choice,
) -> bool {
    let defending_types = get_defending_types(
        defending_side,
        defending_side.get_active_immutable(),
        attacking_ability,
        choice,
    );
    _type_effectiveness_modifier(&choice.move_type, &defending_types) == 0.0
}

#[cfg(feature = "doubles")]
pub(super) fn doubles_hit_type_multiplier(
    defending_side: &Side,
    choice: &Choice,
    attacking_ability: Abilities,
) -> f32 {
    let defender = defending_side.get_active_immutable();
    if !matches!(attacking_ability, Abilities::SCRAPPY | Abilities::MINDSEYE)
        || !matches!(
            choice.move_type,
            PokemonType::NORMAL | PokemonType::FIGHTING
        )
    {
        return type_effectiveness_modifier(&choice.move_type, defender);
    }
    let types = get_defending_types(defending_side, defender, attacking_ability, choice);
    _type_effectiveness_modifier(&choice.move_type, &types)
}

fn get_attacking_and_defending_stats(
    attacker: &Pokemon,
    defender: &Pokemon,
    attacking_side: &Side,
    defending_side: &Side,
    choice: &Choice,
    effective_weather: Weather,
    attacker_has_unaware: bool,
    defender_has_unaware: bool,
) -> (i16, i16, i16, i16) {
    let mut should_calc_attacker_boost = true;
    let mut should_calc_defender_boost = true;
    let defending_stat;
    let (
        attacking_final_stat,
        mut defending_final_stat,
        mut crit_attacking_stat,
        mut crit_defending_stat,
    );

    if defender_has_unaware {
        should_calc_attacker_boost = false;
    }
    if attacker_has_unaware {
        should_calc_defender_boost = false;
    }
    if choice.move_id == Choices::SACREDSWORD
        || choice.move_id == Choices::DARKESTLARIAT
        || choice.move_id == Choices::CHIPAWAY
    {
        should_calc_defender_boost = false;
    }

    match choice.category {
        MoveCategory::Physical => {
            if should_calc_attacker_boost && attacking_side.attack_boost > 0 {
                crit_attacking_stat =
                    attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
            } else {
                crit_attacking_stat = attacker.attack;
            }
            if should_calc_defender_boost && defending_side.defense_boost <= 0 {
                crit_defending_stat =
                    defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
            } else {
                crit_defending_stat = defender.defense;
            }

            if choice.move_id == Choices::FOULPLAY {
                if should_calc_attacker_boost {
                    attacking_final_stat =
                        defending_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
                } else {
                    attacking_final_stat = defender.attack;
                }
                if should_calc_attacker_boost && defending_side.attack_boost > 0 {
                    crit_attacking_stat =
                        defending_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
                } else {
                    crit_attacking_stat = defender.attack;
                }
            } else if choice.move_id == Choices::BODYPRESS {
                if should_calc_attacker_boost {
                    attacking_final_stat =
                        attacking_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
                } else {
                    attacking_final_stat = attacker.defense;
                }
                if should_calc_attacker_boost && attacking_side.defense_boost > 0 {
                    crit_attacking_stat =
                        attacking_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
                } else {
                    crit_attacking_stat = attacker.defense;
                }
            } else if should_calc_attacker_boost {
                attacking_final_stat =
                    attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
            } else {
                attacking_final_stat = attacker.attack;
            }

            defending_stat = PokemonBoostableStat::Defense;
            if should_calc_defender_boost {
                defending_final_stat =
                    defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
            } else {
                defending_final_stat = defender.defense;
            }
        }
        MoveCategory::Special => {
            if should_calc_attacker_boost && attacking_side.special_attack_boost > 0 {
                crit_attacking_stat =
                    attacking_side.calculate_boosted_stat(PokemonBoostableStat::SpecialAttack);
            } else {
                crit_attacking_stat = attacker.special_attack;
            }
            if should_calc_defender_boost && defending_side.special_defense_boost <= 0 {
                crit_defending_stat =
                    defending_side.calculate_boosted_stat(PokemonBoostableStat::SpecialDefense);
            } else {
                crit_defending_stat = defender.special_defense;
            }

            if should_calc_attacker_boost {
                attacking_final_stat =
                    attacking_side.calculate_boosted_stat(PokemonBoostableStat::SpecialAttack);
            } else {
                attacking_final_stat = attacker.special_attack;
            }

            if choice.move_id == Choices::PSYSHOCK
                || choice.move_id == Choices::SECRETSWORD
                || choice.move_id == Choices::PSYSTRIKE
            {
                if should_calc_defender_boost && defending_side.defense_boost <= 0 {
                    crit_defending_stat =
                        defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
                } else {
                    crit_defending_stat = defender.defense;
                }

                defending_stat = PokemonBoostableStat::Defense;
                if should_calc_defender_boost {
                    defending_final_stat =
                        defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
                } else {
                    defending_final_stat = defender.defense;
                }
            } else {
                defending_stat = PokemonBoostableStat::SpecialDefense;
                if should_calc_defender_boost {
                    defending_final_stat =
                        defending_side.calculate_boosted_stat(PokemonBoostableStat::SpecialDefense);
                } else {
                    defending_final_stat = defender.special_defense;
                }
            }
        }
        _ => panic!("Can only calculate damage for physical or special moves"),
    }

    #[cfg(any(
        feature = "gen4",
        feature = "gen5",
        feature = "gen6",
        feature = "gen7",
        feature = "gen8",
        feature = "gen9",
        feature = "champions"
    ))]
    if effective_weather == Weather::SNOW
        && defender.has_type(&PokemonType::ICE)
        && defending_stat == PokemonBoostableStat::Defense
    {
        defending_final_stat = (defending_final_stat as f32 * 1.5) as i16;
        crit_defending_stat = (crit_defending_stat as f32 * 1.5) as i16;
    } else if effective_weather == Weather::SAND
        && defender.has_type(&PokemonType::ROCK)
        && defending_stat == PokemonBoostableStat::SpecialDefense
    {
        defending_final_stat = (defending_final_stat as f32 * 1.5) as i16;
        crit_defending_stat = (crit_defending_stat as f32 * 1.5) as i16;
    }

    (
        attacking_final_stat,
        defending_final_stat,
        crit_attacking_stat,
        crit_defending_stat,
    )
}

fn common_pkmn_damage_calc(
    attacking_side: &Side,
    attacker: &Pokemon,
    attacker_ability: Abilities,
    attacking_stat: i16,
    crit_attacking_stat: i16,
    defending_side: &Side,
    defender: &Pokemon,
    defender_ability: Abilities,
    defending_stat: i16,
    crit_defending_stat: i16,
    weather: &Weather,
    terrain: &Terrain,
    choice: &Choice,
) -> (f32, f32) {
    let mut damage: f32;
    let mut crit_damage: f32;
    let mut common_damage = 2.0 * attacker.level as f32;
    common_damage = common_damage.floor() / 5.0;
    common_damage = common_damage.floor() + 2.0;
    common_damage = common_damage.floor() * choice.base_power;

    damage = common_damage * attacking_stat as f32 / defending_stat as f32;
    damage = damage.floor() / 50.0;
    damage = damage.floor() + 2.0;

    crit_damage = common_damage * crit_attacking_stat as f32 / crit_defending_stat as f32;
    crit_damage = crit_damage.floor() / 50.0;
    crit_damage = crit_damage.floor() + 2.0;

    let mut damage_modifier = 1.0;
    if defender.terastallized && choice.move_type == PokemonType::STELLAR {
        damage_modifier *= 2.0;
    } else {
        let defending_types =
            get_defending_types(&defending_side, defender, attacker_ability, choice);
        damage_modifier *= if *weather == Weather::DELTASTREAM {
            strong_winds_type_effectiveness_modifier(&choice.move_type, &defending_types)
        } else {
            _type_effectiveness_modifier(&choice.move_type, &defending_types)
        };
    }

    if attacker_ability != Abilities::CLOUDNINE
        && attacker_ability != Abilities::AIRLOCK
        && defender_ability != Abilities::CLOUDNINE
        && defender_ability != Abilities::AIRLOCK
    {
        damage_modifier *= weather_modifier(&choice.move_type, weather);
    }

    damage_modifier *= stab_modifier(&choice.move_type, &attacker);
    damage_modifier *= burn_modifier(&choice, &attacker, attacker_ability);
    damage_modifier *= volatile_status_modifier(&choice, attacking_side, defending_side);
    damage_modifier *= terrain_modifier(
        terrain,
        attacker,
        attacker_ability,
        defender,
        defender_ability,
        &choice,
    );

    damage = damage * damage_modifier;
    crit_damage = crit_damage * damage_modifier;

    (damage, crit_damage)
}

#[cfg(feature = "champions")]
fn aura_guard_contact(choice: &Choice, attacker_ability: Abilities) -> bool {
    attacker_ability != Abilities::LONGREACH && (choice.flags.contact || choice.pads_contact)
}

pub fn calculate_damage(
    state: &State,
    attacking_side: &SideReference,
    choice: &Choice,
    _damage_rolls: DamageRolls,
) -> Option<(i16, i16)> {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) || choice.spread_hit {
        let (rolls, crit_rolls) = calculate_damage_16_rolls(state, attacking_side, choice)?;
        return Some(match _damage_rolls {
            DamageRolls::Min => (rolls[0], crit_rolls[0]),
            DamageRolls::Max => (rolls[15], crit_rolls[15]),
            DamageRolls::Average => {
                let avg = |r: &[i16; 16]| (r.iter().map(|&v| v as i32).sum::<i32>() / 16) as i16;
                (avg(&rolls), avg(&crit_rolls))
            }
        });
    }
    let weather = state.get_weather();
    let terrain = &state.terrain.terrain_type;
    let (attacker_ability, defender_ability) = move_modifier_abilities(state, attacking_side);
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side);
    if choice.category == MoveCategory::Status || choice.category == MoveCategory::Switch {
        return None;
    } else if choice.base_power == 0.0 {
        return Some((0, 0));
    }
    let attacker = attacking_side.get_active_immutable();
    let defender = defending_side.get_active_immutable();

    let effective_weather = if attacker_ability == Abilities::MEGASOL {
        Weather::SUN
    } else {
        weather
    };

    let (attacking_stat, defending_stat, crit_attacking_stat, crit_defending_stat) =
        get_attacking_and_defending_stats(
            attacker,
            defender,
            attacking_side,
            defending_side,
            &choice,
            effective_weather,
            attacker_ability == Abilities::UNAWARE,
            defender_ability == Abilities::UNAWARE
                && !ignores_target_ability_with(attacker_ability, choice, &defender_ability),
        );

    let (mut damage, mut crit_damage) = common_pkmn_damage_calc(
        attacking_side,
        attacker,
        attacker_ability,
        attacking_stat,
        crit_attacking_stat,
        defending_side,
        defender,
        defender_ability,
        defending_stat,
        crit_defending_stat,
        &effective_weather,
        terrain,
        choice,
    );
    if attacker_ability != Abilities::INFILTRATOR {
        if defending_side.side_conditions.aurora_veil > 0 {
            damage *= 0.5
        } else if defending_side.side_conditions.reflect > 0
            && choice.category == MoveCategory::Physical
        {
            damage *= 0.5
        } else if defending_side.side_conditions.light_screen > 0
            && choice.category == MoveCategory::Special
        {
            damage *= 0.5
        }
    }

    crit_damage *= CRIT_MULTIPLIER;
    if attacker_ability == Abilities::SNIPER {
        crit_damage *= 1.5;
    }

    match _damage_rolls {
        DamageRolls::Average => {
            damage = damage.floor() * 0.925;
            crit_damage = crit_damage.floor() * 0.925;
        }
        DamageRolls::Min => {
            damage = damage.floor() * 0.85;
            crit_damage = crit_damage.floor() * 0.85;
        }
        DamageRolls::Max => {
            damage = damage.floor();
            crit_damage = crit_damage.floor();
        }
    }

    #[cfg(feature = "champions")]
    if defender_ability == Abilities::AURAGUARD
        && !ignores_target_ability_with(attacker_ability, choice, &defender_ability)
        && aura_guard_contact(choice, attacker_ability)
    {
        let halve = |damage: f32| {
            if damage > 0.0 {
                ((damage as i16) / 2).max(1) as f32
            } else {
                0.0
            }
        };
        damage = halve(damage);
        crit_damage = halve(crit_damage);
    }

    #[cfg(feature = "champions")]
    if matches!(
        attacker_ability,
        Abilities::UNSEENFIST | Abilities::PIERCINGDRILL
    ) && !choice.flags.protect
        && MOVES
            .get(&choice.move_id)
            .map_or(false, |m| m.flags.protect)
        && active_shield(defending_side).is_some()
    {
        let quarter = |damage: f32| {
            if damage > 0.0 {
                poke_round(damage as i32, 1024).max(1) as f32
            } else {
                0.0
            }
        };
        damage = quarter(damage);
        crit_damage = quarter(crit_damage);
    }

    Some((damage as i16, crit_damage as i16))
}

pub fn calculate_futuresight_damage(
    attacking_side: &Side,
    defending_side: &Side,
    attacking_side_pokemon_index: &PokemonIndex,
) -> i16 {
    future_strike_damage(
        attacking_side,
        defending_side,
        attacking_side_pokemon_index,
        false,
    )
}

#[cfg(feature = "doubles")]
pub fn calculate_future_strike_damage(
    attacking_side: &Side,
    defending_side: &Side,
    attacking_side_pokemon_index: &PokemonIndex,
    doom_desire: bool,
) -> i16 {
    future_strike_damage(
        attacking_side,
        defending_side,
        attacking_side_pokemon_index,
        doom_desire,
    )
}

fn future_strike_damage(
    attacking_side: &Side,
    defending_side: &Side,
    attacking_side_pokemon_index: &PokemonIndex,
    doom_desire: bool,
) -> i16 {
    let attacking_stat = attacking_side.pokemon[attacking_side_pokemon_index].special_attack;
    let defending_stat = defending_side.get_active_immutable().special_defense;
    let attacker = attacking_side.get_active_immutable();
    let defender = defending_side.get_active_immutable();
    #[cfg(feature = "doubles")]
    let singles = defending_side.slot_b.is_none();
    #[cfg(not(feature = "doubles"))]
    let singles = true;
    let (attacker_ability, defender_ability) = if singles {
        (
            singles_field_ability(attacking_side, defending_side),
            singles_field_ability(defending_side, attacking_side),
        )
    } else {
        (attacker.ability, defender.ability)
    };
    let (mut damage, _) = common_pkmn_damage_calc(
        attacking_side,
        attacker,
        attacker_ability,
        attacking_stat,
        attacking_stat,
        defending_side,
        defender,
        defender_ability,
        defending_stat,
        defending_stat,
        &Weather::NONE,
        &Terrain::NONE,
        MOVES
            .get(&if doom_desire {
                Choices::DOOMDESIRE
            } else {
                Choices::FUTURESIGHT
            })
            .unwrap(),
    );
    if attacker_ability != Abilities::INFILTRATOR {
        #[cfg(feature = "doubles")]
        if defending_side.slot_b.is_some() {
            if defending_side.side_conditions.light_screen > 0
                || defending_side.side_conditions.aurora_veil > 0
            {
                damage *= doubles_screen_mod(defending_side) as f32 / 4096.0;
            }
            return (damage * 0.925) as i16;
        }
        if defending_side.side_conditions.light_screen > 0 {
            damage *= 0.5
        }
    }

    (damage * 0.925) as i16
}

#[cfg(feature = "doubles")]
#[inline]
fn chain_mod(prev: i32, next: i32) -> i32 {
    (((prev as i64 * next as i64) + 2048) >> 12) as i32
}

#[cfg(any(feature = "champions", feature = "doubles"))]
#[inline]
pub(crate) fn poke_round(value: i32, modifier: i32) -> i32 {
    (((value as i64 * modifier as i64) + 2047) / 4096).clamp(0, i32::MAX as i64) as i32
}

#[cfg(feature = "doubles")]
#[inline]
fn poke_round_f32(value: f32, modifier: i32) -> i32 {
    if value == value.trunc() && value >= 0.0 && value <= i32::MAX as f32 {
        poke_round(value as i32, modifier)
    } else {
        (((value.max(0.0) as f64) * (modifier as f64) + 2047.0) / 4096.0)
            .floor()
            .clamp(0.0, i32::MAX as f64) as i32
    }
}

#[cfg(feature = "doubles")]
fn flower_gift_count(side: &Side, abilities: &[Abilities]) -> u8 {
    IntoIterator::into_iter([Some(side.get_active_immutable()), side.partner()])
        .zip(abilities)
        .filter(|(pokemon, ability)| {
            **ability == Abilities::FLOWERGIFT
                && pokemon.is_some_and(|p| {
                    cfg!(feature = "gen4")
                        || matches!(p.id, PokemonName::CHERRIM | PokemonName::CHERRIMSUNSHINE)
                })
        })
        .count() as u8
}

#[cfg(feature = "doubles")]
fn doubles_base_power(
    attacking_side: &Side,
    attacker: &Pokemon,
    defender: &Pokemon,
    choice: &Choice,
    field_weather: Weather,
    terrain: &Terrain,
    abilities: &[Abilities; 6],
    def_ab: Abilities,
) -> i32 {
    let atk_ab = abilities[0];
    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    let partner_ab = abilities[1];
    let mut bp_mod = 4096i32;

    if atk_ab == Abilities::TECHNICIAN && choice.base_power <= 60.0 {
        bp_mod = chain_mod(bp_mod, 6144);
    }
    let ate_target_type = match atk_ab {
        Abilities::AERILATE => Some(PokemonType::FLYING),
        Abilities::GALVANIZE => Some(PokemonType::ELECTRIC),
        Abilities::PIXILATE => Some(PokemonType::FAIRY),
        Abilities::REFRIGERATE => Some(PokemonType::ICE),
        Abilities::DRAGONIZE => Some(PokemonType::DRAGON),
        _ => None,
    };
    if let Some(target_type) = ate_target_type {
        let modifiable = !matches!(
            choice.move_id,
            Choices::JUDGMENT
                | Choices::MULTIATTACK
                | Choices::NATURALGIFT
                | Choices::REVELATIONDANCE
                | Choices::TECHNOBLAST
                | Choices::TERRAINPULSE
                | Choices::WEATHERBALL
        ) && !(choice.move_id == Choices::TERABLAST && attacker.terastallized);
        let was_normal = MOVES
            .get(&choice.move_id)
            .is_some_and(|m| m.move_type == PokemonType::NORMAL);
        if modifiable
            && was_normal
            && (choice.move_type == target_type || choice.move_type == PokemonType::NORMAL)
        {
            let ate_mod = if cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"))
                && matches!(
                    atk_ab,
                    Abilities::AERILATE | Abilities::PIXILATE | Abilities::REFRIGERATE
                ) {
                5325
            } else {
                4915
            };
            bp_mod = chain_mod(bp_mod, ate_mod);
        }
    }
    if atk_ab == Abilities::IRONFIST && choice.flags.punch {
        bp_mod = chain_mod(bp_mod, 4915);
    }
    if atk_ab == Abilities::RECKLESS && (choice.recoil.is_some() || choice.crash.is_some()) {
        bp_mod = chain_mod(bp_mod, 4915);
    }
    if attacker.item == Items::PUNCHINGGLOVE && choice.flags.punch {
        bp_mod = chain_mod(bp_mod, 4506);
    }
    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    if partner_ab == Abilities::BATTERY && choice.category == MoveCategory::Special {
        bp_mod = chain_mod(bp_mod, 5325);
    }
    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    if partner_ab == Abilities::POWERSPOT {
        bp_mod = chain_mod(bp_mod, 5325);
    }
    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    if choice.move_type == PokemonType::STEEL {
        if atk_ab == Abilities::STEELYSPIRIT {
            bp_mod = chain_mod(bp_mod, 6144);
        }
        if partner_ab == Abilities::STEELYSPIRIT {
            bp_mod = chain_mod(bp_mod, 6144);
        }
    }
    if atk_ab == Abilities::ANALYTIC && !choice.first_move {
        bp_mod = chain_mod(bp_mod, 5325);
    }
    if atk_ab == Abilities::SANDFORCE
        && field_weather == Weather::SAND
        && matches!(
            choice.move_type,
            PokemonType::ROCK | PokemonType::GROUND | PokemonType::STEEL
        )
    {
        bp_mod = chain_mod(bp_mod, 5325);
    }
    if atk_ab == Abilities::SHEERFORCE {
        let sf_boosted = if choice.move_id == Choices::NONE {
            super::abilities::sheer_force_eligible(choice)
        } else {
            MOVES
                .get(&choice.move_id)
                .is_some_and(super::abilities::sheer_force_eligible)
        };
        if sf_boosted {
            bp_mod = chain_mod(bp_mod, 5325);
        }
    }
    if atk_ab == Abilities::SUPREMEOVERLORD {
        const TABLE: [i32; 6] = [4096, 4506, 4915, 5325, 5734, 6144];
        let fallen = super::abilities::supreme_overlord_fallen(attacking_side);
        if fallen > 0 {
            bp_mod = chain_mod(bp_mod, TABLE[fallen]);
        }
    }
    if atk_ab == Abilities::TOUGHCLAWS && choice.flags.contact {
        bp_mod = chain_mod(bp_mod, 5325);
    }
    if let Some(aura_break) = aura_base_power_modifier(abilities[0], abilities, choice) {
        bp_mod = chain_mod(bp_mod, if aura_break { 3072 } else { 5448 });
    }
    if atk_ab == Abilities::FLAREBOOST
        && attacker.status == PokemonStatus::BURN
        && choice.category == MoveCategory::Special
    {
        bp_mod = chain_mod(bp_mod, 6144);
    }
    if atk_ab == Abilities::MEGALAUNCHER && choice.flags.pulse {
        bp_mod = chain_mod(bp_mod, 6144);
    }
    if atk_ab == Abilities::SHARPNESS && choice.flags.slicing {
        bp_mod = chain_mod(bp_mod, 6144);
    }
    if atk_ab == Abilities::STRONGJAW && choice.flags.bite {
        bp_mod = chain_mod(bp_mod, 6144);
    }
    if atk_ab == Abilities::TOXICBOOST
        && matches!(
            attacker.status,
            PokemonStatus::POISON | PokemonStatus::TOXIC
        )
        && choice.category == MoveCategory::Physical
    {
        #[cfg(feature = "champions")]
        {
            bp_mod = chain_mod(bp_mod, 8192);
        }
        #[cfg(not(feature = "champions"))]
        {
            bp_mod = chain_mod(bp_mod, 6144);
        }
    }
    if def_ab == Abilities::DRYSKIN && choice.move_type == PokemonType::FIRE {
        bp_mod = chain_mod(bp_mod, 5120);
    }
    if (attacker.item == Items::MUSCLEBAND && choice.category == MoveCategory::Physical)
        || (attacker.item == Items::WISEGLASSES && choice.category == MoveCategory::Special)
    {
        bp_mod = chain_mod(bp_mod, 4505);
    }
    if let Some((_, type_item_mod)) =
        super::items::type_boost_item_multiplier(attacker, &choice.move_type)
    {
        bp_mod = chain_mod(bp_mod, type_item_mod);
    }
    if attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::HELPINGHAND)
    {
        bp_mod = chain_mod(bp_mod, 6144);
    }
    if atk_ab == Abilities::PUNKROCK && choice.flags.sound {
        bp_mod = chain_mod(bp_mod, 5325);
    }
    #[cfg(any(feature = "champions", feature = "gen9", feature = "gen8"))]
    let terrain_boost = 5325i32;
    #[cfg(not(any(feature = "champions", feature = "gen9", feature = "gen8")))]
    let terrain_boost = 6144i32;
    match terrain {
        Terrain::ELECTRICTERRAIN
            if choice.move_type == PokemonType::ELECTRIC && attacker.is_grounded() =>
        {
            bp_mod = chain_mod(bp_mod, terrain_boost);
        }
        Terrain::GRASSYTERRAIN => {
            if choice.move_type == PokemonType::GRASS && attacker.is_grounded() {
                bp_mod = chain_mod(bp_mod, terrain_boost);
            } else if matches!(choice.move_id, Choices::EARTHQUAKE | Choices::BULLDOZE)
                && defender.is_grounded()
            {
                bp_mod = chain_mod(bp_mod, 2048);
            }
        }
        Terrain::MISTYTERRAIN
            if choice.move_type == PokemonType::DRAGON && defender.is_grounded() =>
        {
            bp_mod = chain_mod(bp_mod, 2048);
        }
        Terrain::PSYCHICTERRAIN
            if choice.move_type == PokemonType::PSYCHIC && attacker.is_grounded() =>
        {
            bp_mod = chain_mod(bp_mod, terrain_boost);
        }
        _ => {}
    }
    if attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CHARGE)
        && choice.move_type == PokemonType::ELECTRIC
    {
        bp_mod = chain_mod(bp_mod, 8192);
    }
    #[cfg(not(any(feature = "gen9", feature = "champions")))]
    if def_ab == Abilities::HEATPROOF && choice.move_type == PokemonType::FIRE {
        bp_mod = chain_mod(bp_mod, 2048);
    }

    poke_round_f32(choice.base_power, bp_mod).max(1)
}

#[cfg(feature = "doubles")]
fn doubles_stats(
    attacking_side: &Side,
    defending_side: &Side,
    attacker: &Pokemon,
    defender: &Pokemon,
    choice: &Choice,
    field_weather: Weather,
    terrain: &Terrain,
    abilities: &[Abilities; 6],
    def_ab: Abilities,
) -> (i32, i32, i32, i32) {
    let atk_ab = abilities[0];
    let partner_ab = abilities[1];

    let (atk, def, crit_atk, crit_def) = get_attacking_and_defending_stats(
        attacker,
        defender,
        attacking_side,
        defending_side,
        choice,
        field_weather,
        atk_ab == Abilities::UNAWARE,
        def_ab == Abilities::UNAWARE,
    );
    let (mut atk, mut crit_atk, mut def, mut crit_def) =
        (atk as i32, crit_atk as i32, def as i32, crit_def as i32);
    let hits_physical = !choice.targets_special_defense();

    if atk_ab == Abilities::HUSTLE && choice.category == MoveCategory::Physical {
        atk = poke_round(atk, 6144);
        crit_atk = poke_round(crit_atk, 6144);
    }

    let mut atk_mod = 4096i32;
    if def_ab == Abilities::THICKFAT
        && matches!(choice.move_type, PokemonType::FIRE | PokemonType::ICE)
    {
        atk_mod = chain_mod(atk_mod, 2048);
    }
    if def_ab == Abilities::PURIFYINGSALT && choice.move_type == PokemonType::GHOST {
        atk_mod = chain_mod(atk_mod, 2048);
    }
    #[cfg(any(feature = "gen9", feature = "champions"))]
    if def_ab == Abilities::HEATPROOF && choice.move_type == PokemonType::FIRE {
        atk_mod = chain_mod(atk_mod, 2048);
    }
    if def_ab == Abilities::WATERBUBBLE && choice.move_type == PokemonType::FIRE {
        atk_mod = chain_mod(atk_mod, 2048);
    }
    if atk_ab == Abilities::WATERBUBBLE && choice.move_type == PokemonType::WATER {
        atk_mod = chain_mod(atk_mod, 8192);
    }
    let pinch = attacker.hp <= attacker.maxhp / 3;
    if pinch
        && ((atk_ab == Abilities::BLAZE && choice.move_type == PokemonType::FIRE)
            || (atk_ab == Abilities::TORRENT && choice.move_type == PokemonType::WATER)
            || (atk_ab == Abilities::OVERGROW && choice.move_type == PokemonType::GRASS)
            || (atk_ab == Abilities::SWARM && choice.move_type == PokemonType::BUG))
    {
        atk_mod = chain_mod(atk_mod, 6144);
    }
    if atk_ab == Abilities::GUTS
        && choice.category == MoveCategory::Physical
        && attacker.status != PokemonStatus::NONE
    {
        atk_mod = chain_mod(atk_mod, 6144);
    }
    if matches!(atk_ab, Abilities::HUGEPOWER | Abilities::PUREPOWER)
        && choice.category == MoveCategory::Physical
    {
        atk_mod = chain_mod(atk_mod, 8192);
    }
    if choice.category == MoveCategory::Special
        && matches!(atk_ab, Abilities::PLUS | Abilities::MINUS)
    {
        #[cfg(feature = "gen4")]
        let plus_minus_active = (atk_ab == Abilities::PLUS && partner_ab == Abilities::MINUS)
            || (atk_ab == Abilities::MINUS && partner_ab == Abilities::PLUS);
        #[cfg(not(feature = "gen4"))]
        let plus_minus_active = matches!(partner_ab, Abilities::PLUS | Abilities::MINUS);
        if plus_minus_active {
            atk_mod = chain_mod(atk_mod, 6144);
        }
    }
    if choice.category == MoveCategory::Physical
        && (attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::PROTOSYNTHESISATK)
            || attacking_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::QUARKDRIVEATK))
    {
        atk_mod = chain_mod(atk_mod, 5325);
    }
    if choice.category == MoveCategory::Special
        && (attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPA)
            || attacking_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::QUARKDRIVESPA))
    {
        atk_mod = chain_mod(atk_mod, 5325);
    }
    if choice.category == MoveCategory::Physical
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SLOWSTART)
    {
        atk_mod = chain_mod(atk_mod, 2048);
    }
    if atk_ab == Abilities::SOLARPOWER
        && choice.category == MoveCategory::Special
        && matches!(field_weather, Weather::SUN | Weather::HARSHSUN)
    {
        atk_mod = chain_mod(atk_mod, 6144);
    }
    if (atk_ab == Abilities::STEELWORKER && choice.move_type == PokemonType::STEEL)
        || (atk_ab == Abilities::DRAGONSMAW && choice.move_type == PokemonType::DRAGON)
        || (atk_ab == Abilities::FIREMANE && choice.move_type == PokemonType::FIRE)
        || (atk_ab == Abilities::ROCKYPAYLOAD && choice.move_type == PokemonType::ROCK)
        || (atk_ab == Abilities::GORILLATACTICS && choice.category == MoveCategory::Physical)
    {
        atk_mod = chain_mod(atk_mod, 6144);
    }
    if atk_ab == Abilities::TRANSISTOR && choice.move_type == PokemonType::ELECTRIC {
        #[cfg(any(feature = "gen9", feature = "champions"))]
        {
            atk_mod = chain_mod(atk_mod, 5325);
        }
        #[cfg(not(any(feature = "gen9", feature = "champions")))]
        {
            atk_mod = chain_mod(atk_mod, 6144);
        }
    }
    if atk_ab == Abilities::DEFEATIST && attacker.hp <= attacker.maxhp / 2 {
        atk_mod = chain_mod(atk_mod, 2048);
    }
    if atk_ab == Abilities::HADRONENGINE
        && choice.category == MoveCategory::Special
        && *terrain == Terrain::ELECTRICTERRAIN
    {
        atk_mod = chain_mod(atk_mod, 5461);
    }
    if atk_ab == Abilities::ORICHALCUMPULSE
        && choice.category == MoveCategory::Physical
        && matches!(field_weather, Weather::SUN | Weather::HARSHSUN)
    {
        atk_mod = chain_mod(atk_mod, 5461);
    }
    #[cfg(not(feature = "gen4"))]
    if choice.move_type == PokemonType::FIRE
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::FLASHFIRE)
    {
        atk_mod = chain_mod(atk_mod, 6144);
    }
    if choice.category == MoveCategory::Physical
        && matches!(field_weather, Weather::SUN | Weather::HARSHSUN)
    {
        for _ in 0..flower_gift_count(attacking_side, &abilities[..2]) {
            atk_mod = chain_mod(atk_mod, 6144);
        }
    }
    if choice.category == MoveCategory::Physical
        && atk_ab != Abilities::TABLETSOFRUIN
        && abilities.contains(&Abilities::TABLETSOFRUIN)
    {
        atk_mod = chain_mod(atk_mod, 3072);
    }
    if choice.category == MoveCategory::Special
        && atk_ab != Abilities::VESSELOFRUIN
        && abilities.contains(&Abilities::VESSELOFRUIN)
    {
        atk_mod = chain_mod(atk_mod, 3072);
    }
    if (attacker.item == Items::CHOICEBAND && choice.category == MoveCategory::Physical)
        || (attacker.item == Items::CHOICESPECS && choice.category == MoveCategory::Special)
    {
        atk_mod = chain_mod(atk_mod, 6144);
    }
    #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
    if attacker.item == Items::SOULDEW
        && matches!(attacker.id, PokemonName::LATIOS | PokemonName::LATIAS)
        && choice.category == MoveCategory::Special
    {
        atk_mod = chain_mod(atk_mod, 6144);
    }
    if (attacker.item == Items::THICKCLUB
        && choice.category == MoveCategory::Physical
        && matches!(
            attacker.id,
            PokemonName::CUBONE
                | PokemonName::MAROWAK
                | PokemonName::MAROWAKALOLA
                | PokemonName::MAROWAKALOLATOTEM
        ))
        || (attacker.item == Items::LIGHTBALL && attacker.id.is_pikachu_variant())
    {
        atk_mod = chain_mod(atk_mod, 8192);
    }
    if atk_mod != 4096 {
        atk = poke_round(atk, atk_mod).max(1);
        crit_atk = poke_round(crit_atk, atk_mod).max(1);
    }

    let mut def_mod = 4096i32;
    if hits_physical && def_ab == Abilities::FURCOAT {
        def_mod = chain_mod(def_mod, 8192);
    }
    if hits_physical && def_ab == Abilities::GRASSPELT && *terrain == Terrain::GRASSYTERRAIN {
        def_mod = chain_mod(def_mod, 6144);
    }
    if hits_physical && def_ab == Abilities::MARVELSCALE && defender.status != PokemonStatus::NONE {
        def_mod = chain_mod(def_mod, 6144);
    }
    if hits_physical
        && (defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::PROTOSYNTHESISDEF)
            || defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::QUARKDRIVEDEF))
    {
        def_mod = chain_mod(def_mod, 5325);
    }
    if !hits_physical
        && (defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPD)
            || defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::QUARKDRIVESPD))
    {
        def_mod = chain_mod(def_mod, 5325);
    }
    if !hits_physical
        && matches!(field_weather, Weather::SUN | Weather::HARSHSUN)
        && !ignores_target_ability_with(atk_ab, choice, &Abilities::FLOWERGIFT)
    {
        for _ in 0..flower_gift_count(defending_side, &abilities[2..]) {
            def_mod = chain_mod(def_mod, 6144);
        }
    }
    if hits_physical
        && abilities[2] != Abilities::SWORDOFRUIN
        && abilities.contains(&Abilities::SWORDOFRUIN)
    {
        def_mod = chain_mod(def_mod, 3072);
    }
    if !hits_physical
        && abilities[2] != Abilities::BEADSOFRUIN
        && abilities.contains(&Abilities::BEADSOFRUIN)
    {
        def_mod = chain_mod(def_mod, 3072);
    }
    if (!hits_physical && defender.item == Items::ASSAULTVEST) || defender.item == Items::EVIOLITE {
        def_mod = chain_mod(def_mod, 6144);
    }
    if hits_physical && defender.item == Items::METALPOWDER && defender.id == PokemonName::DITTO {
        def_mod = chain_mod(def_mod, 6144);
    }
    #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
    if !hits_physical
        && defender.item == Items::SOULDEW
        && matches!(defender.id, PokemonName::LATIOS | PokemonName::LATIAS)
    {
        def_mod = chain_mod(def_mod, 6144);
    }
    if def_mod != 4096 {
        def = poke_round(def, def_mod).max(1);
        crit_def = poke_round(crit_def, def_mod).max(1);
    }
    #[cfg(feature = "gen4")]
    if hits_physical && matches!(choice.move_id, Choices::EXPLOSION | Choices::SELFDESTRUCT) {
        def = (def / 2).max(1);
        crit_def = (crit_def / 2).max(1);
    }

    (atk, crit_atk, def, crit_def)
}

#[cfg(feature = "doubles")]
fn doubles_type_steps(
    defending_side: &Side,
    attacking_ability: Abilities,
    defender: &Pokemon,
    choice: &Choice,
    field_weather: Weather,
) -> Option<i8> {
    let eff = if defender.terastallized && choice.move_type == PokemonType::STELLAR {
        2.0
    } else {
        let defending_types =
            get_defending_types(defending_side, defender, attacking_ability, choice);
        if field_weather == Weather::DELTASTREAM {
            strong_winds_type_effectiveness_modifier(&choice.move_type, &defending_types)
        } else {
            _type_effectiveness_modifier(&choice.move_type, &defending_types)
        }
    };
    if eff == 0.0 {
        return None;
    }
    let mut steps = if eff >= 4.0 {
        2
    } else if eff >= 2.0 {
        1
    } else if eff <= 0.25 {
        -2
    } else if eff < 1.0 {
        -1
    } else {
        0
    };
    if defending_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TARSHOT)
        && choice.move_type == PokemonType::FIRE
    {
        steps += 1;
    }
    Some(steps)
}

#[cfg(feature = "doubles")]
fn doubles_stab_mod(attacker: &Pokemon, choice: &Choice, attacking_ability: Abilities) -> i32 {
    if choice.move_type == PokemonType::TYPELESS {
        return 4096;
    }
    let base_stab = choice.move_type == attacker.types.0 || choice.move_type == attacker.types.1;
    let adaptability = attacking_ability == Abilities::ADAPTABILITY;
    if attacker.terastallized {
        if attacker.tera_type == PokemonType::STELLAR {
            if base_stab {
                8192
            } else {
                4915
            }
        } else if attacker.tera_type == choice.move_type && base_stab {
            if adaptability {
                9216
            } else {
                8192
            }
        } else if attacker.tera_type == choice.move_type {
            if adaptability {
                8192
            } else {
                6144
            }
        } else if base_stab {
            6144
        } else {
            4096
        }
    } else if base_stab {
        if adaptability {
            8192
        } else {
            6144
        }
    } else {
        4096
    }
}

#[cfg(feature = "doubles")]
#[cfg(feature = "champions")]
fn champions_bypass_protect(
    attacking_ability: Abilities,
    defending_side: &Side,
    choice: &Choice,
) -> bool {
    if !matches!(
        attacking_ability,
        Abilities::UNSEENFIST | Abilities::PIERCINGDRILL
    ) || !choice.flags.contact
    {
        return false;
    }
    let protectable = choice.flags.protect
        || MOVES
            .get(&choice.move_id)
            .map_or(false, |m| m.flags.protect);
    if !protectable {
        return false;
    }
    let vs = &defending_side.volatile_statuses;
    let protected_volatile = vs.contains(&PokemonVolatileStatus::PROTECT)
        || vs.contains(&PokemonVolatileStatus::SPIKYSHIELD)
        || vs.contains(&PokemonVolatileStatus::BANEFULBUNKER)
        || vs.contains(&PokemonVolatileStatus::KINGSSHIELD)
        || vs.contains(&PokemonVolatileStatus::OBSTRUCT)
        || vs.contains(&PokemonVolatileStatus::BURNINGBULWARK)
        || vs.contains(&PokemonVolatileStatus::SILKTRAP);
    let sc = &defending_side.side_conditions;
    let cat = move_target_category(choice.move_id);
    let protected_guard = (sc.wide_guard > 0
        && matches!(
            cat,
            MoveTargetCategory::AllAdjacent | MoveTargetCategory::AllAdjacentFoes
        ))
        || (sc.quick_guard > 0 && choice.priority > 0)
        || (sc.mat_block > 0 && choice.category != MoveCategory::Status);
    protected_volatile || protected_guard
}

#[cfg(feature = "doubles")]
fn doubles_screen_mod(defending_side: &Side) -> i32 {
    if defending_side.slot_b.is_none() {
        return 2048;
    }
    #[cfg(feature = "gen4")]
    {
        if defending_side.slot_alive(0) && defending_side.slot_alive(1) {
            2730
        } else {
            2048
        }
    }
    #[cfg(feature = "gen5")]
    {
        2703
    }
    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    {
        2732
    }
}

#[cfg(feature = "doubles")]
fn doubles_screen_active(
    attacking_ability: Abilities,
    defending_side: &Side,
    choice: &Choice,
    is_crit: bool,
) -> bool {
    if is_crit || attacking_ability == Abilities::INFILTRATOR {
        return false;
    }
    let sc = &defending_side.side_conditions;
    match choice.category {
        MoveCategory::Physical => sc.reflect > 0 || sc.aurora_veil > 0,
        MoveCategory::Special => sc.light_screen > 0 || sc.aurora_veil > 0,
        _ => false,
    }
}

#[cfg(feature = "doubles")]
fn doubles_apply_weather(damage: i32, move_type: &PokemonType, weather: Weather) -> Option<i32> {
    match weather {
        Weather::SUN => match move_type {
            PokemonType::FIRE => Some(poke_round(damage, 6144)),
            PokemonType::WATER => Some(poke_round(damage, 2048)),
            _ => Some(damage),
        },
        Weather::RAIN => match move_type {
            PokemonType::WATER => Some(poke_round(damage, 6144)),
            PokemonType::FIRE => Some(poke_round(damage, 2048)),
            _ => Some(damage),
        },
        Weather::HARSHSUN => match move_type {
            PokemonType::FIRE => Some(poke_round(damage, 6144)),
            PokemonType::WATER => None,
            _ => Some(damage),
        },
        Weather::HEAVYRAIN => match move_type {
            PokemonType::WATER => Some(poke_round(damage, 6144)),
            PokemonType::FIRE => None,
            _ => Some(damage),
        },
        _ => Some(damage),
    }
}

#[cfg(feature = "doubles")]
fn doubles_roll_damage(
    base_damage: i32,
    roll: i32,
    is_crit: bool,
    #[cfg(feature = "gen4")] flash_fire: bool,
    defending_side: &Side,
    attacker: &Pokemon,
    #[cfg(not(feature = "gen4"))] defender: &Pokemon,
    choice: &Choice,
    attacker_weather: Weather,
    type_steps: i8,
    stab_mod: i32,
    abilities: &[Abilities; 6],
    def_ab: Abilities,
) -> i16 {
    let atk_ab = abilities[0];
    let burned = attacker.status == PokemonStatus::BURN
        && choice.category == MoveCategory::Physical
        && atk_ab != Abilities::GUTS
        && (cfg!(any(feature = "gen4", feature = "gen5")) || choice.move_id != Choices::FACADE);

    #[cfg(feature = "gen4")]
    let mut d = {
        let mut d = base_damage;
        if burned && d > 0 {
            d = poke_round(d, 2048);
        }
        let mut p1_mod = 4096i32;
        if doubles_screen_active(atk_ab, defending_side, choice, is_crit) {
            p1_mod = chain_mod(p1_mod, doubles_screen_mod(defending_side));
        }
        if choice.move_type == PokemonType::FIRE && flash_fire {
            p1_mod = chain_mod(p1_mod, 6144);
        }
        if p1_mod != 4096 {
            d = poke_round(d, p1_mod);
        }
        if choice.spread_hit {
            d = poke_round(d, 3072);
        }
        d = match doubles_apply_weather(d, &choice.move_type, attacker_weather) {
            Some(v) => v,
            None => return 0,
        };
        d = d.saturating_add(2);
        if is_crit {
            d = poke_round(d, 8192);
        }
        if attacker.item == Items::LIFEORB {
            d = ((d as i64 * 13) / 10).min(i32::MAX as i64) as i32;
        }
        d = ((d as i64 * roll as i64) / 100).min(i32::MAX as i64) as i32;
        if stab_mod != 4096 {
            d = poke_round(d, stab_mod);
        }
        if type_steps > 0 {
            d = ((d as i64) << type_steps).min(i32::MAX as i64) as i32;
        } else if type_steps < 0 {
            d >>= -type_steps;
        }
        let mut final_mod = 4096i32;
        if type_steps > 0 && matches!(def_ab, Abilities::FILTER | Abilities::SOLIDROCK) {
            final_mod = chain_mod(final_mod, 3072);
        }
        if is_crit && atk_ab == Abilities::SNIPER {
            final_mod = chain_mod(final_mod, 6144);
        }
        if type_steps < 0 && atk_ab == Abilities::TINTEDLENS {
            final_mod = chain_mod(final_mod, 8192);
        }
        if type_steps > 0 && attacker.item == Items::EXPERTBELT {
            final_mod = chain_mod(final_mod, 4915);
        }
        if final_mod != 4096 {
            d = poke_round(d, final_mod);
        }
        if d == 0 {
            d = 1;
        }
        d
    };

    #[cfg(not(feature = "gen4"))]
    let mut d = {
        let mut d = base_damage.saturating_add(2);
        if choice.spread_hit {
            d = poke_round(d, 3072);
        }
        d = match doubles_apply_weather(d, &choice.move_type, attacker_weather) {
            Some(v) => v,
            None => return 0,
        };
        if is_crit {
            #[cfg(feature = "gen5")]
            {
                d = d.saturating_mul(2);
            }
            #[cfg(not(feature = "gen5"))]
            {
                d = ((d as i64 * 3) / 2).min(i32::MAX as i64) as i32;
            }
        }
        d = ((d as i64 * roll as i64) / 100).min(i32::MAX as i64) as i32;
        if stab_mod != 4096 {
            d = poke_round(d, stab_mod);
        }
        if type_steps > 0 {
            d = ((d as i64) << type_steps).min(i32::MAX as i64) as i32;
        } else if type_steps < 0 {
            d >>= -type_steps;
        }
        if burned {
            d = poke_round(d, 2048);
        }
        #[cfg(feature = "gen5")]
        if d == 0 {
            d = 1;
        }
        let mut final_mod = 4096i32;
        if doubles_screen_active(atk_ab, defending_side, choice, is_crit) {
            final_mod = chain_mod(final_mod, doubles_screen_mod(defending_side));
        }
        if abilities[3] == Abilities::FRIENDGUARD
            && !ignores_target_ability_with(atk_ab, choice, &Abilities::FRIENDGUARD)
        {
            final_mod = chain_mod(final_mod, 3072);
        }
        if is_crit && atk_ab == Abilities::SNIPER {
            final_mod = chain_mod(final_mod, 6144);
        }
        if type_steps < 0 && atk_ab == Abilities::TINTEDLENS {
            final_mod = chain_mod(final_mod, 8192);
        }
        if type_steps > 0
            && (matches!(def_ab, Abilities::FILTER | Abilities::SOLIDROCK)
                || abilities[2] == Abilities::PRISMARMOR)
        {
            final_mod = chain_mod(final_mod, 3072);
        }
        if defender.hp == defender.maxhp
            && (def_ab == Abilities::MULTISCALE || abilities[2] == Abilities::SHADOWSHIELD)
        {
            final_mod = chain_mod(final_mod, 2048);
        }
        #[cfg(feature = "champions")]
        if def_ab == Abilities::AURAGUARD && aura_guard_contact(choice, atk_ab) {
            final_mod = chain_mod(final_mod, 2048);
        }
        if def_ab == Abilities::FLUFFY {
            let mut mod_fluffy = 4096i32;
            if choice.move_type == PokemonType::FIRE {
                mod_fluffy *= 2;
            }
            if choice.flags.contact {
                mod_fluffy /= 2;
            }
            if mod_fluffy != 4096 {
                final_mod = chain_mod(final_mod, mod_fluffy);
            }
        }
        if def_ab == Abilities::ICESCALES && choice.category == MoveCategory::Special {
            final_mod = chain_mod(final_mod, 2048);
        }
        if def_ab == Abilities::PUNKROCK && choice.flags.sound {
            final_mod = chain_mod(final_mod, 2048);
        }
        if type_steps > 0 && atk_ab == Abilities::NEUROFORCE {
            final_mod = chain_mod(final_mod, 5120);
        }
        if defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::GLAIVERUSH)
        {
            final_mod = chain_mod(final_mod, 8192);
        }
        if attacker.item == Items::LIFEORB {
            final_mod = chain_mod(final_mod, 5324);
        }
        if type_steps > 0 && attacker.item == Items::EXPERTBELT {
            final_mod = chain_mod(final_mod, 4915);
        }
        if final_mod != 4096 {
            d = poke_round(d, final_mod);
        }
        #[cfg(feature = "champions")]
        if champions_bypass_protect(atk_ab, defending_side, choice) {
            d = poke_round(d, 1024);
        }
        #[cfg(not(feature = "gen5"))]
        if d == 0 {
            d = 1;
        }
        d
    };

    d = (d & 0xffff).min(i16::MAX as i32);
    d as i16
}

#[cfg(feature = "doubles")]
pub fn calculate_damage_16_rolls(
    state: &State,
    attacking_side_ref: &SideReference,
    choice: &Choice,
) -> Option<([i16; 16], [i16; 16])> {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    if choice.category == MoveCategory::Status || choice.category == MoveCategory::Switch {
        return None;
    }
    if choice.base_power == 0.0 {
        return Some(([0; 16], [0; 16]));
    }
    let def_vs = &defending_side.volatile_statuses;
    if is_semi_invulnerable(def_vs)
        || (def_vs.contains(&PokemonVolatileStatus::MAGNETRISE)
            && choice.move_type == PokemonType::GROUND
            && choice.move_id != Choices::THOUSANDARROWS)
    {
        return Some(([0; 16], [0; 16]));
    }

    let attacker = attacking_side.get_active_immutable();
    let defender = defending_side.get_active_immutable();
    let defending_side_ref = attacking_side_ref.get_other_side();
    let abilities = [
        effective_move_user_ability(state, attacking_side_ref),
        effective_partner_ability(state, attacking_side_ref),
        effective_ability_focused(state, &defending_side_ref),
        effective_partner_ability(state, &defending_side_ref),
        state.ally_view_foes[0],
        state.ally_view_foes[1],
    ];
    let def_ab = if ignores_target_ability_with(abilities[0], choice, &abilities[2]) {
        Abilities::NONE
    } else {
        abilities[2]
    };
    let field_weather = state.get_weather();
    let terrain = &state.terrain.terrain_type;
    let attacker_weather = if abilities[0] == Abilities::MEGASOL {
        Weather::SUN
    } else {
        field_weather
    };

    let Some(type_steps) = doubles_type_steps(
        defending_side,
        abilities[0],
        defender,
        choice,
        field_weather,
    ) else {
        return Some(([0; 16], [0; 16]));
    };

    let bp = doubles_base_power(
        attacking_side,
        attacker,
        defender,
        choice,
        field_weather,
        terrain,
        &abilities,
        def_ab,
    );
    let (atk, crit_atk, def, crit_def) = doubles_stats(
        attacking_side,
        defending_side,
        attacker,
        defender,
        choice,
        field_weather,
        terrain,
        &abilities,
        def_ab,
    );
    #[cfg(feature = "gen4")]
    let (atk, crit_atk, def, crit_def) = if choice.move_id == Choices::BEATUP {
        let attack = choice.beat_up_base_attack.map(i32::from);
        let species =
            super::choice_effects::beat_up_species(defending_side, defending_side.active_index);
        let defense = super::beat_up_stats::beat_up_base_stats(species)
            .filter(|_| !choice.ally_target)
            .map(|(_, def)| i32::from(def));
        (
            attack.unwrap_or(atk),
            attack.unwrap_or(crit_atk),
            defense.unwrap_or(def),
            defense.unwrap_or(crit_def),
        )
    } else {
        (atk, crit_atk, def, crit_def)
    };
    let level_factor = (2 * attacker.level.max(0) as i64) / 5 + 2;
    let calc_base = |a: i32, d: i32| -> i32 {
        (((level_factor * bp as i64 * a.max(0) as i64) / d.max(1) as i64) / 50)
            .clamp(0, i32::MAX as i64) as i32
    };
    let base_damage = calc_base(atk, def);
    let crit_base_damage = calc_base(crit_atk, crit_def);
    let stab_mod = doubles_stab_mod(attacker, choice, abilities[0]);
    #[cfg(feature = "gen4")]
    let flash_fire = attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::FLASHFIRE);

    let mut rolls = [0i16; 16];
    let mut crit_rolls = [0i16; 16];
    for i in 0..16usize {
        let roll = 85 + i as i32;
        rolls[i] = doubles_roll_damage(
            base_damage,
            roll,
            false,
            #[cfg(feature = "gen4")]
            flash_fire,
            defending_side,
            attacker,
            #[cfg(not(feature = "gen4"))]
            defender,
            choice,
            attacker_weather,
            type_steps,
            stab_mod,
            &abilities,
            def_ab,
        );
        crit_rolls[i] = doubles_roll_damage(
            crit_base_damage,
            roll,
            true,
            #[cfg(feature = "gen4")]
            flash_fire,
            defending_side,
            attacker,
            #[cfg(not(feature = "gen4"))]
            defender,
            choice,
            attacker_weather,
            type_steps,
            stab_mod,
            &abilities,
            def_ab,
        );
    }
    Some((rolls, crit_rolls))
}

#[cfg(test)]
mod tests {
    #[cfg(all(feature = "champions", not(feature = "doubles")))]
    use super::super::items::Items;
    use super::super::state::{PokemonVolatileStatus, Weather};
    use super::*;
    #[cfg(feature = "champions")]
    use crate::pokemon::PokemonName;
    use crate::state::{PokemonStatus, PokemonType, SideReference, State, VolatileStatusBitset};

    #[cfg(feature = "champions")]
    #[test]
    fn aura_guard_singles_contact_and_breaking() {
        let mut state = State::default();
        state.side_two.get_active().ability = Abilities::AURAGUARD;
        let mut choice = MOVES[&Choices::TACKLE].clone();
        choice.move_type = PokemonType::TYPELESS;
        let damage = |s: &State, c: &Choice| {
            calculate_damage(s, &SideReference::SideOne, c, DamageRolls::Max).unwrap()
        };
        let guarded = damage(&state, &choice);
        for index in 0..3 {
            let roll = || match index {
                0 => DamageRolls::Min,
                1 => DamageRolls::Average,
                _ => DamageRolls::Max,
            };
            let guarded_roll =
                calculate_damage(&state, &SideReference::SideOne, &choice, roll()).unwrap();
            state.side_two.get_active().ability = Abilities::NONE;
            let normal_roll =
                calculate_damage(&state, &SideReference::SideOne, &choice, roll()).unwrap();
            assert_eq!(
                guarded_roll,
                ((normal_roll.0 / 2).max(1), (normal_roll.1 / 2).max(1))
            );
            state.side_two.get_active().ability = Abilities::AURAGUARD;
        }
        state.side_two.get_active().ability = Abilities::NONE;
        let normal = damage(&state, &choice);
        assert!(normal.0 >= guarded.0 * 2 && normal.0 <= guarded.0 * 2 + 1);
        assert!(normal.1 >= guarded.1 * 2 && normal.1 <= guarded.1 * 2 + 1);
        state.side_two.get_active().ability = Abilities::AURAGUARD;
        state.side_one.get_active().ability = Abilities::MOLDBREAKER;
        assert_eq!(damage(&state, &choice), normal);
        state.side_one.get_active().ability = Abilities::LONGREACH;
        assert_eq!(damage(&state, &choice), normal);
        state.side_one.get_active().ability = Abilities::NONE;
        choice.flags.contact = false;
        assert_eq!(damage(&state, &choice), normal);
        choice.pads_contact = true;
        assert_eq!(damage(&state, &choice), guarded);
    }

    #[cfg(all(feature = "champions", feature = "doubles"))]
    #[test]
    fn aura_guard_doubles_rolls_and_suppression() {
        use crate::state::ActiveSlot;
        let mut state = State::default();
        state.side_two.slot_b = Some(ActiveSlot::default());
        state.side_two.get_active().ability = Abilities::AURAGUARD;
        let mut choice = MOVES[&Choices::TACKLE].clone();
        choice.move_type = PokemonType::TYPELESS;
        let rolls = |s: &State, c: &Choice| {
            calculate_damage_16_rolls(s, &SideReference::SideOne, c).unwrap()
        };
        let guarded = rolls(&state, &choice);
        state.side_two.get_active().ability = Abilities::NONE;
        let normal = rolls(&state, &choice);
        for (a, b) in guarded
            .0
            .iter()
            .chain(guarded.1.iter())
            .zip(normal.0.iter().chain(normal.1.iter()))
        {
            assert_eq!(*a, *b / 2);
        }
        state.side_two.get_active().ability = Abilities::AURAGUARD;
        state.side_one.get_active().ability = Abilities::MOLDBREAKER;
        assert_eq!(rolls(&state, &choice), normal);
        state.side_one.get_active().ability = Abilities::NONE;
        state.side_two.slot_b.as_mut().unwrap().active_index = PokemonIndex::P1;
        state.side_two.pokemon.pkmn[1].ability = Abilities::NEUTRALIZINGGAS;
        assert_eq!(rolls(&state, &choice), normal);
        state.side_two.get_active().item = Items::ABILITYSHIELD;
        assert_eq!(rolls(&state, &choice), guarded);
    }

    #[cfg(feature = "champions")]
    #[test]
    fn aura_guard_pads_and_glove_contact() {
        use super::super::items::item_before_move_user;
        use crate::instruction::StateInstructions;
        let mut state = State::default();
        let mut pads = MOVES[&Choices::TACKLE].clone();
        state.side_one.get_active().item = Items::PROTECTIVEPADS;
        item_before_move_user(
            &mut state,
            &mut pads,
            &SideReference::SideOne,
            &mut StateInstructions::default(),
        );
        assert!(!pads.flags.contact && pads.pads_contact);
        assert!(aura_guard_contact(&pads, Abilities::NONE));
        assert!(!aura_guard_contact(&pads, Abilities::LONGREACH));
        let mut punch = MOVES[&Choices::DRAINPUNCH].clone();
        state.side_one.get_active().item = Items::PUNCHINGGLOVE;
        super::super::items::item_modify_attack_being_used(
            &state,
            &mut punch,
            &SideReference::SideOne,
        );
        assert!(!aura_guard_contact(&punch, Abilities::NONE));
    }

    #[cfg(feature = "champions")]
    #[test]
    fn aura_guard_mega_evolution_reverses() {
        let mut state = State::default();
        let p = state.side_one.get_active();
        p.id = PokemonName::LUCARIO;
        p.item = Items::LUCARIONITEZ;
        let original = state.clone();
        let mut ins = crate::instruction::StateInstructions::default();
        crate::engine::generate_instructions::mega_evolve(
            &mut state,
            SideReference::SideOne,
            &mut ins,
        );
        assert_eq!(
            state.side_one.get_active_immutable().ability,
            Abilities::AURAGUARD
        );
        assert_eq!(
            state.side_one.get_active_immutable().base_ability,
            Abilities::AURAGUARD
        );
        state.reverse_instructions(&ins.instruction_list);
        assert_eq!(state.serialize(), original.serialize());
        state.apply_instructions(&ins.instruction_list);
        assert_eq!(
            state.side_one.get_active_immutable().id,
            PokemonName::LUCARIOMEGAZ
        );
    }

    #[test]
    fn test_basic_damaging_move() {
        let state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        choice.move_id = Choices::TACKLE;
        choice.move_type = PokemonType::TYPELESS;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Physical;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(32, dmg.unwrap().0);
    }

    #[test]
    fn test_basic_non_damaging_move() {
        let state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        choice.move_id = Choices::PROTECT;
        choice.category = MoveCategory::Status;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(None, dmg);
    }

    #[test]
    fn test_move_with_zero_base_power() {
        let state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        choice.move_id = Choices::TACKLE;
        choice.move_type = PokemonType::TYPELESS;
        choice.base_power = 0.0;
        choice.category = MoveCategory::Physical;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(0, dmg.unwrap().0);
    }

    #[test]
    fn test_boosted_damaging_move() {
        let mut state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        state.side_one.attack_boost = 1;
        choice.move_id = Choices::TACKLE;
        choice.move_type = PokemonType::TYPELESS;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Physical;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(48, dmg.unwrap().0);
    }

    #[test]
    fn test_unaware_does_not_get_damaged_by_boosted_stats() {
        let mut state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        state.side_one.attack_boost = 1;
        state.side_two.get_active().ability = Abilities::UNAWARE;
        choice.move_id = Choices::TACKLE;
        choice.move_type = PokemonType::TYPELESS;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Physical;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(32, dmg.unwrap().0);
    }

    #[test]
    fn test_unaware_does_get_damaged_by_boosted_stats_if_attacker_has_moldbreaker() {
        let mut state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        state.side_one.attack_boost = 1;
        state.side_two.get_active().ability = Abilities::UNAWARE;
        state.side_one.get_active().ability = Abilities::MOLDBREAKER;
        choice.move_id = Choices::TACKLE;
        choice.move_type = PokemonType::TYPELESS;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Physical;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(48, dmg.unwrap().0);
    }

    fn boosted_tackle_into_unaware(attacker_ability: Abilities, move_id: Choices) -> i16 {
        let mut state = State::default();
        state.side_one.attack_boost = 1;
        state.side_one.get_active().ability = attacker_ability;
        state.side_two.get_active().ability = Abilities::UNAWARE;
        let choice = Choice {
            move_id,
            move_type: PokemonType::TYPELESS,
            base_power: 40.0,
            category: MoveCategory::Physical,
            ..Default::default()
        };
        calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .0
    }

    #[test]
    fn test_unaware_is_ignored_by_teravolt_turboblaze_and_sunsteelstrike() {
        assert_eq!(
            32,
            boosted_tackle_into_unaware(Abilities::NONE, Choices::TACKLE)
        );
        assert_eq!(
            48,
            boosted_tackle_into_unaware(Abilities::TERAVOLT, Choices::TACKLE)
        );
        assert_eq!(
            48,
            boosted_tackle_into_unaware(Abilities::TURBOBLAZE, Choices::TACKLE)
        );
        assert_eq!(
            48,
            boosted_tackle_into_unaware(Abilities::NONE, Choices::SUNSTEELSTRIKE)
        );
    }

    #[test]
    fn test_attackers_unaware_is_not_ignored_by_defenders_moldbreaker() {
        let mut state = State::default();
        let choice = Choice {
            move_id: Choices::TACKLE,
            move_type: PokemonType::TYPELESS,
            base_power: 40.0,
            category: MoveCategory::Physical,
            ..Default::default()
        };
        state.side_one.get_active().ability = Abilities::UNAWARE;
        state.side_two.get_active().ability = Abilities::MOLDBREAKER;
        state.side_two.defense_boost = 2;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(32, dmg.unwrap().0);
    }

    fn physical_damage_with_status(move_id: Choices, status: PokemonStatus) -> i16 {
        let mut state = State::default();
        state.side_one.get_active().status = status;
        let choice = Choice {
            move_id,
            move_type: PokemonType::TYPELESS,
            base_power: 70.0,
            category: MoveCategory::Physical,
            ..Default::default()
        };
        calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .0
    }

    #[test]
    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    fn test_burn_does_not_weaken_facade() {
        assert_eq!(
            physical_damage_with_status(Choices::FACADE, PokemonStatus::NONE),
            physical_damage_with_status(Choices::FACADE, PokemonStatus::BURN),
        );
        assert!(
            physical_damage_with_status(Choices::TACKLE, PokemonStatus::BURN)
                < physical_damage_with_status(Choices::TACKLE, PokemonStatus::NONE)
        );
    }

    #[test]
    #[cfg(any(feature = "gen4", feature = "gen5"))]
    fn test_burn_weakens_facade_before_gen6() {
        assert!(
            physical_damage_with_status(Choices::FACADE, PokemonStatus::BURN)
                < physical_damage_with_status(Choices::FACADE, PokemonStatus::NONE)
        );
    }

    fn crit_damage(state: &State, category: MoveCategory) -> i16 {
        let choice = Choice {
            move_id: Choices::TACKLE,
            move_type: PokemonType::TYPELESS,
            base_power: 40.0,
            category,
            ..Default::default()
        };
        calculate_damage(
            state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .1
    }

    #[test]
    fn test_sniper_boosts_crit_damage() {
        let mut state = State::default();
        let normal_crit = crit_damage(&state, MoveCategory::Physical) as f32;
        state.side_one.get_active().ability = Abilities::SNIPER;
        let sniper_crit = crit_damage(&state, MoveCategory::Physical) as f32;

        assert!((sniper_crit - normal_crit * 1.5).abs() <= 1.0);
    }

    #[test]
    fn test_unaware_ignores_attackers_boosts_on_a_crit() {
        let mut state = State::default();
        state.side_two.get_active().ability = Abilities::UNAWARE;
        let unboosted_physical = crit_damage(&state, MoveCategory::Physical);
        let unboosted_special = crit_damage(&state, MoveCategory::Special);

        state.side_one.attack_boost = 2;
        state.side_one.special_attack_boost = 2;

        assert_eq!(
            unboosted_physical,
            crit_damage(&state, MoveCategory::Physical)
        );
        assert_eq!(
            unboosted_special,
            crit_damage(&state, MoveCategory::Special)
        );
    }

    #[test]
    fn test_attacker_with_unaware_ignores_defenders_drops_on_a_crit() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::UNAWARE;
        let unboosted_physical = crit_damage(&state, MoveCategory::Physical);
        let unboosted_special = crit_damage(&state, MoveCategory::Special);

        state.side_two.defense_boost = -2;
        state.side_two.special_defense_boost = -2;

        assert_eq!(
            unboosted_physical,
            crit_damage(&state, MoveCategory::Physical)
        );
        assert_eq!(
            unboosted_special,
            crit_damage(&state, MoveCategory::Special)
        );
    }

    fn physical_crit_damage(state: &State, move_id: Choices) -> i16 {
        let choice = Choice {
            move_id,
            move_type: PokemonType::TYPELESS,
            base_power: 80.0,
            category: MoveCategory::Physical,
            ..Default::default()
        };
        calculate_damage(
            state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .1
    }

    #[test]
    fn test_bodypress_crit_keeps_positive_defense_boosts() {
        let mut state = State::default();
        let unboosted = physical_crit_damage(&state, Choices::BODYPRESS);

        state.side_one.defense_boost = 2;
        assert!(physical_crit_damage(&state, Choices::BODYPRESS) > unboosted);

        state.side_one.defense_boost = -2;
        assert_eq!(unboosted, physical_crit_damage(&state, Choices::BODYPRESS));
    }

    #[test]
    fn test_foulplay_crit_keeps_targets_positive_attack_boosts() {
        let mut state = State::default();
        let unboosted = physical_crit_damage(&state, Choices::FOULPLAY);

        state.side_two.attack_boost = 2;
        assert!(physical_crit_damage(&state, Choices::FOULPLAY) > unboosted);

        state.side_two.attack_boost = -2;
        assert_eq!(unboosted, physical_crit_damage(&state, Choices::FOULPLAY));
    }

    #[test]
    fn test_moldbreaker_crit_uses_boosts_against_unaware() {
        let mut state = State::default();
        state.side_two.get_active().ability = Abilities::UNAWARE;
        state.side_one.get_active().ability = Abilities::MOLDBREAKER;
        let unboosted = crit_damage(&state, MoveCategory::Special);

        state.side_one.special_attack_boost = 2;

        assert!(crit_damage(&state, MoveCategory::Special) > unboosted);
    }

    #[test]
    fn test_basic_super_effective_move() {
        let mut state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };

        state.side_two.get_active().types = (PokemonType::FIRE, PokemonType::TYPELESS);
        choice.move_id = Choices::WATERGUN;
        choice.move_type = PokemonType::WATER;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Special;
        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(64, dmg.unwrap().0);
    }

    #[test]
    fn test_basic_not_very_effective_move() {
        let mut state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };

        state.side_two.get_active().types = (PokemonType::WATER, PokemonType::TYPELESS);
        choice.move_id = Choices::WATERGUN;
        choice.move_type = PokemonType::WATER;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Special;
        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(15, dmg.unwrap().0);
    }

    macro_rules! weather_tests {
        ($($name:ident: $value:expr,)*) => {
            $(
                #[test]
                fn $name() {
                    let (weather_type, move_type, expected_damage_amount) = $value;
                    let mut state = State::default();
                    let mut choice = Choice {
                        ..Default::default()
                    };
                    state.weather.weather_type = weather_type;

                    choice.move_type = move_type;
                    choice.base_power = 40.0;
                    choice.category = MoveCategory::Special;
                    let dmg = calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Average);

                    assert_eq!(expected_damage_amount, dmg.unwrap().0);
                }
             )*
        }
    }
    weather_tests! {
        test_rain_boosting_water: (Weather::RAIN, PokemonType::WATER, 48),
        test_rain_not_boosting_normal: (Weather::RAIN, PokemonType::NORMAL, 48),
        test_sun_boosting_fire: (Weather::SUN, PokemonType::FIRE, 48),
        test_sun_reducing_water: (Weather::SUN, PokemonType::WATER, 15),
        test_sun_not_boosting_normal: (Weather::SUN, PokemonType::NORMAL, 48),
        test_heavy_rain_makes_fire_do_zero: (Weather::HEAVYRAIN, PokemonType::FIRE, 0),
        test_heavy_rain_boost_water: (Weather::HEAVYRAIN, PokemonType::WATER, 48),
        test_harsh_sun_makes_water_do_zero: (Weather::HARSHSUN, PokemonType::WATER, 0),
        test_harsh_sun_boosting_fire: (Weather::HARSHSUN, PokemonType::FIRE, 48),
    }

    fn strong_winds_damage(
        weather: Weather,
        defender_types: (PokemonType, PokemonType),
        move_type: PokemonType,
    ) -> i16 {
        let mut state = State::default();
        state.weather.weather_type = weather;
        state.side_two.get_active().types = defender_types;
        let choice = Choice {
            move_type,
            base_power: 40.0,
            category: MoveCategory::Special,
            ..Default::default()
        };
        calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .0
    }

    #[test]
    fn test_strong_winds_make_super_effective_moves_neutral_against_flying() {
        let flying = (PokemonType::FLYING, PokemonType::TYPELESS);
        let neutral = (PokemonType::NORMAL, PokemonType::TYPELESS);
        for move_type in [PokemonType::ICE, PokemonType::ELECTRIC, PokemonType::ROCK] {
            assert_eq!(
                strong_winds_damage(Weather::NONE, neutral, move_type),
                strong_winds_damage(Weather::DELTASTREAM, flying, move_type),
            );
            assert!(
                strong_winds_damage(Weather::NONE, flying, move_type)
                    > strong_winds_damage(Weather::DELTASTREAM, flying, move_type)
            );
        }
    }

    #[test]
    fn test_strong_winds_keep_the_weakness_of_the_other_type() {
        assert_eq!(
            strong_winds_damage(
                Weather::NONE,
                (PokemonType::DRAGON, PokemonType::TYPELESS),
                PokemonType::ICE
            ),
            strong_winds_damage(
                Weather::DELTASTREAM,
                (PokemonType::FLYING, PokemonType::DRAGON),
                PokemonType::ICE
            ),
        );
    }

    #[test]
    fn test_strong_winds_do_not_change_flying_resistances_or_immunities() {
        let flying = (PokemonType::FLYING, PokemonType::TYPELESS);
        for move_type in [PokemonType::GRASS, PokemonType::GROUND] {
            assert_eq!(
                strong_winds_damage(Weather::NONE, flying, move_type),
                strong_winds_damage(Weather::DELTASTREAM, flying, move_type),
            );
        }
        assert_eq!(
            0,
            strong_winds_damage(Weather::DELTASTREAM, flying, PokemonType::GROUND)
        );
    }

    #[test]
    fn test_strong_winds_do_not_affect_other_types() {
        let dragon = (PokemonType::DRAGON, PokemonType::TYPELESS);
        assert_eq!(
            strong_winds_damage(Weather::NONE, dragon, PokemonType::ICE),
            strong_winds_damage(Weather::DELTASTREAM, dragon, PokemonType::ICE),
        );
    }

    #[test]
    fn test_strong_winds_are_suppressed_by_air_lock() {
        let mut state = State::default();
        state.weather.weather_type = Weather::DELTASTREAM;
        state.side_two.get_active().types = (PokemonType::FLYING, PokemonType::TYPELESS);
        state.side_two.get_active().ability = Abilities::AIRLOCK;
        let choice = Choice {
            move_type: PokemonType::ICE,
            base_power: 40.0,
            category: MoveCategory::Special,
            ..Default::default()
        };
        let damage = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .0;

        assert_eq!(
            strong_winds_damage(
                Weather::NONE,
                (PokemonType::FLYING, PokemonType::TYPELESS),
                PokemonType::ICE
            ),
            damage
        );
    }

    macro_rules! stab_tests {
        ($($name:ident: $value:expr,)*) => {
            $(
                #[test]
                fn $name() {
                    let (attacker_types, attacking_move_type, expected_damage_amount) = $value;
                    let mut state = State::default();
                    let mut choice = Choice {
                        ..Default::default()
                    };
                    state.side_one.get_active().types = attacker_types;

                    choice.move_type = attacking_move_type;
                    choice.base_power = 40.0;
                    choice.category = MoveCategory::Special;
                    let dmg = calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Average);

                    assert_eq!(expected_damage_amount, dmg.unwrap().0);
                }
             )*
        }
    }
    stab_tests! {
        test_basic_stab: ((PokemonType::WATER, PokemonType::FIRE), PokemonType::WATER, 48),
        test_basic_without_stab: ((PokemonType::WATER, PokemonType::FIRE), PokemonType::NORMAL, 32),
    }

    macro_rules! burn_tests {
        ($($name:ident: $value:expr,)*) => {
            $(
                #[test]
                fn $name() {
                    let (attacking_move_category, expected_damage_amount) = $value;
                    let mut state = State::default();
                    let mut choice = Choice {
                        ..Default::default()
                    };
                    state.side_one.get_active().status = PokemonStatus::BURN;

                    choice.category = attacking_move_category;
                    choice.move_type = PokemonType::TYPELESS;
                    choice.base_power = 40.0;
                    let dmg = calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Average);

                    assert_eq!(expected_damage_amount, dmg.unwrap().0);
                }
             )*
        }
    }
    burn_tests! {
        test_physical_move_when_burned_reduces: (MoveCategory::Physical, 15),
        test_special_move_when_burned_does_not_reduce: (MoveCategory::Special, 32),
    }

    macro_rules! screens_tests {
        ($($name:ident: $value:expr,)*) => {
            $(
                #[test]
                fn $name() {
                    let (reflect_count, lightscreen_count, auroraveil_count, move_category, expected_damage_amount) = $value;
                    let mut state = State::default();
                    let mut choice = Choice {
                        ..Default::default()
                    };
                    state.side_two.side_conditions.reflect = reflect_count;
                    state.side_two.side_conditions.light_screen = lightscreen_count;
                    state.side_two.side_conditions.aurora_veil = auroraveil_count;

                    choice.category = move_category;
                    choice.base_power = 40.0;
                    choice.move_type = PokemonType::TYPELESS;
                    let dmg = calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Average);

                    assert_eq!(expected_damage_amount, dmg.unwrap().0);
                }
             )*
        }
    }
    screens_tests! {
        test_reflect_reduces_physical_damage_by_half: (1, 0, 0, MoveCategory::Physical, 15),
        test_lightscreen_reduces_special_damage_by_half: (0, 1, 0, MoveCategory::Special, 15),
        test_auroraveil_reduces_physical_damage_by_half: (0, 0, 1, MoveCategory::Physical, 15),
        test_auroraveil_reduces_special_damage_by_half: (0, 0, 1, MoveCategory::Special, 15),
        test_reflect_does_not_reduce_special_damage: (1, 0, 0, MoveCategory::Special, 32),
        test_light_screen_does_not_reduce_physical_damage: (0, 1, 0, MoveCategory::Physical, 32),
        test_auroraveil_does_not_stack_with_reflect: (1, 1, 1, MoveCategory::Physical, 15),
        test_auroraveil_does_not_stack_with_lightscreen: (1, 1, 1, MoveCategory::Special, 15),
    }

    macro_rules! volatile_status_tests{
        ($($name:ident: $value:expr,)*) => {
            $(
                #[test]
                fn $name() {
                    let (attacking_volatile_status, defending_volatile_status, move_type, move_name, expected_damage_amount) = $value;
                    let mut state = State::default();
                    let mut choice = Choice {
                        ..Default::default()
                    };
                    let mut s1_vs = VolatileStatusBitset::default();
                    for vs in attacking_volatile_status {
                        s1_vs.insert(vs);
                    }
                    let mut s2_vs = VolatileStatusBitset::default();
                    for vs in defending_volatile_status {
                        s2_vs.insert(vs);
                    }
                    state.side_one.volatile_statuses = s1_vs;
                    state.side_two.volatile_statuses = s2_vs;

                    choice.move_id = move_name;
                    choice.category = MoveCategory::Physical;
                    choice.move_type = move_type;
                    choice.base_power = 40.0;
                    let dmg = calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Average);

                    assert_eq!(expected_damage_amount, dmg.unwrap().0);
                }
             )*
        }
    }
    volatile_status_tests! {
        test_flashfire_boosts_fire_move: (
            vec![PokemonVolatileStatus::FLASHFIRE],
            vec![],
            PokemonType::FIRE,
            Choices::NONE,
            48
        ),
        test_flashfire_does_not_boost_normal_move: (
            vec![PokemonVolatileStatus::FLASHFIRE],
            vec![],
            PokemonType::TYPELESS,
            Choices::NONE,
            32
        ),
        test_magnetrise_makes_pkmn_immune_to_ground_move: (
            vec![],
            vec![PokemonVolatileStatus::MAGNETRISE],
            PokemonType::GROUND,
            Choices::NONE,
            0
        ),
        test_thousandarrows_can_hit_magnetrise_pokemon: (
            vec![],
            vec![PokemonVolatileStatus::MAGNETRISE],
            PokemonType::GROUND,
            Choices::THOUSANDARROWS,
            32
        ),
        test_tarshot_boosts_fire_move: (
            vec![],
            vec![PokemonVolatileStatus::TARSHOT],
            PokemonType::FIRE,
            Choices::NONE,
            64
        ),
        test_slowstart_halves_move: (
            vec![PokemonVolatileStatus::SLOWSTART],
            vec![],
            PokemonType::NORMAL,
            Choices::NONE,
            24
        ),
        test_tarshot_and_flashfire_together: (
            vec![PokemonVolatileStatus::FLASHFIRE],
            vec![PokemonVolatileStatus::TARSHOT],
            PokemonType::FIRE,
            Choices::NONE,
            97
        ),
        test_glaiverush_doubles_damage_against: (
            vec![],
            vec![PokemonVolatileStatus::GLAIVERUSH],
            PokemonType::NORMAL,
            Choices::NONE,
            97
        ),
        test_phantomforce_on_defender_causes_0_damage: (
            vec![],
            vec![PokemonVolatileStatus::PHANTOMFORCE],
            PokemonType::NORMAL,
            Choices::NONE,
            0
        ),
    }
}
