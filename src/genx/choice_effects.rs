#[cfg(feature = "doubles")]
use super::abilities::{
    ability_after_damage_hit, ability_on_side_condition_start, effective_ability_at,
    effective_move_user_ability, neutralizing_gas_on_end, order_up_boost_stat, slot_volatiles,
    veil_blocks_volatile,
};
use super::abilities::{
    ability_cant_suppress, ability_on_switch_in, break_blocking_forme, copy_crit_volatiles,
    effective_ability_focused, forget_supreme_overlord_fallen, remove_slow_start, remove_unburden,
    set_boost_direct, ALL_BOOST_STATS,
};
use super::abilities::{ability_unless_singles_suppressed, ignores_target_ability_with, Abilities};
use super::damage_calc::type_effectiveness_modifier;
#[cfg(feature = "doubles")]
use super::damage_calc::{calculate_damage, poke_round, DamageRolls};
#[cfg(feature = "doubles")]
use super::doubles::ally::{focused, with_focus};
use super::generate_instructions::{
    active_is_grounded, add_remove_status_instructions, apply_boost_focused,
    apply_boost_unless_singles_suppressed, forme_absorbs_hit, push_and_apply, set_terrain,
    set_terrain_from, set_weather_from, substitute_stops_status_move,
};
#[cfg(feature = "doubles")]
use super::generate_instructions::{
    damage_after_survival, doubles_active_is_grounded, knocked_out_destiny_bond_foe, Gen4FocusSash,
};
use super::items::{change_held_item, lock_received_choice_item, release_choice_lock, Items};
use super::state::{PokemonVolatileStatus, Terrain, Weather};
use crate::choices::{
    Boost, Choice, Choices, Effect, Heal, MoveCategory, MoveTarget, Secondary, StatBoosts, MOVES,
};
#[cfg(feature = "doubles")]
use crate::choices::{FlingEffect, VolatileStatus};
use crate::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeAbilityInstruction,
    ChangeSideConditionInstruction, ChangeStatInstruction, ChangeStatusInstruction,
    ChangeSubsituteHealthInstruction, ChangeType, ChangeWishInstruction, DamageInstruction,
    HealInstruction, Instruction, RemoveVolatileStatusInstruction, SetFutureSightInstruction,
    SetSleepTurnsInstruction, StateInstructions, ToggleTrickRoomInstruction,
};
use crate::pokemon::PokemonName;
#[cfg(feature = "doubles")]
use crate::state::{is_doubles_state, BattlePosition, PokemonIndex, PokemonNature};
use crate::state::{
    pokemon_index_iter, LastUsedMove, Pokemon, PokemonBoostableStat, PokemonMoveIndex,
    PokemonSideCondition, PokemonStatus, PokemonType, Side, SideReference, State,
};
use std::cmp;

pub(crate) const CHOICE_THAWS_USER: [Choices; 10] = [
    Choices::FLAMEWHEEL,
    Choices::SACREDFIRE,
    Choices::FLAREBLITZ,
    Choices::FUSIONFLARE,
    Choices::SCALD,
    Choices::STEAMERUPTION,
    Choices::BURNUP,
    Choices::PYROBALL,
    Choices::SCORCHINGSANDS,
    Choices::MATCHAGOTCHA,
];

fn weight_kg(pkmn: &Pokemon, ability: Abilities) -> f32 {
    match ability {
        Abilities::HEAVYMETAL => pkmn.weight_kg * 2.0,
        Abilities::LIGHTMETAL => ((pkmn.weight_kg * 10.0 / 2.0).trunc() / 10.0).max(0.1),
        _ => pkmn.weight_kg,
    }
}

fn target_weight_kg(state: &State, choice: &Choice, attacking_side_ref: &SideReference) -> f32 {
    let target_side_ref = attacking_side_ref.get_other_side();
    let target_ability = ability_unless_singles_suppressed(state, &target_side_ref);
    let attacking_ability = ability_unless_singles_suppressed(state, attacking_side_ref);
    let ability = if ignores_target_ability_with(attacking_ability, choice, &target_ability) {
        Abilities::NONE
    } else {
        target_ability
    };
    let target = state.get_side_immutable(&target_side_ref);
    weight_kg(target.get_active_immutable(), ability)
}

pub fn modify_choice(
    state: &State,
    attacker_choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side_ref: &SideReference,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    match attacker_choice.move_id {
        Choices::ROOST => {
            let attacker = attacking_side.get_active_immutable();
            if attacker.hp == attacker.maxhp {
                attacker_choice.volatile_status = None
            }
        }
        Choices::ELECTROSHOT => {
            if state.weather_is_active(&Weather::RAIN) {
                attacker_choice.flags.charge = false;
            }
        }
        #[cfg(not(feature = "champions"))]
        Choices::DIRECLAW => {
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 16.67,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::POISON),
            });
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 20.00,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::PARALYZE),
            });
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 25.0,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::SLEEP),
            });
        }
        #[cfg(feature = "champions")]
        Choices::DIRECLAW => {
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 10.00,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::POISON),
            });
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 11.125,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::PARALYZE),
            });
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 12.25,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::SLEEP),
            });
        }
        Choices::DOUBLESHOCK => {
            if !attacking_side
                .get_active_immutable()
                .has_type(&PokemonType::ELECTRIC)
            {
                attacker_choice.remove_all_effects();
            }
        }
        #[cfg(all(feature = "champions", not(feature = "doubles")))]
        Choices::DRAGONCHEER => attacker_choice.remove_all_effects(),
        #[cfg(all(feature = "champions", feature = "doubles"))]
        Choices::DRAGONCHEER if !is_doubles_state(state) => attacker_choice.remove_all_effects(),
        Choices::BURNUP => {
            if !attacking_side
                .get_active_immutable()
                .has_type(&PokemonType::FIRE)
            {
                attacker_choice.remove_all_effects();
            }
        }
        Choices::FLAIL | Choices::REVERSAL => {
            let attacker = attacking_side.get_active_immutable();
            let hp_ratio = attacker.hp as f32 / attacker.maxhp as f32;
            if hp_ratio >= 0.688 {
                attacker_choice.base_power = 20.0;
            } else if hp_ratio >= 0.354 {
                attacker_choice.base_power = 40.0;
            } else if hp_ratio >= 0.208 {
                attacker_choice.base_power = 80.0;
            } else if hp_ratio >= 0.104 {
                attacker_choice.base_power = 100.0;
            } else if hp_ratio >= 0.042 {
                attacker_choice.base_power = 150.0;
            } else {
                attacker_choice.base_power = 200.0;
            }
        }
        Choices::AURAWHEEL => {
            if attacking_side.get_active_immutable().id == PokemonName::MORPEKOHANGRY {
                attacker_choice.move_type = PokemonType::DARK;
            }
        }
        Choices::IVYCUDGEL => {
            let attacker = attacking_side.get_active_immutable();
            match attacker.item {
                Items::WELLSPRINGMASK => {
                    attacker_choice.move_type = PokemonType::WATER;
                }
                Items::HEARTHFLAMEMASK => {
                    attacker_choice.move_type = PokemonType::FIRE;
                }
                Items::CORNERSTONEMASK => {
                    attacker_choice.move_type = PokemonType::ROCK;
                }
                _ => {}
            }
        }
        Choices::RAGINGBULL => {
            if defending_side.side_conditions.reflect > 0
                || defending_side.side_conditions.aurora_veil > 0
            {
                attacker_choice.base_power *= 2.0;
            }
            match attacking_side.get_active_immutable().id {
                PokemonName::TAUROSPALDEACOMBAT => {
                    attacker_choice.move_type = PokemonType::FIGHTING;
                }
                PokemonName::TAUROSPALDEABLAZE => {
                    attacker_choice.move_type = PokemonType::FIRE;
                }
                PokemonName::TAUROSPALDEAAQUA => {
                    attacker_choice.move_type = PokemonType::WATER;
                }
                _ => {}
            }
        }
        Choices::BOLTBEAK | Choices::FISHIOUSREND => {
            if attacker_choice.first_move {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::HARDPRESS => {
            let defender = defending_side.get_active_immutable();
            attacker_choice.base_power = 100.0 * (defender.hp as f32 / defender.maxhp as f32);
        }
        Choices::LASTRESPECTS => {
            let mut bp_boost = 1.0;
            bp_boost += 1.0 * attacking_side.num_fainted_pkmn() as f32;
            attacker_choice.base_power *= bp_boost
        }
        Choices::CLANGOROUSSOUL => {
            attacker_choice.accuracy = f32::INFINITY;
            let attacker = attacking_side.get_active_immutable();
            if attacker.hp > attacker.maxhp / 3 {
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::User,
                    amount: -0.33,
                });
                attacker_choice.boost = Some(Boost {
                    target: MoveTarget::User,
                    boosts: StatBoosts {
                        attack: 1,
                        defense: 1,
                        special_attack: 1,
                        special_defense: 1,
                        speed: 1,
                        accuracy: 0,
                        evasion: 0,
                    },
                });
            }
        }
        Choices::EXPANDINGFORCE => {
            #[cfg(feature = "doubles")]
            let boosted = if is_doubles_state(state) {
                state.terrain_is_active(&Terrain::PSYCHICTERRAIN)
                    && doubles_active_is_grounded(state, attacking_side_ref)
            } else {
                state.terrain.terrain_type == Terrain::PSYCHICTERRAIN
            };
            #[cfg(not(feature = "doubles"))]
            let boosted = state.terrain.terrain_type == Terrain::PSYCHICTERRAIN;
            if boosted {
                attacker_choice.base_power *= 1.5;
            }
        }
        Choices::FILLETAWAY => {
            let attacker = attacking_side.get_active_immutable();
            if attacker.hp > attacker.maxhp / 2 {
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::User,
                    amount: -0.5,
                });
                attacker_choice.boost = Some(Boost {
                    target: MoveTarget::User,
                    boosts: StatBoosts {
                        attack: 2,
                        defense: 0,
                        special_attack: 2,
                        special_defense: 0,
                        speed: 2,
                        accuracy: 0,
                        evasion: 0,
                    },
                });
            }
        }
        Choices::FAKEOUT | Choices::FIRSTIMPRESSION => {
            #[cfg(feature = "doubles")]
            if !is_doubles_state(state) {
                if matches!(attacking_side.last_used_move, LastUsedMove::Move(_)) {
                    attacker_choice.remove_all_effects();
                }
            }
            #[cfg(not(feature = "doubles"))]
            match attacking_side.last_used_move {
                LastUsedMove::Move(_) => attacker_choice.remove_all_effects(),
                _ => {}
            }
        }
        Choices::GROWTH => {
            if state.weather_is_active(&Weather::SUN) {
                attacker_choice.boost = Some(Boost {
                    target: MoveTarget::User,
                    boosts: StatBoosts {
                        attack: 2,
                        defense: 0,
                        special_attack: 2,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                });
            }
        }
        Choices::HEX => {
            if defending_side.get_active_immutable().status != PokemonStatus::NONE {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::HYDROSTEAM => {
            if state.weather_is_active(&Weather::SUN) {
                attacker_choice.base_power *= 3.0;
            }
        }
        Choices::JUDGMENT => {
            attacker_choice.move_type = attacking_side.get_active_immutable().types.0;
        }
        Choices::MULTIATTACK => {
            attacker_choice.move_type = attacking_side.get_active_immutable().types.0;
        }
        Choices::MISTYEXPLOSION => {
            if state.terrain.terrain_type == Terrain::MISTYTERRAIN {
                attacker_choice.base_power *= 1.5;
            }
        }
        #[cfg(all(feature = "gen4", feature = "doubles"))]
        Choices::EXPLOSION | Choices::SELFDESTRUCT if is_doubles_state(state) => {}
        #[cfg(feature = "gen4")]
        Choices::EXPLOSION | Choices::SELFDESTRUCT => {
            attacker_choice.base_power *= 2.0;
        }

        Choices::MORNINGSUN | Choices::MOONLIGHT | Choices::SYNTHESIS => {
            if ability_unless_singles_suppressed(state, attacking_side_ref) == Abilities::MEGASOL {
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::User,
                    amount: 0.667,
                })
            } else {
                match state.weather.weather_type {
                    Weather::SUN => {
                        attacker_choice.heal = Some(Heal {
                            target: MoveTarget::User,
                            amount: 0.667,
                        })
                    }
                    Weather::NONE => {}
                    _ => {
                        attacker_choice.heal = Some(Heal {
                            target: MoveTarget::User,
                            amount: 0.25,
                        })
                    }
                }
            }
        }
        Choices::NORETREAT => {
            if attacking_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::NORETREAT)
            {
                attacker_choice.boost = None;
            }
        }
        Choices::POLTERGEIST => {
            if defending_side.get_active_immutable().item == Items::NONE {
                attacker_choice.base_power = 0.0;
            }
        }
        Choices::PSYBLADE => {
            if state.terrain.terrain_type == Terrain::ELECTRICTERRAIN {
                attacker_choice.base_power *= 1.5;
            }
        }
        #[cfg(feature = "doubles")]
        Choices::PURSUIT if is_doubles_state(state) => {
            if defender_choice.category == MoveCategory::Switch {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::REVELATIONDANCE => {
            if attacking_side.get_active_immutable().terastallized {
                attacker_choice.move_type = attacking_side.get_active_immutable().tera_type;
            } else {
                attacker_choice.move_type = attacking_side.get_active_immutable().types.0;
            }
        }
        Choices::RISINGVOLTAGE => {
            if state.terrain_is_active(&Terrain::ELECTRICTERRAIN)
                && super::generate_instructions::active_is_grounded(
                    state,
                    &attacking_side_ref.get_other_side(),
                )
            {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::SHOREUP => {
            if state.weather_is_active(&Weather::SAND) {
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::User,
                    amount: 0.667,
                });
            }
        }
        Choices::STEELROLLER => {
            if state.terrain.terrain_type == Terrain::NONE {
                attacker_choice.base_power = 0.0;
            }
        }
        Choices::STRENGTHSAP => {
            attacker_choice.boost = Some(Boost {
                target: MoveTarget::Opponent,
                boosts: StatBoosts {
                    attack: -1,
                    defense: 0,
                    special_attack: 0,
                    special_defense: 0,
                    speed: 0,
                    accuracy: 0,
                    evasion: 0,
                },
            });
            if defending_side.attack_boost != -6 {
                let defender_attack =
                    defending_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
                let attacker_maxhp = attacking_side.get_active_immutable().maxhp;

                if ability_unless_singles_suppressed(state, &attacking_side_ref.get_other_side())
                    == Abilities::LIQUIDOOZE
                {
                    attacker_choice.heal = Some(Heal {
                        target: MoveTarget::User,
                        amount: -1.0 * defender_attack as f32 / attacker_maxhp as f32,
                    });
                } else {
                    attacker_choice.heal = Some(Heal {
                        target: MoveTarget::User,
                        amount: defender_attack as f32 / attacker_maxhp as f32,
                    });
                }
            }
        }
        Choices::TERABLAST => {
            let active = attacking_side.get_active_immutable();
            if active.terastallized {
                attacker_choice.move_type = active.tera_type;
                if attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack)
                    > attacking_side.calculate_boosted_stat(PokemonBoostableStat::SpecialAttack)
                {
                    attacker_choice.category = MoveCategory::Physical;
                }
                if active.tera_type == PokemonType::STELLAR {
                    attacker_choice.add_or_create_secondaries(Secondary {
                        chance: 100.0,
                        target: MoveTarget::User,
                        effect: Effect::Boost(StatBoosts {
                            attack: -1,
                            defense: 0,
                            special_attack: -1,
                            special_defense: 0,
                            speed: 0,
                            accuracy: 0,
                            evasion: 0,
                        }),
                    })
                }
            }
        }
        Choices::PHOTONGEYSER => {
            if attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack)
                > attacking_side.calculate_boosted_stat(PokemonBoostableStat::SpecialAttack)
            {
                attacker_choice.category = MoveCategory::Physical;
            }
        }
        Choices::TERRAINPULSE => match state.terrain.terrain_type {
            Terrain::ELECTRICTERRAIN => {
                attacker_choice.move_type = PokemonType::ELECTRIC;
                attacker_choice.base_power *= 2.0;
            }
            Terrain::GRASSYTERRAIN => {
                attacker_choice.move_type = PokemonType::GRASS;
                attacker_choice.base_power *= 2.0;
            }
            Terrain::MISTYTERRAIN => {
                attacker_choice.move_type = PokemonType::FAIRY;
                attacker_choice.base_power *= 2.0;
            }
            Terrain::PSYCHICTERRAIN => {
                attacker_choice.move_type = PokemonType::PSYCHIC;
                attacker_choice.base_power *= 2.0;
            }
            Terrain::NONE => {}
        },
        Choices::OBSTRUCT => {
            attacker_choice.accuracy = f32::INFINITY;
        }
        #[cfg(not(any(feature = "gen4", feature = "gen5")))]
        Choices::TOXIC => {
            if attacking_side
                .get_active_immutable()
                .has_type(&PokemonType::POISON)
            {
                attacker_choice.accuracy = f32::INFINITY;
            }
        }
        Choices::WEATHERBALL => {
            if ability_unless_singles_suppressed(state, attacking_side_ref) == Abilities::MEGASOL {
                attacker_choice.base_power = 100.0;
                attacker_choice.move_type = PokemonType::FIRE;
            } else {
                match state.weather.weather_type {
                    Weather::SUN | Weather::HARSHSUN => {
                        attacker_choice.base_power = 100.0;
                        attacker_choice.move_type = PokemonType::FIRE;
                    }
                    Weather::RAIN | Weather::HEAVYRAIN => {
                        attacker_choice.base_power = 100.0;
                        attacker_choice.move_type = PokemonType::WATER;
                    }
                    Weather::SAND => {
                        attacker_choice.base_power = 100.0;
                        attacker_choice.move_type = PokemonType::ROCK;
                    }
                    Weather::HAIL | Weather::SNOW => {
                        attacker_choice.base_power = 100.0;
                        attacker_choice.move_type = PokemonType::ICE;
                    }
                    Weather::NONE | Weather::DELTASTREAM => {}
                }
            }
        }
        Choices::SOLARBEAM | Choices::SOLARBLADE => {
            if state.weather_is_active(&Weather::SUN) || state.weather_is_active(&Weather::HARSHSUN)
            {
                attacker_choice.flags.charge = false;
            } else if !state.weather_is_active(&Weather::SUN)
                && state.weather.weather_type != Weather::NONE
            {
                attacker_choice.base_power /= 2.0;
            }
        }
        Choices::BLIZZARD => {
            if state.hail_or_snow_is_active() {
                attacker_choice.accuracy = f32::INFINITY;
            }
        }
        Choices::HURRICANE | Choices::THUNDER => {
            if state.weather_is_active(&Weather::RAIN)
                || state.weather_is_active(&Weather::HEAVYRAIN)
            {
                attacker_choice.accuracy = f32::INFINITY;
            } else if state.weather_is_active(&Weather::SUN)
                || state.weather_is_active(&Weather::HARSHSUN)
            {
                attacker_choice.accuracy = 50.0;
            }
        }

        #[cfg(any(
            feature = "gen6",
            feature = "gen7",
            feature = "gen8",
            feature = "gen9",
            feature = "champions"
        ))]
        Choices::KNOCKOFF => {
            let defender = defending_side.get_active_immutable();
            if !defender.item_is_permanent() && defender.item != Items::NONE {
                attacker_choice.base_power *= 1.5;
            }
        }

        Choices::ACROBATICS => {
            if attacking_side.get_active_immutable().item == Items::NONE {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::FOCUSPUNCH => {
            if (defending_side.damage_dealt.move_category == MoveCategory::Physical
                || defending_side.damage_dealt.move_category == MoveCategory::Special)
                && !defending_side.damage_dealt.hit_substitute
                && defending_side.damage_dealt.damage > 0
            {
                attacker_choice.remove_all_effects();
            }
        }
        Choices::ELECTROBALL => {
            let attacker_speed = attacking_side.calculate_boosted_stat(PokemonBoostableStat::Speed);
            let defender_speed = defending_side.calculate_boosted_stat(PokemonBoostableStat::Speed);
            let speed_ratio = attacker_speed as f32 / defender_speed as f32;
            if speed_ratio >= 4.0 {
                attacker_choice.base_power = 150.0;
            } else if speed_ratio >= 3.0 {
                attacker_choice.base_power = 120.0;
            } else if speed_ratio >= 2.0 {
                attacker_choice.base_power = 80.0;
            } else if speed_ratio >= 1.0 {
                attacker_choice.base_power = 60.0;
            } else {
                attacker_choice.base_power = 40.0;
            }
        }
        Choices::GYROBALL => {
            let attacker_speed = attacking_side.calculate_boosted_stat(PokemonBoostableStat::Speed);
            let defender_speed = defending_side.calculate_boosted_stat(PokemonBoostableStat::Speed);

            attacker_choice.base_power =
                ((25.0 * defender_speed as f32 / attacker_speed as f32) + 1.0).min(150.0);
        }
        Choices::AVALANCHE => {
            if !attacker_choice.first_move
                && defender_choice.category != MoveCategory::Switch
                && defending_side.damage_dealt.damage > 0
            {
                attacker_choice.base_power *= 2.0;
            }
        }

        #[cfg(feature = "gen4")]
        Choices::PAYBACK => {
            if !attacker_choice.first_move {
                attacker_choice.base_power *= 2.0;
            }
        }

        #[cfg(any(
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8",
            feature = "gen9",
            feature = "champions"
        ))]
        Choices::PAYBACK => {
            if !attacker_choice.first_move && defender_choice.category != MoveCategory::Switch {
                attacker_choice.base_power *= 2.0;
            }
        }

        Choices::FACADE => {
            if attacking_side.get_active_immutable().status != PokemonStatus::NONE {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::STOREDPOWER | Choices::POWERTRIP => {
            let total_boosts = attacking_side.attack_boost.max(0)
                + attacking_side.defense_boost.max(0)
                + attacking_side.special_attack_boost.max(0)
                + attacking_side.special_defense_boost.max(0)
                + attacking_side.speed_boost.max(0)
                + attacking_side.accuracy_boost.max(0)
                + attacking_side.evasion_boost.max(0);
            if total_boosts > 0 {
                attacker_choice.base_power += 20.0 * total_boosts as f32;
            }
        }
        Choices::BARBBARRAGE => {
            let defending_pkmn_status = defending_side.get_active_immutable().status;
            if defending_pkmn_status == PokemonStatus::POISON
                || defending_pkmn_status == PokemonStatus::TOXIC
            {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::FREEZEDRY => {
            if defending_side
                .get_active_immutable()
                .has_type(&PokemonType::WATER)
            {
                attacker_choice.base_power *= 4.0;
            }
        }
        Choices::ERUPTION | Choices::WATERSPOUT | Choices::DRAGONENERGY => {
            let attacker = attacking_side.get_active_immutable();
            let hp_ratio = attacker.hp as f32 / attacker.maxhp as f32;
            attacker_choice.base_power *= hp_ratio;
        }
        Choices::SUCKERPUNCH | Choices::THUNDERCLAP => {
            if !attacker_choice.first_move || defender_choice.category == MoveCategory::Status {
                attacker_choice.base_power = 0.0;
            }
        }
        Choices::UPPERHAND => {
            if !(attacker_choice.first_move && defender_choice.priority > 0) {
                attacker_choice.remove_all_effects()
            }
        }
        Choices::COLLISIONCOURSE | Choices::ELECTRODRIFT => {
            let defender_active = defending_side.get_active_immutable();
            if type_effectiveness_modifier(&attacker_choice.move_type, &defender_active) > 1.0 {
                attacker_choice.base_power *= 1.3;
            }
        }
        Choices::GRASSKNOT | Choices::LOWKICK => {
            let defender_weight = target_weight_kg(state, attacker_choice, attacking_side_ref);
            if defender_weight < 10.0 {
                attacker_choice.base_power = 20.0;
            } else if defender_weight < 25.0 {
                attacker_choice.base_power = 40.0;
            } else if defender_weight < 50.0 {
                attacker_choice.base_power = 60.0;
            } else if defender_weight < 100.0 {
                attacker_choice.base_power = 80.0;
            } else if defender_weight < 200.0 {
                attacker_choice.base_power = 100.0;
            } else {
                attacker_choice.base_power = 120.0;
            }
        }
        Choices::HEATCRASH | Choices::HEAVYSLAM => {
            let attacker = attacking_side.get_active_immutable();
            let defender_weight = target_weight_kg(state, attacker_choice, attacking_side_ref);
            let attacker_ability = ability_unless_singles_suppressed(state, attacking_side_ref);
            let weight_ratio = defender_weight / weight_kg(attacker, attacker_ability);
            if weight_ratio > 0.5 {
                attacker_choice.base_power = 40.0;
            } else if weight_ratio > 0.3335 {
                attacker_choice.base_power = 60.0;
            } else if weight_ratio >= 0.2501 {
                attacker_choice.base_power = 80.0;
            } else if weight_ratio >= 0.2001 {
                attacker_choice.base_power = 100.0;
            } else {
                attacker_choice.base_power = 120.0;
            }
        }
        _ => {}
    }
    if matches!(
        attacker_choice.move_id,
        Choices::DECORATE
            | Choices::FLATTER
            | Choices::SPICYEXTRACT
            | Choices::STRENGTHSAP
            | Choices::SWAGGER
    ) && substitute_stops_status_move(state, attacking_side_ref)
    {
        attacker_choice.boost = None;
        attacker_choice.heal = None;
    }
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        modify_choice_doubles(state, attacker_choice, attacking_side_ref);
    }
}

pub fn choice_after_damage_hit(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
    hit_sub: bool,
) {
    let attacker_ability = ability_unless_singles_suppressed(state, attacking_side_ref);
    let defender_ability =
        ability_unless_singles_suppressed(state, &attacking_side_ref.get_other_side());
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
    if choice.flags.recharge {
        let instruction = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: attacking_side_ref.clone(),
            volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
        });
        instructions.instruction_list.push(instruction);
        attacking_side
            .volatile_statuses
            .insert(PokemonVolatileStatus::MUSTRECHARGE);
    } else if !cfg!(feature = "gen4") && attacker_ability == Abilities::TRUANT {
        let instruction = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: attacking_side_ref.clone(),
            volatile_status: PokemonVolatileStatus::TRUANT,
        });
        instructions.instruction_list.push(instruction);
        attacking_side
            .volatile_statuses
            .insert(PokemonVolatileStatus::TRUANT);
    }
    match choice.move_id {
        Choices::FINALGAMBIT => {
            let attacker_active = attacking_side.get_active();
            instructions
                .instruction_list
                .push(Instruction::Damage(DamageInstruction {
                    side_ref: *attacking_side_ref,
                    damage_amount: attacker_active.hp,
                }));
            attacker_active.hp = 0;
        }
        Choices::DOUBLESHOCK => {
            let attacker_active = attacking_side.get_active_immutable();
            let instruction = if attacker_active.types.0 == PokemonType::ELECTRIC {
                Some(Instruction::ChangeType(ChangeType {
                    side_ref: *attacking_side_ref,
                    new_types: (PokemonType::TYPELESS, attacker_active.types.1),
                    old_types: attacker_active.types,
                }))
            } else if attacker_active.types.1 == PokemonType::ELECTRIC {
                Some(Instruction::ChangeType(ChangeType {
                    side_ref: *attacking_side_ref,
                    new_types: (attacker_active.types.0, PokemonType::TYPELESS),
                    old_types: attacker_active.types,
                }))
            } else {
                None
            };
            if let Some(typechange_instruction) = instruction {
                if !attacking_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::TYPECHANGE)
                {
                    instructions
                        .instruction_list
                        .push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: attacking_side_ref.clone(),
                                volatile_status: PokemonVolatileStatus::TYPECHANGE,
                            },
                        ));
                    attacking_side
                        .volatile_statuses
                        .insert(PokemonVolatileStatus::TYPECHANGE);
                }
                state.apply_one_instruction(&typechange_instruction);
                instructions.instruction_list.push(typechange_instruction);
            }
        }
        Choices::BURNUP => {
            let attacker_active = attacking_side.get_active_immutable();
            let instruction = if attacker_active.types.0 == PokemonType::FIRE {
                Some(Instruction::ChangeType(ChangeType {
                    side_ref: *attacking_side_ref,
                    new_types: (PokemonType::TYPELESS, attacker_active.types.1),
                    old_types: attacker_active.types,
                }))
            } else if attacker_active.types.1 == PokemonType::FIRE {
                Some(Instruction::ChangeType(ChangeType {
                    side_ref: *attacking_side_ref,
                    new_types: (attacker_active.types.0, PokemonType::TYPELESS),
                    old_types: attacker_active.types,
                }))
            } else {
                None
            };
            if let Some(typechange_instruction) = instruction {
                if !attacking_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::TYPECHANGE)
                {
                    instructions
                        .instruction_list
                        .push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: attacking_side_ref.clone(),
                                volatile_status: PokemonVolatileStatus::TYPECHANGE,
                            },
                        ));
                    attacking_side
                        .volatile_statuses
                        .insert(PokemonVolatileStatus::TYPECHANGE);
                }
                state.apply_one_instruction(&typechange_instruction);
                instructions.instruction_list.push(typechange_instruction);
            }
        }
        Choices::RAGINGBULL => {
            if defending_side.side_conditions.reflect > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: attacking_side_ref.get_other_side(),
                            side_condition: PokemonSideCondition::Reflect,
                            amount: -1 * defending_side.side_conditions.reflect,
                        },
                    ));
                defending_side.side_conditions.reflect = 0;
            }
            if defending_side.side_conditions.light_screen > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: attacking_side_ref.get_other_side(),
                            side_condition: PokemonSideCondition::LightScreen,
                            amount: -1 * defending_side.side_conditions.light_screen,
                        },
                    ));
                defending_side.side_conditions.light_screen = 0;
            }
            if defending_side.side_conditions.aurora_veil > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: attacking_side_ref.get_other_side(),
                            side_condition: PokemonSideCondition::AuroraVeil,
                            amount: -1 * defending_side.side_conditions.aurora_veil,
                        },
                    ));
                defending_side.side_conditions.aurora_veil = 0;
            }
        }
        Choices::KNOCKOFF => {
            let defender_active = defending_side.get_active();
            if defender_active.item_can_be_removed_with(defender_ability)
                && defender_active.item != Items::NONE
                && !hit_sub
            {
                change_held_item(
                    state,
                    attacking_side_ref.get_other_side(),
                    Items::NONE,
                    instructions,
                );
            }
        }
        Choices::THIEF => {
            let attacker_active = attacking_side.get_active();
            let defender_active = defending_side.get_active();
            if defender_active.item_can_be_removed_with(defender_ability)
                && defender_active.item != Items::NONE
                && attacker_active.item == Items::NONE
                && !hit_sub
            {
                let defender_item = defender_active.item;
                change_held_item(
                    state,
                    attacking_side_ref.get_other_side(),
                    Items::NONE,
                    instructions,
                );
                change_held_item(state, *attacking_side_ref, defender_item, instructions);
                lock_received_choice_item(state, attacking_side_ref, choice, instructions);
            }
        }
        Choices::CLEARSMOG if !hit_sub => {
            state.reset_boosts(
                &attacking_side_ref.get_other_side(),
                &mut instructions.instruction_list,
            );
        }
        Choices::ICESPINNER => {
            #[cfg(feature = "doubles")]
            let skip =
                hit_sub && attacking_side.get_active_immutable().hp == 0 && is_doubles_state(state);
            #[cfg(not(feature = "doubles"))]
            let skip = false;
            if !skip
                && state.terrain.terrain_type != Terrain::NONE
                && state.terrain.turns_remaining > 0
            {
                set_terrain(state, Terrain::NONE, 0, instructions);
            }
        }
        _ => {}
    }
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        choice_after_damage_hit_doubles(state, choice, attacking_side_ref, instructions, hit_sub);
    }
}

#[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
fn destinybond_before_move(
    attacking_side: &mut Side,
    attacking_side_ref: &SideReference,
    choice: &Choice,
    instructions: &mut StateInstructions,
) {
    if choice.move_id != Choices::DESTINYBOND
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::DESTINYBOND)
    {
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *attacking_side_ref,
                    volatile_status: PokemonVolatileStatus::DESTINYBOND,
                },
            ));
        attacking_side
            .volatile_statuses
            .remove(&PokemonVolatileStatus::DESTINYBOND);
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
fn destinybond_before_move(
    attacking_side: &mut Side,
    attacking_side_ref: &SideReference,
    choice: &mut Choice,
    instructions: &mut StateInstructions,
) {
    if attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::DESTINYBOND)
    {
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *attacking_side_ref,
                    volatile_status: PokemonVolatileStatus::DESTINYBOND,
                },
            ));
        attacking_side
            .volatile_statuses
            .remove(&PokemonVolatileStatus::DESTINYBOND);
        if choice.move_id == Choices::DESTINYBOND {
            choice.remove_all_effects();
        }
    }
}

pub fn choice_before_move(
    state: &mut State,
    choice: &mut Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let defender_ability =
        ability_unless_singles_suppressed(state, &attacking_side_ref.get_other_side());
    let attacking_side = state.get_side(attacking_side_ref);

    destinybond_before_move(attacking_side, attacking_side_ref, choice, instructions);

    if attacking_side.get_active_immutable().status == PokemonStatus::FREEZE
        && CHOICE_THAWS_USER.contains(&choice.move_id)
    {
        add_remove_status_instructions(
            instructions,
            attacking_side.active_index,
            *attacking_side_ref,
            attacking_side,
        );
    }

    let attacker = attacking_side.get_active();

    match choice.move_id {
        Choices::FUTURESIGHT | Choices::DOOMDESIRE => {
            choice.remove_all_effects();
            if attacking_side.future_sight.0 == 0 {
                instructions
                    .instruction_list
                    .push(Instruction::SetFutureSight(SetFutureSightInstruction {
                        side_ref: *attacking_side_ref,
                        pokemon_index: attacking_side.active_index,
                        previous_pokemon_index: attacking_side.future_sight.1,
                    }));
                attacking_side.future_sight = (3, attacking_side.active_index);
            }
        }
        Choices::EXPLOSION | Choices::SELFDESTRUCT | Choices::MISTYEXPLOSION
            if defender_ability != Abilities::DAMP =>
        {
            let damage_amount = attacker.hp;
            instructions
                .instruction_list
                .push(Instruction::Damage(DamageInstruction {
                    side_ref: *attacking_side_ref,
                    damage_amount,
                }));
            attacker.hp = 0;
        }
        Choices::MINDBLOWN if defender_ability != Abilities::DAMP => {
            let damage_amount = cmp::min(attacker.maxhp / 2, attacker.hp);
            instructions
                .instruction_list
                .push(Instruction::Damage(DamageInstruction {
                    side_ref: *attacking_side_ref,
                    damage_amount,
                }));
            attacker.hp -= damage_amount;
        }
        Choices::METEORBEAM | Choices::ELECTROSHOT if choice.flags.charge => {
            apply_boost_unless_singles_suppressed(
                state,
                &PokemonBoostableStat::SpecialAttack,
                &1,
                attacking_side_ref,
                attacking_side_ref,
                instructions,
            );
        }
        _ => {}
    }
    if choice.flags.charge
        && state
            .get_side_immutable(attacking_side_ref)
            .get_active_immutable()
            .item
            == Items::POWERHERB
        && choice.move_id != Choices::SKYDROP
    {
        choice.flags.charge = false;
        change_held_item(state, *attacking_side_ref, Items::NONE, instructions);
    }
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        choice_before_move_doubles(state, choice, attacking_side_ref);
    }
}

pub fn choice_hazard_clear(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let defender_ability =
        ability_unless_singles_suppressed(state, &attacking_side_ref.get_other_side());
    let attacking_side = state.get_side(attacking_side_ref);
    match choice.move_id {
        Choices::COURTCHANGE => {
            let mut instruction_list = vec![];
            let courtchange_swaps = [
                PokemonSideCondition::Stealthrock,
                PokemonSideCondition::Spikes,
                PokemonSideCondition::ToxicSpikes,
                PokemonSideCondition::StickyWeb,
                PokemonSideCondition::Reflect,
                PokemonSideCondition::LightScreen,
                PokemonSideCondition::AuroraVeil,
                PokemonSideCondition::Tailwind,
                PokemonSideCondition::Mist,
                PokemonSideCondition::Safeguard,
                PokemonSideCondition::LuckyChant,
            ];

            for side in [SideReference::SideOne, SideReference::SideTwo] {
                for side_condition in courtchange_swaps {
                    let side_condition_num = state
                        .get_side_immutable(&side)
                        .get_side_condition(side_condition);
                    if side_condition_num > 0 {
                        instruction_list.push(Instruction::ChangeSideCondition(
                            ChangeSideConditionInstruction {
                                side_ref: side,
                                side_condition: side_condition,
                                amount: -1 * side_condition_num,
                            },
                        ));
                        instruction_list.push(Instruction::ChangeSideCondition(
                            ChangeSideConditionInstruction {
                                side_ref: side.get_other_side(),
                                side_condition: side_condition,
                                amount: side_condition_num,
                            },
                        ));
                    }
                }
            }
            state.apply_instructions(&instruction_list);
            for i in instruction_list {
                instructions.instruction_list.push(i)
            }
        }
        Choices::DEFOG if defender_ability != Abilities::GOODASGOLD => {
            if state.terrain.terrain_type != Terrain::NONE {
                set_terrain(state, Terrain::NONE, 0, instructions);
            }
            let side_condition_clears = [
                PokemonSideCondition::Stealthrock,
                PokemonSideCondition::Spikes,
                PokemonSideCondition::ToxicSpikes,
                PokemonSideCondition::StickyWeb,
                PokemonSideCondition::Reflect,
                PokemonSideCondition::LightScreen,
                PokemonSideCondition::AuroraVeil,
            ];

            for side in [SideReference::SideOne, SideReference::SideTwo] {
                #[cfg(feature = "doubles")]
                if choice.ally_target && side == *attacking_side_ref {
                    continue;
                }
                for side_condition in side_condition_clears {
                    let side_condition_num = state
                        .get_side_immutable(&side)
                        .get_side_condition(side_condition);
                    if side_condition_num > 0 {
                        let i = Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                            side_ref: side,
                            side_condition: side_condition,
                            amount: -1 * side_condition_num,
                        });
                        state.apply_one_instruction(&i);
                        instructions.instruction_list.push(i)
                    }
                }
            }
        }
        Choices::TIDYUP => {
            let side_condition_clears = [
                PokemonSideCondition::Stealthrock,
                PokemonSideCondition::Spikes,
                PokemonSideCondition::ToxicSpikes,
                PokemonSideCondition::StickyWeb,
            ];

            for side in [SideReference::SideOne, SideReference::SideTwo] {
                for side_condition in side_condition_clears {
                    let side_condition_num = state
                        .get_side_immutable(&side)
                        .get_side_condition(side_condition);
                    if side_condition_num > 0 {
                        let i = Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                            side_ref: side,
                            side_condition: side_condition,
                            amount: -1 * side_condition_num,
                        });
                        state.apply_one_instruction(&i);
                        instructions.instruction_list.push(i)
                    }
                }
            }
            if state
                .side_one
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSubstituteHealth(
                        ChangeSubsituteHealthInstruction {
                            side_ref: SideReference::SideOne,
                            health_change: -1 * state.side_one.substitute_health,
                        },
                    ));
                instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: SideReference::SideOne,
                            volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                        },
                    ));
                state.side_one.substitute_health = 0;
                state
                    .side_one
                    .volatile_statuses
                    .remove(&PokemonVolatileStatus::SUBSTITUTE);
            }
            if state
                .side_two
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSubstituteHealth(
                        ChangeSubsituteHealthInstruction {
                            side_ref: SideReference::SideTwo,
                            health_change: -1 * state.side_two.substitute_health,
                        },
                    ));
                instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: SideReference::SideTwo,
                            volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                        },
                    ));
                state.side_two.substitute_health = 0;
                state
                    .side_two
                    .volatile_statuses
                    .remove(&PokemonVolatileStatus::SUBSTITUTE);
            }
        }
        Choices::RAPIDSPIN | Choices::MORTALSPIN => {
            if attacking_side.side_conditions.stealth_rock > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: *attacking_side_ref,
                            side_condition: PokemonSideCondition::Stealthrock,
                            amount: -1 * attacking_side.side_conditions.stealth_rock,
                        },
                    ));
                attacking_side.side_conditions.stealth_rock = 0;
            }
            if attacking_side.side_conditions.spikes > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: *attacking_side_ref,
                            side_condition: PokemonSideCondition::Spikes,
                            amount: -1 * attacking_side.side_conditions.spikes,
                        },
                    ));
                attacking_side.side_conditions.spikes = 0;
            }
            if attacking_side.side_conditions.toxic_spikes > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: *attacking_side_ref,
                            side_condition: PokemonSideCondition::ToxicSpikes,
                            amount: -1 * attacking_side.side_conditions.toxic_spikes,
                        },
                    ));
                attacking_side.side_conditions.toxic_spikes = 0;
            }
            if attacking_side.side_conditions.sticky_web > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: *attacking_side_ref,
                            side_condition: PokemonSideCondition::StickyWeb,
                            amount: -1 * attacking_side.side_conditions.sticky_web,
                        },
                    ));
                attacking_side.side_conditions.sticky_web = 0;
            }
        }
        _ => {}
    }
}

fn deal_retaliation_damage(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    damage_amount: i16,
    instructions: &mut StateInstructions,
) {
    if forme_absorbs_hit(state, choice, attacking_side_ref) {
        break_blocking_forme(state, attacking_side_ref, instructions);
        return;
    }
    let target_ref = attacking_side_ref.get_other_side();
    instructions
        .instruction_list
        .push(Instruction::Damage(DamageInstruction {
            side_ref: target_ref,
            damage_amount,
        }));
    state.get_side(&target_ref).get_active().hp -= damage_amount;
}

pub(super) fn has_custom_hit(move_id: Choices) -> bool {
    matches!(
        move_id,
        Choices::PSYCHUP
            | Choices::POWERSWAP
            | Choices::GUARDSWAP
            | Choices::HEARTSWAP
            | Choices::TOPSYTURVY
            | Choices::SPECTRALTHIEF
            | Choices::POWERTRICK
            | Choices::POWERSHIFT
            | Choices::VENOMDRENCH
            | Choices::ROTOTILLER
            | Choices::FLOWERSHIELD
            | Choices::TAKEHEART
            | Choices::SOAK
            | Choices::MAGICPOWDER
            | Choices::REFLECTTYPE
            | Choices::CAMOUFLAGE
            | Choices::CONVERSION
            | Choices::SIMPLEBEAM
            | Choices::WORRYSEED
            | Choices::GEARUP
            | Choices::MAGNETICFLUX
            | Choices::ACUPRESSURE
            | Choices::SKILLSWAP
            | Choices::ROLEPLAY
            | Choices::ENTRAINMENT
            | Choices::DOODLE
    )
}

fn change_move_types(
    state: &mut State,
    target: SideReference,
    new_types: (PokemonType, PokemonType),
    ins: &mut StateInstructions,
) {
    let side = state.get_side_immutable(&target);
    let active = side.get_active_immutable();
    let fixed_type = if cfg!(feature = "gen4") {
        effective_ability_focused(state, &target) == Abilities::MULTITYPE
    } else {
        let species = active.id.to_string();
        species.starts_with("ARCEUS") || species.starts_with("SILVALLY")
    };
    if active.terastallized
        || fixed_type
        || active.types == new_types
        || new_types.0 == PokemonType::STELLAR
        || new_types.0 == PokemonType::TYPELESS
    {
        return;
    }
    let old_types = active.types;
    let marked = side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TYPECHANGE);
    let mark_type_change = active.transform_original.is_none() && new_types != active.base_types;
    push_and_apply(
        state,
        ins,
        Instruction::ChangeType(ChangeType {
            side_ref: target,
            old_types,
            new_types,
        }),
    );
    if mark_type_change && !marked {
        push_and_apply(
            state,
            ins,
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: target,
                volatile_status: PokemonVolatileStatus::TYPECHANGE,
            }),
        );
    } else if marked && !mark_type_change {
        push_and_apply(
            state,
            ins,
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: target,
                volatile_status: PokemonVolatileStatus::TYPECHANGE,
            }),
        );
    }
}

pub(super) fn random_hit_effects(
    state: &mut State,
    choice: &Choice,
    user: SideReference,
    target: SideReference,
) -> Option<Vec<StateInstructions>> {
    let side = state.get_side_immutable(&target);
    let active = side.get_active_immutable();
    let mut effects = Vec::new();
    match choice.move_id {
        Choices::ACUPRESSURE => {
            if !cfg!(feature = "gen4")
                || !side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SUBSTITUTE)
            {
                for stat in ALL_BOOST_STATS {
                    if state
                        .get_side_immutable(&target)
                        .get_boost_from_boost_enum(&stat)
                        < 6
                    {
                        let mut effect = StateInstructions::default();
                        apply_boost_focused(state, &stat, &2, &user, &target, &mut effect);
                        state.reverse_instructions(&effect.instruction_list);
                        effects.push(effect);
                    }
                }
            }
        }
        Choices::CONVERSION if cfg!(any(feature = "gen4", feature = "gen5")) => {
            let types: Vec<_> = (&active.moves)
                .into_iter()
                .filter_map(|mv| {
                    if matches!(mv.id, Choices::CONVERSION | Choices::NONE)
                        || (cfg!(feature = "gen4") && mv.id == Choices::CURSE)
                    {
                        return None;
                    }
                    let move_type = MOVES[&mv.id].move_type;
                    (!active.has_type(&move_type)).then_some(move_type)
                })
                .collect();
            for move_type in types {
                let mut effect = StateInstructions::default();
                change_move_types(state, user, (move_type, PokemonType::TYPELESS), &mut effect);
                state.reverse_instructions(&effect.instruction_list);
                effects.push(effect);
            }
        }
        _ => return None,
    }
    if effects.is_empty() {
        effects.push(StateInstructions::default());
    }
    let weight = 1.0 / effects.len() as f32;
    for effect in &mut effects {
        effect.update_percentage(weight);
    }
    Some(effects)
}

pub(super) fn swap_raw_attack_and_defense(
    state: &mut State,
    side_ref: SideReference,
    ins: &mut StateInstructions,
) {
    let pokemon = state.get_side_immutable(&side_ref).get_active_immutable();
    let amount = pokemon.defense - pokemon.attack;
    if amount != 0 {
        push_and_apply(
            state,
            ins,
            Instruction::ChangeAttack(ChangeStatInstruction { side_ref, amount }),
        );
        push_and_apply(
            state,
            ins,
            Instruction::ChangeDefense(ChangeStatInstruction {
                side_ref,
                amount: -amount,
            }),
        );
    }
}

pub(super) fn boost_grass_target(
    state: &mut State,
    move_id: Choices,
    user: SideReference,
    target: SideReference,
    ins: &mut StateInstructions,
) {
    let active = state.get_side_immutable(&target).get_active_immutable();
    if active.hp == 0 || !active.has_type(&PokemonType::GRASS) {
        return;
    }
    if move_id == Choices::FLOWERSHIELD {
        apply_boost_focused(
            state,
            &PokemonBoostableStat::Defense,
            &1,
            &user,
            &target,
            ins,
        );
    } else if active_is_grounded(state, &target) {
        for stat in [
            PokemonBoostableStat::Attack,
            PokemonBoostableStat::SpecialAttack,
        ] {
            apply_boost_focused(state, &stat, &1, &user, &target, ins);
        }
    }
}

pub(super) fn apply_custom_hit(
    state: &mut State,
    choice: &Choice,
    user: SideReference,
    ins: &mut StateInstructions,
) {
    use PokemonBoostableStat::{Attack, Defense, SpecialAttack, SpecialDefense, Speed};
    use PokemonType::*;

    let target = user.get_other_side();
    #[cfg(feature = "doubles")]
    let doubles = is_doubles_state(state);
    #[cfg(not(feature = "doubles"))]
    let doubles = false;
    let (source, recipient) = state.get_both_sides_immutable(&user);
    match choice.move_id {
        Choices::PSYCHUP => {
            let (source, recipient) = state.get_both_sides(&user);
            for stat in ALL_BOOST_STATS {
                set_boost_direct(
                    source,
                    doubles,
                    user,
                    stat,
                    recipient.get_boost_from_boost_enum(&stat),
                    ins,
                );
            }
            if !cfg!(any(feature = "gen4", feature = "gen5")) {
                copy_crit_volatiles(source, &user, &recipient.volatile_statuses, ins);
            }
        }
        Choices::POWERSWAP | Choices::GUARDSWAP | Choices::HEARTSWAP => {
            let stats: &[PokemonBoostableStat] = match choice.move_id {
                Choices::POWERSWAP => &[Attack, SpecialAttack],
                Choices::GUARDSWAP => &[Defense, SpecialDefense],
                _ => &ALL_BOOST_STATS,
            };
            let (source, recipient) = state.get_both_sides(&user);
            let source_stages: Vec<_> = stats
                .iter()
                .map(|stat| source.get_boost_from_boost_enum(stat))
                .collect();
            let target_stages: Vec<_> = stats
                .iter()
                .map(|stat| recipient.get_boost_from_boost_enum(stat))
                .collect();
            let to_source = (source, user, target_stages);
            let to_target = (recipient, target, source_stages);
            let order = if choice.move_id == Choices::HEARTSWAP {
                [to_target, to_source]
            } else {
                [to_source, to_target]
            };
            for (side, side_ref, stages) in order {
                for (&stat, stage) in stats.iter().zip(stages) {
                    set_boost_direct(side, doubles, side_ref, stat, stage, ins);
                }
            }
        }
        Choices::TOPSYTURVY => {
            let recipient = state.get_side(&target);
            for stat in ALL_BOOST_STATS {
                let old = recipient.get_boost_from_boost_enum(&stat);
                set_boost_direct(recipient, doubles, target, stat, -old, ins);
            }
        }
        Choices::SPECTRALTHIEF => {
            let positive =
                ALL_BOOST_STATS.map(|stat| recipient.get_boost_from_boost_enum(&stat).max(0));
            for (stat, stage) in ALL_BOOST_STATS
                .iter()
                .copied()
                .zip(positive)
                .filter(|(_, stage)| *stage > 0)
            {
                apply_boost_focused(state, &stat, &stage, &user, &user, ins);
            }
            let recipient = state.get_side(&target);
            for (stat, stage) in ALL_BOOST_STATS.iter().copied().zip(positive) {
                if stage > 0 {
                    set_boost_direct(recipient, doubles, target, stat, 0, ins);
                }
            }
        }
        Choices::POWERTRICK | Choices::POWERSHIFT => {
            let volatile_status = if choice.move_id == Choices::POWERTRICK {
                PokemonVolatileStatus::POWERTRICK
            } else {
                PokemonVolatileStatus::POWERSHIFT
            };
            let instruction = if source.volatile_statuses.contains(&volatile_status) {
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: user,
                    volatile_status,
                })
            } else {
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: user,
                    volatile_status,
                })
            };
            push_and_apply(state, ins, instruction);
            swap_raw_attack_and_defense(state, user, ins);
        }
        Choices::VENOMDRENCH => {
            if matches!(
                recipient.get_active_immutable().status,
                PokemonStatus::POISON | PokemonStatus::TOXIC
            ) {
                for stat in [Attack, SpecialAttack, Speed] {
                    apply_boost_focused(state, &stat, &-1, &user, &target, ins);
                }
            }
        }
        Choices::ROTOTILLER | Choices::FLOWERSHIELD => {
            for side_ref in [user, target] {
                boost_grass_target(state, choice.move_id, user, side_ref, ins);
            }
        }
        Choices::TAKEHEART => {
            for stat in [SpecialAttack, SpecialDefense] {
                apply_boost_focused(state, &stat, &1, &user, &user, ins);
            }
            let side = state.get_side(&user);
            if side.get_active_immutable().status != PokemonStatus::NONE {
                add_remove_status_instructions(ins, side.active_index, user, side);
            }
        }
        Choices::SOAK => {
            if choice.heal.is_none() && choice.boost.is_none() {
                change_move_types(state, target, (WATER, TYPELESS), ins);
            }
        }
        Choices::MAGICPOWDER => change_move_types(state, target, (PSYCHIC, TYPELESS), ins),
        Choices::REFLECTTYPE => {
            let pokemon = recipient.get_active_immutable();
            let mut types = if pokemon.terastallized && pokemon.tera_type != STELLAR {
                (pokemon.tera_type, TYPELESS)
            } else {
                pokemon.types
            };
            if recipient
                .volatile_statuses
                .contains(&PokemonVolatileStatus::ROOST)
            {
                if types.0 == FLYING {
                    types.0 = TYPELESS;
                }
                if types.1 == FLYING {
                    types.1 = TYPELESS;
                }
                if types == (TYPELESS, TYPELESS) && !cfg!(feature = "gen4") {
                    types.0 = NORMAL;
                }
            }
            if types.0 == TYPELESS {
                types = (types.1, TYPELESS);
            }
            change_move_types(state, user, types, ins);
        }
        Choices::CAMOUFLAGE => {
            let move_type = if cfg!(feature = "gen4") {
                NORMAL
            } else if cfg!(feature = "gen5") {
                GROUND
            } else {
                match state.get_terrain() {
                    Terrain::ELECTRICTERRAIN => ELECTRIC,
                    Terrain::GRASSYTERRAIN => GRASS,
                    Terrain::MISTYTERRAIN => FAIRY,
                    Terrain::PSYCHICTERRAIN => PSYCHIC,
                    _ => NORMAL,
                }
            };
            if !cfg!(feature = "gen4") || !source.get_active_immutable().has_type(&move_type) {
                change_move_types(state, user, (move_type, TYPELESS), ins);
            }
        }
        Choices::CONVERSION => {
            let first = source.get_active_immutable().moves[&PokemonMoveIndex::M0].id;
            let move_type = MOVES[&first].move_type;
            if !source.get_active_immutable().has_type(&move_type) {
                change_move_types(state, user, (move_type, TYPELESS), ins);
            }
        }
        Choices::GEARUP | Choices::MAGNETICFLUX => {
            if matches!(
                effective_ability_focused(state, &user),
                Abilities::PLUS | Abilities::MINUS
            ) {
                let stats = if choice.move_id == Choices::GEARUP {
                    [Attack, SpecialAttack]
                } else {
                    [Defense, SpecialDefense]
                };
                for stat in stats {
                    apply_boost_focused(state, &stat, &1, &user, &user, ins);
                }
            }
        }
        _ => apply_ability_move(state, choice, user, ins),
    }
}

pub fn choice_special_effect(
    state: &mut State,
    choice: &mut Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state)
        && choice_special_effect_doubles(state, choice, attacking_side_ref, instructions)
    {
        return;
    }
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
    match choice.move_id {
        Choices::TRANSFORM => {
            super::abilities::transform_focused(state, attacking_side_ref, instructions);
        }
        Choices::BELLYDRUM => {
            let boost_amount = 6 - attacking_side.attack_boost;
            let attacker = attacking_side.get_active();
            if attacker.hp > attacker.maxhp / 2 {
                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: *attacking_side_ref,
                        damage_amount: attacker.maxhp / 2,
                    }));
                instructions
                    .instruction_list
                    .push(Instruction::Boost(BoostInstruction {
                        side_ref: *attacking_side_ref,
                        stat: PokemonBoostableStat::Attack,
                        amount: boost_amount,
                    }));
                attacker.hp -= attacker.maxhp / 2;
                attacking_side.attack_boost = 6;
            }
        }
        Choices::COUNTER => {
            if defending_side.damage_dealt.move_category == MoveCategory::Physical
                && !defending_side
                    .get_active_immutable()
                    .has_type(&PokemonType::GHOST)
            {
                let damage_amount = cmp::min(
                    defending_side.damage_dealt.damage * 2,
                    defending_side.get_active_immutable().hp,
                );
                if damage_amount > 0 {
                    deal_retaliation_damage(
                        state,
                        choice,
                        attacking_side_ref,
                        damage_amount,
                        instructions,
                    );
                }
            }
        }
        Choices::MIRRORCOAT => {
            if defending_side.damage_dealt.move_category == MoveCategory::Special
                && !defending_side
                    .get_active_immutable()
                    .has_type(&PokemonType::DARK)
            {
                let damage_amount = cmp::min(
                    defending_side.damage_dealt.damage * 2,
                    defending_side.get_active_immutable().hp,
                );
                if damage_amount > 0 {
                    deal_retaliation_damage(
                        state,
                        choice,
                        attacking_side_ref,
                        damage_amount,
                        instructions,
                    );
                }
            }
        }
        Choices::METALBURST | Choices::COMEUPPANCE => {
            if defending_side.damage_dealt.move_category != MoveCategory::Status
                && !defending_side.damage_dealt.hit_substitute
                && !choice.first_move
            {
                let damage_amount = cmp::min(
                    (defending_side.damage_dealt.damage * 3) / 2,
                    defending_side.get_active_immutable().hp,
                );
                if damage_amount > 0 {
                    deal_retaliation_damage(
                        state,
                        choice,
                        attacking_side_ref,
                        damage_amount,
                        instructions,
                    );
                }
            }
        }
        Choices::WISH => {
            if attacking_side.wish.0 == 0 {
                let previous_wish_amount = attacking_side.wish.1;
                instructions.instruction_list.push(Instruction::ChangeWish(
                    ChangeWishInstruction {
                        side_ref: *attacking_side_ref,
                        wish_amount_change: attacking_side.get_active_immutable().maxhp / 2
                            - previous_wish_amount,
                    },
                ));
                attacking_side.wish = (2, attacking_side.get_active_immutable().maxhp / 2);
            }
        }
        Choices::REFRESH => {
            let active_index = attacking_side.active_index;
            let active_pkmn = attacking_side.get_active();
            if active_pkmn.status != PokemonStatus::NONE {
                add_remove_status_instructions(
                    instructions,
                    active_index,
                    *attacking_side_ref,
                    attacking_side,
                );
            }
        }
        Choices::HEALBELL | Choices::AROMATHERAPY => {
            for pkmn_index in pokemon_index_iter() {
                if attacking_side.pokemon[pkmn_index].status != PokemonStatus::NONE {
                    add_remove_status_instructions(
                        instructions,
                        pkmn_index,
                        *attacking_side_ref,
                        attacking_side,
                    );
                }
            }
        }
        Choices::HAZE => {
            state.reset_boosts(&SideReference::SideOne, &mut instructions.instruction_list);
            state.reset_boosts(&SideReference::SideTwo, &mut instructions.instruction_list);
        }
        Choices::REST => {
            let electric_terrain_active = state.terrain_is_active(&Terrain::ELECTRICTERRAIN);
            let attacking_side = state.get_side(attacking_side_ref);
            let active_index = attacking_side.active_index;
            let active_pkmn = attacking_side.get_active();
            if active_pkmn.status != PokemonStatus::SLEEP && !electric_terrain_active {
                let heal_amount = active_pkmn.maxhp - active_pkmn.hp;
                instructions
                    .instruction_list
                    .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: *attacking_side_ref,
                        pokemon_index: active_index,
                        old_status: active_pkmn.status,
                        new_status: PokemonStatus::SLEEP,
                    }));
                instructions
                    .instruction_list
                    .push(Instruction::SetRestTurns(SetSleepTurnsInstruction {
                        side_ref: *attacking_side_ref,
                        pokemon_index: active_index,
                        new_turns: 3,
                        previous_turns: active_pkmn.rest_turns,
                    }));
                instructions
                    .instruction_list
                    .push(Instruction::Heal(HealInstruction {
                        side_ref: *attacking_side_ref,
                        heal_amount,
                    }));
                active_pkmn.hp = active_pkmn.maxhp;
                active_pkmn.status = PokemonStatus::SLEEP;
                active_pkmn.rest_turns = 3;
            }
        }
        Choices::TRICKROOM => {
            let currently_active = state.trick_room.active;
            let instruction = Instruction::ToggleTrickRoom(ToggleTrickRoomInstruction {
                currently_active,
                new_trickroom_turns_remaining: if currently_active { 0 } else { 5 },
                previous_trickroom_turns_remaining: state.trick_room.turns_remaining,
            });
            push_and_apply(state, instructions, instruction);
        }
        Choices::PAINSPLIT => {
            if !defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
            {
                let target_hp = (attacking_side.get_active_immutable().hp
                    + defending_side.get_active_immutable().hp)
                    / 2;
                let attacker_hp = cmp::min(target_hp, attacking_side.get_active_immutable().maxhp);
                let defender_hp = cmp::min(target_hp, defending_side.get_active_immutable().maxhp);
                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: *attacking_side_ref,
                        damage_amount: attacking_side.get_active_immutable().hp - attacker_hp,
                    }));
                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: attacking_side_ref.get_other_side(),
                        damage_amount: defending_side.get_active_immutable().hp - defender_hp,
                    }));

                attacking_side.get_active().hp = attacker_hp;
                defending_side.get_active().hp = defender_hp;
            }
        }
        Choices::SUBSTITUTE | Choices::SHEDTAIL => {
            if attacking_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
            {
                return;
            }
            let sub_current_health = attacking_side.substitute_health;
            let active_pkmn = attacking_side.get_active();
            let sub_target_health = active_pkmn.maxhp / 4;
            let pkmn_health_reduction = if choice.move_id == Choices::SHEDTAIL {
                active_pkmn.maxhp / 2
            } else {
                sub_target_health
            };
            if active_pkmn.hp > pkmn_health_reduction {
                if choice.move_id == Choices::SHEDTAIL {
                    choice.flags.pivot = true;
                }

                let damage_instruction = Instruction::Damage(DamageInstruction {
                    side_ref: attacking_side_ref.clone(),
                    damage_amount: pkmn_health_reduction,
                });
                let set_sub_health_instruction =
                    Instruction::ChangeSubstituteHealth(ChangeSubsituteHealthInstruction {
                        side_ref: attacking_side_ref.clone(),
                        health_change: sub_target_health - sub_current_health,
                    });
                let apply_vs_instruction =
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: attacking_side_ref.clone(),
                        volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                    });
                active_pkmn.hp -= pkmn_health_reduction;
                attacking_side.substitute_health = sub_target_health;
                attacking_side
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::SUBSTITUTE);
                instructions.instruction_list.push(damage_instruction);
                instructions
                    .instruction_list
                    .push(set_sub_health_instruction);
                instructions.instruction_list.push(apply_vs_instruction);
            }
        }
        Choices::PERISHSONG => {
            for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
                let ability = ability_unless_singles_suppressed(state, &side_ref);
                let side = state.get_side(&side_ref);
                let pkmn = side.get_active();
                if pkmn.hp != 0
                    && ability != Abilities::SOUNDPROOF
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
        Choices::TRICK | Choices::SWITCHEROO => {
            #[cfg(feature = "doubles")]
            let doubles_sticky_hold = is_doubles_state(state).then(|| {
                effective_ability_focused(state, &attacking_side_ref.get_other_side())
                    == Abilities::STICKYHOLD
            });
            let defender_ability =
                ability_unless_singles_suppressed(state, &attacking_side_ref.get_other_side());
            let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
            let defender_has_sub = defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE);
            let attacker = attacking_side.get_active();
            let defender = defending_side.get_active();
            let attacker_item = attacker.item;
            let defender_item = defender.item;
            #[cfg(feature = "doubles")]
            let removable = match doubles_sticky_hold {
                Some(sticky_hold) => {
                    !sticky_hold && !defender.item_is_permanent() && !attacker.item_is_permanent()
                }
                None => defender.item_can_be_removed_with(defender_ability),
            };
            #[cfg(not(feature = "doubles"))]
            let removable = defender.item_can_be_removed_with(defender_ability);
            if !removable || defender_has_sub {
                return;
            }
            if attacker_item != defender_item {
                change_held_item(state, *attacking_side_ref, defender_item, instructions);
                change_held_item(
                    state,
                    attacking_side_ref.get_other_side(),
                    attacker_item,
                    instructions,
                );
            } else {
                release_choice_lock(state, attacking_side_ref, attacker_item, instructions);
                release_choice_lock(
                    state,
                    &attacking_side_ref.get_other_side(),
                    defender_item,
                    instructions,
                );
            }
            lock_received_choice_item(state, attacking_side_ref, choice, instructions);
        }
        Choices::SUNNYDAY => {
            if state.weather.weather_type != Weather::SUN
                && !state.weather.strong_winds_block_weather()
            {
                set_weather_from(state, Weather::SUN, 5, *attacking_side_ref, instructions);
            }
        }
        Choices::RAINDANCE => {
            if state.weather.weather_type != Weather::RAIN
                && !state.weather.strong_winds_block_weather()
            {
                set_weather_from(state, Weather::RAIN, 5, *attacking_side_ref, instructions);
            }
        }
        Choices::SANDSTORM => {
            if state.weather.weather_type != Weather::SAND
                && !state.weather.strong_winds_block_weather()
            {
                set_weather_from(state, Weather::SAND, 5, *attacking_side_ref, instructions);
            }
        }
        Choices::HAIL => {
            if state.weather.weather_type != Weather::HAIL
                && !state.weather.strong_winds_block_weather()
            {
                set_weather_from(state, Weather::HAIL, 5, *attacking_side_ref, instructions);
            }
        }
        Choices::SNOWSCAPE | Choices::CHILLYRECEPTION => {
            if state.weather.weather_type != Weather::SNOW
                && !state.weather.strong_winds_block_weather()
            {
                set_weather_from(state, Weather::SNOW, 5, *attacking_side_ref, instructions);
            }
        }
        Choices::ELECTRICTERRAIN => {
            if state.terrain.terrain_type != Terrain::ELECTRICTERRAIN {
                set_terrain_from(
                    state,
                    Terrain::ELECTRICTERRAIN,
                    *attacking_side_ref,
                    instructions,
                );
            }
        }
        Choices::GRASSYTERRAIN => {
            if state.terrain.terrain_type != Terrain::GRASSYTERRAIN {
                set_terrain_from(
                    state,
                    Terrain::GRASSYTERRAIN,
                    *attacking_side_ref,
                    instructions,
                );
            }
        }
        Choices::PSYCHICTERRAIN => {
            if state.terrain.terrain_type != Terrain::PSYCHICTERRAIN {
                set_terrain_from(
                    state,
                    Terrain::PSYCHICTERRAIN,
                    *attacking_side_ref,
                    instructions,
                );
            }
        }
        Choices::MISTYTERRAIN => {
            if state.terrain.terrain_type != Terrain::MISTYTERRAIN {
                set_terrain_from(
                    state,
                    Terrain::MISTYTERRAIN,
                    *attacking_side_ref,
                    instructions,
                );
            }
        }
        _ => {}
    }
}

pub fn starts_charging(choice: &Choice, attacking_side: &Side) -> bool {
    choice.flags.charge
        && !attacking_side
            .volatile_statuses
            .contains(&charge_choice_to_volatile(&choice.move_id))
}

pub fn charge_choice_to_volatile(choice: &Choices) -> PokemonVolatileStatus {
    match choice {
        Choices::BOUNCE => PokemonVolatileStatus::BOUNCE,
        Choices::DIG => PokemonVolatileStatus::DIG,
        Choices::DIVE => PokemonVolatileStatus::DIVE,
        Choices::FLY => PokemonVolatileStatus::FLY,
        Choices::FREEZESHOCK => PokemonVolatileStatus::FREEZESHOCK,
        Choices::GEOMANCY => PokemonVolatileStatus::GEOMANCY,
        Choices::ICEBURN => PokemonVolatileStatus::ICEBURN,
        Choices::METEORBEAM => PokemonVolatileStatus::METEORBEAM,
        Choices::ELECTROSHOT => PokemonVolatileStatus::ELECTROSHOT,
        Choices::PHANTOMFORCE => PokemonVolatileStatus::PHANTOMFORCE,
        Choices::RAZORWIND => PokemonVolatileStatus::RAZORWIND,
        Choices::SHADOWFORCE => PokemonVolatileStatus::SHADOWFORCE,
        Choices::SKULLBASH => PokemonVolatileStatus::SKULLBASH,
        Choices::SKYATTACK => PokemonVolatileStatus::SKYATTACK,
        Choices::SKYDROP => PokemonVolatileStatus::SKYDROP,
        Choices::SOLARBEAM => PokemonVolatileStatus::SOLARBEAM,
        Choices::SOLARBLADE => PokemonVolatileStatus::SOLARBLADE,
        _ => {
            panic!("Invalid choice for charge: {:?}", choice)
        }
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn doubles_move_priority(move_id: Choices) -> Option<i8> {
    match move_id {
        Choices::FOLLOWME | Choices::RAGEPOWDER
            if cfg!(any(feature = "gen4", feature = "gen5")) =>
        {
            Some(3)
        }
        Choices::ALLYSWITCH if cfg!(any(feature = "gen5", feature = "gen6")) => Some(1),
        Choices::EXTREMESPEED | Choices::FAKEOUT if cfg!(feature = "gen4") => Some(1),
        _ => None,
    }
}

#[cfg(feature = "doubles")]
pub fn expanding_force_is_spread(state: &mut State, actor: &BattlePosition) -> bool {
    state.terrain_is_active(&Terrain::PSYCHICTERRAIN)
        && state.active_at(actor).is_some()
        && with_focus(state, actor, |state| {
            doubles_active_is_grounded(state, &actor.side)
        })
}

#[cfg(feature = "doubles")]
fn modify_choice_doubles(
    state: &State,
    attacker_choice: &mut Choice,
    attacking_side_ref: &SideReference,
) {
    let def_ref = attacking_side_ref.get_other_side();
    let defending_side = state.get_side_immutable(&def_ref);
    let attacking_side = state.get_side_immutable(attacking_side_ref);
    match attacker_choice.move_id {
        Choices::FOCUSENERGY
            if attacking_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::DRAGONCHEER1)
                || attacking_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::DRAGONCHEER2) =>
        {
            attacker_choice.volatile_status = None;
        }
        Choices::DRAGONCHEER => {
            attacker_choice.base_power = 0.0;
            attacker_choice.accuracy = f32::INFINITY;
            use PokemonVolatileStatus as V;
            let statuses = &defending_side.volatile_statuses;
            let target = defending_side.get_active_immutable();
            let dragon = if target.terastallized && target.tera_type != PokemonType::STELLAR {
                target.tera_type == PokemonType::DRAGON
            } else {
                target.types.0 == PokemonType::DRAGON || target.types.1 == PokemonType::DRAGON
            };
            attacker_choice.volatile_status = if statuses.contains(&V::FOCUSENERGY)
                || statuses.contains(&V::DRAGONCHEER1)
                || statuses.contains(&V::DRAGONCHEER2)
            {
                None
            } else {
                Some(VolatileStatus {
                    target: MoveTarget::Opponent,
                    volatile_status: if dragon {
                        V::DRAGONCHEER2
                    } else {
                        V::DRAGONCHEER1
                    },
                })
            };
        }
        Choices::HEALINGWISH | Choices::LUNARDANCE => {
            attacker_choice.side_condition = None;
            attacker_choice.heal = MOVES[&Choices::HEALINGWISH].heal.clone();
        }
        Choices::HELPINGHAND => {
            attacker_choice.accuracy = f32::INFINITY;
            if !attacker_choice.first_move {
                attacker_choice.remove_all_effects();
            }
        }
        Choices::DECORATE => {
            attacker_choice.accuracy = f32::INFINITY;
            if defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
                && effective_ability_focused(state, attacking_side_ref) != Abilities::INFILTRATOR
            {
                attacker_choice.remove_all_effects();
            }
        }
        Choices::COACHING
        | Choices::AROMATICMIST
        | Choices::HEALPULSE
        | Choices::FLORALHEALING
        | Choices::LIFEDEW
        | Choices::JUNGLEHEALING
        | Choices::HOWL
        | Choices::GEARUP
        | Choices::MAGNETICFLUX
        | Choices::SKILLSWAP
        | Choices::ROLEPLAY
        | Choices::TAILWIND
        | Choices::TRICKROOM
        | Choices::CLEARSMOG => {
            attacker_choice.accuracy = f32::INFINITY;
        }
        Choices::BESTOW => {
            attacker_choice.accuracy = f32::INFINITY;
            #[cfg(feature = "gen5")]
            {
                attacker_choice.flags.protect = true;
            }
        }
        #[cfg(feature = "gen4")]
        Choices::BEATUP => {
            attacker_choice.move_type = PokemonType::TYPELESS;
        }
        Choices::POLLENPUFF if attacker_choice.category == MoveCategory::Status => {
            let blocked_gen7_sub = cfg!(feature = "gen7")
                && defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SUBSTITUTE)
                && effective_ability_focused(state, attacking_side_ref) != Abilities::INFILTRATOR;
            if defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::HEALBLOCK)
                || blocked_gen7_sub
            {
                attacker_choice.heal = None;
            }
        }
        Choices::MILKDRINK => {
            attacker_choice.accuracy = f32::INFINITY;
            if attacker_choice
                .heal
                .as_ref()
                .is_some_and(|h| h.target == MoveTarget::Opponent)
                && defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::HEALBLOCK)
            {
                attacker_choice.heal = None;
            }
        }
        _ => {}
    }

    let attacking_ability = effective_ability_focused(state, attacking_side_ref);
    if !ignores_target_ability_with(attacking_ability, attacker_choice, &Abilities::AROMAVEIL) {
        if let Some(vs) = &attacker_choice.volatile_status {
            if vs.target == MoveTarget::Opponent
                && veil_blocks_volatile(state, &def_ref, vs.volatile_status)
            {
                attacker_choice.volatile_status = None;
            }
        }
        if let Some(secondaries) = &mut attacker_choice.secondaries {
            secondaries.retain(|sec| {
                !(sec.target == MoveTarget::Opponent
                    && matches!(
                        sec.effect,
                        Effect::VolatileStatus(vs) if veil_blocks_volatile(state, &def_ref, vs)
                    ))
            });
        }
    }
}

fn ability_fail_skill_swap(ability: Abilities) -> bool {
    if ability == Abilities::GULPMISSILE {
        return cfg!(feature = "gen8");
    }
    ability_fail_role_play(ability)
        && !matches!(
            ability,
            Abilities::FLOWERGIFT
                | Abilities::FORECAST
                | Abilities::IMPOSTER
                | Abilities::POWEROFALCHEMY
                | Abilities::RECEIVER
                | Abilities::TERASHELL
                | Abilities::TRACE
        )
}

fn ability_fail_role_play(ability: Abilities) -> bool {
    ability_cant_suppress(ability)
        || matches!(
            ability,
            Abilities::NONE
                | Abilities::NOABILITY
                | Abilities::COMMANDER
                | Abilities::ILLUSION
                | Abilities::EMBODYASPECT
                | Abilities::EMBODYASPECTCORNERSTONE
                | Abilities::EMBODYASPECTHEARTHFLAME
                | Abilities::EMBODYASPECTTEAL
                | Abilities::EMBODYASPECTWELLSPRING
                | Abilities::FLOWERGIFT
                | Abilities::FORECAST
                | Abilities::HUNGERSWITCH
                | Abilities::IMPOSTER
                | Abilities::NEUTRALIZINGGAS
                | Abilities::POISONPUPPETEER
                | Abilities::POWEROFALCHEMY
                | Abilities::PROTOSYNTHESIS
                | Abilities::QUARKDRIVE
                | Abilities::RECEIVER
                | Abilities::TERAFORMZERO
                | Abilities::TERASHELL
                | Abilities::TRACE
                | Abilities::WONDERGUARD
        )
}

pub(crate) fn trigger_ability_start_focused(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let ability = effective_ability_focused(state, side_ref);
    if matches!(
        ability,
        Abilities::NONE | Abilities::NOABILITY | Abilities::IMPOSTER
    ) && state
        .get_side_immutable(side_ref)
        .get_active_immutable()
        .ability
        != Abilities::SUPREMEOVERLORD
    {
        return;
    }
    ability_on_switch_in(state, side_ref, instructions);
}

fn set_ability_focused(
    state: &mut State,
    side_ref: &SideReference,
    new_ability: Abilities,
    instructions: &mut StateInstructions,
) {
    let old_ability = state
        .get_side_immutable(side_ref)
        .get_active_immutable()
        .ability;
    if old_ability == Abilities::SLOWSTART {
        remove_slow_start(state.get_side(side_ref), *side_ref, instructions);
    }
    if old_ability == new_ability {
        return;
    }
    push_and_apply(
        state,
        instructions,
        Instruction::ChangeAbility(ChangeAbilityInstruction {
            side_ref: *side_ref,
            ability_change: new_ability as i16 - old_ability as i16,
        }),
    );
    if old_ability == Abilities::UNBURDEN {
        remove_unburden(state.get_side(side_ref), *side_ref, instructions);
    }
    forget_supreme_overlord_fallen(state.get_side(side_ref), *side_ref, instructions);
}

fn ability_change_allowed(state: &State, target: SideReference) -> bool {
    let side = state.get_side_immutable(&target);
    let pokemon = side.get_active_immutable();
    pokemon.hp > 0
        && (cfg!(any(
            feature = "gen4",
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8"
        )) || pokemon.item != Items::ABILITYSHIELD
            || side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::EMBARGO))
}

fn apply_ability_move(
    state: &mut State,
    choice: &Choice,
    user: SideReference,
    ins: &mut StateInstructions,
) {
    let target = user.get_other_side();
    let (source, recipient) = state.get_both_sides_immutable(&user);
    let source_ability = source.get_active_immutable().ability;
    let target_ability = recipient.get_active_immutable().ability;
    #[cfg(feature = "doubles")]
    let allied = choice.ally_target;
    #[cfg(not(feature = "doubles"))]
    let allied = false;
    match choice.move_id {
        Choices::SKILLSWAP => {
            if ability_fail_skill_swap(source_ability)
                || ability_fail_skill_swap(target_ability)
                || !ability_change_allowed(state, user)
                || !ability_change_allowed(state, target)
                || (cfg!(any(feature = "gen4", feature = "gen5"))
                    && source_ability == target_ability)
            {
                return;
            }
            set_ability_focused(state, &user, target_ability, ins);
            set_ability_focused(state, &target, source_ability, ins);
            if allied && source_ability == target_ability {
                push_and_apply(
                    state,
                    ins,
                    Instruction::ChangeAbility(ChangeAbilityInstruction {
                        side_ref: user,
                        ability_change: 0,
                    }),
                );
            }
            #[cfg(feature = "doubles")]
            if is_doubles_state(state)
                && [source_ability, target_ability].contains(&Abilities::TRACE)
            {
                return;
            }
            if !allied {
                trigger_ability_start_focused(state, &target, ins);
                trigger_ability_start_focused(state, &user, ins);
            }
        }
        Choices::DOODLE => {
            if ability_fail_role_play(target_ability) {
                return;
            }
            change_ability_by_move(state, user, target_ability, false, ins);
            #[cfg(feature = "doubles")]
            if is_doubles_state(state) {
                let partner = BattlePosition {
                    side: user,
                    slot: 1,
                };
                focused(state, ins, &partner, |state, ins| {
                    if state.get_side_immutable(&user).slot_b.is_some() {
                        change_ability_by_move(state, user, target_ability, false, ins);
                    }
                });
            }
        }
        Choices::ROLEPLAY if !ability_fail_role_play(target_ability) => {
            change_ability_by_move(state, user, target_ability, allied, ins);
        }
        Choices::ENTRAINMENT
            if (!ability_fail_role_play(source_ability)
                || source_ability == Abilities::WONDERGUARD)
                && target_ability != Abilities::TRUANT =>
        {
            change_ability_by_move(state, target, source_ability, allied, ins);
        }
        Choices::SIMPLEBEAM | Choices::WORRYSEED if target_ability != Abilities::TRUANT => {
            let new_ability = if choice.move_id == Choices::SIMPLEBEAM {
                Abilities::SIMPLE
            } else {
                Abilities::INSOMNIA
            };
            if change_ability_by_move(state, target, new_ability, allied, ins)
                && new_ability == Abilities::INSOMNIA
            {
                let side = state.get_side(&target);
                if side.get_active_immutable().status == PokemonStatus::SLEEP {
                    add_remove_status_instructions(ins, side.active_index, target, side);
                }
            }
        }
        _ => {}
    }
}

fn change_ability_by_move(
    state: &mut State,
    target: SideReference,
    new_ability: Abilities,
    allied: bool,
    ins: &mut StateInstructions,
) -> bool {
    let old = state
        .get_side_immutable(&target)
        .get_active_immutable()
        .ability;
    if old == new_ability
        || ability_cant_suppress(old)
        || ability_cant_suppress(new_ability)
        || !ability_change_allowed(state, target)
    {
        return false;
    }
    #[cfg(feature = "doubles")]
    let doubles = is_doubles_state(state);
    #[cfg(not(feature = "doubles"))]
    let doubles = false;
    if !doubles && old == Abilities::NEUTRALIZINGGAS {
        super::abilities::neutralizing_gas_switches_out(state, target, ins);
    }
    set_ability_focused(state, &target, new_ability, ins);
    if !allied {
        #[cfg(feature = "doubles")]
        if doubles && old == Abilities::NEUTRALIZINGGAS {
            neutralizing_gas_on_end(
                state,
                &BattlePosition {
                    side: target,
                    slot: 0,
                },
                ins,
            );
        }
        trigger_ability_start_focused(state, &target, ins);
    }
    true
}

#[cfg(feature = "doubles")]
fn heal_target_doubles(
    state: &mut State,
    target_side_ref: &SideReference,
    amount: i32,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side(target_side_ref);
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::HEALBLOCK)
    {
        return;
    }
    let pkmn = side.get_active();
    if pkmn.hp <= 0 || pkmn.hp >= pkmn.maxhp {
        return;
    }
    let heal_amount = amount.min(i32::from(pkmn.maxhp - pkmn.hp)) as i16;
    if heal_amount > 0 {
        pkmn.hp += heal_amount;
        instructions
            .instruction_list
            .push(Instruction::Heal(HealInstruction {
                side_ref: *target_side_ref,
                heal_amount,
            }));
    }
}

#[cfg(feature = "doubles")]
fn fling_item_base_power(item: Items) -> Option<f32> {
    match item {
        Items::LEEK
            if cfg!(any(
                feature = "gen8",
                feature = "gen9",
                feature = "champions"
            )) =>
        {
            Some(60.0)
        }
        Items::TERRAINEXTENDER
            if !cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6")) =>
        {
            Some(60.0)
        }
        Items::BINDINGBAND if !cfg!(feature = "gen4") => Some(30.0),
        Items::MENTALHERB => Some(10.0),
        Items::QUICKCLAW => Some(80.0),
        Items::EJECTBUTTON if !cfg!(feature = "gen4") => Some(30.0),
        Items::REDCARD if !cfg!(feature = "gen4") => Some(10.0),
        Items::SAFETYGOGGLES if !cfg!(any(feature = "gen4", feature = "gen5")) => Some(80.0),
        Items::EJECTPACK
            if cfg!(any(
                feature = "gen8",
                feature = "gen9",
                feature = "champions"
            )) =>
        {
            Some(50.0)
        }
        Items::ROOMSERVICE
            if cfg!(any(
                feature = "gen8",
                feature = "gen9",
                feature = "champions"
            )) =>
        {
            Some(100.0)
        }
        Items::ABILITYSHIELD | Items::MIRRORHERB
            if cfg!(any(feature = "gen9", feature = "champions")) =>
        {
            Some(30.0)
        }
        item if cfg!(any(
            feature = "gen6",
            feature = "gen7",
            feature = "champions"
        )) && super::state::is_mega_stone(item) =>
        {
            Some(80.0)
        }
        Items::IRONBALL => Some(130.0),
        Items::HARDSTONE => Some(100.0),
        Items::THICKCLUB
        | Items::DREADPLATE
        | Items::EARTHPLATE
        | Items::FISTPLATE
        | Items::SKYPLATE
        | Items::TOXICPLATE
        | Items::STONEPLATE
        | Items::INSECTPLATE
        | Items::SPOOKYPLATE
        | Items::IRONPLATE
        | Items::FLAMEPLATE
        | Items::SPLASHPLATE
        | Items::MEADOWPLATE
        | Items::ZAPPLATE
        | Items::MINDPLATE
        | Items::ICICLEPLATE
        | Items::DRACOPLATE
        | Items::PIXIEPLATE => Some(90.0),
        Items::ASSAULTVEST
        | Items::BLUNDERPOLICY
        | Items::HEAVYDUTYBOOTS
        | Items::WEAKNESSPOLICY => Some(80.0),
        Items::DRAGONFANG | Items::POISONBARB => Some(70.0),
        Items::ADAMANTORB
        | Items::GRISEOUSORB
        | Items::LUSTROUSORB
        | Items::DAMPROCK
        | Items::HEATROCK
        | Items::ROCKYHELMET
        | Items::WELLSPRINGMASK
        | Items::HEARTHFLAMEMASK
        | Items::CORNERSTONEMASK => Some(60.0),
        Items::SHARPBEAK
        | Items::BUGMEMORY
        | Items::FIGHTINGMEMORY
        | Items::GHOSTMEMORY
        | Items::PSYCHICMEMORY
        | Items::FLYINGMEMORY
        | Items::STEELMEMORY
        | Items::ICEMEMORY
        | Items::POISONMEMORY
        | Items::FIREMEMORY
        | Items::DRAGONMEMORY
        | Items::GROUNDMEMORY
        | Items::WATERMEMORY
        | Items::DARKMEMORY
        | Items::ROCKMEMORY
        | Items::GRASSMEMORY
        | Items::FAIRYMEMORY
        | Items::ELECTRICMEMORY => Some(50.0),
        Items::EVIOLITE | Items::ICYROCK => Some(40.0),
        Items::ABSORBBULB
        | Items::ADRENALINEORB
        | Items::BLACKBELT
        | Items::BLACKGLASSES
        | Items::BLACKSLUDGE
        | Items::BOOSTERENERGY
        | Items::CELLBATTERY
        | Items::CHARCOAL
        | Items::CLEARAMULET
        | Items::COVERTCLOAK
        | Items::DRAGONSCALE
        | Items::FLAMEORB
        | Items::KINGSROCK
        | Items::LIFEORB
        | Items::LIGHTBALL
        | Items::LIGHTCLAY
        | Items::LOADEDDICE
        | Items::MAGNET
        | Items::METALCOAT
        | Items::METRONOME
        | Items::MIRACLESEED
        | Items::MYSTICWATER
        | Items::NEVERMELTICE
        | Items::PROTECTIVEPADS
        | Items::PUNCHINGGLOVE
        | Items::SCOPELENS
        | Items::SHELLBELL
        | Items::SOULDEW
        | Items::SPELLTAG
        | Items::THROATSPRAY
        | Items::TOXICORB
        | Items::TWISTEDSPOON => Some(30.0),
        Items::AIRBALLOON
        | Items::BIGROOT
        | Items::BRIGHTPOWDER
        | Items::CHOICEBAND
        | Items::CHOICESCARF
        | Items::CHOICESPECS
        | Items::ELECTRICSEED
        | Items::EXPERTBELT
        | Items::FAIRYFEATHER
        | Items::FOCUSBAND
        | Items::FOCUSSASH
        | Items::GRASSYSEED
        | Items::LEFTOVERS
        | Items::LEPPABERRY
        | Items::METALPOWDER
        | Items::MISTYSEED
        | Items::MUSCLEBAND
        | Items::ODDINCENSE
        | Items::ORANBERRY
        | Items::PERSIMBERRY
        | Items::PINKBOW
        | Items::POLKADOTBOW
        | Items::POWERHERB
        | Items::PSYCHICSEED
        | Items::SEAINCENSE
        | Items::SHEDSHELL
        | Items::SILKSCARF
        | Items::SILVERPOWDER
        | Items::SMOOTHROCK
        | Items::SOFTSAND
        | Items::WAVEINCENSE
        | Items::WHITEHERB
        | Items::WIDELENS
        | Items::WISEGLASSES
        | Items::ASPEARBERRY
        | Items::BABIRIBERRY
        | Items::CHARTIBERRY
        | Items::CHERIBERRY
        | Items::CHESTOBERRY
        | Items::CHILANBERRY
        | Items::CHOPLEBERRY
        | Items::COBABERRY
        | Items::COLBURBERRY
        | Items::CUSTAPBERRY
        | Items::HABANBERRY
        | Items::KASIBBERRY
        | Items::KEBIABERRY
        | Items::LIECHIBERRY
        | Items::LUMBERRY
        | Items::OCCABERRY
        | Items::PASSHOBERRY
        | Items::PAYAPABERRY
        | Items::PECHABERRY
        | Items::PETAYABERRY
        | Items::RAWSTBERRY
        | Items::RINDOBERRY
        | Items::ROSELIBERRY
        | Items::SALACBERRY
        | Items::SHUCABERRY
        | Items::SITRUSBERRY
        | Items::TANGABERRY
        | Items::WACANBERRY
        | Items::YACHEBERRY
        | Items::ZOOMLENS => Some(10.0),
        item if super::state::is_mega_stone(item) => None,
        Items::ABILITYSHIELD
        | Items::ADAMANTCRYSTAL
        | Items::BINDINGBAND
        | Items::BLANKPLATE
        | Items::BUGGEM
        | Items::DARKGEM
        | Items::DRAGONGEM
        | Items::EJECTBUTTON
        | Items::EJECTPACK
        | Items::ELECTRICGEM
        | Items::FAIRYGEM
        | Items::FIGHTINGGEM
        | Items::FIREGEM
        | Items::FLYINGGEM
        | Items::GHOSTGEM
        | Items::GRASSGEM
        | Items::GRISEOUSCORE
        | Items::GROUNDGEM
        | Items::ICEGEM
        | Items::LEEK
        | Items::LUSTROUSGLOBE
        | Items::MIRRORHERB
        | Items::NONE
        | Items::NORMALGEM
        | Items::POISONGEM
        | Items::PSYCHICGEM
        | Items::REDCARD
        | Items::ROCKGEM
        | Items::ROOMSERVICE
        | Items::RUSTEDSHIELD
        | Items::RUSTEDSWORD
        | Items::SAFETYGOGGLES
        | Items::STEELGEM
        | Items::TERRAINEXTENDER
        | Items::UNKNOWNITEM
        | Items::WATERGEM => None,
        #[cfg(test)]
        _ => panic!("missing Fling classification for {:?}", item),
        #[cfg(not(test))]
        _ => None,
    }
}

#[cfg(feature = "doubles")]
fn mega_stone_species(side: &Side) -> PokemonName {
    match beat_up_species(side, side.active_index) {
        PokemonName::GRENINJABOND => PokemonName::GRENINJA,
        PokemonName::RAICHUALOLA => PokemonName::RAICHU,
        PokemonName::SLOWBROGALAR => PokemonName::SLOWBRO,
        PokemonName::ZYGARDE | PokemonName::ZYGARDE10 => PokemonName::ZYGARDECOMPLETE,
        species => species,
    }
}

#[cfg(all(test, feature = "doubles"))]
#[test]
fn fling_has_an_explicit_rule_for_every_item() {
    for &item in Items::ALL {
        let _ = fling_item_base_power(item);
    }
    for (item, expected) in [
        (Items::MENTALHERB, 10.0),
        (Items::QUICKCLAW, 80.0),
        (Items::EJECTBUTTON, 30.0),
        (Items::REDCARD, 10.0),
        (Items::SAFETYGOGGLES, 80.0),
        (Items::EJECTPACK, 50.0),
        (Items::ROOMSERVICE, 100.0),
        (Items::ABILITYSHIELD, 30.0),
        (Items::MIRRORHERB, 30.0),
        (Items::VENUSAURITE, 80.0),
    ] {
        if let Some(power) = fling_item_base_power(item) {
            assert_eq!(power, expected, "{:?}", item);
        }
    }
}

#[cfg(feature = "doubles")]
pub(crate) fn guard_effect(move_id: Choices) -> Option<PokemonSideCondition> {
    Some(match move_id {
        Choices::WIDEGUARD => PokemonSideCondition::WideGuard,
        Choices::QUICKGUARD => PokemonSideCondition::QuickGuard,
        Choices::CRAFTYSHIELD => PokemonSideCondition::CraftyShield,
        Choices::MATBLOCK => PokemonSideCondition::MatBlock,
        _ => return None,
    })
}

#[cfg(feature = "doubles")]
fn choice_before_move_doubles(
    state: &mut State,
    choice: &mut Choice,
    attacking_side_ref: &SideReference,
) {
    if matches!(choice.move_id, Choices::FAKEOUT | Choices::FIRSTIMPRESSION) {
        if matches!(
            state.get_side_immutable(attacking_side_ref).last_used_move,
            LastUsedMove::Move(_)
        ) {
            choice.remove_all_effects();
        }
        return;
    }
    if choice.move_id != Choices::FLING {
        return;
    }
    let embargo = state
        .get_side_immutable(attacking_side_ref)
        .volatile_statuses
        .contains(&PokemonVolatileStatus::EMBARGO);
    let klutz = !cfg!(feature = "gen4")
        && effective_ability_focused(state, attacking_side_ref) == Abilities::KLUTZ;
    let attacking_side = state.get_side_immutable(attacking_side_ref);
    let attacker = attacking_side.get_active_immutable();
    let item = attacker.item;
    let permanent = if super::state::is_mega_stone(item) {
        mega_stone_species(attacking_side)
            .mega_evolve_target(item)
            .is_some()
    } else {
        attacker.item_is_permanent()
    };
    let Some(bp) = (!embargo && !klutz && !permanent)
        .then(|| fling_item_base_power(item))
        .flatten()
    else {
        choice.remove_all_effects();
        return;
    };
    choice.base_power = bp;
    match item {
        Items::FLAMEORB => choice.add_or_create_secondaries(Secondary {
            chance: 100.0,
            target: MoveTarget::Opponent,
            effect: Effect::Status(PokemonStatus::BURN),
        }),
        Items::TOXICORB => choice.add_or_create_secondaries(Secondary {
            chance: 100.0,
            target: MoveTarget::Opponent,
            effect: Effect::Status(PokemonStatus::TOXIC),
        }),
        Items::LIGHTBALL => choice.add_or_create_secondaries(Secondary {
            chance: 100.0,
            target: MoveTarget::Opponent,
            effect: Effect::Status(PokemonStatus::PARALYZE),
        }),
        Items::POISONBARB => choice.add_or_create_secondaries(Secondary {
            chance: 100.0,
            target: MoveTarget::Opponent,
            effect: Effect::Status(PokemonStatus::POISON),
        }),
        Items::SITRUSBERRY => choice.fling_effect = FlingEffect::SitrusBerry,
        Items::LIECHIBERRY => {
            choice.boost = Some(Boost {
                target: MoveTarget::Opponent,
                boosts: StatBoosts {
                    attack: 1,
                    defense: 0,
                    special_attack: 0,
                    special_defense: 0,
                    speed: 0,
                    accuracy: 0,
                    evasion: 0,
                },
            });
        }
        Items::PETAYABERRY => {
            choice.boost = Some(Boost {
                target: MoveTarget::Opponent,
                boosts: StatBoosts {
                    attack: 0,
                    defense: 0,
                    special_attack: 1,
                    special_defense: 0,
                    speed: 0,
                    accuracy: 0,
                    evasion: 0,
                },
            });
        }
        Items::SALACBERRY => {
            choice.boost = Some(Boost {
                target: MoveTarget::Opponent,
                boosts: StatBoosts {
                    attack: 0,
                    defense: 0,
                    special_attack: 0,
                    special_defense: 0,
                    speed: 1,
                    accuracy: 0,
                    evasion: 0,
                },
            });
        }
        Items::LUMBERRY => choice.fling_effect = FlingEffect::CureAnyStatus,
        Items::CHERIBERRY => choice.fling_effect = FlingEffect::CureStatus(PokemonStatus::PARALYZE),
        Items::CHESTOBERRY => choice.fling_effect = FlingEffect::CureStatus(PokemonStatus::SLEEP),
        Items::PECHABERRY => choice.fling_effect = FlingEffect::CureStatus(PokemonStatus::POISON),
        Items::RAWSTBERRY => choice.fling_effect = FlingEffect::CureStatus(PokemonStatus::BURN),
        Items::ASPEARBERRY => choice.fling_effect = FlingEffect::CureStatus(PokemonStatus::FREEZE),
        Items::MENTALHERB => choice.fling_effect = FlingEffect::MentalHerb,
        Items::WHITEHERB => choice.fling_effect = FlingEffect::WhiteHerb,
        _ => {}
    }
}

#[cfg(feature = "doubles")]
fn choice_after_damage_hit_doubles(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
    hit_sub: bool,
) {
    match choice.move_id {
        Choices::STEELROLLER => {
            if state.terrain.terrain_type != Terrain::NONE && state.terrain.turns_remaining > 0 {
                set_terrain(state, Terrain::NONE, 0, instructions);
            }
        }
        Choices::ORDERUP => {
            if let Some(stat) = order_up_boost_stat(state, attacking_side_ref) {
                apply_boost_focused(
                    state,
                    &stat,
                    &1,
                    attacking_side_ref,
                    attacking_side_ref,
                    instructions,
                );
            }
        }
        Choices::FLING if !hit_sub => {
            let def_ref = attacking_side_ref.get_other_side();
            if state.get_side_immutable(&def_ref).get_active_immutable().hp <= 0 {
                return;
            }
            match choice.fling_effect {
                FlingEffect::None => {}
                FlingEffect::SitrusBerry => {
                    let maxhp = state
                        .get_side_immutable(&def_ref)
                        .get_active_immutable()
                        .maxhp;
                    heal_target_doubles(state, &def_ref, (maxhp / 4).max(1).into(), instructions);
                }
                FlingEffect::CureAnyStatus => {
                    let side = state.get_side(&def_ref);
                    let idx = side.active_index;
                    if side.get_active_immutable().status != PokemonStatus::NONE {
                        add_remove_status_instructions(instructions, idx, def_ref, side);
                    }
                }
                FlingEffect::CureStatus(status) => {
                    let side = state.get_side(&def_ref);
                    let idx = side.active_index;
                    let current = side.get_active_immutable().status;
                    let matches_status = current == status
                        || (status == PokemonStatus::POISON && current == PokemonStatus::TOXIC);
                    if matches_status {
                        add_remove_status_instructions(instructions, idx, def_ref, side);
                    }
                }
                FlingEffect::MentalHerb => {
                    super::items::remove_mental_volatiles(state, def_ref, instructions);
                }
                FlingEffect::WhiteHerb => {
                    let side = state.get_side(&def_ref);
                    for stat in [
                        PokemonBoostableStat::Attack,
                        PokemonBoostableStat::Defense,
                        PokemonBoostableStat::SpecialAttack,
                        PokemonBoostableStat::SpecialDefense,
                        PokemonBoostableStat::Speed,
                        PokemonBoostableStat::Accuracy,
                        PokemonBoostableStat::Evasion,
                    ] {
                        let current = side.get_boost_from_boost_enum(&stat);
                        if current < 0 {
                            let restore = -current;
                            match stat {
                                PokemonBoostableStat::Attack => side.attack_boost = 0,
                                PokemonBoostableStat::Defense => side.defense_boost = 0,
                                PokemonBoostableStat::SpecialAttack => {
                                    side.special_attack_boost = 0
                                }
                                PokemonBoostableStat::SpecialDefense => {
                                    side.special_defense_boost = 0
                                }
                                PokemonBoostableStat::Speed => side.speed_boost = 0,
                                PokemonBoostableStat::Accuracy => side.accuracy_boost = 0,
                                PokemonBoostableStat::Evasion => side.evasion_boost = 0,
                            }
                            instructions.instruction_list.push(Instruction::SetBoost(
                                BoostInstruction {
                                    side_ref: def_ref,
                                    stat,
                                    amount: restore,
                                },
                            ));
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

#[cfg(feature = "doubles")]
fn beat_up_hit_bp(pkmn: &Pokemon, species: PokemonName) -> f32 {
    if cfg!(feature = "gen4") {
        return 10.0;
    }
    if let Some((attack, _)) = super::beat_up_stats::beat_up_base_stats(species) {
        return (5 + attack / 10) as f32;
    }
    let ev = i32::from(pkmn.evs.1);
    #[cfg(feature = "champions")]
    let ev = if ev == 0 { 0 } else { 8 * ev - 4 };
    let level = i32::from(pkmn.level);
    let nature = match pkmn.nature {
        PokemonNature::LONELY
        | PokemonNature::ADAMANT
        | PokemonNature::NAUGHTY
        | PokemonNature::BRAVE => 11,
        PokemonNature::BOLD
        | PokemonNature::MODEST
        | PokemonNature::CALM
        | PokemonNature::TIMID => 9,
        _ => 10,
    };
    let base_atk = (1..=255)
        .find(|base| {
            ((2 * base + 31 + ev / 4) * level / 100 + 5) * nature / 10 >= i32::from(pkmn.attack)
        })
        .unwrap_or(255);
    (5 + base_atk / 10) as f32
}

#[cfg(feature = "doubles")]
pub(crate) fn beat_up_species(side: &Side, index: PokemonIndex) -> PokemonName {
    let pkmn = &side.pokemon[index];
    let species = match &pkmn.transform_original {
        Some(original) => original.id,
        None if pkmn.base_ability == Abilities::IMPOSTER => PokemonName::DITTO,
        None => pkmn.id,
    };
    super::beat_up_stats::beat_up_original_species(species)
}

#[cfg(feature = "doubles")]
fn beat_up_hits(side: &Side) -> impl Iterator<Item = (f32, Option<u8>)> + '_ {
    pokemon_index_iter().filter_map(move |idx| {
        let pkmn = &side.pokemon[idx];
        let active = idx == side.active_index;
        if !(!cfg!(feature = "gen4") && active)
            && (pkmn.hp <= 0 || pkmn.status != PokemonStatus::NONE)
        {
            return None;
        }
        let species = beat_up_species(side, idx);
        let attack = super::beat_up_stats::beat_up_base_stats(species).map(|(atk, _)| atk);
        Some((beat_up_hit_bp(pkmn, species), attack))
    })
}

#[cfg(feature = "doubles")]
pub fn beat_up_hit_powers(side: &Side) -> Vec<f32> {
    beat_up_hits(side).map(|(bp, _)| bp).collect()
}

#[cfg(feature = "doubles")]
pub(super) fn run_beat_up_doubles(
    state: &mut State,
    choice: &mut Choice,
    attacking_side_ref: &SideReference,
    gen4_sash: &mut Gen4FocusSash,
    instructions: &mut StateInstructions,
) -> u8 {
    let def_ref = attacking_side_ref.get_other_side();
    let side = state.get_side_immutable(attacking_side_ref);
    let hits: Vec<_> = beat_up_hits(side).collect();
    if hits.is_empty() {
        choice.remove_all_effects();
        return 0;
    }
    if cfg!(feature = "gen4") {
        choice.move_type = PokemonType::TYPELESS;
    }
    let last_idx = hits.len() - 1;
    let mut dealt_any = false;
    let mut ally_cotton_down_triggers = 0;
    let mut hp_lost = 0;
    for &(bp, _attack) in &hits[..last_idx] {
        let defender_hp = state.get_side_immutable(&def_ref).get_active_immutable().hp;
        if defender_hp <= 0 {
            break;
        }
        let mut hit_choice = choice.clone();
        hit_choice.base_power = bp;
        #[cfg(feature = "gen4")]
        {
            hit_choice.beat_up_base_attack = _attack;
        }
        hit_choice.secondaries = None;
        let Some((dmg, _)) =
            calculate_damage(state, attacking_side_ref, &hit_choice, DamageRolls::Average)
        else {
            continue;
        };
        if dmg <= 0 {
            continue;
        }
        dealt_any = true;
        let hit_sub = state
            .get_side_immutable(&def_ref)
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
            && effective_ability_focused(state, attacking_side_ref) != Abilities::INFILTRATOR;
        if hit_sub {
            let sub_hp = state.get_side_immutable(&def_ref).substitute_health;
            let dealt = dmg.min(sub_hp);
            if dealt > 0 {
                push_and_apply(
                    state,
                    instructions,
                    Instruction::DamageSubstitute(DamageInstruction {
                        side_ref: def_ref,
                        damage_amount: dealt,
                    }),
                );
            }
            if state.get_side_immutable(&def_ref).substitute_health == 0 {
                push_and_apply(
                    state,
                    instructions,
                    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                        side_ref: def_ref,
                        volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                    }),
                );
            }
        } else if forme_absorbs_hit(state, &hit_choice, attacking_side_ref) {
            break_blocking_forme(state, attacking_side_ref, instructions);
        } else {
            let dealt = damage_after_survival(
                state,
                &hit_choice,
                *attacking_side_ref,
                dmg,
                gen4_sash,
                instructions,
            );
            if dealt > 0 {
                push_and_apply(
                    state,
                    instructions,
                    Instruction::Damage(DamageInstruction {
                        side_ref: def_ref,
                        damage_amount: dealt,
                    }),
                );
                if hit_choice.ally_target
                    && effective_move_user_ability(state, &def_ref) == Abilities::COTTONDOWN
                {
                    ally_cotton_down_triggers += 1;
                }
                if hit_choice.move_type == PokemonType::DARK
                    && effective_ability_focused(state, &def_ref) == Abilities::JUSTIFIED
                {
                    apply_boost_focused(
                        state,
                        &PokemonBoostableStat::Attack,
                        &1,
                        attacking_side_ref,
                        &def_ref,
                        instructions,
                    );
                }
                hit_choice.user_destiny_bonded =
                    knocked_out_destiny_bond_foe(state, *attacking_side_ref, choice);
                hit_choice.earlier_hits_damage = hp_lost;
                hp_lost += dealt;
                ability_after_damage_hit(
                    state,
                    &mut hit_choice,
                    attacking_side_ref,
                    dealt,
                    instructions,
                );
                let def_pkmn = state.get_side_immutable(&def_ref).get_active_immutable();
                if def_pkmn.hp > 0
                    && def_pkmn.item == Items::WEAKNESSPOLICY
                    && !cfg!(any(feature = "gen4", feature = "gen5"))
                    && type_effectiveness_modifier(&hit_choice.move_type, def_pkmn) > 1.0
                {
                    for stat in [
                        PokemonBoostableStat::Attack,
                        PokemonBoostableStat::SpecialAttack,
                    ] {
                        apply_boost_focused(state, &stat, &2, &def_ref, &def_ref, instructions);
                    }
                    change_held_item(state, def_ref, Items::NONE, instructions);
                    crate::engine::items::item_consumed(
                        state,
                        &BattlePosition {
                            side: def_ref,
                            slot: 0,
                        },
                        instructions,
                    );
                }
            }
        }
    }
    if state.get_side_immutable(&def_ref).get_active_immutable().hp <= 0 {
        if dealt_any && !knocked_out_destiny_bond_foe(state, *attacking_side_ref, choice) {
            let user = state
                .get_side_immutable(attacking_side_ref)
                .get_active_immutable();
            if user.item == Items::LIFEORB
                && effective_ability_focused(state, attacking_side_ref) != Abilities::MAGICGUARD
            {
                let recoil = (user.maxhp / 10).max(1).min(user.hp);
                if recoil > 0 {
                    push_and_apply(
                        state,
                        instructions,
                        Instruction::Damage(DamageInstruction {
                            side_ref: *attacking_side_ref,
                            damage_amount: recoil,
                        }),
                    );
                }
            }
        }
        choice.remove_all_effects();
    } else {
        choice.base_power = hits[last_idx].0;
        choice.earlier_hits_damage = hp_lost;
        #[cfg(feature = "gen4")]
        {
            choice.beat_up_base_attack = hits[last_idx].1;
        }
    }
    ally_cotton_down_triggers
}

#[cfg(feature = "doubles")]
pub fn cure_team_doubles(
    state: &mut State,
    actor: BattlePosition,
    move_id: Choices,
    ins: &mut StateInstructions,
) {
    let source_idx = state
        .get_side_immutable(&actor.side)
        .active_index_of(actor.slot);
    let infiltrator = effective_ability_at(state, &actor) == Abilities::INFILTRATOR;

    let can_cure = |state: &State, idx: PokemonIndex, active_slot: Option<usize>| -> bool {
        let side = state.get_side_immutable(&actor.side);
        let pkmn = &side.pokemon[idx];
        if pkmn.status == PokemonStatus::NONE {
            return false;
        }
        let is_source = Some(idx) == source_idx;
        let ability = match active_slot {
            Some(slot) => effective_ability_at(
                state,
                &BattlePosition {
                    side: actor.side,
                    slot,
                },
            ),
            None if cfg!(feature = "gen4") => pkmn.ability,
            None => Abilities::NONE,
        };
        if move_id == Choices::HEALBELL {
            if cfg!(feature = "gen5") {
                return true;
            }
            if cfg!(any(feature = "gen4", feature = "gen6", feature = "gen7")) {
                return ability != Abilities::SOUNDPROOF;
            }
            return is_source || !matches!(ability, Abilities::SOUNDPROOF | Abilities::GOODASGOLD);
        }
        if cfg!(any(feature = "gen4", feature = "gen5")) {
            return true;
        }
        if is_source {
            return true;
        }
        let sub_blocks = active_slot.is_some_and(|s| {
            !infiltrator
                && slot_volatiles(side, s)
                    .map_or(false, |v| v.contains(&PokemonVolatileStatus::SUBSTITUTE))
        });
        !matches!(ability, Abilities::SAPSIPPER | Abilities::GOODASGOLD) && !sub_blocks
    };

    for slot in 0..2 {
        let Some(idx) = state.get_side_immutable(&actor.side).active_index_of(slot) else {
            continue;
        };
        if can_cure(state, idx, Some(slot)) {
            let pos = BattlePosition {
                side: actor.side,
                slot,
            };
            focused(state, ins, &pos, |state, ins| {
                add_remove_status_instructions(ins, idx, actor.side, state.get_side(&actor.side));
            });
        }
    }
    for idx in pokemon_index_iter() {
        let side = state.get_side_immutable(&actor.side);
        if side.active_index_of(0) == Some(idx)
            || side.active_index_of(1) == Some(idx)
            || !can_cure(state, idx, None)
        {
            continue;
        }
        let side = state.get_side(&actor.side);
        if side.pokemon[idx].status == PokemonStatus::TOXIC {
            push_and_apply(
                state,
                ins,
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: actor.side,
                    pokemon_index: idx,
                    old_status: PokemonStatus::TOXIC,
                    new_status: PokemonStatus::NONE,
                }),
            );
        } else {
            add_remove_status_instructions(ins, idx, actor.side, side);
        }
    }
}

#[cfg(feature = "doubles")]
fn choice_special_effect_doubles(
    state: &mut State,
    choice: &mut Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) -> bool {
    let def_ref = attacking_side_ref.get_other_side();
    match choice.move_id {
        Choices::FLORALHEALING => {
            let maxhp = state
                .get_side_immutable(&def_ref)
                .get_active_immutable()
                .maxhp;
            let amount = if state.terrain_is_active(&Terrain::GRASSYTERRAIN) {
                poke_round(maxhp.into(), 2732)
            } else {
                (i32::from(maxhp) + 1) / 2
            };
            heal_target_doubles(state, &def_ref, amount, instructions);
            true
        }
        Choices::HEALPULSE => {
            let maxhp = state
                .get_side_immutable(&def_ref)
                .get_active_immutable()
                .maxhp;
            let mega_launcher = !cfg!(feature = "gen5")
                && effective_ability_focused(state, attacking_side_ref) == Abilities::MEGALAUNCHER;
            let amount = if mega_launcher {
                poke_round(maxhp.into(), 3072)
            } else {
                (i32::from(maxhp) + 1) / 2
            };
            heal_target_doubles(state, &def_ref, amount, instructions);
            true
        }
        Choices::LIFEDEW => {
            let target_ref = if choice.target == MoveTarget::Opponent {
                def_ref
            } else {
                *attacking_side_ref
            };
            let maxhp = state
                .get_side_immutable(&target_ref)
                .get_active_immutable()
                .maxhp;
            let amount = ((i32::from(maxhp) + 2) / 4).max(1);
            heal_target_doubles(state, &target_ref, amount, instructions);
            choice.heal = None;
            true
        }
        Choices::JUNGLEHEALING => {
            let target_ref = if choice.target == MoveTarget::Opponent {
                def_ref
            } else {
                *attacking_side_ref
            };
            let maxhp = state
                .get_side_immutable(&target_ref)
                .get_active_immutable()
                .maxhp;
            let amount = poke_round(maxhp.into(), 1024);
            heal_target_doubles(state, &target_ref, amount, instructions);
            choice.heal = None;
            true
        }
        Choices::TAILWIND => {
            choice.side_condition = None;
            let duration = if cfg!(feature = "gen4") { 3 } else { 4 };
            if state
                .get_side_immutable(attacking_side_ref)
                .side_conditions
                .tailwind
                == 0
            {
                push_and_apply(
                    state,
                    instructions,
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref: *attacking_side_ref,
                        side_condition: PokemonSideCondition::Tailwind,
                        amount: duration,
                    }),
                );
                ability_on_side_condition_start(
                    state,
                    attacking_side_ref,
                    PokemonSideCondition::Tailwind,
                    instructions,
                );
            }
            true
        }
        Choices::BESTOW => {
            let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
            let attacker = attacking_side.get_active();
            let defender = defending_side.get_active();
            let item = attacker.item;
            if item == Items::NONE || defender.item != Items::NONE || attacker.item_is_permanent() {
                return true;
            }
            change_held_item(state, *attacking_side_ref, Items::NONE, instructions);
            change_held_item(state, def_ref, item, instructions);
            true
        }
        Choices::HEALBELL | Choices::AROMATHERAPY => {
            cure_team_doubles(
                state,
                BattlePosition {
                    side: *attacking_side_ref,
                    slot: 0,
                },
                choice.move_id,
                instructions,
            );
            true
        }
        _ => false,
    }
}
