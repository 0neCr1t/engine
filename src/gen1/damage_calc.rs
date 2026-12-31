use super::state::PokemonVolatileStatus;
use crate::choices::{Choice, Choices, MoveCategory};
use crate::state::{
    Pokemon, PokemonBoostableStat, PokemonStatus, PokemonType, Side, SideReference, State,
};

#[rustfmt::skip]
const TYPE_MATCHUP_DAMAGE_MULTIPICATION: [[f32; 19]; 19] = [
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0, 1.0, 1.0, 0.5, 1.0, 1.0],
 [1.0, 0.5, 0.5, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 2.0, 1.0, 1.0],
 [1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0],
 [1.0, 1.0, 2.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0],
 [1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 1.0, 0.5, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 0.5, 1.0, 1.0],
 [1.0, 1.0, 0.5, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0],
 [2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 0.5, 0.5, 0.5, 2.0, 0.0, 1.0, 2.0, 2.0, 0.5, 1.0],
 [1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 2.0, 0.5, 0.5, 1.0, 1.0, 0.0, 2.0, 1.0],
 [1.0, 2.0, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.0, 1.0, 0.5, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0],
 [1.0, 1.0, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 0.0, 0.5, 1.0, 1.0],
 [1.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.5, 2.0, 1.0, 0.5, 2.0, 1.0, 1.0, 0.5, 1.0, 2.0, 0.5, 0.5, 1.0],
 [1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0],
 [0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.5, 1.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.5, 0.5, 1.0],
 [1.0, 0.5, 0.5, 0.5, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 0.5, 2.0, 1.0],
 [1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 0.5, 1.0, 1.0],
 [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]
];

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
        PokemonType::STELLAR => panic!("Stellar is not a valid type for type calculations"),
    }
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

fn stab_modifier(attacking_move_type: &PokemonType, active_pkmn: &Pokemon) -> f32 {
    if attacking_move_type == &PokemonType::TYPELESS {
        return 1.0;
    }
    let active_types = active_pkmn.types;
    if attacking_move_type == &active_types.0 || attacking_move_type == &active_types.1 {
        1.5
    } else {
        1.0
    }
}

fn burn_modifier(
    attacking_move_category: &MoveCategory,
    attacking_pokemon_status: &PokemonStatus,
) -> f32 {
    if attacking_pokemon_status == &PokemonStatus::BURN
        && attacking_move_category == &MoveCategory::Physical
    {
        return 0.5;
    }

    1.0
}

fn volatile_status_modifier(defending_side: &Side, choice: &Choice) -> f32 {
    if defending_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::REFLECT)
        && choice.category == MoveCategory::Physical
    {
        0.5
    } else if defending_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::LIGHTSCREEN)
        && choice.category == MoveCategory::Special
    {
        0.5
    } else {
        1.0
    }
}

fn common_pkmn_damage_calc(
    attacker: &Pokemon,
    attacking_stat: i16,
    defender: &Pokemon,
    defending_stat: i16,
    choice: &Choice,
) -> f32 {
    let mut damage: f32;
    damage = 2.0 * attacker.level as f32;
    damage = damage.floor() / 5.0;
    damage = damage.floor() + 2.0;
    damage = damage.floor() * choice.base_power;
    damage = damage * attacking_stat as f32 / defending_stat as f32;
    damage = damage.floor() / 50.0;
    damage = damage.floor() + 2.0;

    let defender_types = defender.types;

    let mut damage_modifier = 1.0;
    damage_modifier *= _type_effectiveness_modifier(&choice.move_type, &defender_types);
    damage_modifier *= stab_modifier(&choice.move_type, &attacker);

    damage * damage_modifier
}

pub fn has_fixed_damage(move_id: Choices) -> bool {
    matches!(
        move_id,
        Choices::SEISMICTOSS | Choices::NIGHTSHADE | Choices::SUPERFANG
    )
}

pub fn calculate_damage(
    state: &State,
    attacking_side: &SideReference,
    choice: &Choice,
    _damage_rolls: DamageRolls,
) -> Option<(i16, i16)> {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side);
    if choice.category == MoveCategory::Status || choice.category == MoveCategory::Switch {
        return None;
    } else if defending_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::FLY)
        || defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::DIG)
    {
        return Some((0, 0));
    }

    let attacker = attacking_side.get_active_immutable();
    let defender = defending_side.get_active_immutable();

    if has_fixed_damage(choice.move_id) {
        return choice
            .move_id
            .fixed_damage(attacker, defender)
            .map(|damage| (damage, damage));
    } else if choice.base_power == 0.0 {
        return Some((0, 0));
    }

    let (attacking_stat, defending_stat, boosted_attacking_stat, boosted_defending_stat);
    if choice.category == MoveCategory::Physical {
        attacking_stat = attacker.attack;
        boosted_attacking_stat =
            attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
        defending_stat = defender.defense;
        boosted_defending_stat =
            defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
    } else {
        attacking_stat = attacker.special_attack;
        boosted_attacking_stat =
            attacking_side.calculate_boosted_stat(PokemonBoostableStat::SpecialAttack);
        defending_stat = defender.special_attack;
        boosted_defending_stat =
            defending_side.calculate_boosted_stat(PokemonBoostableStat::SpecialAttack);
    }

    let mut damage = common_pkmn_damage_calc(
        attacker,
        boosted_attacking_stat,
        defender,
        boosted_defending_stat,
        choice,
    );
    if !attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::GEN1BURNNULLIFY)
    {
        damage *= burn_modifier(&choice.category, &attacker.status);
    }
    damage *= volatile_status_modifier(defending_side, &choice);

    let mut crit_damage =
        common_pkmn_damage_calc(attacker, attacking_stat, defender, defending_stat, choice);
    crit_damage *= (2.0 * attacker.level as f32 + 5.0) / (attacker.level as f32 + 5.0);
    match _damage_rolls {
        DamageRolls::Average => {
            damage = damage.floor() * 0.925;
            crit_damage = crit_damage.floor() * 0.925
        }
        DamageRolls::Min => {
            damage = damage.floor() * 0.85;
            crit_damage = crit_damage.floor() * 0.85
        }
        DamageRolls::Max => {
            damage = damage.floor();
            crit_damage = crit_damage.floor()
        }
    }
    Some((damage as i16, crit_damage as i16))
}
