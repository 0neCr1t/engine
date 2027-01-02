#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::{ability_on_switch_in, Abilities};
use poke_engine::engine::generate_instructions::{
    generate_instructions_from_move_pair, BASE_CRIT_CHANCE,
};
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, Terrain, Weather};
use poke_engine::instruction::{
    ChangeSideConditionInstruction, ChangeTerrain, ChangeWeather, DamageInstruction, Instruction,
    StateInstructions,
};
use poke_engine::state::{
    PokemonIndex, PokemonMoveIndex, PokemonSideCondition, PokemonType, SideReference, State,
};

use PokemonMoveIndex::M0;
use SideReference::{SideOne, SideTwo};

#[test]
fn all_champions_items_round_trip_through_state_text() {
    let names = include_str!("fixtures/champions_items.txt");
    assert_eq!(names.lines().count(), 178);
    let mut state = State::default();
    state.side_one.pokemon[PokemonIndex::P2].item = Items::UNKNOWNITEM;
    let singles_template = state.serialize();
    assert!(singles_template.contains(",UNKNOWNITEM,"));
    #[cfg(feature = "doubles")]
    let doubles_template = {
        state.side_one.slot_b = Some(poke_engine::state::ActiveSlot {
            active_index: PokemonIndex::P1,
            ..Default::default()
        });
        state.side_two.slot_b = state.side_one.slot_b.clone();
        state.serialize()
    };

    for name in names.lines() {
        let item = Items::try_from_str(name).unwrap_or_else(|| panic!("missing item {}", name));
        let singles_text = singles_template.replace(",UNKNOWNITEM,", &format!(",{},", name));
        assert_eq!(
            State::deserialize(&singles_text).side_one.pokemon[PokemonIndex::P2].item,
            item
        );
        assert_eq!(
            State::try_load(&singles_text).unwrap().serialize(),
            singles_text
        );
        #[cfg(feature = "doubles")]
        {
            let doubles_text = doubles_template.replace(",UNKNOWNITEM,", &format!(",{},", name));
            let loaded = State::try_deserialize(&doubles_text).unwrap();
            assert_eq!(loaded.side_one.pokemon[PokemonIndex::P2].item, item);
            assert_eq!(loaded.serialize(), doubles_text);
        }
    }
}

fn checked_turn(
    state: &mut State,
    action: Choices,
    damage_branches: bool,
) -> Vec<StateInstructions> {
    state.side_one.get_active().replace_move(M0, action);
    let before = format!("{:?}", state);
    let branches = generate_instructions_from_move_pair(
        state,
        &MoveChoice::Move(M0),
        &MoveChoice::None,
        damage_branches,
    );
    assert_eq!(format!("{:?}", state), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{:?}", state), before);
    }
    branches
}

#[test]
fn duration_items_extend_the_users_moves_and_respect_suppression() {
    for (action, condition) in [
        (Choices::REFLECT, PokemonSideCondition::Reflect),
        (Choices::LIGHTSCREEN, PokemonSideCondition::LightScreen),
        (Choices::AURORAVEIL, PokemonSideCondition::AuroraVeil),
    ] {
        if action == Choices::AURORAVEIL
            && cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"))
        {
            continue;
        }
        for ability in [Abilities::NONE, Abilities::KLUTZ] {
            let mut state = State::default();
            let actor = state.side_one.get_active();
            actor.item = Items::LIGHTCLAY;
            actor.ability = ability;
            actor.base_ability = ability;
            if action == Choices::AURORAVEIL {
                actor.types = (PokemonType::ICE, PokemonType::TYPELESS);
                state.side_two.get_active().types = (PokemonType::ICE, PokemonType::TYPELESS);
                state.weather.weather_type = if cfg!(any(feature = "gen9", feature = "champions")) {
                    Weather::SNOW
                } else {
                    Weather::HAIL
                };
            }
            let duration = if ability == Abilities::NONE { 8 } else { 5 };
            let branches = checked_turn(&mut state, action, false);
            assert_eq!(
                branches[0].instruction_list,
                [duration, -1].map(|amount| Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: SideOne,
                        side_condition: condition,
                        amount
                    },
                )),
                "{:?} {:?}",
                action,
                ability,
            );
        }
    }

    for (action, rock, weather, immune_type) in [
        (
            Choices::SUNNYDAY,
            Items::HEATROCK,
            Weather::SUN,
            PokemonType::NORMAL,
        ),
        (
            Choices::RAINDANCE,
            Items::DAMPROCK,
            Weather::RAIN,
            PokemonType::NORMAL,
        ),
        (
            Choices::SANDSTORM,
            Items::SMOOTHROCK,
            Weather::SAND,
            PokemonType::ROCK,
        ),
        (
            Choices::HAIL,
            Items::ICYROCK,
            Weather::HAIL,
            PokemonType::ICE,
        ),
        (
            Choices::SNOWSCAPE,
            Items::ICYROCK,
            Weather::SNOW,
            PokemonType::ICE,
        ),
    ] {
        let mut state = State::default();
        for side in [&mut state.side_one, &mut state.side_two] {
            side.get_active().types = (immune_type, PokemonType::TYPELESS);
        }
        state.side_one.get_active().item = rock;
        assert_eq!(
            checked_turn(&mut state, action, false)[0].instruction_list,
            [
                Instruction::ChangeWeather(ChangeWeather {
                    new_weather: weather,
                    previous_weather: Weather::NONE,
                    new_weather_turns_remaining: 8,
                    previous_weather_turns_remaining: -1,
                }),
                Instruction::DecrementWeatherTurnsRemaining,
            ],
            "{:?}",
            action,
        );
    }

    if !cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6")) {
        let mut state = State::default();
        state.side_one.get_active().item = Items::TERRAINEXTENDER;
        assert_eq!(
            checked_turn(&mut state, Choices::ELECTRICTERRAIN, false)[0].instruction_list,
            [
                Instruction::ChangeTerrain(ChangeTerrain {
                    new_terrain: Terrain::ELECTRICTERRAIN,
                    previous_terrain: Terrain::NONE,
                    new_terrain_turns_remaining: 8,
                    previous_terrain_turns_remaining: 0,
                }),
                Instruction::DecrementTerrainTurnsRemaining,
            ],
        );
    }
}

#[cfg(feature = "doubles")]
#[test]
fn second_slot_uses_its_own_item_even_with_a_klutz_suppressor() {
    use poke_engine::decision::generate_instructions_from_side_actions;
    use poke_engine::engine::state::{SlotChoice, SlotTarget};
    use poke_engine::instruction::DecrementPPInstruction;
    use poke_engine::state::ActiveSlot;

    for (item_slot, ability, gas, expected) in [
        (PokemonIndex::P1, Abilities::NONE, Abilities::NONE, 8),
        (PokemonIndex::P0, Abilities::NONE, Abilities::NONE, 5),
        (PokemonIndex::P1, Abilities::KLUTZ, Abilities::NONE, 5),
        (
            PokemonIndex::P1,
            Abilities::KLUTZ,
            Abilities::NEUTRALIZINGGAS,
            8,
        ),
    ] {
        if gas == Abilities::NEUTRALIZINGGAS
            && cfg!(any(
                feature = "gen4",
                feature = "gen5",
                feature = "gen6",
                feature = "gen7"
            ))
        {
            continue;
        }
        let mut state = State::default();
        for side in [&mut state.side_one, &mut state.side_two] {
            side.slot_b = Some(ActiveSlot {
                active_index: PokemonIndex::P1,
                ..Default::default()
            });
        }
        state.side_two.pokemon[PokemonIndex::P1].ability = gas;
        state.side_two.pokemon[PokemonIndex::P1].base_ability = gas;
        state.side_one.pokemon[item_slot].item = Items::LIGHTCLAY;
        let holder = &mut state.side_one.pokemon[PokemonIndex::P1];
        holder.ability = ability;
        holder.base_ability = ability;
        holder.replace_move(M0, Choices::REFLECT);
        state.validate().unwrap();
        let before = format!("{:?}", state);
        let action = [
            SlotChoice::NONE,
            SlotChoice {
                choice: MoveChoice::Move(M0),
                target: SlotTarget::None,
            },
        ];

        let branches = generate_instructions_from_side_actions(
            &mut state,
            &action,
            &[SlotChoice::NONE; 2],
            false,
        );

        assert_eq!(branches.len(), 1);
        let list = &branches[0].instruction_list;
        let screen = |amount| {
            Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                side_ref: SideOne,
                side_condition: PokemonSideCondition::Reflect,
                amount,
            })
        };
        assert_eq!(
            list,
            &[
                Instruction::SwapSlots(SideOne),
                Instruction::DecrementPP(DecrementPPInstruction {
                    side_ref: SideOne,
                    move_index: M0,
                    amount: 1,
                }),
                Instruction::SwapSlots(SideTwo),
                screen(expected),
                Instruction::SwapSlots(SideTwo),
                Instruction::SwapSlots(SideOne),
                screen(-1)
            ]
        );
        state.apply_instructions(list);
        assert_eq!(state.side_one.side_conditions.reflect, expected - 1);
        state.reverse_instructions(list);
        assert_eq!(format!("{:?}", state), before);
    }
}

#[test]
fn entry_abilities_use_the_holders_duration_item() {
    let mut state = State::default();
    let actor = state.side_two.get_active();
    actor.ability = Abilities::DRIZZLE;
    actor.base_ability = actor.ability;
    actor.item = Items::DAMPROCK;
    let before = format!("{:?}", state);
    let turns = if cfg!(any(feature = "gen4", feature = "gen5")) {
        -1
    } else {
        8
    };
    let mut instructions = StateInstructions::default();

    ability_on_switch_in(&mut state, &SideTwo, &mut instructions);

    assert_eq!(
        instructions.instruction_list,
        [Instruction::ChangeWeather(ChangeWeather {
            new_weather: Weather::RAIN,
            previous_weather: Weather::NONE,
            new_weather_turns_remaining: turns,
            previous_weather_turns_remaining: -1,
        })]
    );
    assert_eq!(state.weather.turns_remaining, turns);
    state.reverse_instructions(&instructions.instruction_list);
    assert_eq!(format!("{:?}", state), before);
}

#[test]
fn scope_lens_changes_crit_branches_and_stacks_with_high_crit_moves() {
    for (action, ability, expected) in [
        (
            Choices::SLASH,
            Abilities::NONE,
            if cfg!(any(feature = "gen4", feature = "gen5")) {
                25.0
            } else {
                50.0
            },
        ),
        (Choices::POUND, Abilities::NONE, 12.5),
        (Choices::POUND, Abilities::KLUTZ, BASE_CRIT_CHANCE * 100.0),
    ] {
        let mut state = State::default();
        let actor = state.side_one.get_active();
        actor.item = Items::SCOPELENS;
        actor.ability = ability;
        actor.base_ability = ability;
        state.side_two.get_active().hp = 300;
        state.side_two.get_active().maxhp = 300;

        let branches = checked_turn(&mut state, action, true);

        assert_eq!(branches.len(), 2);
        let ordinary = &branches[0];
        let critical = &branches[1];
        assert!(
            (critical.percentage - expected).abs() < 0.001,
            "{:?}",
            branches
        );
        assert!((ordinary.percentage + critical.percentage - 100.0).abs() < 0.001);
        assert!(matches!(
            ordinary.instruction_list.as_slice(),
            [Instruction::Damage(DamageInstruction {
                side_ref: SideTwo,
                ..
            })]
        ));
        assert!(matches!(
            critical.instruction_list.as_slice(),
            [Instruction::Damage(DamageInstruction {
                side_ref: SideTwo,
                ..
            })]
        ));
    }
}
