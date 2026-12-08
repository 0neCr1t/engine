use super::abilities::Abilities;
use super::items::Items;
use super::state::PokemonVolatileStatus;
use crate::choices::MoveCategory;
#[cfg(feature = "doubles")]
use crate::state::is_doubles_state;
use crate::state::{Pokemon, PokemonStatus, Side, State, VolatileStatusBitset};

const POKEMON_ALIVE: f32 = 30.0;
const POKEMON_HP: f32 = 100.0;
const USED_TERA: f32 = -75.0;

const POKEMON_ATTACK_BOOST: f32 = 30.0;
const POKEMON_DEFENSE_BOOST: f32 = 15.0;
const POKEMON_SPECIAL_ATTACK_BOOST: f32 = 30.0;
const POKEMON_SPECIAL_DEFENSE_BOOST: f32 = 15.0;
const POKEMON_SPEED_BOOST: f32 = 30.0;

const POKEMON_BOOST_MULTIPLIER_6: f32 = 3.3;
const POKEMON_BOOST_MULTIPLIER_5: f32 = 3.15;
const POKEMON_BOOST_MULTIPLIER_4: f32 = 3.0;
const POKEMON_BOOST_MULTIPLIER_3: f32 = 2.5;
const POKEMON_BOOST_MULTIPLIER_2: f32 = 2.0;
const POKEMON_BOOST_MULTIPLIER_1: f32 = 1.0;
const POKEMON_BOOST_MULTIPLIER_0: f32 = 0.0;
const POKEMON_BOOST_MULTIPLIER_NEG_1: f32 = -1.0;
const POKEMON_BOOST_MULTIPLIER_NEG_2: f32 = -2.0;
const POKEMON_BOOST_MULTIPLIER_NEG_3: f32 = -2.5;
const POKEMON_BOOST_MULTIPLIER_NEG_4: f32 = -3.0;
const POKEMON_BOOST_MULTIPLIER_NEG_5: f32 = -3.15;
const POKEMON_BOOST_MULTIPLIER_NEG_6: f32 = -3.3;

const POKEMON_FROZEN: f32 = -40.0;
const POKEMON_ASLEEP: f32 = -25.0;
const POKEMON_PARALYZED: f32 = -25.0;
const POKEMON_TOXIC: f32 = -30.0;
const POKEMON_POISONED: f32 = -10.0;
const POKEMON_BURNED: f32 = -25.0;

const LEECH_SEED: f32 = -30.0;
const SUBSTITUTE: f32 = 75.0;
const CONFUSION: f32 = -20.0;

const REFLECT: f32 = 20.0;
const LIGHT_SCREEN: f32 = 20.0;
const AURORA_VEIL: f32 = 40.0;
const SAFE_GUARD: f32 = 5.0;
const TAILWIND: f32 = 7.0;
const HEALING_WISH: f32 = 30.0;

#[cfg(feature = "doubles")]
const DOUBLES_TAILWIND_BONUS: f32 = 8.0;
#[cfg(feature = "doubles")]
const DOUBLES_TRICK_ROOM_MAX_PER_TURN: f32 = 12.0;

const STEALTH_ROCK: f32 = -10.0;
const SPIKES: f32 = -7.0;
const TOXIC_SPIKES: f32 = -7.0;
const STICKY_WEB: f32 = -25.0;

fn evaluate_poison(pokemon: &Pokemon, base_score: f32) -> f32 {
    match pokemon.ability {
        Abilities::POISONHEAL => 15.0,
        Abilities::GUTS
        | Abilities::MARVELSCALE
        | Abilities::QUICKFEET
        | Abilities::TOXICBOOST
        | Abilities::MAGICGUARD => 10.0,
        _ => base_score,
    }
}

fn evaluate_burned(pokemon: &Pokemon) -> f32 {
    // burn is not as punishing in certain situations

    // guts, marvel scale, quick feet will result in a positive evaluation
    match pokemon.ability {
        Abilities::GUTS | Abilities::MARVELSCALE | Abilities::QUICKFEET => {
            return -2.0 * POKEMON_BURNED
        }
        _ => {}
    }

    let mut multiplier = 0.0;
    for mv in pokemon.moves.into_iter() {
        if mv.choice.category == MoveCategory::Physical {
            multiplier += 1.0;
        }
    }

    // don't make burn as punishing for special attackers
    if pokemon.special_attack > pokemon.attack {
        multiplier /= 2.0;
    }

    multiplier * POKEMON_BURNED
}

fn get_boost_multiplier(boost: i8) -> f32 {
    #[cfg(feature = "doubles")]
    let boost = boost.clamp(-6, 6);
    match boost {
        6 => POKEMON_BOOST_MULTIPLIER_6,
        5 => POKEMON_BOOST_MULTIPLIER_5,
        4 => POKEMON_BOOST_MULTIPLIER_4,
        3 => POKEMON_BOOST_MULTIPLIER_3,
        2 => POKEMON_BOOST_MULTIPLIER_2,
        1 => POKEMON_BOOST_MULTIPLIER_1,
        0 => POKEMON_BOOST_MULTIPLIER_0,
        -1 => POKEMON_BOOST_MULTIPLIER_NEG_1,
        -2 => POKEMON_BOOST_MULTIPLIER_NEG_2,
        -3 => POKEMON_BOOST_MULTIPLIER_NEG_3,
        -4 => POKEMON_BOOST_MULTIPLIER_NEG_4,
        -5 => POKEMON_BOOST_MULTIPLIER_NEG_5,
        -6 => POKEMON_BOOST_MULTIPLIER_NEG_6,
        _ => panic!("Invalid boost value: {}", boost),
    }
}

fn evaluate_hazards(pokemon: &Pokemon, side: &Side) -> f32 {
    let mut score = 0.0;
    let pkmn_is_grounded = pokemon.is_grounded();
    if pokemon.item != Items::HEAVYDUTYBOOTS {
        if pokemon.ability != Abilities::MAGICGUARD {
            score += side.side_conditions.stealth_rock as f32 * STEALTH_ROCK;
            if pkmn_is_grounded {
                score += side.side_conditions.spikes as f32 * SPIKES;
                score += side.side_conditions.toxic_spikes as f32 * TOXIC_SPIKES;
            }
        }
        if pkmn_is_grounded {
            score += side.side_conditions.sticky_web as f32 * STICKY_WEB;
        }
    }

    score
}

fn evaluate_pokemon(pokemon: &Pokemon) -> f32 {
    let mut score = 0.0;
    score += POKEMON_HP * pokemon.hp as f32 / pokemon.maxhp as f32;

    match pokemon.status {
        PokemonStatus::BURN => score += evaluate_burned(pokemon),
        PokemonStatus::FREEZE => score += POKEMON_FROZEN,
        PokemonStatus::SLEEP => score += POKEMON_ASLEEP,
        PokemonStatus::PARALYZE => score += POKEMON_PARALYZED,
        PokemonStatus::TOXIC => score += evaluate_poison(pokemon, POKEMON_TOXIC),
        PokemonStatus::POISON => score += evaluate_poison(pokemon, POKEMON_POISONED),
        PokemonStatus::NONE => {}
    }

    if pokemon.item != Items::NONE {
        score += 10.0;
    }

    // without this a low hp pokemon could get a negative score and incentivize the other side
    // to keep it alive
    if score < 0.0 {
        score = 0.0;
    }

    score += POKEMON_ALIVE;

    score
}

fn evaluate_active(
    mut score: f32,
    sign: f32,
    volatile_statuses: &VolatileStatusBitset,
    boosts: [i8; 5],
) -> f32 {
    for (volatile_status, value) in [
        (PokemonVolatileStatus::LEECHSEED, LEECH_SEED),
        (PokemonVolatileStatus::SUBSTITUTE, SUBSTITUTE),
        (PokemonVolatileStatus::CONFUSION, CONFUSION),
    ] {
        if volatile_statuses.contains(&volatile_status) {
            score += sign * value;
        }
    }
    for (boost, weight) in boosts.iter().zip([
        POKEMON_ATTACK_BOOST,
        POKEMON_DEFENSE_BOOST,
        POKEMON_SPECIAL_ATTACK_BOOST,
        POKEMON_SPECIAL_DEFENSE_BOOST,
        POKEMON_SPEED_BOOST,
    ]) {
        score += sign * (get_boost_multiplier(*boost) * weight);
    }
    score
}

fn evaluate_side(mut score: f32, sign: f32, side: &Side) -> f32 {
    let mut iter = side.pokemon.into_iter();
    let mut used_tera = false;
    while let Some(pkmn) = iter.next() {
        if pkmn.hp > 0 {
            score += sign * evaluate_pokemon(pkmn);
            score += sign * evaluate_hazards(pkmn, side);
            if iter.pokemon_index == side.active_index {
                score = evaluate_active(
                    score,
                    sign,
                    &side.volatile_statuses,
                    [
                        side.attack_boost,
                        side.defense_boost,
                        side.special_attack_boost,
                        side.special_defense_boost,
                        side.speed_boost,
                    ],
                );
            }
            #[cfg(feature = "doubles")]
            if let Some(slot) = side.slot_b.as_ref() {
                if iter.pokemon_index == slot.active_index {
                    score = evaluate_active(
                        score,
                        sign,
                        &slot.volatile_statuses,
                        [
                            slot.attack_boost,
                            slot.defense_boost,
                            slot.special_attack_boost,
                            slot.special_defense_boost,
                            slot.speed_boost,
                        ],
                    );
                }
            }
        }
        if pkmn.terastallized {
            used_tera = true;
        }
    }
    if used_tera {
        score += sign * USED_TERA;
    }
    score
}

#[cfg(feature = "doubles")]
fn avg_alive_active_speed(side: &Side) -> Option<f32> {
    let mut total = 0.0;
    let mut count = 0.0;
    for slot in 0..2 {
        if let Some(idx) = side.active_index_of(slot) {
            let pkmn = &side.pokemon[idx];
            if pkmn.hp > 0 {
                total += pkmn.speed as f32;
                count += 1.0;
            }
        }
    }
    if count > 0.0 {
        Some(total / count)
    } else {
        None
    }
}

#[cfg(feature = "doubles")]
fn evaluate_doubles_conditions(state: &State) -> f32 {
    let mut score = 0.0;
    let tw_delta = if state.trick_room.active {
        -2.0 * TAILWIND
    } else {
        DOUBLES_TAILWIND_BONUS
    };
    if state.side_one.slot_b.is_some() {
        score += state.side_one.side_conditions.tailwind as f32 * tw_delta;
    }
    if state.side_two.slot_b.is_some() {
        score -= state.side_two.side_conditions.tailwind as f32 * tw_delta;
    }

    if state.trick_room.active && state.trick_room.turns_remaining > 0 {
        if let (Some(s1_speed), Some(s2_speed)) = (
            avg_alive_active_speed(&state.side_one),
            avg_alive_active_speed(&state.side_two),
        ) {
            let speed_adv = ((s2_speed - s1_speed) / 100.0).clamp(-1.0, 1.0);
            score += speed_adv
                * DOUBLES_TRICK_ROOM_MAX_PER_TURN
                * state.trick_room.turns_remaining as f32;
        }
    }

    score
}

pub fn evaluate(state: &State) -> f32 {
    let mut score = evaluate_side(0.0, 1.0, &state.side_one);
    score = evaluate_side(score, -1.0, &state.side_two);

    score += state.side_one.side_conditions.reflect as f32 * REFLECT;
    score += state.side_one.side_conditions.light_screen as f32 * LIGHT_SCREEN;
    score += state.side_one.side_conditions.aurora_veil as f32 * AURORA_VEIL;
    score += state.side_one.side_conditions.safeguard as f32 * SAFE_GUARD;
    score += state.side_one.side_conditions.tailwind as f32 * TAILWIND;
    score += state.side_one.side_conditions.healing_wish as f32 * HEALING_WISH;

    score -= state.side_two.side_conditions.reflect as f32 * REFLECT;
    score -= state.side_two.side_conditions.light_screen as f32 * LIGHT_SCREEN;
    score -= state.side_two.side_conditions.aurora_veil as f32 * AURORA_VEIL;
    score -= state.side_two.side_conditions.safeguard as f32 * SAFE_GUARD;
    score -= state.side_two.side_conditions.tailwind as f32 * TAILWIND;
    score -= state.side_two.side_conditions.healing_wish as f32 * HEALING_WISH;

    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        score += evaluate_doubles_conditions(state);
    }

    score
}
