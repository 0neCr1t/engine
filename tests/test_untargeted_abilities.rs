#![cfg(not(any(feature = "gen1", feature = "gen2")))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Weather};
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, ChangeWeather, HealInstruction, Instruction,
    RemoveVolatileStatusInstruction, StateInstructions,
};
use poke_engine::state::{PokemonMoveIndex, SideReference, State};

fn damaged_defender(user_move: Choices, defender_ability: Abilities) -> State {
    let mut state = State::default();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, user_move);
    let defender = state.side_two.get_active();
    defender.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    defender.ability = defender_ability;
    defender.hp = 40;
    state
}

fn branches(state: &mut State) -> Vec<StateInstructions> {
    let before = format!("{:?}", state);
    let first = MoveChoice::Move(PokemonMoveIndex::M0);
    let branches = generate_instructions_from_move_pair(state, &first, &first, false);
    assert_eq!(format!("{:?}", state), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{:?}", state), before);
    }
    branches
}

fn certain(instruction_list: Vec<Instruction>) -> Vec<StateInstructions> {
    vec![StateInstructions {
        percentage: 100.0,
        instruction_list,
    }]
}

fn weather_starts(weather: Weather) -> Vec<Instruction> {
    vec![
        Instruction::ChangeWeather(ChangeWeather {
            new_weather: weather,
            new_weather_turns_remaining: 5,
            previous_weather: Weather::NONE,
            previous_weather_turns_remaining: -1,
        }),
        Instruction::DecrementWeatherTurnsRemaining,
    ]
}

fn defender_heals(heal_amount: i16) -> Instruction {
    Instruction::Heal(HealInstruction {
        side_ref: SideReference::SideTwo,
        heal_amount,
    })
}

fn charge_starts(volatile_status: PokemonVolatileStatus) -> Instruction {
    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
        side_ref: SideReference::SideOne,
        volatile_status,
    })
}

fn charge_ends(volatile_status: PokemonVolatileStatus) -> Instruction {
    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
        side_ref: SideReference::SideOne,
        volatile_status,
    })
}

fn assert_charges_then(
    state: &mut State,
    volatile_status: PokemonVolatileStatus,
    release: Vec<Instruction>,
) {
    let charging = branches(state);
    assert_eq!(charging, certain(vec![charge_starts(volatile_status)]));

    state.apply_instructions(&charging[0].instruction_list);
    let mut expected = vec![charge_ends(volatile_status)];
    expected.extend(release);
    assert_eq!(branches(state), certain(expected));
}

fn assert_same_as_without_ability(user_move: Choices, ability: Abilities) {
    let expected = branches(&mut damaged_defender(user_move, Abilities::NONE));

    let actual = branches(&mut damaged_defender(user_move, ability));

    assert_eq!(actual, expected, "{:?} against {:?}", user_move, ability);
}

#[test]
fn rain_dance_does_not_heal_water_absorb() {
    let mut state = damaged_defender(Choices::RAINDANCE, Abilities::WATERABSORB);

    assert_eq!(branches(&mut state), certain(weather_starts(Weather::RAIN)));
}

#[test]
fn rain_dance_only_starts_the_rain_against_dry_skin() {
    let mut state = damaged_defender(Choices::RAINDANCE, Abilities::DRYSKIN);
    state.side_two.get_active().hp = 100;

    assert_eq!(branches(&mut state), certain(weather_starts(Weather::RAIN)));
}

#[test]
fn sunny_day_does_not_activate_flash_fire() {
    let mut state = damaged_defender(Choices::SUNNYDAY, Abilities::FLASHFIRE);

    assert_eq!(branches(&mut state), certain(weather_starts(Weather::SUN)));
}

#[test]
fn surf_still_heals_water_absorb() {
    let mut state = damaged_defender(Choices::SURF, Abilities::WATERABSORB);

    assert_eq!(branches(&mut state), certain(vec![defender_heals(25)]));
}

#[test]
fn self_targeted_moves_do_not_activate_the_ability_of_the_foe() {
    assert_same_as_without_ability(Choices::WITHDRAW, Abilities::WATERABSORB);
    assert_same_as_without_ability(Choices::CHARGE, Abilities::LIGHTNINGROD);
}

#[test]
fn dive_charges_and_is_then_absorbed_by_water_absorb() {
    let mut state = damaged_defender(Choices::DIVE, Abilities::WATERABSORB);

    assert_charges_then(
        &mut state,
        PokemonVolatileStatus::DIVE,
        vec![defender_heals(25)],
    );
}

#[test]
fn dig_charges_and_then_does_nothing_against_wonder_guard() {
    let mut state = damaged_defender(Choices::DIG, Abilities::WONDERGUARD);

    assert_charges_then(&mut state, PokemonVolatileStatus::DIG, vec![]);
}

#[test]
fn stench_does_not_make_status_moves_flinch() {
    for user_move in [
        Choices::SPIKES,
        Choices::RAINDANCE,
        Choices::SUNNYDAY,
        Choices::THUNDERWAVE,
        Choices::GROWL,
        Choices::TAUNT,
        Choices::STEALTHROCK,
        Choices::SPLASH,
        Choices::SWORDSDANCE,
        Choices::PROTECT,
    ] {
        let mut expected_state = damaged_defender(user_move, Abilities::NONE);
        let mut state = damaged_defender(user_move, Abilities::NONE);
        for state in [&mut expected_state, &mut state] {
            state.side_one.get_active().speed = 200;
        }
        state.side_one.get_active().ability = Abilities::STENCH;

        assert_eq!(branches(&mut state), branches(&mut expected_state));
    }
}

#[cfg(not(feature = "gen3"))]
mod gen4_and_later {
    use super::*;
    use poke_engine::engine::items::Items;
    use poke_engine::instruction::{
        BoostInstruction, ChangeItemInstruction, ChangeSideConditionInstruction,
    };
    use poke_engine::pokemon::PokemonName;
    use poke_engine::state::{LastUsedMove, PokemonBoostableStat, PokemonSideCondition};

    fn boost(side_ref: SideReference, stat: PokemonBoostableStat) -> Instruction {
        Instruction::Boost(BoostInstruction {
            side_ref,
            stat,
            amount: 1,
        })
    }

    #[test]
    fn field_moves_do_not_activate_the_ability_of_the_foe() {
        for (user_move, abilities) in [
            (
                Choices::RAINDANCE,
                &[
                    Abilities::STORMDRAIN,
                    Abilities::STEAMENGINE,
                    Abilities::WATERCOMPACTION,
                ][..],
            ),
            (
                Choices::SUNNYDAY,
                &[Abilities::WELLBAKEDBODY, Abilities::THERMALEXCHANGE][..],
            ),
            (
                Choices::ELECTRICTERRAIN,
                &[
                    Abilities::VOLTABSORB,
                    Abilities::MOTORDRIVE,
                    Abilities::LIGHTNINGROD,
                ][..],
            ),
            (Choices::GRASSYTERRAIN, &[Abilities::SAPSIPPER][..]),
        ] {
            for ability in abilities {
                assert_same_as_without_ability(user_move, *ability);
            }
        }
    }

    #[test]
    fn spikes_are_set_against_earth_eater() {
        let mut state = damaged_defender(Choices::SPIKES, Abilities::EARTHEATER);

        assert_eq!(
            branches(&mut state),
            certain(vec![Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: 1,
                }
            )])
        );
    }

    #[test]
    fn magic_bounce_still_reflects_spikes() {
        let mut state = damaged_defender(Choices::SPIKES, Abilities::MAGICBOUNCE);

        assert_eq!(
            branches(&mut state),
            certain(vec![Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: 1,
                }
            )])
        );
    }

    #[test]
    fn solar_beam_charges_and_is_then_absorbed_by_sap_sipper() {
        let mut state = damaged_defender(Choices::SOLARBEAM, Abilities::SAPSIPPER);

        assert_charges_then(
            &mut state,
            PokemonVolatileStatus::SOLARBEAM,
            vec![boost(SideReference::SideTwo, PokemonBoostableStat::Attack)],
        );
    }

    #[test]
    fn dig_charges_and_is_then_absorbed_by_earth_eater() {
        let mut state = damaged_defender(Choices::DIG, Abilities::EARTHEATER);

        assert_charges_then(
            &mut state,
            PokemonVolatileStatus::DIG,
            vec![defender_heals(25)],
        );
    }

    #[test]
    fn moves_that_skip_the_charge_are_absorbed_at_once() {
        let mut sunny = damaged_defender(Choices::SOLARBEAM, Abilities::SAPSIPPER);
        sunny.weather.weather_type = Weather::SUN;
        sunny.weather.turns_remaining = -1;
        let mut with_herb = damaged_defender(Choices::DIG, Abilities::EARTHEATER);
        with_herb.side_one.get_active().item = Items::POWERHERB;

        for (mut state, absorption) in [
            (
                sunny,
                boost(SideReference::SideTwo, PokemonBoostableStat::Attack),
            ),
            (with_herb, defender_heals(25)),
        ] {
            let turn = branches(&mut state);

            assert_eq!(turn.len(), 1);
            assert!(turn[0].instruction_list.contains(&absorption));
            assert!(!turn[0]
                .instruction_list
                .iter()
                .any(|instruction| matches!(instruction, Instruction::ApplyVolatileStatus(_))));
        }
    }

    #[test]
    fn meteor_beam_boosts_and_charges_against_wonder_guard() {
        let mut state = damaged_defender(Choices::METEORBEAM, Abilities::WONDERGUARD);

        assert_eq!(
            branches(&mut state),
            certain(vec![
                boost(SideReference::SideOne, PokemonBoostableStat::SpecialAttack),
                charge_starts(PokemonVolatileStatus::METEORBEAM),
            ])
        );
    }

    #[test]
    fn toxic_chain_does_not_poison_with_status_moves() {
        for user_move in [
            Choices::TRICKROOM,
            Choices::SPIKES,
            Choices::STEALTHROCK,
            Choices::SUNNYDAY,
            Choices::GROWL,
            Choices::TAUNT,
        ] {
            let expected = branches(&mut damaged_defender(user_move, Abilities::NONE));
            let mut state = damaged_defender(user_move, Abilities::NONE);
            state.side_one.get_active().ability = Abilities::TOXICCHAIN;

            assert_eq!(branches(&mut state), expected);
        }
    }

    #[test]
    fn burning_bulwark_does_not_activate_flash_fire() {
        assert_same_as_without_ability(Choices::BURNINGBULWARK, Abilities::FLASHFIRE);
    }

    fn holder(user_move: Choices, ability: Abilities, item: Items) -> State {
        let mut state = damaged_defender(user_move, ability);
        let defender = state.side_two.get_active();
        defender.hp = defender.maxhp;
        defender.item = item;
        state
    }

    fn assert_item_stays_unused(user_move: Choices, ability: Abilities, item: Items) {
        let expected = branches(&mut holder(user_move, ability, Items::NONE));

        let actual = branches(&mut holder(user_move, ability, item));

        assert_eq!(actual, expected, "{:?} against {:?}", user_move, item);
    }

    fn defender_boost(stat: PokemonBoostableStat, amount: i8) -> Instruction {
        Instruction::Boost(BoostInstruction {
            side_ref: SideReference::SideTwo,
            stat,
            amount,
        })
    }

    fn defender_uses(item: Items) -> Instruction {
        Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: SideReference::SideTwo,
            current_item: item,
            new_item: Items::NONE,
        })
    }

    fn with_appended(
        mut branches: Vec<StateInstructions>,
        reaction: &[Instruction],
    ) -> Vec<StateInstructions> {
        for branch in &mut branches {
            branch.instruction_list.extend_from_slice(reaction);
        }
        branches
    }

    #[test]
    fn status_moves_do_not_activate_damage_reactions() {
        for (user_move, ability) in [
            (Choices::TAUNT, Abilities::RATTLED),
            (Choices::CONFUSERAY, Abilities::RATTLED),
            (Choices::PARTINGSHOT, Abilities::RATTLED),
            (Choices::TAUNT, Abilities::JUSTIFIED),
            (Choices::PARTINGSHOT, Abilities::JUSTIFIED),
            (Choices::FAKETEARS, Abilities::JUSTIFIED),
            (Choices::WILLOWISP, Abilities::STEAMENGINE),
            (Choices::SOAK, Abilities::STEAMENGINE),
            (Choices::SOAK, Abilities::WATERCOMPACTION),
            (Choices::GROWL, Abilities::SPICYSPRAY),
            (Choices::THUNDERWAVE, Abilities::SPICYSPRAY),
            (Choices::LEECHSEED, Abilities::SPICYSPRAY),
            (Choices::STEALTHROCK, Abilities::SPICYSPRAY),
        ] {
            assert_same_as_without_ability(user_move, ability);
        }
    }

    #[test]
    fn will_o_wisp_does_not_activate_thermal_exchange() {
        let mut state = damaged_defender(Choices::WILLOWISP, Abilities::THERMALEXCHANGE);

        assert_eq!(branches(&mut state), certain(vec![]));
    }

    #[test]
    fn will_o_wisp_still_raises_the_defense_of_well_baked_body() {
        let mut state = damaged_defender(Choices::WILLOWISP, Abilities::WELLBAKEDBODY);

        let mut expected = certain(vec![defender_boost(PokemonBoostableStat::Defense, 2)]);
        if cfg!(feature = "gen4") {
            expected[0].percentage = 75.0;
            expected.insert(
                0,
                StateInstructions {
                    percentage: 25.0,
                    instruction_list: vec![],
                },
            );
        }
        assert_eq!(branches(&mut state), expected);
    }

    #[test]
    fn status_moves_do_not_consume_absorb_bulb_or_cell_battery() {
        for (user_move, item) in [
            (Choices::THUNDERWAVE, Items::CELLBATTERY),
            (Choices::ELECTRICTERRAIN, Items::CELLBATTERY),
            (Choices::SOAK, Items::ABSORBBULB),
        ] {
            assert_item_stays_unused(user_move, Abilities::NONE, item);
        }
    }

    #[test]
    #[cfg(not(feature = "gen4"))]
    fn absorbed_hits_do_not_consume_absorb_bulb_or_cell_battery() {
        for (user_move, ability, item) in [
            (
                Choices::THUNDERBOLT,
                Abilities::VOLTABSORB,
                Items::CELLBATTERY,
            ),
            (
                Choices::THUNDERBOLT,
                Abilities::LIGHTNINGROD,
                Items::CELLBATTERY,
            ),
            (
                Choices::THUNDERBOLT,
                Abilities::MOTORDRIVE,
                Items::CELLBATTERY,
            ),
            (Choices::WATERGUN, Abilities::WATERABSORB, Items::ABSORBBULB),
            (Choices::WATERGUN, Abilities::STORMDRAIN, Items::ABSORBBULB),
            (Choices::WATERGUN, Abilities::DRYSKIN, Items::ABSORBBULB),
        ] {
            assert_item_stays_unused(user_move, ability, item);
        }
    }

    #[test]
    fn damaging_hits_still_activate_damage_reactions() {
        for (user_move, ability, item, reaction) in [
            (
                Choices::FEINTATTACK,
                Abilities::JUSTIFIED,
                Items::NONE,
                vec![defender_boost(PokemonBoostableStat::Attack, 1)],
            ),
            (
                Choices::WATERGUN,
                Abilities::STEAMENGINE,
                Items::NONE,
                vec![defender_boost(PokemonBoostableStat::Speed, 6)],
            ),
            (
                Choices::WATERGUN,
                Abilities::WATERCOMPACTION,
                Items::NONE,
                vec![defender_boost(PokemonBoostableStat::Defense, 2)],
            ),
            (
                Choices::WATERGUN,
                Abilities::NONE,
                Items::ABSORBBULB,
                vec![
                    defender_boost(PokemonBoostableStat::SpecialAttack, 1),
                    defender_uses(Items::ABSORBBULB),
                ],
            ),
            (
                Choices::SHOCKWAVE,
                Abilities::NONE,
                Items::CELLBATTERY,
                vec![
                    defender_boost(PokemonBoostableStat::Attack, 1),
                    defender_uses(Items::CELLBATTERY),
                ],
            ),
        ] {
            let plain = branches(&mut holder(user_move, Abilities::NONE, Items::NONE));

            let actual = branches(&mut holder(user_move, ability, item));

            assert_eq!(actual, with_appended(plain, &reaction), "{:?}", user_move);
        }
    }

    #[test]
    fn a_hit_on_a_substitute_or_a_protect_does_not_activate_damage_reactions() {
        for (user_move, ability, item) in [
            (Choices::FEINTATTACK, Abilities::JUSTIFIED, Items::NONE),
            (Choices::TACKLE, Abilities::SPICYSPRAY, Items::NONE),
            (Choices::WATERGUN, Abilities::NONE, Items::ABSORBBULB),
            (Choices::SHOCKWAVE, Abilities::NONE, Items::CELLBATTERY),
        ] {
            let behind_substitute = |ability, item| {
                let mut state = holder(user_move, ability, item);
                state
                    .side_two
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::SUBSTITUTE);
                state.side_two.substitute_health = 100;
                state
            };
            let behind_protect = |ability, item| {
                let mut state = holder(user_move, ability, item);
                state
                    .side_two
                    .get_active()
                    .replace_move(PokemonMoveIndex::M0, Choices::PROTECT);
                state
            };

            assert_eq!(
                branches(&mut behind_substitute(ability, item)),
                branches(&mut behind_substitute(Abilities::NONE, Items::NONE))
            );
            assert_eq!(
                branches(&mut behind_protect(ability, item)),
                branches(&mut behind_protect(Abilities::NONE, Items::NONE))
            );
        }
    }

    #[test]
    fn a_hit_blocked_by_ice_face_still_consumes_cell_battery() {
        let eiscue = |item| {
            let mut state = holder(Choices::WILDCHARGE, Abilities::ICEFACE, item);
            state.side_two.get_active().id = PokemonName::EISCUE;
            state
        };
        let plain = branches(&mut eiscue(Items::NONE));

        let actual = branches(&mut eiscue(Items::CELLBATTERY));

        assert_eq!(
            actual,
            with_appended(
                plain,
                &[
                    defender_boost(PokemonBoostableStat::Attack, 1),
                    defender_uses(Items::CELLBATTERY),
                ]
            )
        );
    }

    #[test]
    #[cfg(any(feature = "gen7", feature = "gen8", feature = "gen9"))]
    fn fixed_damage_moves_still_consume_cell_battery() {
        for fixed_damage_move in [Choices::SUPERFANG, Choices::ENDEAVOR] {
            let galvanized = |item| {
                let mut state = holder(fixed_damage_move, Abilities::NONE, item);
                state.side_one.get_active().ability = Abilities::GALVANIZE;
                state.side_one.get_active().hp = 20;
                state
            };
            let plain = branches(&mut galvanized(Items::NONE));

            let actual = branches(&mut galvanized(Items::CELLBATTERY));

            assert_ne!(actual, plain);
            for branch in actual {
                let hit = branch
                    .instruction_list
                    .iter()
                    .any(|instruction| matches!(instruction, Instruction::Damage(_)));
                assert_eq!(
                    branch
                        .instruction_list
                        .contains(&defender_uses(Items::CELLBATTERY)),
                    hit
                );
            }
        }
    }

    #[test]
    #[cfg(not(feature = "gen4"))]
    fn damaging_moves_still_let_stench_flinch() {
        let mut state = holder(Choices::TACKLE, Abilities::NONE, Items::NONE);
        state.side_one.get_active().ability = Abilities::STENCH;
        state.side_one.get_active().speed = 200;
        let flinch = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: SideReference::SideTwo,
            volatile_status: PokemonVolatileStatus::FLINCH,
        });

        let chance: f32 = branches(&mut state)
            .iter()
            .filter(|branch| branch.instruction_list.contains(&flinch))
            .map(|branch| branch.percentage)
            .sum();

        assert_eq!(chance, 10.0);
    }

    #[test]
    fn failed_first_turn_moves_do_not_activate_stench_or_toxic_chain() {
        for user_move in [Choices::FAKEOUT, Choices::FIRSTIMPRESSION] {
            let after_first_turn = |ability| {
                let mut state = damaged_defender(user_move, Abilities::NONE);
                state.side_one.get_active().ability = ability;
                state.side_one.get_active().speed = 200;
                state.side_one.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M0);
                state
            };
            let expected = branches(&mut after_first_turn(Abilities::NONE));

            for ability in [Abilities::STENCH, Abilities::TOXICCHAIN] {
                assert_eq!(branches(&mut after_first_turn(ability)), expected);
            }
        }
    }
}
