#![cfg(feature = "doubles")]

use poke_engine::choices::Choices;
use poke_engine::decision::{generate_instructions_from_side_actions, SideAction};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::doubles::preview::generate_instructions_for_vgc_team_preview;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{
    MoveChoice, PokemonVolatileStatus as Volatile, SlotChoice, SlotTarget, Terrain, Weather,
};
#[cfg(any(feature = "gen9", feature = "champions"))]
use poke_engine::instruction::BoostInstruction;
#[cfg(not(feature = "gen4"))]
use poke_engine::instruction::ChangeItemInstruction;
use poke_engine::instruction::DamageInstruction;
use poke_engine::instruction::{
    ApplyVolatileStatusInstruction, ChangeAbilityInstruction, ChangeSideConditionInstruction,
    ChangeStatusInstruction, DecrementPPInstruction, HealInstruction, Instruction,
    RemoveVolatileStatusInstruction, StateInstructions, SwitchInstruction,
};
use poke_engine::pokemon::PokemonName;
#[cfg(any(feature = "gen9", feature = "champions"))]
use poke_engine::state::PokemonBoostableStat;
use poke_engine::state::{
    pokemon_index_iter, ActiveSlot, PokemonIndex, PokemonMoveIndex, PokemonSideCondition,
    PokemonStatus, PokemonType, SideReference, State,
};

#[cfg(any(feature = "gen6", feature = "gen7"))]
use poke_engine::state::TransformData;

const PASS: SideAction = [SlotChoice::NONE; 2];

fn battle() -> State {
    let mut state = State::default();
    for (side, speed) in [(&mut state.side_one, 120), (&mut state.side_two, 140)] {
        side.slot_b = Some(ActiveSlot {
            active_index: PokemonIndex::P1,
            ..ActiveSlot::default()
        });
        for (i, index) in pokemon_index_iter().enumerate() {
            let p = &mut side.pokemon[index];
            p.maxhp = 160;
            p.hp = if i < 2 { 160 } else { 0 };
            p.speed = speed - i as i16 * 10;
            p.ability = Abilities::NONE;
            p.item = Items::NONE;
            p.types = (PokemonType::NORMAL, PokemonType::TYPELESS);
        }
    }
    state
}

fn switch(next: PokemonIndex) -> SlotChoice {
    SlotChoice {
        choice: MoveChoice::Switch(next),
        target: SlotTarget::None,
    }
}

fn action(target: SlotTarget) -> SlotChoice {
    SlotChoice {
        choice: MoveChoice::Move(PokemonMoveIndex::M0),
        target,
    }
}

fn check(state: &mut State, branches: &[StateInstructions], before: &str) {
    assert_eq!(format!("{state:?}"), before);
    let sum = branches.iter().map(|branch| branch.percentage).sum::<f32>();
    assert!((sum - 100.0).abs() < 0.001, "probability mass {}", sum);
    for branch in branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before, "{branch:?}");
    }
}

fn turn(state: &mut State, one: SideAction, two: SideAction) -> Vec<StateInstructions> {
    state.validate().unwrap();
    let before = format!("{state:?}");
    let branches = generate_instructions_from_side_actions(state, &one, &two, false);
    check(state, &branches, &before);
    branches
}

fn apply(state: &State, branch: &StateInstructions) -> State {
    let mut after = state.clone();
    after.apply_instructions(&branch.instruction_list);
    after
}

fn reload(state: &State) -> State {
    let text = state.serialize();
    assert_eq!(text.split('/').next().unwrap().split('=').count(), 55);
    let decoded = State::try_deserialize(&text).unwrap();
    assert_eq!(decoded.serialize(), text);
    decoded
}

#[test]
fn preview_trace_branches_over_both_leads() {
    let mut state = battle();
    state.team_preview = true;
    let selection = [
        PokemonIndex::P0,
        PokemonIndex::P1,
        PokemonIndex::P2,
        PokemonIndex::P3,
    ];
    for side in [&mut state.side_one, &mut state.side_two] {
        for index in &selection {
            side.pokemon[*index].hp = 160;
        }
    }
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::LEVITATE;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::PRESSURE;
    let before = format!("{state:?}");
    let branches = generate_instructions_for_vgc_team_preview(&mut state, selection, selection);
    check(&mut state, &branches, &before);
    assert_eq!(branches.len(), 2);
    assert!(branches.iter().all(|branch| branch.percentage == 50.0));
    let copied = branches
        .iter()
        .map(|branch| apply(&state, branch).side_one.pokemon[PokemonIndex::P1].ability)
        .collect::<Vec<_>>();
    assert_eq!(copied, [Abilities::LEVITATE, Abilities::PRESSURE]);
}

#[cfg(not(feature = "gen4"))]
#[test]
fn simultaneous_replacements_install_both_before_weather() {
    use poke_engine::engine::state::Weather;
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P0].hp = 0;
    state.side_two.pokemon[PokemonIndex::P0].hp = 0;
    for (side, speed, ability) in [
        (&mut state.side_one, 80, Abilities::DROUGHT),
        (&mut state.side_two, 150, Abilities::DRIZZLE),
    ] {
        let reserve = &mut side.pokemon[PokemonIndex::P2];
        reserve.hp = reserve.maxhp;
        reserve.speed = speed;
        reserve.ability = ability;
    }
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::PROTOSYNTHESIS;
    state.side_two.pokemon[PokemonIndex::P1].item = Items::BOOSTERENERGY;
    let choices = [switch(PokemonIndex::P2), SlotChoice::NONE];
    let branches = turn(&mut state, choices, choices);
    assert_eq!(branches.len(), 1);
    let instructions = &branches[0].instruction_list;
    let first_weather = instructions
        .iter()
        .position(|i| matches!(i, Instruction::ChangeWeather(_)))
        .unwrap();
    assert_eq!(
        instructions[..first_weather]
            .iter()
            .filter(|i| matches!(i, Instruction::Switch(_)))
            .count(),
        2
    );
    let weather = instructions
        .iter()
        .filter_map(|i| match i {
            Instruction::ChangeWeather(w) => Some(w.new_weather),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(weather, [Weather::RAIN, Weather::SUN]);
    let after = apply(&state, &branches[0]);
    assert_eq!(
        after.side_two.pokemon[PokemonIndex::P1].item,
        Items::BOOSTERENERGY
    );
    state.trick_room.active = true;
    state.trick_room.turns_remaining = 3;
    let inverted = turn(&mut state, choices, choices);
    assert_eq!(
        apply(&state, &inverted[0]).weather.weather_type,
        Weather::RAIN
    );
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn switch_in_weather_does_not_reorder_mega_evolutions() {
    use poke_engine::engine::state::Weather;
    use poke_engine::pokemon::PokemonName;

    let mut state = battle();
    let (fast, fast_stone, slow, slow_stone) = if cfg!(feature = "champions") {
        (
            PokemonName::ALAKAZAM,
            Items::ALAKAZITE,
            PokemonName::SCOVILLAIN,
            Items::SCOVILLAINITE,
        )
    } else {
        (
            PokemonName::CHARIZARD,
            Items::CHARIZARDITEY,
            PokemonName::ABOMASNOW,
            Items::ABOMASITE,
        )
    };
    for (side, species, stone, speed, ability) in [
        (&mut state.side_one, fast, fast_stone, 140, Abilities::NONE),
        (
            &mut state.side_two,
            slow,
            slow_stone,
            80,
            Abilities::CHLOROPHYLL,
        ),
    ] {
        let lead = side.get_active();
        lead.id = species;
        lead.item = stone;
        lead.speed = speed;
        lead.ability = ability;
        lead.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    }
    let entrant = &mut state.side_two.pokemon[PokemonIndex::P2];
    entrant.id = PokemonName::TORKOAL;
    entrant.hp = 160;
    entrant.ability = Abilities::DROUGHT;
    let mega = SlotChoice {
        choice: MoveChoice::MoveMega(PokemonMoveIndex::M0),
        target: SlotTarget::None,
    };
    let branches = turn(
        &mut state,
        [mega, SlotChoice::NONE],
        [mega, switch(PokemonIndex::P2)],
    );
    assert!(!branches.is_empty());
    for branch in branches {
        let order: Vec<_> = branch
            .instruction_list
            .iter()
            .filter_map(|instruction| {
                if let Instruction::ToggleMegaEvolved(event) = instruction {
                    Some(event.side_ref)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(
            order,
            [
                poke_engine::state::SideReference::SideOne,
                poke_engine::state::SideReference::SideTwo
            ]
        );
        if !cfg!(feature = "champions") {
            assert_eq!(
                apply(&state, &branch).weather.weather_type,
                if cfg!(feature = "gen8") {
                    Weather::HAIL
                } else {
                    Weather::SNOW
                }
            );
        }
    }
}

#[cfg(feature = "gen4")]
#[test]
fn gen4_weather_priority_overrides_intimidate_speed() {
    use poke_engine::engine::state::Weather;
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P0].hp = 0;
    state.side_two.pokemon[PokemonIndex::P0].hp = 0;
    let intimidate = &mut state.side_one.pokemon[PokemonIndex::P2];
    intimidate.hp = 160;
    intimidate.speed = 200;
    intimidate.ability = Abilities::INTIMIDATE;
    let drizzle = &mut state.side_two.pokemon[PokemonIndex::P2];
    drizzle.hp = 160;
    drizzle.speed = 50;
    drizzle.ability = Abilities::DRIZZLE;
    let replacement = [switch(PokemonIndex::P2), SlotChoice::NONE];
    let branches = turn(&mut state, replacement, replacement);
    let effects = branches[0]
        .instruction_list
        .iter()
        .filter(|i| matches!(i, Instruction::ChangeWeather(_) | Instruction::Boost(_)))
        .collect::<Vec<_>>();
    assert!(matches!(effects.as_slice(),
        [Instruction::ChangeWeather(weather), Instruction::Boost(first), Instruction::Boost(second)]
            if weather.new_weather == Weather::RAIN && first.amount == -1 && second.amount == -1
    ));
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn unchanged_terrain_only_activates_the_entrants_seed() {
    use poke_engine::instruction::BoostInstruction;
    use poke_engine::state::PokemonBoostableStat;

    let mut state = battle();
    state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
    state.terrain.turns_remaining = 3;
    state.side_one.pokemon[PokemonIndex::P1].item = Items::PSYCHICSEED;
    let entrant = &mut state.side_one.pokemon[PokemonIndex::P2];
    entrant.hp = 160;
    entrant.ability = Abilities::PSYCHICSURGE;
    entrant.item = Items::PSYCHICSEED;

    let branches = turn(
        &mut state,
        [switch(PokemonIndex::P2), SlotChoice::NONE],
        PASS,
    );

    assert_eq!(branches.len(), 1);
    let effects: Vec<_> = branches[0]
        .instruction_list
        .iter()
        .filter(|i| {
            matches!(
                i,
                Instruction::ChangeTerrain(_) | Instruction::Boost(_) | Instruction::ChangeItem(_)
            )
        })
        .collect();
    assert_eq!(
        effects,
        [
            &Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::SpecialDefense,
                amount: 1,
            }),
            &Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideReference::SideOne,
                current_item: Items::PSYCHICSEED,
                new_item: Items::NONE,
            }),
        ]
    );
    let after = apply(&state, &branches[0]);
    assert_eq!(
        after.side_one.pokemon[PokemonIndex::P1].item,
        Items::PSYCHICSEED
    );
    assert_eq!(
        after
            .side_one
            .slot_b
            .as_ref()
            .unwrap()
            .special_defense_boost,
        0
    );
    assert_eq!(after.side_one.get_active_immutable().item, Items::NONE);
    assert_eq!(after.side_one.special_defense_boost, 1);
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn terrain_seeds_react_to_each_simultaneous_entry_ability() {
    use poke_engine::instruction::{BoostInstruction, ChangeTerrain};
    use poke_engine::state::PokemonBoostableStat;

    let mut state = battle();
    for (side, seed, surge, speed) in [
        (
            &mut state.side_one,
            Items::GRASSYSEED,
            Abilities::GRASSYSURGE,
            200,
        ),
        (
            &mut state.side_two,
            Items::ELECTRICSEED,
            Abilities::ELECTRICSURGE,
            50,
        ),
    ] {
        side.pokemon[PokemonIndex::P0].hp = 0;
        side.pokemon[PokemonIndex::P1].item = seed;
        let entrant = &mut side.pokemon[PokemonIndex::P2];
        entrant.hp = 160;
        entrant.ability = surge;
        entrant.speed = speed;
    }

    let replacement = [switch(PokemonIndex::P2), SlotChoice::NONE];
    let branches = turn(&mut state, replacement, replacement);

    assert_eq!(branches.len(), 1);
    let effects: Vec<_> = branches[0]
        .instruction_list
        .iter()
        .filter(|i| {
            matches!(
                i,
                Instruction::ChangeTerrain(_) | Instruction::Boost(_) | Instruction::ChangeItem(_)
            )
        })
        .collect();
    assert_eq!(
        effects,
        [
            &Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::GRASSYTERRAIN,
                new_terrain_turns_remaining: 5,
                previous_terrain: Terrain::NONE,
                previous_terrain_turns_remaining: 0,
            }),
            &Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Defense,
                amount: 1,
            }),
            &Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideReference::SideOne,
                current_item: Items::GRASSYSEED,
                new_item: Items::NONE,
            }),
            &Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::ELECTRICTERRAIN,
                new_terrain_turns_remaining: 5,
                previous_terrain: Terrain::GRASSYTERRAIN,
                previous_terrain_turns_remaining: 5,
            }),
            &Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideTwo,
                stat: PokemonBoostableStat::Defense,
                amount: 1,
            }),
            &Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideReference::SideTwo,
                current_item: Items::ELECTRICSEED,
                new_item: Items::NONE,
            }),
        ]
    );
    let after = apply(&state, &branches[0]);
    assert_eq!(after.terrain.terrain_type, Terrain::ELECTRICTERRAIN);
    for side in [after.side_one, after.side_two] {
        assert_eq!(side.pokemon[PokemonIndex::P1].item, Items::NONE);
        assert_eq!(side.slot_b.unwrap().defense_boost, 1);
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn terrain_seed_reacts_when_neutralizing_gas_switches_out() {
    use poke_engine::instruction::{BoostInstruction, ChangeTerrain};
    use poke_engine::state::PokemonBoostableStat;

    for pivot in [false, true] {
        let mut state = battle();
        let leaver = &mut state.side_one.pokemon[PokemonIndex::P1];
        leaver.ability = Abilities::NEUTRALIZINGGAS;
        leaver.item = Items::GRASSYSEED;
        leaver.speed = 200;
        state.side_one.pokemon[PokemonIndex::P2].hp = 160;
        state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::GRASSYSURGE;
        let holder = &mut state.side_two.pokemon[PokemonIndex::P1];
        holder.item = Items::GRASSYSEED;
        holder.ability = Abilities::UNBURDEN;
        if pivot {
            state.side_one.pokemon[PokemonIndex::P1]
                .replace_move(PokemonMoveIndex::M0, Choices::UTURN);
            let paused = turn(
                &mut state,
                [SlotChoice::NONE, action(SlotTarget::Foe(0))],
                PASS,
            );
            assert_eq!(paused.len(), 1);
            state = reload(&apply(&state, &paused[0]));
        }

        let branches = turn(
            &mut state,
            [SlotChoice::NONE, switch(PokemonIndex::P2)],
            PASS,
        );

        assert_eq!(branches.len(), 1);
        let effects: Vec<_> = branches[0]
            .instruction_list
            .iter()
            .filter(|i| {
                matches!(
                    i,
                    Instruction::ChangeTerrain(_)
                        | Instruction::Boost(_)
                        | Instruction::ChangeItem(_)
                        | Instruction::Switch(_)
                )
            })
            .collect();
        assert_eq!(
            effects,
            [
                &Instruction::ChangeTerrain(ChangeTerrain {
                    new_terrain: Terrain::GRASSYTERRAIN,
                    new_terrain_turns_remaining: 5,
                    previous_terrain: Terrain::NONE,
                    previous_terrain_turns_remaining: 0,
                }),
                &Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Defense,
                    amount: 1,
                }),
                &Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideOne,
                    current_item: Items::GRASSYSEED,
                    new_item: Items::NONE,
                }),
                &Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideTwo,
                    stat: PokemonBoostableStat::Defense,
                    amount: 1,
                }),
                &Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideTwo,
                    current_item: Items::GRASSYSEED,
                    new_item: Items::NONE,
                }),
                &Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Defense,
                    amount: -1,
                }),
                &Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P1,
                    next_index: PokemonIndex::P2,
                }),
            ]
        );
        let after = apply(&state, &branches[0]);
        assert_eq!(after.side_one.pokemon[PokemonIndex::P1].item, Items::NONE);
        assert_eq!(after.side_one.slot_b.unwrap().defense_boost, 0);
        assert_eq!(after.side_two.pokemon[PokemonIndex::P1].item, Items::NONE);
        let slot = after.side_two.slot_b.unwrap();
        assert_eq!(slot.defense_boost, 1);
        assert!(slot.volatile_statuses.contains(&Volatile::UNBURDEN));
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn terrain_seeds_react_to_each_surge_when_neutralizing_gas_faints_on_entry() {
    use poke_engine::instruction::{BoostInstruction, ChangeTerrain};
    use poke_engine::state::PokemonBoostableStat;

    let mut state = battle();
    state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
    state.terrain.turns_remaining = 3;
    state.side_one.side_conditions.stealth_rock = 1;
    let entrant = &mut state.side_one.pokemon[PokemonIndex::P2];
    entrant.hp = 1;
    entrant.ability = Abilities::NEUTRALIZINGGAS;
    let grassy = &mut state.side_one.pokemon[PokemonIndex::P1];
    grassy.ability = Abilities::GRASSYSURGE;
    grassy.item = Items::GRASSYSEED;
    grassy.speed = 200;
    let electric = &mut state.side_two.pokemon[PokemonIndex::P0];
    electric.ability = Abilities::ELECTRICSURGE;
    electric.item = Items::ELECTRICSEED;
    electric.speed = 50;
    let opportunist = cfg!(any(feature = "gen9", feature = "champions"));
    if opportunist {
        state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::OPPORTUNIST;
    }

    let branches = turn(
        &mut state,
        [switch(PokemonIndex::P2), SlotChoice::NONE],
        PASS,
    );

    assert_eq!(branches.len(), 1);
    let effects: Vec<_> = branches[0]
        .instruction_list
        .iter()
        .filter(|i| {
            matches!(
                i,
                Instruction::ChangeTerrain(_) | Instruction::Boost(_) | Instruction::ChangeItem(_)
            )
        })
        .cloned()
        .collect();
    let boost = |side_ref| {
        Instruction::Boost(BoostInstruction {
            side_ref,
            stat: PokemonBoostableStat::Defense,
            amount: 1,
        })
    };
    let mut expected = vec![
        Instruction::ChangeTerrain(ChangeTerrain {
            new_terrain: Terrain::GRASSYTERRAIN,
            new_terrain_turns_remaining: 5,
            previous_terrain: Terrain::ELECTRICTERRAIN,
            previous_terrain_turns_remaining: 3,
        }),
        boost(SideReference::SideOne),
        Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: SideReference::SideOne,
            current_item: Items::GRASSYSEED,
            new_item: Items::NONE,
        }),
        Instruction::ChangeTerrain(ChangeTerrain {
            new_terrain: Terrain::ELECTRICTERRAIN,
            new_terrain_turns_remaining: 5,
            previous_terrain: Terrain::GRASSYTERRAIN,
            previous_terrain_turns_remaining: 5,
        }),
        boost(SideReference::SideTwo),
        Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: SideReference::SideTwo,
            current_item: Items::ELECTRICSEED,
            new_item: Items::NONE,
        }),
    ];
    if opportunist {
        expected.push(boost(SideReference::SideTwo));
    }
    assert_eq!(effects, expected);
    let after = apply(&state, &branches[0]);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P2].hp, 0);
    assert_eq!(after.terrain.terrain_type, Terrain::ELECTRICTERRAIN);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P1].item, Items::NONE);
    assert_eq!(after.side_one.slot_b.unwrap().defense_boost, 1);
    assert_eq!(after.side_two.pokemon[PokemonIndex::P0].item, Items::NONE);
    assert_eq!(after.side_two.defense_boost, 1);
    assert_eq!(
        after.side_two.slot_b.unwrap().defense_boost,
        i8::from(opportunist)
    );
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn terrain_started_by_a_copied_surge_keeps_its_first_turn() {
    use poke_engine::instruction::ChangeTerrain;

    for copy in [Abilities::RECEIVER, Abilities::POWEROFALCHEMY] {
        for (surge, terrain) in [
            (Abilities::ELECTRICSURGE, Terrain::ELECTRICTERRAIN),
            (Abilities::GRASSYSURGE, Terrain::GRASSYTERRAIN),
            (Abilities::MISTYSURGE, Terrain::MISTYTERRAIN),
            (Abilities::PSYCHICSURGE, Terrain::PSYCHICTERRAIN),
        ] {
            let mut state = battle();
            let donor = &mut state.side_one.pokemon[PokemonIndex::P0];
            donor.hp = 1;
            donor.ability = surge;
            donor.status = PokemonStatus::POISON;
            state.side_one.pokemon[PokemonIndex::P1].ability = copy;

            let branches = turn(&mut state, PASS, PASS);

            assert_eq!(branches.len(), 1);
            let branch = &branches[0];
            let effects: Vec<_> = branch
                .instruction_list
                .iter()
                .filter(|i| {
                    matches!(
                        i,
                        Instruction::ChangeTerrain(_) | Instruction::DecrementTerrainTurnsRemaining
                    )
                })
                .collect();
            assert_eq!(
                effects,
                [&Instruction::ChangeTerrain(ChangeTerrain {
                    new_terrain: terrain,
                    new_terrain_turns_remaining: 5,
                    previous_terrain: Terrain::NONE,
                    previous_terrain_turns_remaining: 0,
                })]
            );
            let mut after = apply(&state, branch);
            assert_eq!(after.side_one.pokemon[PokemonIndex::P1].ability, surge);
            assert_eq!(after.terrain.turns_remaining, 5);

            let next = turn(&mut after, PASS, PASS);
            assert_eq!(next.len(), 1);
            assert!(next[0]
                .instruction_list
                .contains(&Instruction::DecrementTerrainTurnsRemaining));
            assert_eq!(apply(&after, &next[0]).terrain.turns_remaining, 4);
        }
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn terrain_set_on_entry_activates_the_existing_partners_seed() {
    use poke_engine::instruction::ChangeItemInstruction;
    use poke_engine::state::SideReference;

    for (boost, gas, embargo) in [
        (0, false, false),
        (6, false, false),
        (6, true, false),
        (6, false, true),
    ] {
        let mut state = battle();
        let holder = &mut state.side_one.pokemon[PokemonIndex::P1];
        holder.item = Items::GRASSYSEED;
        holder.ability = Abilities::UNBURDEN;
        let slot = state.side_one.slot_b.as_mut().unwrap();
        slot.defense_boost = boost;
        if embargo {
            slot.volatile_statuses.insert(Volatile::EMBARGO);
        }
        if gas {
            state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
        }
        let entrant = &mut state.side_one.pokemon[PokemonIndex::P2];
        entrant.hp = 160;
        entrant.ability = Abilities::GRASSYSURGE;
        let branches = turn(
            &mut state,
            [switch(PokemonIndex::P2), SlotChoice::NONE],
            PASS,
        );
        let expected = [
            Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideReference::SideOne,
                current_item: Items::GRASSYSEED,
                new_item: Items::NONE,
            }),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideReference::SideOne,
                volatile_status: Volatile::UNBURDEN,
            }),
        ];
        for branch in &branches {
            assert_eq!(
                branch
                    .instruction_list
                    .windows(2)
                    .any(|pair| pair == expected),
                !gas && !embargo
            );
            let after = apply(&state, branch);
            let slot = after.side_one.slot_b.unwrap();
            assert_eq!(
                after.side_one.pokemon[PokemonIndex::P1].item,
                if gas || embargo {
                    Items::GRASSYSEED
                } else {
                    Items::NONE
                }
            );
            assert_eq!(
                slot.defense_boost,
                if gas || embargo {
                    boost
                } else {
                    (boost + 1).min(6)
                }
            );
            assert_eq!(
                slot.volatile_statuses.contains(&Volatile::UNBURDEN),
                !gas && !embargo
            );
        }
    }
}

#[test]
fn ally_knock_off_triggers_unburden_only_without_neutralizing_gas() {
    use poke_engine::instruction::ChangeItemInstruction;
    use poke_engine::state::SideReference;

    for gas in [false, true] {
        let mut state = battle();
        state
            .side_one
            .get_active()
            .replace_move(PokemonMoveIndex::M0, Choices::KNOCKOFF);
        let holder = &mut state.side_one.pokemon[PokemonIndex::P1];
        holder.item = Items::LEFTOVERS;
        holder.ability = Abilities::UNBURDEN;
        if gas {
            state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
        }
        let branches = turn(
            &mut state,
            [action(SlotTarget::Own(1)), SlotChoice::NONE],
            PASS,
        );
        let loss = Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: SideReference::SideOne,
            current_item: Items::LEFTOVERS,
            new_item: Items::NONE,
        });
        let unburden = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: SideReference::SideOne,
            volatile_status: Volatile::UNBURDEN,
        });
        for branch in &branches {
            assert!(branch.instruction_list.contains(&loss));
            assert_eq!(
                branch
                    .instruction_list
                    .windows(2)
                    .any(|pair| pair == [loss.clone(), unburden.clone()]),
                !gas
            );
            let after = apply(&state, branch);
            assert_eq!(after.side_one.pokemon[PokemonIndex::P1].item, Items::NONE);
            assert_eq!(
                after
                    .side_one
                    .slot_b
                    .unwrap()
                    .volatile_statuses
                    .contains(&Volatile::UNBURDEN),
                !gas
            );
            assert!(!after
                .side_one
                .volatile_statuses
                .contains(&Volatile::UNBURDEN));
        }
    }
}

#[cfg(feature = "gen9")]
#[test]
fn booster_energy_boost_survives_sun_expiration_after_reload() {
    use poke_engine::engine::state::Weather;
    let mut state = battle();
    let entrant = &mut state.side_one.pokemon[PokemonIndex::P2];
    entrant.hp = 160;
    entrant.ability = Abilities::PROTOSYNTHESIS;
    entrant.item = Items::BOOSTERENERGY;
    let branches = turn(
        &mut state,
        [SlotChoice::NONE, switch(PokemonIndex::P2)],
        PASS,
    );
    let mut after = reload(&apply(&state, &branches[0]));
    assert_eq!(after.side_one.pokemon[PokemonIndex::P2].item, Items::NONE);
    let slot = after.side_one.slot_b.as_ref().unwrap();
    assert!(slot.damage_dealt.occupant_effects.booster_activated);
    let volatiles = slot.volatile_statuses.clone();
    after.weather.weather_type = Weather::SUN;
    after.weather.turns_remaining = 1;
    let branches = turn(&mut after, PASS, PASS);
    let after = apply(&after, &branches[0]);
    assert_eq!(after.weather.weather_type, Weather::NONE);
    assert_eq!(after.side_one.slot_b.unwrap().volatile_statuses, volatiles);
}

#[cfg(not(feature = "gen4"))]
#[test]
fn two_replacements_use_distinct_reserves_and_both_take_hazards() {
    use poke_engine::decision::get_all_side_options;
    let mut state = battle();
    for index in [PokemonIndex::P0, PokemonIndex::P1] {
        state.side_one.pokemon[index].hp = 0;
    }
    for index in [PokemonIndex::P2, PokemonIndex::P3] {
        state.side_one.pokemon[index].hp = 160;
    }
    state.side_one.side_conditions.stealth_rock = 1;
    state.side_one.side_conditions.spikes = 2;
    state.side_one.side_conditions.sticky_web = 1;
    let (one, two) = get_all_side_options(&state);
    assert_eq!(one.len(), 2);
    assert_eq!(two, [PASS]);
    for selection in one {
        for branch in turn(&mut state, selection, PASS) {
            let after = apply(&state, &branch);
            assert_eq!(after.side_one.pokemon[PokemonIndex::P2].hp, 114);
            assert_eq!(after.side_one.pokemon[PokemonIndex::P3].hp, 114);
            assert_eq!(after.side_one.speed_boost, -1);
            assert_eq!(after.side_one.slot_b.as_ref().unwrap().speed_boost, -1);
            assert_eq!(after.side_two.speed_boost, 0);
            assert_ne!(
                after.side_one.active_index_of(0),
                after.side_one.active_index_of(1)
            );
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn healer_in_slot_one_cures_before_poison_damage() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::HEALER;
    state.side_one.pokemon[PokemonIndex::P0].status = PokemonStatus::POISON;
    let branches = turn(&mut state, PASS, PASS);
    assert_eq!(branches.len(), 2);
    let cure_weight = if cfg!(feature = "champions") {
        50.0
    } else {
        30.0
    };
    for branch in branches {
        let after = apply(&state, &branch);
        let target = &after.side_one.pokemon[PokemonIndex::P0];
        if target.status == PokemonStatus::NONE {
            assert_eq!(target.hp, 160);
            assert!((branch.percentage - cure_weight).abs() < 0.001);
        } else {
            assert_eq!(target.hp, 140);
            assert!((branch.percentage - (100.0 - cure_weight)).abs() < 0.001);
        }
    }
}

#[test]
fn wish_and_last_turn_grassy_terrain_heal_both_positions() {
    let mut state = battle();
    if !cfg!(feature = "gen4") {
        state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
        state.terrain.turns_remaining = 1;
    }
    state.side_one.wish = (1, 50);
    state.side_one.slot_b.as_mut().unwrap().wish = (1, 70);
    state.side_one.pokemon[PokemonIndex::P0].hp = 20;
    state.side_one.pokemon[PokemonIndex::P1].hp = 20;
    let branches = turn(&mut state, PASS, PASS);
    let after = apply(&state, &branches[0]);
    let hp = if cfg!(feature = "gen4") {
        [100, 100]
    } else {
        [80, 100]
    };
    assert_eq!(after.side_one.pokemon[PokemonIndex::P0].hp, hp[0]);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P1].hp, hp[1]);
    assert_eq!(after.terrain.terrain_type, Terrain::NONE);
}

#[test]
fn leech_seed_follows_the_original_sources_slot() {
    let mut state = battle();
    let source = &mut state.side_one.pokemon[PokemonIndex::P1];
    source.replace_move(PokemonMoveIndex::M0, Choices::LEECHSEED);
    source.hp = 80;
    state.side_one.pokemon[PokemonIndex::P2].hp = 80;
    let branches = turn(
        &mut state,
        [SlotChoice::NONE, action(SlotTarget::Foe(0))],
        PASS,
    );
    let hit = branches
        .iter()
        .map(|branch| apply(&state, branch))
        .find(|after| {
            after
                .side_two
                .volatile_statuses
                .contains(&Volatile::LEECHSEED)
        })
        .unwrap();
    assert_eq!(hit.side_one.pokemon[PokemonIndex::P0].hp, 160);
    assert_eq!(hit.side_one.pokemon[PokemonIndex::P1].hp, 100);
    let mut state = reload(&hit);
    let branches = turn(
        &mut state,
        [SlotChoice::NONE, switch(PokemonIndex::P2)],
        PASS,
    );
    let after = apply(&state, &branches[0]);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P1].hp, 100);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P2].hp, 100);
}

#[test]
fn last_perish_faint_wins_using_the_expiring_trick_room() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P0].hp = 0;
    state.side_two.pokemon[PokemonIndex::P1].hp = 0;
    state
        .side_one
        .slot_b
        .as_mut()
        .unwrap()
        .volatile_statuses
        .insert(Volatile::PERISH1);
    state.side_two.volatile_statuses.insert(Volatile::PERISH1);
    state.trick_room.active = true;
    state.trick_room.turns_remaining = 1;
    let branches = turn(&mut state, PASS, PASS);
    assert_eq!(branches.len(), 1);
    let after = apply(&state, &branches[0]);
    assert!(after.battle_has_ended());
    assert_eq!(after.trick_room.turns_remaining, 1);
    assert_eq!(reload(&after).battle_is_over(), -1.0);
    state.trick_room.active = false;
    state.trick_room.turns_remaining = 0;
    let branches = turn(&mut state, PASS, PASS);
    assert_eq!(
        apply(&state, &branches[0]).battle_is_over(),
        if cfg!(feature = "gen4") { -1.0 } else { 1.0 }
    );
}

#[test]
fn terminal_poison_damage_skips_later_burn_damage() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    state.side_two.pokemon[PokemonIndex::P1].hp = 0;
    let poisoned = &mut state.side_one.pokemon[PokemonIndex::P0];
    poisoned.hp = 1;
    poisoned.speed = 200;
    poisoned.status = PokemonStatus::POISON;
    let burned = &mut state.side_two.pokemon[PokemonIndex::P0];
    burned.hp = 1;
    burned.status = PokemonStatus::BURN;
    let branches = turn(&mut state, PASS, PASS);
    let after = apply(&state, &branches[0]);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P0].hp, 0);
    assert_eq!(after.side_two.pokemon[PokemonIndex::P0].hp, 1);
    assert_eq!(after.battle_is_over(), -1.0);
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn emergency_exit_at_residual_does_not_run_residual_twice() {
    let mut state = battle();
    let carrier = &mut state.side_one.pokemon[PokemonIndex::P1];
    carrier.hp = 81;
    carrier.ability = Abilities::EMERGENCYEXIT;
    carrier.status = PokemonStatus::POISON;
    let reserve = &mut state.side_one.pokemon[PokemonIndex::P2];
    reserve.hp = 81;
    reserve.ability = Abilities::WIMPOUT;
    state.side_one.side_conditions.stealth_rock = 1;
    state.side_two.pokemon[PokemonIndex::P0].status = PokemonStatus::POISON;
    let branches = turn(&mut state, PASS, PASS);
    let mut after = reload(&apply(&state, &branches[0]));
    assert!(after.side_one.slot_b.as_ref().unwrap().force_switch);
    assert_eq!(after.side_two.pokemon[PokemonIndex::P0].hp, 140);
    let branches = turn(
        &mut after,
        [SlotChoice::NONE, switch(PokemonIndex::P2)],
        PASS,
    );
    let mut after = reload(&apply(&after, &branches[0]));
    assert_eq!(after.side_two.pokemon[PokemonIndex::P0].hp, 140);
    assert_eq!(after.side_one.active_index_of(1), Some(PokemonIndex::P2));
    assert!(after.side_one.slot_b.as_ref().unwrap().force_switch);
    let branches = turn(
        &mut after,
        [SlotChoice::NONE, switch(PokemonIndex::P1)],
        PASS,
    );
    let after = apply(&after, &branches[0]);
    assert_eq!(after.side_two.pokemon[PokemonIndex::P0].hp, 140);
    assert_eq!(after.side_one.active_index_of(1), Some(PokemonIndex::P1));
}

fn protecting_battle() -> State {
    let mut state = battle();
    for index in [PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2] {
        state.side_one.pokemon[index].replace_move(PokemonMoveIndex::M0, Choices::PROTECT);
        state.side_two.pokemon[index].replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    }
    state.side_one.pokemon[PokemonIndex::P2].hp = 160;
    state
}

fn protect_both(state: &mut State) -> State {
    let attacks = [action(SlotTarget::Foe(0)), action(SlotTarget::Foe(1))];
    let branches = turn(state, [action(SlotTarget::None); 2], attacks);
    let after = reload(&apply(state, &branches[0]));
    assert_eq!(after.side_one.side_conditions.protect, 1);
    assert_eq!(after.side_one.slot_b.as_ref().unwrap().protect, 1);
    after
}

fn protect_streak_change(amount: i8) -> Instruction {
    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
        side_ref: SideReference::SideOne,
        side_condition: PokemonSideCondition::Protect,
        amount,
    })
}

fn side_one_switch_to_reserve() -> Instruction {
    Instruction::Switch(SwitchInstruction {
        side_ref: SideReference::SideOne,
        previous_index: PokemonIndex::P0,
        next_index: PokemonIndex::P2,
    })
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
fn replace_the_ejected_and_protect(state: &mut State) -> StateInstructions {
    assert!(state.side_one.force_switch);
    assert!(state.side_one.doubles_effects.residual_switch);
    assert_eq!(state.side_one.side_conditions.protect, 1);

    let replacement = [switch(PokemonIndex::P2), SlotChoice::NONE];
    let mut branches = turn(state, replacement, PASS);
    let mut after = reload(&apply(state, &branches[0]));
    assert_eq!(after.side_one.active_index_of(0), Some(PokemonIndex::P2));
    assert_eq!(after.side_one.side_conditions.protect, 0);
    assert_eq!(after.side_one.slot_b.as_ref().unwrap().protect, 1);

    let attacked = turn(
        &mut after,
        [action(SlotTarget::None), SlotChoice::NONE],
        [action(SlotTarget::Foe(0)), SlotChoice::NONE],
    );
    for branch in &attacked {
        let protected = apply(&after, branch);
        assert_eq!(protected.side_one.pokemon[PokemonIndex::P2].hp, 160);
    }
    branches.remove(0)
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn ability_switch_after_the_turn_does_not_pass_the_protect_streak_on() {
    for ability in [Abilities::EMERGENCYEXIT, Abilities::WIMPOUT] {
        let mut state = protecting_battle();
        let user = &mut state.side_one.pokemon[PokemonIndex::P0];
        user.hp = 81;
        user.ability = ability;
        user.base_ability = ability;
        user.status = PokemonStatus::POISON;
        let mut after = protect_both(&mut state);

        let replaced = replace_the_ejected_and_protect(&mut after);

        assert_eq!(
            replaced.instruction_list,
            vec![
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ResidualSwitch,
                    amount: -1,
                }),
                protect_streak_change(-1),
                Instruction::ToggleSideOneForceSwitch,
                side_one_switch_to_reserve(),
            ],
            "{ability:?}"
        );
    }
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn eject_pack_after_the_turn_does_not_pass_the_protect_streak_on() {
    let mut octolocked = protecting_battle();
    octolocked.side_one.pokemon[PokemonIndex::P0].item = Items::EJECTPACK;
    octolocked
        .side_one
        .volatile_statuses
        .insert(Volatile::OCTOLOCK);
    octolocked
        .side_one
        .damage_dealt
        .occupant_effects
        .octolock_source = 7;
    let mut after = protect_both(&mut octolocked);
    replace_the_ejected_and_protect(&mut after);

    let mut intimidated = protecting_battle();
    intimidated.side_one.pokemon[PokemonIndex::P0].item = Items::EJECTPACK;
    let fainting = &mut intimidated.side_two.pokemon[PokemonIndex::P0];
    fainting.hp = 10;
    fainting.status = PokemonStatus::POISON;
    let intimidator = &mut intimidated.side_two.pokemon[PokemonIndex::P2];
    intimidator.hp = 160;
    intimidator.ability = Abilities::INTIMIDATE;
    let mut fainted = protect_both(&mut intimidated);
    let entry = [switch(PokemonIndex::P2), SlotChoice::NONE];
    let branches = turn(&mut fainted, PASS, entry);
    let mut after = reload(&apply(&fainted, &branches[0]));
    replace_the_ejected_and_protect(&mut after);
}

#[test]
fn switches_during_the_turn_still_reset_the_protect_streak_at_its_end() {
    let marked_entry_and_both_streaks_end = [
        Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: SideReference::SideOne,
            volatile_status: Volatile::NEWLYSWITCHED,
        }),
        Instruction::SwapSlots(SideReference::SideOne),
        protect_streak_change(-1),
        Instruction::SwapSlots(SideReference::SideOne),
        protect_streak_change(-1),
        Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
            side_ref: SideReference::SideOne,
            volatile_status: Volatile::NEWLYSWITCHED,
        }),
    ];
    let mut state = protecting_battle();
    let mut protected = protect_both(&mut state);
    let voluntary = [switch(PokemonIndex::P2), SlotChoice::NONE];

    let branches = turn(&mut protected, voluntary, PASS);

    let mut expected = vec![side_one_switch_to_reserve()];
    expected.extend(marked_entry_and_both_streaks_end.clone());
    assert_eq!(branches[0].instruction_list, expected);

    protected.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::UTURN);
    let pivot = [action(SlotTarget::Foe(0)), SlotChoice::NONE];
    let branches = turn(&mut protected, pivot, PASS);
    let mut pivoting = reload(&apply(&protected, &branches[0]));
    assert!(pivoting.side_one.force_switch);
    assert_eq!(pivoting.side_one.side_conditions.protect, 1);
    let branches = turn(&mut pivoting, voluntary, PASS);

    let mut expected = vec![
        Instruction::ToggleSideOneForceSwitch,
        side_one_switch_to_reserve(),
    ];
    expected.extend(marked_entry_and_both_streaks_end);
    assert_eq!(branches[0].instruction_list, expected);
}

#[cfg(not(feature = "gen4"))]
#[test]
fn bad_dreams_damages_both_and_faint_runs_receiver() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::BADDREAMS;
    state.side_two.pokemon[PokemonIndex::P0].hp = 15;
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::LEVITATE;
    state.side_two.pokemon[PokemonIndex::P0].status = PokemonStatus::SLEEP;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::RECEIVER;
    state.side_two.pokemon[PokemonIndex::P1].status = PokemonStatus::SLEEP;
    let branches = turn(&mut state, PASS, PASS);
    let after = apply(&state, &branches[0]);
    assert_eq!(after.side_two.pokemon[PokemonIndex::P0].hp, 0);
    assert_eq!(after.side_two.pokemon[PokemonIndex::P1].hp, 140);
    assert_eq!(
        after.side_two.pokemon[PokemonIndex::P1].ability,
        Abilities::LEVITATE
    );
}

#[test]
fn future_sight_hits_the_replacement_in_the_targeted_slot() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::FUTURESIGHT);
    state.side_two.pokemon[PokemonIndex::P2].hp = 160;
    let branches = turn(
        &mut state,
        [action(SlotTarget::Foe(1)), SlotChoice::NONE],
        PASS,
    );
    let scheduled = branches
        .iter()
        .map(|branch| apply(&state, branch))
        .find(|after| after.side_two.doubles_effects.future_strike_turns[1] == 2)
        .unwrap();
    let mut after = reload(&scheduled);
    assert_eq!(after.side_two.pokemon[PokemonIndex::P1].hp, 160);
    let branches = turn(
        &mut after,
        PASS,
        [SlotChoice::NONE, switch(PokemonIndex::P2)],
    );
    let mut switched = apply(&after, &branches[0]);
    assert_eq!(switched.side_two.pokemon[PokemonIndex::P2].hp, 160);
    let branches = turn(&mut switched, PASS, PASS);
    let after = apply(&switched, &branches[0]);
    assert_eq!(after.side_two.pokemon[PokemonIndex::P0].hp, 160);
    assert_eq!(after.side_two.pokemon[PokemonIndex::P1].hp, 160);
    assert!(after.side_two.pokemon[PokemonIndex::P2].hp < 160);
}

#[test]
fn healing_wish_only_heals_the_replacement_in_its_slot() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P1]
        .replace_move(PokemonMoveIndex::M0, Choices::HEALINGWISH);
    state.side_one.pokemon[PokemonIndex::P2].hp = 60;
    state.side_one.pokemon[PokemonIndex::P2].status = PokemonStatus::BURN;
    state.side_one.pokemon[PokemonIndex::P3].hp = 40;
    let branches = turn(
        &mut state,
        [SlotChoice::NONE, action(SlotTarget::None)],
        PASS,
    );
    let mut after = reload(&apply(&state, &branches[0]));
    assert_eq!(after.side_one.pokemon[PokemonIndex::P1].hp, 0);
    assert_eq!(after.side_one.side_conditions.healing_wish, 0);
    let branches = turn(
        &mut after,
        [SlotChoice::NONE, switch(PokemonIndex::P2)],
        PASS,
    );
    let after = apply(&after, &branches[0]);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P2].hp, 160);
    assert_eq!(
        after.side_one.pokemon[PokemonIndex::P2].status,
        PokemonStatus::NONE
    );
    assert_eq!(after.side_one.pokemon[PokemonIndex::P3].hp, 40);
    assert!(!after.side_one.doubles_effects.healing_wish[1]);
}

#[test]
fn drag_resolves_the_wish_in_the_incoming_slot() {
    let side = SideReference::SideOne;
    for (red_card, lunar_dance) in [(false, false), (true, false), (false, true), (true, true)] {
        if red_card && cfg!(feature = "gen4") {
            continue;
        }
        let mut state = battle();
        let (one, two) = if red_card {
            state.side_one.pokemon[PokemonIndex::P1]
                .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
            state.side_two.get_active().item = Items::REDCARD;
            ([SlotChoice::NONE, action(SlotTarget::Foe(0))], PASS)
        } else {
            state
                .side_two
                .get_active()
                .replace_move(PokemonMoveIndex::M0, Choices::ROAR);
            (PASS, [action(SlotTarget::Foe(1)), SlotChoice::NONE])
        };
        let condition = if lunar_dance {
            state.side_one.doubles_effects.lunar_dance = [true, true];
            PokemonSideCondition::SlotLunarDance(1)
        } else {
            state.side_one.doubles_effects.healing_wish = [true, true];
            PokemonSideCondition::SlotHealingWish(1)
        };
        state.side_one.side_conditions.stealth_rock = 1;
        let injured = &mut state.side_one.pokemon[PokemonIndex::P2];
        injured.hp = 60;
        injured.status = PokemonStatus::BURN;
        injured.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
        injured.moves[&PokemonMoveIndex::M0].pp = 1;
        state.side_one.pokemon[PokemonIndex::P3].hp = 160;
        let max_pp = if cfg!(feature = "champions") { 20 } else { 56 };
        let gen4 = cfg!(feature = "gen4");
        let modern = cfg!(any(
            feature = "gen8",
            feature = "gen9",
            feature = "champions"
        ));

        let mut entries = [false; 2];
        for branch in turn(&mut state, one, two) {
            let after = apply(&state, &branch);
            let index = after.side_one.active_index_of(1).unwrap();
            if index == PokemonIndex::P1 {
                continue;
            }
            let was_injured = index == PokemonIndex::P2;
            entries[usize::from(was_injured)] = true;
            let start = branch
                .instruction_list
                .iter()
                .position(|instruction| {
                    *instruction
                        == Instruction::Switch(SwitchInstruction {
                            side_ref: side,
                            previous_index: PokemonIndex::P1,
                            next_index: index,
                        })
                })
                .unwrap();
            let effects: Vec<_> = branch.instruction_list[start + 1..]
                .iter()
                .filter(|instruction| {
                    matches!(
                        instruction,
                        Instruction::Heal(_)
                            | Instruction::Damage(_)
                            | Instruction::ChangeStatus(_)
                            | Instruction::DecrementPP(_)
                            | Instruction::ChangeSideCondition(_)
                    )
                })
                .cloned()
                .collect();
            let rock_damage = Instruction::Damage(DamageInstruction {
                side_ref: side,
                damage_amount: 20,
            });
            let mut expected = Vec::new();
            if gen4 {
                expected.push(rock_damage.clone());
            }
            if was_injured || gen4 {
                expected.push(Instruction::Heal(HealInstruction {
                    side_ref: side,
                    heal_amount: 100 * i16::from(was_injured) + 20 * i16::from(gen4),
                }));
            }
            if was_injured {
                expected.push(Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: side,
                    pokemon_index: index,
                    old_status: PokemonStatus::BURN,
                    new_status: PokemonStatus::NONE,
                }));
                if lunar_dance {
                    expected.push(Instruction::DecrementPP(DecrementPPInstruction {
                        side_ref: side,
                        move_index: PokemonMoveIndex::M0,
                        amount: 1 - max_pp,
                    }));
                }
            }
            if was_injured || !modern {
                expected.push(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: side,
                        side_condition: condition,
                        amount: -1,
                    },
                ));
            }
            if !gen4 {
                expected.push(rock_damage);
            }
            assert_eq!(
                effects, expected,
                "red card: {red_card}, Lunar Dance: {lunar_dance}, entrant: {index:?}"
            );
            let wishes = if lunar_dance {
                after.side_one.doubles_effects.lunar_dance
            } else {
                after.side_one.doubles_effects.healing_wish
            };
            assert_eq!(wishes, [true, modern && !was_injured]);
            assert_eq!(
                after.side_one.pokemon[index].hp,
                if gen4 { 160 } else { 140 }
            );
            assert_eq!(after.side_one.pokemon[index].status, PokemonStatus::NONE);
            if was_injured {
                assert_eq!(
                    after.side_one.pokemon[index].moves[&PokemonMoveIndex::M0].pp,
                    if lunar_dance { max_pp } else { 1 }
                );
            }
        }
        assert_eq!(entries, [true; 2]);
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn costar_copies_the_opportunist_boost_only_on_a_later_entry() {
    use PokemonIndex::{P0, P1, P2, P3};

    for (ability, expected_boost) in [(Abilities::DOWNLOAD, 1), (Abilities::ADAPTABILITY, 0)] {
        let mut state = battle();
        state.team_preview = true;
        let selection = [P0, P1, P2, P3];
        for side in [&mut state.side_one, &mut state.side_two] {
            for index in selection {
                side.pokemon[index].hp = 160;
                side.pokemon[index].defense = 120;
                side.pokemon[index].special_defense = 100;
            }
        }
        state.side_one.pokemon[P0].ability = Abilities::OPPORTUNIST;
        state.side_one.pokemon[P1].ability = Abilities::COSTAR;
        state.side_one.pokemon[P1].base_ability = Abilities::COSTAR;
        state.side_two.pokemon[P0].ability = ability;
        let boost = |side_ref| {
            Instruction::Boost(BoostInstruction {
                side_ref,
                stat: PokemonBoostableStat::SpecialAttack,
                amount: 1,
            })
        };
        let before = format!("{state:?}");

        let branches = generate_instructions_for_vgc_team_preview(&mut state, selection, selection);
        check(&mut state, &branches, &before);
        assert_eq!(branches.len(), 1);
        let expected = if expected_boost == 1 {
            vec![boost(SideReference::SideTwo), boost(SideReference::SideOne)]
        } else {
            Vec::new()
        };
        let boosts = |branch: &StateInstructions| {
            branch
                .instruction_list
                .iter()
                .filter(|instruction| matches!(instruction, Instruction::Boost(_)))
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(boosts(&branches[0]), expected);
        let mut started = apply(&state, &branches[0]);
        assert_eq!(started.side_one.special_attack_boost, expected_boost);
        assert_eq!(
            started
                .side_one
                .slot_b
                .as_ref()
                .unwrap()
                .special_attack_boost,
            0
        );

        let branches = turn(&mut started, [SlotChoice::NONE, switch(P2)], PASS);
        assert_eq!(branches.len(), 1);
        let mut switched = apply(&started, &branches[0]);
        let branches = turn(&mut switched, [SlotChoice::NONE, switch(P1)], PASS);
        assert_eq!(branches.len(), 1);
        let expected = if expected_boost == 1 {
            vec![boost(SideReference::SideOne)]
        } else {
            Vec::new()
        };
        assert_eq!(boosts(&branches[0]), expected);
        let returned = apply(&switched, &branches[0]);
        assert_eq!(
            returned
                .side_one
                .slot_b
                .as_ref()
                .unwrap()
                .special_attack_boost,
            expected_boost
        );
    }
}

#[test]
fn healing_wish_keeps_the_user_alive_without_reserves() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P1]
        .replace_move(PokemonMoveIndex::M0, Choices::HEALINGWISH);
    let branches = turn(
        &mut state,
        [SlotChoice::NONE, action(SlotTarget::None)],
        PASS,
    );
    let after = apply(&state, &branches[0]);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P1].hp, 160);
    assert!(!after.side_one.doubles_effects.healing_wish[1]);
}

#[cfg(not(feature = "gen4"))]
#[test]
fn moody_raises_and_lowers_different_stats_and_opportunist_only_copies_raise() {
    use poke_engine::state::SideReference;
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::MOODY;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::OPPORTUNIST;
    let branches = turn(&mut state, PASS, PASS);
    assert_eq!(
        branches.len(),
        if cfg!(any(feature = "gen5", feature = "gen6", feature = "gen7")) {
            42
        } else {
            20
        }
    );
    for branch in branches {
        let raises = branch
            .instruction_list
            .iter()
            .filter_map(|instruction| match instruction {
                Instruction::Boost(boost) if boost.amount == 2 => Some(boost),
                _ => None,
            })
            .collect::<Vec<_>>();
        let drop = branch
            .instruction_list
            .iter()
            .find_map(|instruction| match instruction {
                Instruction::Boost(boost) if boost.amount == -1 => Some(boost),
                _ => None,
            })
            .unwrap();
        assert_eq!(raises.len(), 2);
        assert_eq!(raises[0].side_ref, SideReference::SideOne);
        assert_eq!(raises[1].side_ref, SideReference::SideTwo);
        assert_eq!(raises[0].stat, raises[1].stat);
        assert_ne!(raises[0].stat, drop.stat);
    }
}

#[test]
fn explosion_users_lose_the_last_double_ko_in_modern_generations() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::EXPLOSION);
    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    state.side_two.pokemon[PokemonIndex::P0].hp = 1;
    state.side_two.pokemon[PokemonIndex::P1].hp = 0;
    let branches = turn(
        &mut state,
        [action(SlotTarget::None), SlotChoice::NONE],
        PASS,
    );
    for branch in branches {
        let after = apply(&state, &branch);
        assert!(after.battle_has_ended());
        assert_eq!(after.battle_is_over(), -1.0);
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn harvest_recovers_consumed_berry_between_turns() {
    use poke_engine::engine::state::Weather;
    let mut state = battle();
    let carrier = &mut state.side_one.pokemon[PokemonIndex::P1];
    carrier.ability = Abilities::HARVEST;
    carrier.item = Items::SITRUSBERRY;
    carrier.hp = 80;
    let branches = turn(&mut state, PASS, PASS);
    let mut next = apply(&state, &branches[0]);
    assert_eq!(next.side_one.pokemon[PokemonIndex::P1].hp, 120);
    assert_eq!(next.side_one.pokemon[PokemonIndex::P1].item, Items::NONE);
    let branches = turn(&mut next, PASS, PASS);
    assert_eq!(branches.len(), 2);
    assert!(branches.iter().all(|branch| branch.percentage == 50.0));
    next.weather.weather_type = Weather::SUN;
    next.weather.turns_remaining = 4;
    let branches = turn(&mut next, PASS, PASS);
    assert_eq!(branches.len(), 1);
    assert_eq!(
        apply(&next, &branches[0]).side_one.pokemon[PokemonIndex::P1].item,
        Items::SITRUSBERRY
    );
}

#[cfg(not(feature = "gen4"))]
#[test]
fn tied_last_perish_faints_have_equal_win_probabilities() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    state.side_two.pokemon[PokemonIndex::P1].hp = 0;
    state.side_two.pokemon[PokemonIndex::P0].speed = state.side_one.pokemon[PokemonIndex::P0].speed;
    state.side_one.volatile_statuses.insert(Volatile::PERISH1);
    state.side_two.volatile_statuses.insert(Volatile::PERISH1);
    let branches = turn(&mut state, PASS, PASS);
    assert_eq!(branches.len(), 2);
    assert!(branches.iter().all(|branch| branch.percentage == 50.0));
    let winners = branches
        .iter()
        .map(|branch| apply(&state, branch).battle_is_over())
        .collect::<Vec<_>>();
    assert!(winners.contains(&-1.0));
    assert!(winners.contains(&1.0));
}

#[test]
fn residual_items_status_and_speed_boost_are_ordered_per_position() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P0].item = Items::LEFTOVERS;
    state.side_one.pokemon[PokemonIndex::P0].status = PokemonStatus::POISON;
    state.side_one.pokemon[PokemonIndex::P0].hp = 20;
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::SPEEDBOOST;
    state.side_one.pokemon[PokemonIndex::P1].item = Items::FLAMEORB;
    let branches = turn(&mut state, PASS, PASS);
    let after = apply(&state, &branches[0]);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P0].hp, 10);
    assert_eq!(after.side_one.slot_b.as_ref().unwrap().speed_boost, 1);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P1].hp, 160);
    assert_eq!(
        after.side_one.pokemon[PokemonIndex::P1].status,
        PokemonStatus::BURN
    );
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn salt_cure_and_syrup_bomb_tick_in_the_target_slots() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::SYRUPBOMB);
    state.side_two.pokemon[PokemonIndex::P0].types.0 = PokemonType::WATER;
    state.side_two.volatile_statuses.insert(Volatile::SALTCURE);
    let branches = turn(
        &mut state,
        [action(SlotTarget::Foe(1)), SlotChoice::NONE],
        PASS,
    );
    let hit = branches
        .iter()
        .map(|branch| apply(&state, branch))
        .find(|after| {
            after
                .side_two
                .slot_b
                .as_ref()
                .unwrap()
                .volatile_statuses
                .contains(&Volatile::SYRUPBOMB)
        })
        .unwrap();
    assert_eq!(hit.side_two.slot_b.as_ref().unwrap().speed_boost, -1);
    let salt_damage = if cfg!(feature = "champions") { 20 } else { 40 };
    assert_eq!(hit.side_two.pokemon[PokemonIndex::P0].hp, 160 - salt_damage);
    let mut after = reload(&hit);
    for speed in [-2, -3, -3] {
        let branches = turn(&mut after, PASS, PASS);
        after = apply(&after, &branches[0]);
        assert_eq!(after.side_two.slot_b.as_ref().unwrap().speed_boost, speed);
    }
    assert!(!after
        .side_two
        .slot_b
        .unwrap()
        .volatile_statuses
        .contains(&Volatile::SYRUPBOMB));
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn leaving_source_clears_octolock_and_syrup_bomb() {
    for (move_id, volatile) in [
        (Choices::OCTOLOCK, Volatile::OCTOLOCK),
        (Choices::SYRUPBOMB, Volatile::SYRUPBOMB),
    ] {
        let mut state = battle();
        state.side_one.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, move_id);
        state.side_one.pokemon[PokemonIndex::P2].hp = 160;
        let branches = turn(
            &mut state,
            [SlotChoice::NONE, action(SlotTarget::Foe(1))],
            PASS,
        );
        let hit = branches
            .iter()
            .map(|branch| apply(&state, branch))
            .find(|after| {
                after
                    .side_two
                    .slot_b
                    .as_ref()
                    .unwrap()
                    .volatile_statuses
                    .contains(&volatile)
            })
            .unwrap();
        let target = hit.side_two.slot_b.as_ref().unwrap();
        let stage = if volatile == Volatile::OCTOLOCK {
            assert_eq!(target.special_defense_boost, -1);
            target.defense_boost
        } else {
            target.speed_boost
        };
        assert_eq!(stage, -1);
        let mut hit = reload(&hit);
        let branches = turn(&mut hit, [SlotChoice::NONE, switch(PokemonIndex::P2)], PASS);
        let after = apply(&hit, &branches[0]);
        let target = after.side_two.slot_b.unwrap();
        assert!(!target.volatile_statuses.contains(&volatile));
        if volatile == Volatile::OCTOLOCK {
            assert_eq!(target.defense_boost, -1);
            assert_eq!(target.special_defense_boost, -1);
        } else {
            assert_eq!(target.speed_boost, -1);
        }
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
#[test]
fn emergency_exit_at_half_health_interrupts_u_turn_by_generation() {
    let mut state = battle();
    let user = &mut state.side_one.pokemon[PokemonIndex::P0];
    user.speed = 200;
    user.replace_move(PokemonMoveIndex::M0, Choices::UTURN);
    let target = &mut state.side_two.pokemon[PokemonIndex::P1];
    target.hp = 81;
    target.defense = 180;
    target.ability = Abilities::WIMPOUT;
    state.side_one.pokemon[PokemonIndex::P2].hp = 160;
    state.side_two.pokemon[PokemonIndex::P2].hp = 160;
    let branches = turn(
        &mut state,
        [action(SlotTarget::Foe(1)), SlotChoice::NONE],
        PASS,
    );
    for branch in branches {
        let after = apply(&state, &branch);
        assert!(after.side_two.slot_b.as_ref().unwrap().force_switch);
        assert_eq!(after.side_one.force_switch, cfg!(feature = "champions"));
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn ally_switch_leaves_position_effects_in_place() {
    use poke_engine::engine::state::Weather;
    use poke_engine::state::SideReference;
    let mut state = battle();
    state.weather.weather_type = Weather::SUN;
    state.weather.turns_remaining = 3;
    let effects = &mut state.side_one.doubles_effects;
    effects.healing_wish[1] = true;
    effects.future_strike_turns[0] = 1;
    effects.future_strike_source[0] = 7;
    effects.harvest_berries[PokemonIndex::P1 as usize] = 26;
    effects.residual_switch = true;
    state
        .side_one
        .damage_dealt
        .occupant_effects
        .booster_activated = true;
    let harvester = &mut state.side_one.pokemon[PokemonIndex::P1];
    harvester.ability = Abilities::HARVEST;
    harvester.special_defense = 500;
    state.side_one.pokemon[PokemonIndex::P2].hp = 60;

    let swap = vec![Instruction::SwapSlots(SideReference::SideOne)];
    let effects = state.side_one.doubles_effects.clone();
    state.apply_instructions(&swap);
    assert_eq!(state.side_one.active_index_of(0), Some(PokemonIndex::P1));
    assert_eq!(state.side_one.doubles_effects, effects);
    let moved = &state.side_one.slot_b.as_ref().unwrap().damage_dealt;
    assert!(moved.occupant_effects.booster_activated);
    assert!(
        !state
            .side_one
            .damage_dealt
            .occupant_effects
            .booster_activated
    );
    let mut state = reload(&state);
    assert_eq!(state.side_one.doubles_effects, effects);
    state.side_one.doubles_effects.residual_switch = false;

    let branches = turn(&mut state, PASS, PASS);
    assert_eq!(branches.len(), 1);
    let mut after = reload(&apply(&state, &branches[0]));
    let struck = &after.side_one.pokemon[PokemonIndex::P1];
    assert!(struck.hp < 160);
    assert_eq!(struck.item, Items::SITRUSBERRY);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P0].hp, 160);
    assert_eq!(after.side_one.doubles_effects.future_strike_turns, [0, 0]);
    assert!(after.side_one.doubles_effects.healing_wish[1]);

    let branches = turn(
        &mut after,
        [SlotChoice::NONE, switch(PokemonIndex::P2)],
        PASS,
    );
    let healed = apply(&after, &branches[0]);
    assert_eq!(healed.side_one.active_index_of(1), Some(PokemonIndex::P2));
    assert_eq!(healed.side_one.pokemon[PokemonIndex::P2].hp, 160);
    assert_eq!(healed.side_one.doubles_effects.healing_wish, [false, false]);
}

#[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
#[test]
fn heavy_duty_boots_still_absorb_toxic_spikes() {
    for (types, layers) in [
        ((PokemonType::POISON, PokemonType::TYPELESS), 0),
        ((PokemonType::NORMAL, PokemonType::TYPELESS), 2),
    ] {
        let mut state = battle();
        let conditions = &mut state.side_one.side_conditions;
        conditions.toxic_spikes = 2;
        conditions.stealth_rock = 1;
        conditions.spikes = 3;
        let entrant = &mut state.side_one.pokemon[PokemonIndex::P2];
        entrant.hp = 160;
        entrant.item = Items::HEAVYDUTYBOOTS;
        entrant.types = types;
        let branches = turn(
            &mut state,
            [SlotChoice::NONE, switch(PokemonIndex::P2)],
            PASS,
        );
        assert_eq!(branches.len(), 1);
        let after = apply(&state, &branches[0]);
        let entrant = &after.side_one.pokemon[PokemonIndex::P2];
        assert_eq!(after.side_one.side_conditions.toxic_spikes, layers);
        assert_eq!(entrant.hp, 160);
        assert_eq!(entrant.status, PokemonStatus::NONE);
    }
}

#[test]
fn double_ko_is_terminal_in_every_generation() {
    let mut state = battle();
    for side in [&mut state.side_one, &mut state.side_two] {
        for index in pokemon_index_iter() {
            side.pokemon[index].hp = 0;
        }
    }
    assert!(state.battle_has_ended());
    assert_eq!(state.battle_is_over(), -1.0);
    state.side_two.pokemon[PokemonIndex::P0].hp = 1;
    assert!(state.battle_has_ended());
    assert_eq!(state.battle_is_over(), -1.0);
    state.side_one.pokemon[PokemonIndex::P0].hp = 1;
    assert!(!state.battle_has_ended());
    assert_eq!(state.battle_is_over(), 0.0);
}

#[test]
fn residual_speed_ties_branch_only_when_observable() {
    let mut state = battle();
    for side in [&mut state.side_one, &mut state.side_two] {
        for index in [PokemonIndex::P0, PokemonIndex::P1] {
            let pokemon = &mut side.pokemon[index];
            pokemon.speed = 100;
            pokemon.status = PokemonStatus::POISON;
            pokemon.item = Items::LEFTOVERS;
            pokemon.hp = 100;
        }
    }
    let branches = turn(&mut state, PASS, PASS);
    assert_eq!(branches.len(), 1);
    let after = apply(&state, &branches[0]);
    for side in [&after.side_one, &after.side_two] {
        assert_eq!(side.pokemon[PokemonIndex::P0].hp, 90);
        assert_eq!(side.pokemon[PokemonIndex::P1].hp, 90);
    }

    #[cfg(not(feature = "gen4"))]
    {
        let mut state = battle();
        for side in [&mut state.side_one, &mut state.side_two] {
            for index in [PokemonIndex::P0, PokemonIndex::P1] {
                let pokemon = &mut side.pokemon[index];
                pokemon.speed = 100;
                pokemon.ability = Abilities::HEALER;
                pokemon.item = Items::LEFTOVERS;
                pokemon.hp = 100;
            }
        }
        assert_eq!(turn(&mut state, PASS, PASS).len(), 1);
    }

    state.side_one.pokemon[PokemonIndex::P0].hp = 1;
    state.side_one.pokemon[PokemonIndex::P0].item = Items::NONE;
    let branches = turn(&mut state, PASS, PASS);
    assert!(
        branches.len() > 1 && branches.len() <= 24,
        "{}",
        branches.len()
    );
    assert!(branches
        .iter()
        .all(|branch| apply(&state, branch).side_one.pokemon[PokemonIndex::P0].hp == 0));
}

#[test]
fn preview_drop_of_a_damaged_reserve_is_reversible() {
    use poke_engine::state::SideReference;
    let mut state = battle();
    state.team_preview = true;
    for side in [&mut state.side_one, &mut state.side_two] {
        for index in pokemon_index_iter() {
            side.pokemon[index].hp = 160;
        }
    }
    state.side_one.pokemon[PokemonIndex::P5].id = PokemonName::SYLVEON;
    state.side_one.pokemon[PokemonIndex::P5].hp = 70;
    let selection = [
        PokemonIndex::P0,
        PokemonIndex::P1,
        PokemonIndex::P2,
        PokemonIndex::P3,
    ];
    let before = format!("{state:?}");
    let branches = generate_instructions_for_vgc_team_preview(&mut state, selection, selection);
    check(&mut state, &branches, &before);
    let drop = Instruction::TeamPreviewFaintIndex(
        SideReference::SideOne,
        PokemonIndex::P5,
        PokemonName::SYLVEON,
        70,
    );
    assert!(branches[0].instruction_list.contains(&drop));
    let after = apply(&state, &branches[0]);
    assert_eq!(after.side_one.pokemon[PokemonIndex::P5].hp, 0);
    assert_eq!(
        after.side_one.pokemon[PokemonIndex::P5].id,
        PokemonName::NONE
    );
}

#[test]
fn doom_desire_strikes_later_with_steel_typing() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::DOOMDESIRE);
    state.side_two.pokemon[PokemonIndex::P1].types = (PokemonType::DARK, PokemonType::TYPELESS);
    let branches = turn(
        &mut state,
        [action(SlotTarget::Foe(1)), SlotChoice::NONE],
        PASS,
    );
    let mut scheduled = branches
        .iter()
        .map(|branch| reload(&apply(&state, branch)))
        .find(|after| after.side_two.doubles_effects.future_strike_turns[1] > 0)
        .unwrap();
    assert_eq!(scheduled.side_two.pokemon[PokemonIndex::P1].hp, 160);
    assert_eq!(scheduled.side_two.doubles_effects.future_strike_turns[1], 2);
    assert!(scheduled.side_two.doubles_effects.future_strike_source[1] > 12);
    let branches = turn(&mut scheduled, PASS, PASS);
    let mut next = reload(&apply(&scheduled, &branches[0]));
    let branches = turn(&mut next, PASS, PASS);
    let after = apply(&next, &branches[0]);
    assert!(after.side_two.pokemon[PokemonIndex::P1].hp < 160);
    assert_eq!(after.side_two.doubles_effects.future_strike_source[1], 0);
}

#[test]
fn lunar_dance_restores_pp_on_a_healthy_replacement() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P1]
        .replace_move(PokemonMoveIndex::M0, Choices::LUNARDANCE);
    state.side_one.pokemon[PokemonIndex::P2].hp = 160;
    state.side_one.pokemon[PokemonIndex::P2].replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    state.side_one.pokemon[PokemonIndex::P2].moves[&PokemonMoveIndex::M0].pp = 1;
    let branches = turn(
        &mut state,
        [SlotChoice::NONE, action(SlotTarget::None)],
        PASS,
    );
    let mut after = reload(&apply(&state, &branches[0]));
    assert!(after.side_one.doubles_effects.lunar_dance[1]);
    let branches = turn(
        &mut after,
        [SlotChoice::NONE, switch(PokemonIndex::P2)],
        PASS,
    );
    let after = apply(&after, &branches[0]);
    assert_eq!(
        after.side_one.pokemon[PokemonIndex::P2].moves[&PokemonMoveIndex::M0].pp,
        if cfg!(feature = "champions") { 20 } else { 56 }
    );
    assert!(!after.side_one.doubles_effects.lunar_dance[1]);
}

const FUTURE_STRIKES: [(Choices, i8, f32); 2] = [
    (
        Choices::FUTURESIGHT,
        0,
        if cfg!(feature = "gen4") { 90.0 } else { 100.0 },
    ),
    (
        Choices::DOOMDESIRE,
        12,
        if cfg!(feature = "gen4") { 85.0 } else { 100.0 },
    ),
];

fn assert_future_strike_at(
    state: &mut State,
    one: SideAction,
    two: SideAction,
    slot: usize,
    source: i8,
    accuracy: f32,
) {
    let mut scheduled = 0.0;
    for branch in turn(state, one, two) {
        let effects = reload(&apply(state, &branch)).side_two.doubles_effects;
        if effects.future_strike_turns == [0, 0] {
            assert_eq!(effects.future_strike_source, [0, 0]);
            continue;
        }
        scheduled += branch.percentage;
        let mut turns = [0, 0];
        turns[slot] = 2;
        let mut sources = [0, 0];
        sources[slot] = source;
        assert_eq!(effects.future_strike_turns, turns);
        assert_eq!(effects.future_strike_source, sources);
    }
    assert!((scheduled - accuracy).abs() < 0.001, "{}", scheduled);
}

#[test]
fn future_strikes_follow_redirection() {
    for (strike, offset, accuracy) in FUTURE_STRIKES {
        for caster in 0..2 {
            for target in 0..2 {
                let redirector = 1 - target;
                let mut state = battle();
                let user = state.side_one.active_index_of(caster).unwrap();
                state.side_one.pokemon[user].replace_move(PokemonMoveIndex::M0, strike);
                let foe = state.side_two.active_index_of(redirector).unwrap();
                state.side_two.pokemon[foe].replace_move(PokemonMoveIndex::M0, Choices::FOLLOWME);
                let (mut one, mut two) = (PASS, PASS);
                one[caster] = action(SlotTarget::Foe(target));
                let source = caster as i8 + 1 + offset;
                assert_future_strike_at(&mut state, one, two, target, source, accuracy);
                two[redirector] = action(SlotTarget::None);
                assert_future_strike_at(&mut state, one, two, redirector, source, accuracy);
            }
        }
    }
}

#[test]
fn future_strikes_on_an_ally_follow_the_foe_redirection() {
    for (strike, offset, accuracy) in FUTURE_STRIKES {
        for caster in 0..2 {
            for redirector in 0..2 {
                let mut state = battle();
                let user = state.side_one.active_index_of(caster).unwrap();
                state.side_one.pokemon[user].replace_move(PokemonMoveIndex::M0, strike);
                let foe = state.side_two.active_index_of(redirector).unwrap();
                state.side_two.pokemon[foe].replace_move(PokemonMoveIndex::M0, Choices::FOLLOWME);
                let (mut one, mut two) = (PASS, PASS);
                one[caster] = action(SlotTarget::Own(1 - caster));
                let on_ally: f32 = turn(&mut state, one, two)
                    .iter()
                    .filter(|branch| {
                        let after = reload(&apply(&state, branch));
                        after.side_one.doubles_effects.future_strike_turns[1 - caster] == 2
                    })
                    .map(|branch| branch.percentage)
                    .sum();
                assert!((on_ally - accuracy).abs() < 0.001, "{}", on_ally);
                two[redirector] = action(SlotTarget::None);
                let source = caster as i8 + 1 + offset;
                assert_future_strike_at(&mut state, one, two, redirector, source, accuracy);
            }
        }
    }
}

#[test]
fn sleep_talk_schedules_the_called_future_strike() {
    for (strike, offset, accuracy) in FUTURE_STRIKES {
        for caster in 0..2 {
            let mut state = battle();
            let user = state.side_one.active_index_of(caster).unwrap();
            let user = &mut state.side_one.pokemon[user];
            user.replace_move(PokemonMoveIndex::M0, Choices::SLEEPTALK);
            user.replace_move(PokemonMoveIndex::M1, strike);
            for index in [PokemonMoveIndex::M2, PokemonMoveIndex::M3] {
                user.replace_move(index, Choices::NONE);
            }
            user.status = PokemonStatus::SLEEP;
            let mut one = PASS;
            one[caster] = action(SlotTarget::None);
            let mut scheduled = [0.0; 2];
            for branch in turn(&mut state, one, PASS) {
                let after = reload(&apply(&state, &branch));
                assert_eq!(after.side_one.future_sight.0, 0);
                assert_eq!(after.side_one.slot_b.unwrap().future_sight.0, 0);
                let effects = after.side_two.doubles_effects;
                for slot in 0..2 {
                    if effects.future_strike_turns[slot] > 0 {
                        assert_eq!(
                            effects.future_strike_source[slot],
                            caster as i8 + 1 + offset
                        );
                        scheduled[slot] += branch.percentage;
                    }
                }
            }
            for chance in scheduled {
                assert!((chance - accuracy / 2.0).abs() < 0.001, "{}", chance);
            }
        }
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
#[test]
fn instruct_schedules_the_repeated_future_strike() {
    for (strike, offset, accuracy) in FUTURE_STRIKES {
        for caster in 0..2 {
            for target in 0..2 {
                let mut state = battle();
                state.use_last_used_move = true;
                let user = state.side_one.active_index_of(caster).unwrap();
                state.side_one.pokemon[user].replace_move(PokemonMoveIndex::M0, strike);
                let partner = state.side_one.active_index_of(1 - caster).unwrap();
                state.side_one.pokemon[partner]
                    .replace_move(PokemonMoveIndex::M0, Choices::INSTRUCT);
                if caster == 1 {
                    state.side_one.swap_slots();
                }
                state.side_one.last_used_move =
                    poke_engine::state::LastUsedMove::Move(PokemonMoveIndex::M0);
                state.side_one.volatile_status_durations.last_move_target = SlotTarget::Foe(target);
                if caster == 1 {
                    state.side_one.swap_slots();
                }
                let mut one = PASS;
                one[1 - caster] = action(SlotTarget::Own(caster));
                let source = caster as i8 + 1 + offset;
                assert_future_strike_at(&mut state, one, PASS, target, source, accuracy);
            }
        }
    }
}

#[test]
fn a_pending_future_strike_blocks_another_on_its_position() {
    for (strike, _, _) in FUTURE_STRIKES {
        for legacy in [false, true] {
            let mut state = battle();
            state.side_one.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, strike);
            if legacy {
                state.side_one.future_sight = (2, PokemonIndex::P0);
            } else {
                state.side_two.doubles_effects.future_strike_turns[0] = 2;
                state.side_two.doubles_effects.future_strike_source[0] = 1;
            }
            for branch in turn(
                &mut state,
                [SlotChoice::NONE, action(SlotTarget::Foe(0))],
                PASS,
            ) {
                let after = reload(&apply(&state, &branch));
                let effects = after.side_two.doubles_effects;
                assert_eq!(after.side_one.future_sight.0, i8::from(legacy));
                assert_eq!(effects.future_strike_turns, [i8::from(!legacy), 0]);
                assert_eq!(effects.future_strike_source, [i8::from(!legacy), 0]);
            }
        }
    }
}

#[test]
fn sleep_talk_lunar_dance_marks_its_own_condition() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P2].hp = 160;
    let user = &mut state.side_one.pokemon[PokemonIndex::P1];
    user.replace_move(PokemonMoveIndex::M0, Choices::SLEEPTALK);
    user.replace_move(PokemonMoveIndex::M1, Choices::LUNARDANCE);
    for index in [PokemonMoveIndex::M2, PokemonMoveIndex::M3] {
        user.replace_move(index, Choices::NONE);
    }
    user.status = PokemonStatus::SLEEP;
    let one = [SlotChoice::NONE, action(SlotTarget::None)];
    for branch in turn(&mut state, one, PASS) {
        let after = reload(&apply(&state, &branch)).side_one;
        assert_eq!(after.pokemon[PokemonIndex::P1].hp, 0);
        assert_eq!(after.doubles_effects.lunar_dance, [false, true]);
        assert_eq!(after.doubles_effects.healing_wish, [false, false]);
    }
    state.side_one.pokemon[PokemonIndex::P2].hp = 0;
    for branch in turn(&mut state, one, PASS) {
        let after = reload(&apply(&state, &branch)).side_one;
        assert_eq!(after.pokemon[PokemonIndex::P1].hp, 160);
        assert_eq!(after.doubles_effects.lunar_dance, [false, false]);
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
#[test]
fn a_dancer_copying_lunar_dance_marks_its_own_slot() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P2].hp = 160;
    state.side_one.pokemon[PokemonIndex::P0]
        .replace_move(PokemonMoveIndex::M0, Choices::LUNARDANCE);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::DANCER;
    for branch in turn(
        &mut state,
        [action(SlotTarget::None), SlotChoice::NONE],
        PASS,
    ) {
        let after = reload(&apply(&state, &branch)).side_one;
        assert_eq!(after.pokemon[PokemonIndex::P0].hp, 0);
        assert_eq!(after.pokemon[PokemonIndex::P1].hp, 0);
        assert_eq!(after.doubles_effects.lunar_dance, [true, true]);
        assert_eq!(after.doubles_effects.healing_wish, [false, false]);
    }
}

#[test]
fn pending_healing_wish_and_lunar_dance_resolve_in_turn() {
    let spends_unused = cfg!(any(
        feature = "gen4",
        feature = "gen5",
        feature = "gen6",
        feature = "gen7"
    ));
    for (missing_hp, missing_pp) in [(0, 0), (0, 5), (50, 0), (50, 5)] {
        let mut state = battle();
        state.side_one.doubles_effects.healing_wish[0] = true;
        state.side_one.doubles_effects.lunar_dance[0] = true;
        let reserve = &mut state.side_one.pokemon[PokemonIndex::P2];
        reserve.hp = 160 - missing_hp;
        for index in [
            PokemonMoveIndex::M1,
            PokemonMoveIndex::M2,
            PokemonMoveIndex::M3,
        ] {
            reserve.replace_move(index, Choices::NONE);
        }
        reserve.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
        let max_pp = if cfg!(feature = "champions") { 20 } else { 56 };
        reserve.moves[&PokemonMoveIndex::M0].pp = max_pp - missing_pp;
        for branch in turn(
            &mut state,
            [switch(PokemonIndex::P2), SlotChoice::NONE],
            PASS,
        ) {
            let after = reload(&apply(&state, &branch)).side_one;
            let entered = &after.pokemon[PokemonIndex::P2];
            assert_eq!(entered.hp, 160);
            assert_eq!(entered.moves[&PokemonMoveIndex::M0].pp, max_pp);
            assert_eq!(
                after.doubles_effects.healing_wish[0],
                missing_hp == 0 && !spends_unused
            );
            assert_eq!(
                after.doubles_effects.lunar_dance[0],
                missing_pp == 0 && !spends_unused
            );
        }
    }
}

#[test]
fn future_strikes_retarget_when_the_target_faints_first() {
    for (strike, offset, accuracy) in FUTURE_STRIKES {
        for caster in 0..2 {
            for target in 0..2 {
                let mut state = battle();
                let user = state.side_one.active_index_of(caster).unwrap();
                state.side_one.pokemon[user].replace_move(PokemonMoveIndex::M0, strike);
                let partner = state.side_one.active_index_of(1 - caster).unwrap();
                state.side_one.pokemon[partner]
                    .replace_move(PokemonMoveIndex::M0, Choices::AERIALACE);
                state.side_one.pokemon[partner].speed = 300;
                let foe = state.side_two.active_index_of(target).unwrap();
                state.side_two.pokemon[foe].hp = 1;
                assert_future_strike_at(
                    &mut state,
                    [action(SlotTarget::Foe(target)); 2],
                    PASS,
                    1 - target,
                    caster as i8 + 1 + offset,
                    accuracy,
                );
            }
        }
    }
}

#[test]
fn lunar_dance_restores_the_max_pp_of_each_generation() {
    let generation = if cfg!(feature = "gen4") {
        0
    } else if cfg!(feature = "gen5") {
        1
    } else if cfg!(feature = "gen6") {
        2
    } else if cfg!(feature = "gen7") {
        3
    } else if cfg!(feature = "gen8") {
        4
    } else if cfg!(feature = "gen9") {
        5
    } else {
        6
    };
    for (restored, max_pp) in [
        (Choices::CLAMP, [16, 24, 24, 24, 24, 24, 16]),
        (Choices::DRAINPUNCH, [8, 16, 16, 16, 16, 16, 12]),
        (Choices::SWORDSDANCE, [48, 48, 32, 32, 32, 32, 20]),
        (Choices::GROWTH, [64, 64, 32, 32, 32, 32, 20]),
        (Choices::LEECHLIFE, [24, 24, 24, 16, 16, 16, 12]),
        (Choices::ZIPPYZAP, [24, 24, 24, 24, 16, 16, 12]),
        (Choices::RECOVER, [16, 16, 16, 16, 16, 8, 8]),
        (Choices::PROTECT, [16, 16, 16, 16, 16, 16, 8]),
        (Choices::NIGHTSLASH, [24, 24, 24, 24, 24, 24, 20]),
        (Choices::HIDDENPOWERFIRE60, [24, 24, 24, 24, 24, 24, 16]),
        (Choices::HIDDENPOWERICE70, [24, 24, 24, 24, 24, 24, 16]),
        (Choices::RETURN102, [32, 32, 32, 32, 32, 32, 20]),
        (Choices::TRUMPCARD, [5, 5, 5, 5, 5, 5, 8]),
        (Choices::SKETCH, [1, 1, 1, 1, 1, 1, 1]),
        (Choices::TACKLE, [56, 56, 56, 56, 56, 56, 20]),
    ] {
        let mut state = battle();
        state.side_one.doubles_effects.lunar_dance[1] = true;
        let reserve = &mut state.side_one.pokemon[PokemonIndex::P2];
        reserve.hp = 160;
        reserve.replace_move(PokemonMoveIndex::M3, restored);
        reserve.moves[&PokemonMoveIndex::M3].pp = 0;
        let mut state = reload(&state);
        for branch in turn(
            &mut state,
            [SlotChoice::NONE, switch(PokemonIndex::P2)],
            PASS,
        ) {
            let after = reload(&apply(&state, &branch));
            assert!(!after.side_one.doubles_effects.lunar_dance[1]);
            assert_eq!(
                after.side_one.pokemon[PokemonIndex::P2].moves[&PokemonMoveIndex::M3].pp,
                max_pp[generation],
                "{restored:?}"
            );
        }
    }
}

#[test]
fn waiting_trace_copies_an_eligible_switch_in_ability() {
    for (item, other_ability, expected) in [
        (Items::NONE, Abilities::ILLUSION, 100.0),
        (Items::NONE, Abilities::NOABILITY, 0.0),
        #[cfg(any(feature = "gen9", feature = "champions"))]
        (Items::ABILITYSHIELD, Abilities::ILLUSION, 0.0),
    ] {
        let mut state = battle();
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
        state.side_one.pokemon[PokemonIndex::P1].item = item;
        state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::ILLUSION;
        state.side_two.pokemon[PokemonIndex::P1].ability = other_ability;
        let entrant = &mut state.side_two.pokemon[PokemonIndex::P2];
        entrant.hp = 160;
        entrant.ability = Abilities::INTIMIDATE;

        let branches = turn(
            &mut state,
            PASS,
            [switch(PokemonIndex::P2), SlotChoice::NONE],
        );
        let mut copied = 0.0;
        for branch in &branches {
            let after = apply(&state, branch);
            let ability = after.side_one.pokemon[PokemonIndex::P1].ability;
            if ability == Abilities::INTIMIDATE {
                copied += branch.percentage;
                assert_eq!(after.side_two.attack_boost, -1);
            } else {
                assert_eq!(ability, Abilities::TRACE);
                assert_eq!(after.side_two.attack_boost, 0);
            }
        }
        assert!((copied - expected).abs() < 0.01, "{}", copied);
    }
}

#[test]
fn entering_trace_copies_an_ability_that_a_foe_copies_on_the_same_entry() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P0].hp = 0;
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
    state.side_two.pokemon[PokemonIndex::P0].hp = 0;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::ILLUSION;
    for (side, speed) in [(&mut state.side_one, 200), (&mut state.side_two, 20)] {
        let entrant = &mut side.pokemon[PokemonIndex::P2];
        entrant.hp = 160;
        entrant.speed = speed;
        entrant.ability = Abilities::TRACE;
        side.force_switch = true;
    }

    let branches = turn(
        &mut state,
        [switch(PokemonIndex::P2), SlotChoice::NONE],
        [switch(PokemonIndex::P2), SlotChoice::NONE],
    );

    for branch in &branches {
        let after = apply(&state, branch);
        for side in [&after.side_one, &after.side_two] {
            assert_eq!(
                side.pokemon[PokemonIndex::P2].ability,
                Abilities::INTIMIDATE
            );
        }
    }
}

#[test]
fn trace_copies_on_a_forced_entry() {
    for (trace_side, trace_index) in [
        (SideReference::SideOne, PokemonIndex::P1),
        (SideReference::SideTwo, PokemonIndex::P2),
    ] {
        let mut state = battle();
        state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::ROAR);
        state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::INTIMIDATE;
        state.side_two.pokemon[PokemonIndex::P2].hp = 160;
        state.side_two.pokemon[PokemonIndex::P2].ability = Abilities::INTIMIDATE;
        state.get_side(&trace_side).pokemon[trace_index].ability = Abilities::TRACE;

        let branches = turn(
            &mut state,
            [action(SlotTarget::Foe(0)), SlotChoice::NONE],
            PASS,
        );

        for branch in &branches {
            let after = apply(&state, branch);
            assert_eq!(after.side_two.active_index, PokemonIndex::P2);
            assert_eq!(
                after.get_side_immutable(&trace_side).pokemon[trace_index].ability,
                Abilities::INTIMIDATE
            );
        }
    }
}

#[test]
fn trace_users_on_both_sides_copy_after_a_forced_entry() {
    for (user, own_foe, dragged) in [
        (Abilities::INTIMIDATE, Abilities::ILLUSION, Abilities::TRACE),
        (Abilities::ILLUSION, Abilities::TRACE, Abilities::INTIMIDATE),
    ] {
        for speed in [10, 100, 200] {
            let mut state = battle();
            state.side_one.pokemon[PokemonIndex::P0]
                .replace_move(PokemonMoveIndex::M0, Choices::ROAR);
            state.side_one.pokemon[PokemonIndex::P0].ability = user;
            state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
            state.side_one.pokemon[PokemonIndex::P1].speed = 100;
            state.side_two.pokemon[PokemonIndex::P1].ability = own_foe;
            state.side_two.pokemon[PokemonIndex::P1].speed = speed;
            let entrant = &mut state.side_two.pokemon[PokemonIndex::P2];
            entrant.hp = 160;
            entrant.speed = speed;
            entrant.ability = dragged;

            let branches = turn(
                &mut state,
                [action(SlotTarget::Foe(0)), SlotChoice::NONE],
                PASS,
            );

            for branch in &branches {
                let after = apply(&state, branch);
                assert_eq!(after.side_two.active_index, PokemonIndex::P2);
                for side in [&after.side_one, &after.side_two] {
                    assert!([
                        side.pokemon[side.active_index].ability,
                        side.pokemon[PokemonIndex::P1].ability
                    ]
                    .iter()
                    .all(|ability| *ability != Abilities::TRACE));
                }
            }
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn waiting_trace_users_copy_in_speed_order_and_split_ties() {
    for (trick_room, own_speed, foe_speed, expected) in [
        (false, 120, 80, 100.0),
        (false, 80, 120, 50.0),
        (true, 120, 80, 50.0),
        (false, 100, 100, 75.0),
    ] {
        let mut state = battle();
        state.trick_room.active = trick_room;
        state.trick_room.turns_remaining = if trick_room { 3 } else { 0 };
        for (side, speed, ability) in [
            (&mut state.side_one, own_speed, Abilities::DROUGHT),
            (&mut state.side_two, foe_speed, Abilities::DRIZZLE),
        ] {
            side.pokemon[PokemonIndex::P0].hp = 0;
            side.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
            side.pokemon[PokemonIndex::P1].speed = speed;
            side.pokemon[PokemonIndex::P2].hp = 1;
            side.pokemon[PokemonIndex::P2].ability = ability;
            side.side_conditions.stealth_rock = 1;
            side.force_switch = true;
        }
        let choices = [switch(PokemonIndex::P2), SlotChoice::NONE];

        let entrant_copied: f32 = turn(&mut state, choices, choices)
            .iter()
            .filter(|branch| {
                apply(&state, branch).side_one.pokemon[PokemonIndex::P1].ability
                    == Abilities::DRIZZLE
            })
            .map(|branch| branch.percentage)
            .sum();

        assert!(
            (entrant_copied - expected).abs() < 0.01,
            "{}",
            entrant_copied
        );
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn entering_imposter_that_copies_trace_copies_an_ability() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::INTIMIDATE;
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::ILLUSION;
    let ditto = &mut state.side_two.pokemon[PokemonIndex::P2];
    ditto.id = poke_engine::pokemon::PokemonName::DITTO;
    ditto.hp = 160;
    ditto.ability = Abilities::IMPOSTER;

    let branches = turn(
        &mut state,
        PASS,
        [switch(PokemonIndex::P2), SlotChoice::NONE],
    );

    for branch in &branches {
        let after = apply(&state, branch);
        assert_eq!(
            after.side_two.pokemon[PokemonIndex::P2].ability,
            Abilities::INTIMIDATE
        );
        assert_eq!(
            after.side_one.pokemon[PokemonIndex::P1].ability,
            Abilities::INTIMIDATE
        );
    }
}

#[cfg(any(
    feature = "gen6",
    feature = "gen7",
    feature = "champions",
    feature = "bss"
))]
#[test]
fn mega_trace_copies_and_starts_either_foe_ability() {
    let mega = SlotChoice {
        choice: MoveChoice::MoveMega(PokemonMoveIndex::M0),
        target: SlotTarget::None,
    };
    for (index, actions) in [
        (PokemonIndex::P0, [mega, SlotChoice::NONE]),
        (PokemonIndex::P1, [SlotChoice::NONE, mega]),
    ] {
        for right_ability in [Abilities::DOWNLOAD, Abilities::INTIMIDATE] {
            let mut state = battle();
            let alakazam = &mut state.side_one.pokemon[index];
            alakazam.id = PokemonName::ALAKAZAM;
            alakazam.item = Items::ALAKAZITE;
            alakazam.ability = Abilities::INNERFOCUS;
            alakazam.base_ability = Abilities::INNERFOCUS;
            alakazam.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
            state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::INTIMIDATE;
            state.side_two.pokemon[PokemonIndex::P1].ability = right_ability;

            let branches = turn(&mut state, actions, PASS);

            let unique = right_ability != Abilities::INTIMIDATE;
            assert_eq!(branches.len(), if unique { 2 } else { 1 });
            let mut copied = Vec::new();
            for branch in &branches {
                assert_eq!(branch.percentage, if unique { 50.0 } else { 100.0 });
                let after = apply(&state, branch);
                let ability = after.side_one.pokemon[index].ability;
                let changes: Vec<_> = branch
                    .instruction_list
                    .iter()
                    .filter_map(|instruction| match instruction {
                        Instruction::ChangeAbility(change) => {
                            Some((change.side_ref, change.ability_change))
                        }
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    changes,
                    [
                        (
                            SideReference::SideOne,
                            Abilities::TRACE as i16 - Abilities::INNERFOCUS as i16
                        ),
                        (
                            SideReference::SideOne,
                            ability as i16 - Abilities::TRACE as i16
                        ),
                    ]
                );
                assert_eq!(after.side_one.pokemon[index].base_ability, Abilities::TRACE);
                let drop = -i8::from(ability == Abilities::INTIMIDATE);
                assert_eq!(after.side_two.attack_boost, drop);
                assert_eq!(after.side_two.slot_b.as_ref().unwrap().attack_boost, drop);
                if ability == Abilities::DOWNLOAD {
                    let mut ally = after.side_one;
                    if index == PokemonIndex::P1 {
                        ally.swap_slots();
                    }
                    assert_eq!(ally.special_attack_boost + ally.attack_boost, 1);
                }
                copied.push(ability);
            }
            assert!(copied.contains(&Abilities::INTIMIDATE));
            assert!(copied.contains(&right_ability));
        }
    }
}

#[test]
fn skill_swap_starts_trace_in_the_recipients_real_slot() {
    for target in [SlotTarget::Own(1), SlotTarget::Foe(1)] {
        let mut state = battle();
        let user = state.side_one.get_active();
        user.ability = Abilities::TRACE;
        user.replace_move(PokemonMoveIndex::M0, Choices::SKILLSWAP);
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
        state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::INTIMIDATE;
        state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
        let (recipient, foe) = match target {
            SlotTarget::Own(1) => (SideReference::SideOne, SideReference::SideTwo),
            _ => (SideReference::SideTwo, SideReference::SideOne),
        };
        state.get_side(&recipient).pokemon[PokemonIndex::P1].ability = Abilities::PRESSURE;

        let branches = turn(&mut state, [action(target), SlotChoice::NONE], PASS);

        assert_eq!(
            branches.len(),
            if recipient == SideReference::SideOne {
                1
            } else {
                2
            }
        );
        for branch in &branches {
            let after = apply(&state, branch);
            let copied = after.get_side_immutable(&recipient).pokemon[PokemonIndex::P1].ability;
            assert!(matches!(
                copied,
                Abilities::INTIMIDATE | Abilities::PRESSURE
            ));
            let change = Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref: recipient,
                ability_change: copied as i16 - Abilities::TRACE as i16,
            });
            assert!(branch.instruction_list.contains(&change));
            let targets = after.get_side_immutable(&foe);
            assert_eq!(
                targets.attack_boost,
                -i8::from(copied == Abilities::INTIMIDATE)
            );
            assert_eq!(
                targets.slot_b.as_ref().unwrap().attack_boost,
                targets.attack_boost
            );
        }
    }
}

#[test]
fn skill_swap_starts_the_ability_copied_by_trace_before_the_users_new_ability() {
    let mut state = battle();
    let user = state.side_one.get_active();
    user.ability = Abilities::TRACE;
    user.replace_move(PokemonMoveIndex::M0, Choices::SKILLSWAP);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::DROUGHT;
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::DRIZZLE;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::PRESSURE;

    let branches = turn(
        &mut state,
        [action(SlotTarget::Own(1)), SlotChoice::NONE],
        PASS,
    );

    assert_eq!(branches.len(), 2);
    assert!(branches.iter().all(|branch| branch.percentage == 50.0));
    let weathers: Vec<Vec<_>> = branches
        .iter()
        .map(|branch| {
            branch
                .instruction_list
                .iter()
                .filter_map(|instruction| match instruction {
                    Instruction::ChangeWeather(change) => Some(change.new_weather),
                    _ => None,
                })
                .collect()
        })
        .collect();
    assert!(weathers.contains(&vec![Weather::RAIN, Weather::SUN]));
    assert!(weathers.contains(&vec![Weather::SUN]));
}

#[cfg(any(
    feature = "gen8",
    feature = "gen9",
    feature = "terastallization",
    feature = "champions",
    feature = "bss"
))]
#[test]
fn trace_restarts_when_neutralizing_gas_faints_switches_or_loses_its_ability() {
    for action_id in [Choices::TACKLE, Choices::NONE, Choices::ENTRAINMENT] {
        let mut state = battle();
        let user = state.side_one.get_active();
        user.ability = Abilities::TRACE;
        user.replace_move(PokemonMoveIndex::M0, action_id);
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
        state.side_one.pokemon[PokemonIndex::P2].hp = 160;
        state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::INTIMIDATE;
        let opposing_partner = &mut state.side_two.pokemon[PokemonIndex::P1];
        opposing_partner.ability = Abilities::PRESSURE;
        opposing_partner.replace_move(PokemonMoveIndex::M0, Choices::ENTRAINMENT);

        let (one, two) = match action_id {
            Choices::TACKLE => {
                state.side_one.pokemon[PokemonIndex::P1].hp = 1;
                ([action(SlotTarget::Own(1)), SlotChoice::NONE], PASS)
            }
            Choices::NONE => ([SlotChoice::NONE, switch(PokemonIndex::P2)], PASS),
            _ => (PASS, [SlotChoice::NONE, action(SlotTarget::Foe(1))]),
        };
        let branches = turn(&mut state, one, two);

        assert_eq!(branches.len(), 2);
        for branch in &branches {
            assert_eq!(branch.percentage, 50.0);
            let after = apply(&state, branch);
            let copied = after.side_one.pokemon[PokemonIndex::P0].ability;
            assert!(matches!(
                copied,
                Abilities::INTIMIDATE | Abilities::PRESSURE
            ));
            let change = Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref: SideReference::SideOne,
                ability_change: copied as i16 - Abilities::TRACE as i16,
            });
            assert!(branch.instruction_list.contains(&change));
            let drop = -i8::from(copied == Abilities::INTIMIDATE);
            assert_eq!(after.side_two.attack_boost, drop);
            assert_eq!(after.side_two.slot_b.as_ref().unwrap().attack_boost, drop);
        }
    }
}

#[cfg(any(
    feature = "gen8",
    feature = "gen9",
    feature = "terastallization",
    feature = "champions",
    feature = "bss"
))]
#[test]
fn trace_restarts_before_the_neutralizing_gas_replacement_enters() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::INTIMIDATE;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
    state.side_two.pokemon[PokemonIndex::P2].ability = Abilities::PRESSURE;
    state.side_two.pokemon[PokemonIndex::P2].hp = 160;

    let branches = turn(
        &mut state,
        PASS,
        [SlotChoice::NONE, switch(PokemonIndex::P2)],
    );

    assert_eq!(branches.len(), 1);
    let branch = &branches[0];
    let copy = Instruction::ChangeAbility(ChangeAbilityInstruction {
        side_ref: SideReference::SideOne,
        ability_change: Abilities::INTIMIDATE as i16 - Abilities::TRACE as i16,
    });
    let copy_index = branch
        .instruction_list
        .iter()
        .position(|i| *i == copy)
        .unwrap();
    let switch_index = branch
        .instruction_list
        .iter()
        .position(|i| matches!(i, Instruction::Switch(_)))
        .unwrap();
    assert!(copy_index < switch_index);
    let after = apply(&state, branch);
    assert_eq!(after.side_two.attack_boost, -1);
    assert_eq!(after.side_two.slot_b.as_ref().unwrap().attack_boost, 0);
}

#[cfg(not(any(
    feature = "gen4",
    feature = "gen5",
    feature = "gen6",
    feature = "gen7",
    feature = "gen8"
)))]
#[test]
fn trace_restart_respects_another_gas_carrier_and_ability_shield() {
    for (ally_ability, item) in [
        (Abilities::NEUTRALIZINGGAS, Items::NONE),
        (Abilities::NONE, Items::ABILITYSHIELD),
    ] {
        let mut state = battle();
        state.side_one.pokemon[PokemonIndex::P0].ability = ally_ability;
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
        state.side_one.pokemon[PokemonIndex::P1].item = item;
        state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::INTIMIDATE;
        state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::NEUTRALIZINGGAS;
        state.side_two.pokemon[PokemonIndex::P1].base_ability = Abilities::NEUTRALIZINGGAS;
        state.side_two.pokemon[PokemonIndex::P2].hp = 160;

        let branches = turn(
            &mut state,
            PASS,
            [SlotChoice::NONE, switch(PokemonIndex::P2)],
        );

        assert_eq!(branches.len(), 1);
        assert!(
            !branches[0]
                .instruction_list
                .iter()
                .any(|instruction| matches!(instruction, Instruction::ChangeAbility(_))),
            "{ally_ability:?}, {item:?}: {:?}",
            branches[0]
        );
        let after = apply(&state, &branches[0]);
        assert_eq!(
            after.side_one.pokemon[PokemonIndex::P1].ability,
            Abilities::TRACE
        );
    }
}

#[test]
fn waiting_trace_splits_over_two_copyable_entrants() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
    for (fainted, index, ability) in [
        (PokemonIndex::P0, PokemonIndex::P2, Abilities::INTIMIDATE),
        (PokemonIndex::P1, PokemonIndex::P3, Abilities::PRESSURE),
    ] {
        state.side_two.pokemon[fainted].hp = 0;
        state.side_two.pokemon[index].hp = 160;
        state.side_two.pokemon[index].ability = ability;
    }
    state.side_two.force_switch = true;

    let branches = turn(
        &mut state,
        PASS,
        [switch(PokemonIndex::P2), switch(PokemonIndex::P3)],
    );

    for ability in [Abilities::INTIMIDATE, Abilities::PRESSURE] {
        let copied: f32 = branches
            .iter()
            .filter(|branch| {
                apply(&state, branch).side_one.pokemon[PokemonIndex::P1].ability == ability
            })
            .map(|branch| branch.percentage)
            .sum();
        assert!((copied - 50.0).abs() < 0.01, "{:?}: {}", ability, copied);
    }
}

#[test]
fn waiting_trace_without_a_copy_does_not_repeat_pastel_veil() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::PASTELVEIL;
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
    state.side_one.pokemon[PokemonIndex::P1].status = PokemonStatus::POISON;
    for index in [PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2] {
        state.side_two.pokemon[index].ability = Abilities::ILLUSION;
    }
    state.side_two.pokemon[PokemonIndex::P0].hp = 0;
    state.side_two.pokemon[PokemonIndex::P2].hp = 160;
    state.side_two.force_switch = true;

    let branches = turn(
        &mut state,
        PASS,
        [switch(PokemonIndex::P2), SlotChoice::NONE],
    );

    for branch in &branches {
        assert_eq!(
            apply(&state, branch).side_one.pokemon[PokemonIndex::P1].status,
            PokemonStatus::POISON
        );
    }
}

#[test]
fn waiting_trace_copies_a_foe_that_faints_to_entry_hazards_from_gen5() {
    let mut state = battle();
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
    state.side_two.side_conditions.stealth_rock = 1;
    state.side_two.pokemon[PokemonIndex::P2].hp = 1;
    state.side_two.pokemon[PokemonIndex::P2].ability = Abilities::INTIMIDATE;

    let branches = turn(
        &mut state,
        PASS,
        [switch(PokemonIndex::P2), SlotChoice::NONE],
    );

    for branch in &branches {
        let after = apply(&state, branch);
        assert_eq!(after.side_two.pokemon[PokemonIndex::P2].hp, 0);
        assert_eq!(
            after.side_one.pokemon[PokemonIndex::P1].ability,
            if cfg!(feature = "gen4") {
                Abilities::TRACE
            } else {
                Abilities::INTIMIDATE
            }
        );
    }
}

#[cfg(feature = "champions")]
#[test]
fn mega_evolution_terrain_activates_both_sides_seeds_before_moves() {
    use poke_engine::instruction::BoostInstruction;
    use poke_engine::pokemon::PokemonName;
    use poke_engine::state::{PokemonBoostableStat, SideReference};

    let mut state = battle();
    let lead = state.side_one.get_active();
    lead.id = PokemonName::RAICHU;
    lead.item = Items::RAICHUNITEX;
    lead.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    let partner = &mut state.side_one.pokemon[PokemonIndex::P1];
    partner.item = Items::ELECTRICSEED;
    partner.ability = Abilities::UNBURDEN;
    partner.replace_move(PokemonMoveIndex::M0, Choices::SWORDSDANCE);
    let foe = &mut state.side_two.pokemon[PokemonIndex::P1];
    foe.item = Items::ELECTRICSEED;
    foe.replace_move(PokemonMoveIndex::M0, Choices::IRONDEFENSE);

    let actions = [
        SlotChoice {
            choice: MoveChoice::MoveMega(PokemonMoveIndex::M0),
            target: SlotTarget::None,
        },
        action(SlotTarget::None),
    ];
    let branches = turn(
        &mut state,
        actions,
        [SlotChoice::NONE, action(SlotTarget::None)],
    );

    assert_eq!(branches.len(), 1);
    let branch = &branches[0];
    let boosts: Vec<_> = branch
        .instruction_list
        .iter()
        .filter_map(|instruction| match instruction {
            Instruction::Boost(BoostInstruction {
                side_ref,
                stat,
                amount,
            }) => Some((*side_ref, *stat, *amount)),
            _ => None,
        })
        .collect();
    assert_eq!(boosts.len(), 4);
    for side in [SideReference::SideOne, SideReference::SideTwo] {
        assert!(boosts[..2].contains(&(side, PokemonBoostableStat::Defense, 1)));
    }
    assert_eq!(
        boosts[2..],
        [
            (SideReference::SideOne, PokemonBoostableStat::Attack, 2),
            (SideReference::SideTwo, PokemonBoostableStat::Defense, 2),
        ]
    );
    let mut after = apply(&state, branch);
    assert_eq!(after.terrain.terrain_type, Terrain::ELECTRICTERRAIN);
    for (side, defense) in [(&mut after.side_one, 1), (&mut after.side_two, 3)] {
        side.swap_slots();
        assert_eq!(side.get_active_immutable().item, Items::NONE);
        assert_eq!(side.defense_boost, defense);
    }
}

#[cfg(feature = "champions")]
#[test]
fn terrain_seed_is_consumed_at_max_defense_and_triggers_unburden() {
    use poke_engine::instruction::BoostInstruction;
    use poke_engine::pokemon::PokemonName;
    use poke_engine::state::{PokemonBoostableStat, SideReference};

    let mut state = battle();
    let lead = state.side_one.get_active();
    lead.id = PokemonName::RAICHU;
    lead.item = Items::RAICHUNITEX;
    lead.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    let partner = &mut state.side_one.pokemon[PokemonIndex::P1];
    partner.item = Items::ELECTRICSEED;
    partner.ability = Abilities::UNBURDEN;
    partner.replace_move(PokemonMoveIndex::M0, Choices::SWORDSDANCE);
    state.side_one.slot_b.as_mut().unwrap().defense_boost = 6;
    let foe = &mut state.side_two.pokemon[PokemonIndex::P1];
    foe.replace_move(PokemonMoveIndex::M0, Choices::IRONDEFENSE);

    let actions = [
        SlotChoice {
            choice: MoveChoice::MoveMega(PokemonMoveIndex::M0),
            target: SlotTarget::None,
        },
        action(SlotTarget::None),
    ];
    let branches = turn(
        &mut state,
        actions,
        [SlotChoice::NONE, action(SlotTarget::None)],
    );

    assert_eq!(branches.len(), 1);
    let branch = &branches[0];
    let boosts: Vec<_> = branch
        .instruction_list
        .iter()
        .filter_map(|instruction| match instruction {
            Instruction::Boost(BoostInstruction {
                side_ref,
                stat,
                amount,
            }) => Some((*side_ref, *stat, *amount)),
            _ => None,
        })
        .collect();
    assert_eq!(
        boosts,
        [
            (SideReference::SideOne, PokemonBoostableStat::Attack, 2),
            (SideReference::SideTwo, PokemonBoostableStat::Defense, 2),
        ]
    );
    let mut after = apply(&state, branch);
    after.side_one.swap_slots();
    assert_eq!(after.side_one.get_active_immutable().item, Items::NONE);
    assert_eq!(after.side_one.defense_boost, 6);
    assert!(after
        .side_one
        .volatile_statuses
        .contains(&Volatile::UNBURDEN));
}

#[cfg(not(feature = "gen4"))]
#[test]
fn faster_position_takes_its_whole_recovery_order_before_the_slower_one() {
    use poke_engine::engine::state::Weather;
    use poke_engine::instruction::{ChangeStatusInstruction, DamageInstruction, HealInstruction};
    let mut state = battle();
    state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
    state.terrain.turns_remaining = 4;
    state.side_one.pokemon[PokemonIndex::P0].hp = 100;
    state.side_two.pokemon[PokemonIndex::P0].item = Items::BLACKSLUDGE;
    let slow_grassy_heal = Instruction::Heal(HealInstruction {
        side_ref: SideReference::SideOne,
        heal_amount: 10,
    });
    let branches = turn(&mut state, PASS, PASS);
    assert_eq!(branches.len(), 1);
    assert_eq!(
        branches[0].instruction_list,
        [
            Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 20,
            }),
            slow_grassy_heal.clone(),
            Instruction::DecrementTerrainTurnsRemaining,
        ]
    );

    state.weather.weather_type = Weather::RAIN;
    state.weather.turns_remaining = 4;
    let fast = &mut state.side_two.pokemon[PokemonIndex::P0];
    fast.ability = Abilities::HYDRATION;
    fast.status = PokemonStatus::BURN;
    fast.item = Items::LEFTOVERS;
    fast.hp = 100;
    let fast_heal = Instruction::Heal(HealInstruction {
        side_ref: SideReference::SideTwo,
        heal_amount: 10,
    });
    let branches = turn(&mut state, PASS, PASS);
    assert_eq!(branches.len(), 1);
    assert_eq!(
        branches[0].instruction_list,
        [
            Instruction::DecrementWeatherTurnsRemaining,
            fast_heal.clone(),
            Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideTwo,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::BURN,
                new_status: PokemonStatus::NONE,
            }),
            fast_heal,
            slow_grassy_heal,
            Instruction::DecrementTerrainTurnsRemaining,
        ]
    );
}

#[cfg(not(feature = "gen4"))]
#[test]
fn faster_orb_acts_before_the_slower_speed_boost_and_bad_dreams() {
    use poke_engine::instruction::{BoostInstruction, ChangeStatusInstruction, DamageInstruction};
    use poke_engine::state::PokemonBoostableStat;
    let burned = Instruction::ChangeStatus(ChangeStatusInstruction {
        side_ref: SideReference::SideTwo,
        pokemon_index: PokemonIndex::P0,
        old_status: PokemonStatus::NONE,
        new_status: PokemonStatus::BURN,
    });

    let mut state = battle();
    state.side_two.pokemon[PokemonIndex::P0].item = Items::FLAMEORB;
    state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::SPEEDBOOST;
    let branches = turn(&mut state, PASS, PASS);
    assert_eq!(
        branches[0].instruction_list,
        [
            burned.clone(),
            Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Speed,
                amount: 1,
            }),
        ]
    );

    let mut state = battle();
    state.side_two.pokemon[PokemonIndex::P0].item = Items::FLAMEORB;
    state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::BADDREAMS;
    state.side_two.pokemon[PokemonIndex::P1].status = PokemonStatus::SLEEP;
    let dreams = Instruction::Damage(DamageInstruction {
        side_ref: SideReference::SideTwo,
        damage_amount: 20,
    });
    let branches = turn(&mut state, PASS, PASS);
    let list = &branches[0].instruction_list;
    let position = |wanted: &Instruction| list.iter().position(|i| i == wanted).unwrap();
    assert!(position(&burned) < position(&dreams), "{:?}", list);
}

#[cfg(not(feature = "gen4"))]
#[test]
fn a_berry_is_eaten_after_the_bad_dreams_of_a_slower_position() {
    let mut state = battle();
    let fast = &mut state.side_two.pokemon[PokemonIndex::P0];
    fast.status = PokemonStatus::SLEEP;
    fast.item = Items::SITRUSBERRY;
    fast.hp = 90;
    state.side_one.pokemon[PokemonIndex::P0].ability = Abilities::BADDREAMS;
    let branches = turn(&mut state, PASS, PASS);
    let after = apply(&state, &branches[0]);
    assert_eq!(after.side_two.pokemon[PokemonIndex::P0].hp, 110);
    assert_eq!(after.side_two.pokemon[PokemonIndex::P0].item, Items::NONE);
}

#[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
#[test]
fn a_form_change_comes_before_the_berry() {
    let mut state = battle();
    let minior = &mut state.side_one.pokemon[PokemonIndex::P0];
    minior.id = PokemonName::MINIORMETEOR;
    minior.ability = Abilities::SHIELDSDOWN;
    minior.item = Items::SITRUSBERRY;
    minior.status = PokemonStatus::BURN;
    minior.hp = minior.maxhp / 2 + 1;
    let branches = turn(&mut state, PASS, PASS);
    let after = apply(&state, &branches[0]);
    let minior = &after.side_one.pokemon[PokemonIndex::P0];
    assert_eq!(minior.item, Items::NONE);
    assert_eq!(minior.id, PokemonName::MINIOR);
}

#[cfg(not(feature = "gen4"))]
fn future_strike_changes(state: &mut State, side: SideReference, source: i8) -> Vec<Instruction> {
    let struck = match side {
        SideReference::SideOne => &mut state.side_one,
        SideReference::SideTwo => &mut state.side_two,
    };
    struck.doubles_effects.future_strike_turns[0] = 1;
    struck.doubles_effects.future_strike_source[0] = source;
    let branches = turn(state, PASS, PASS);
    assert_eq!(branches.len(), 1);
    branches[0]
        .instruction_list
        .iter()
        .filter(|instruction| {
            matches!(
                instruction,
                Instruction::Damage(_) | Instruction::ChangeItem(_)
            )
        })
        .cloned()
        .collect()
}

#[cfg(not(feature = "gen4"))]
fn damage(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

#[cfg(not(feature = "gen4"))]
fn future_sight_battle() -> State {
    let mut state = battle();
    state.side_two.pokemon[PokemonIndex::P0].maxhp = 1000;
    state.side_two.pokemon[PokemonIndex::P0].hp = 1000;
    state
}

#[cfg(not(feature = "gen4"))]
#[test]
fn future_sight_applies_the_modifiers_of_both_pokemon() {
    let hit = |gen5, later| {
        damage(
            SideReference::SideTwo,
            if cfg!(feature = "gen5") { gen5 } else { later },
        )
    };
    let cases: [(fn(&mut State), Vec<Instruction>); 7] = [
        (
            |state| state.side_one.special_attack_boost = 2,
            vec![hit(157, 187)],
        ),
        (
            |state| state.side_one.pokemon[PokemonIndex::P0].item = Items::LIFEORB,
            vec![hit(103, 123), damage(SideReference::SideOne, 16)],
        ),
        (
            |state| state.side_one.pokemon[PokemonIndex::P0].item = Items::TWISTEDSPOON,
            vec![hit(94, 112)],
        ),
        (
            |state| state.side_two.special_defense_boost = 2,
            vec![hit(40, 48)],
        ),
        (
            |state| state.side_two.pokemon[PokemonIndex::P0].item = Items::ASSAULTVEST,
            vec![hit(53, 63)],
        ),
        (
            |state| {
                let target = &mut state.side_two.pokemon[PokemonIndex::P0];
                target.types.0 = PokemonType::FIGHTING;
                target.ability = Abilities::FILTER;
            },
            vec![hit(119, 141)],
        ),
        (
            |state| {
                let target = &mut state.side_two.pokemon[PokemonIndex::P0];
                target.types.0 = PokemonType::FIGHTING;
                target.item = Items::PAYAPABERRY;
            },
            vec![
                Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideTwo,
                    current_item: Items::PAYAPABERRY,
                    new_item: Items::NONE,
                }),
                hit(81, 96),
            ],
        ),
    ];
    for (modify, expected) in cases {
        let mut state = future_sight_battle();
        modify(&mut state);
        assert_eq!(
            future_strike_changes(&mut state, SideReference::SideTwo, 1),
            expected
        );
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn future_sight_misses_a_commanding_tatsugiri() {
    let mut state = future_sight_battle();
    state.side_one.pokemon[PokemonIndex::P0].item = Items::PSYCHICGEM;
    let target = &mut state.side_two.pokemon[PokemonIndex::P0];
    target.types.0 = PokemonType::FIGHTING;
    target.item = Items::PAYAPABERRY;
    state
        .side_two
        .volatile_statuses
        .insert(Volatile::COMMANDING);
    assert_eq!(
        future_strike_changes(&mut state, SideReference::SideTwo, 1),
        vec![]
    );
}

#[cfg(any(feature = "gen9", feature = "champions"))]
#[test]
fn ruin_of_the_replacement_does_not_stack_on_future_sight() {
    for (ability, expected) in [(Abilities::BEADSOFRUIN, 125), (Abilities::VESSELOFRUIN, 71)] {
        for other in [Abilities::NONE, ability] {
            let mut state = future_sight_battle();
            state.side_one.pokemon[PokemonIndex::P0].ability = ability;
            state.side_two.pokemon[PokemonIndex::P1].ability = other;
            assert_eq!(
                future_strike_changes(&mut state, SideReference::SideTwo, 3),
                vec![damage(SideReference::SideTwo, expected)]
            );
        }
    }
}

#[cfg(any(feature = "gen9", feature = "gen8", feature = "champions"))]
#[test]
fn neutralizing_gas_of_the_replacement_suppresses_friend_guard_for_future_sight() {
    for (ability, expected) in [(Abilities::NONE, 70), (Abilities::NEUTRALIZINGGAS, 94)] {
        let mut state = future_sight_battle();
        state.side_one.pokemon[PokemonIndex::P0].ability = ability;
        state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::FRIENDGUARD;
        assert_eq!(
            future_strike_changes(&mut state, SideReference::SideTwo, 3),
            vec![damage(SideReference::SideTwo, expected)]
        );
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5")))]
#[test]
fn future_strikes_use_the_caster_only_while_it_is_active() {
    for (offset, move_type, active, benched) in [
        (0, PokemonType::PSYCHIC, 245, 141),
        (12, PokemonType::STEEL, 285, 164),
    ] {
        for (index, expected) in [
            (
                PokemonIndex::P1,
                vec![
                    damage(SideReference::SideTwo, active),
                    damage(SideReference::SideOne, 16),
                ],
            ),
            (
                PokemonIndex::P2,
                vec![damage(SideReference::SideTwo, benched)],
            ),
        ] {
            let mut state = battle();
            state.side_one.special_attack_boost = 6;
            state.side_two.pokemon[PokemonIndex::P0].maxhp = 1000;
            state.side_two.pokemon[PokemonIndex::P0].hp = 1000;
            let caster = &mut state.side_one.pokemon[index];
            caster.hp = 160;
            caster.types.0 = move_type;
            caster.ability = Abilities::ADAPTABILITY;
            caster.item = Items::LIFEORB;
            let source = index as i8 + 1 + offset;
            assert_eq!(
                future_strike_changes(&mut state, SideReference::SideTwo, source),
                expected
            );
        }
    }
}

#[cfg(not(feature = "gen4"))]
#[test]
fn a_future_strike_fails_on_its_own_caster() {
    for (_, offset, _) in FUTURE_STRIKES {
        let mut state = battle();
        for (source, struck) in [(1, false), (2, true)] {
            let changes =
                future_strike_changes(&mut state, SideReference::SideOne, source + offset);
            assert_eq!(!changes.is_empty(), struck);
        }
    }
}

#[cfg(feature = "terastallization")]
#[test]
fn a_fainted_caster_strikes_without_its_tera_type() {
    let mut state = battle();
    state.side_two.pokemon[PokemonIndex::P0].maxhp = 1000;
    state.side_two.pokemon[PokemonIndex::P0].hp = 1000;
    let caster = &mut state.side_one.pokemon[PokemonIndex::P2];
    caster.tera_type = PokemonType::PSYCHIC;
    caster.terastallized = true;
    assert_eq!(
        future_strike_changes(&mut state, SideReference::SideTwo, 3),
        vec![damage(SideReference::SideTwo, 94)]
    );
}

#[cfg(any(feature = "gen6", feature = "gen7"))]
#[test]
fn a_fainted_mega_strikes_with_its_base_special_attack() {
    let strike = |id, special_attack| {
        let mut state = battle();
        state.side_two.pokemon[PokemonIndex::P0].maxhp = 1000;
        state.side_two.pokemon[PokemonIndex::P0].hp = 1000;
        let caster = &mut state.side_one.pokemon[PokemonIndex::P2];
        caster.id = id;
        caster.evs = (0, 0, 0, 0, 0, 0);
        caster.mega_evolved = id == PokemonName::GARDEVOIRMEGA;
        caster.special_attack = special_attack;
        future_strike_changes(&mut state, SideReference::SideTwo, 3)
    };
    let expected = strike(PokemonName::GARDEVOIR, 286);
    assert_eq!(expected.len(), 1);
    assert_eq!(strike(PokemonName::GARDEVOIRMEGA, 366), expected);
}

#[cfg(any(feature = "gen6", feature = "gen7"))]
#[test]
fn a_fainted_transformed_caster_strikes_with_its_original_special_attack() {
    let mut state = future_sight_battle();
    let caster = &mut state.side_one.pokemon[PokemonIndex::P2];
    caster.transform_original = Some(Box::new(TransformData {
        id: PokemonName::DITTO,
        types: caster.types,
        ability: Abilities::IMPOSTER,
        attack: 100,
        defense: 100,
        special_attack: 100,
        special_defense: 100,
        speed: 100,
        weight_kg: 4.0,
        moves: caster.moves.clone(),
    }));
    caster.id = PokemonName::GARDEVOIRMEGA;
    caster.special_attack = 366;
    assert_eq!(
        future_strike_changes(&mut state, SideReference::SideTwo, 3),
        vec![damage(SideReference::SideTwo, 94)]
    );
}

fn speed_boost_in_reserve() -> State {
    let mut state = battle();
    let holder = &mut state.side_one.pokemon[PokemonIndex::P2];
    holder.hp = 160;
    holder.ability = Abilities::SPEEDBOOST;
    state
}

fn boosts(state: &State, branches: &[StateInstructions]) -> Vec<(i8, i8)> {
    branches
        .iter()
        .map(|branch| {
            let after = apply(state, branch);
            (
                after.side_one.slot_b.as_ref().unwrap().speed_boost,
                after.side_two.speed_boost,
            )
        })
        .collect()
}

#[test]
fn speed_boost_skips_the_turn_its_holder_switches_in_and_opportunist_copies_nothing() {
    let mut state = speed_boost_in_reserve();
    state.side_two.pokemon[PokemonIndex::P0].ability = Abilities::OPPORTUNIST;

    let entry = turn(
        &mut state,
        [SlotChoice::NONE, switch(PokemonIndex::P2)],
        PASS,
    );

    assert_eq!(boosts(&state, &entry), [(0, 0)]);
    let mut after = apply(&state, &entry[0]);
    assert_eq!(after.side_one.active_index_of(1), Some(PokemonIndex::P2));
    let slot = after.side_one.slot_b.as_ref().unwrap();
    assert!(!slot.volatile_statuses.contains(&Volatile::NEWLYSWITCHED));
    let next = turn(&mut after, PASS, PASS);
    assert_eq!(boosts(&after, &next), [(1, 1)]);
}

#[test]
fn speed_boost_skips_a_holder_that_enters_through_a_pivot_or_a_drag() {
    let mut pivoting = speed_boost_in_reserve();
    pivoting.side_one.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, Choices::UTURN);
    let paused = turn(
        &mut pivoting,
        [SlotChoice::NONE, action(SlotTarget::Foe(0))],
        PASS,
    );
    let mut paused = reload(&apply(&pivoting, &paused[0]));
    let resumed = turn(
        &mut paused,
        [SlotChoice::NONE, switch(PokemonIndex::P2)],
        PASS,
    );

    let mut dragging = speed_boost_in_reserve();
    dragging.side_two.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::ROAR);
    let dragged = turn(
        &mut dragging,
        PASS,
        [action(SlotTarget::Foe(1)), SlotChoice::NONE],
    );

    for (state, branches) in [(&paused, &resumed), (&dragging, &dragged)] {
        assert!(boosts(state, branches).iter().all(|boost| *boost == (0, 0)));
        let after = apply(state, &branches[0]);
        assert_eq!(after.side_one.active_index_of(1), Some(PokemonIndex::P2));
    }
}

#[test]
fn a_newly_switched_holder_is_remembered_while_the_turn_is_paused() {
    let mut state = speed_boost_in_reserve();
    state.side_one.pokemon[PokemonIndex::P3].hp = 160;
    state.side_one.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, Choices::UTURN);
    let paused = turn(
        &mut state,
        [switch(PokemonIndex::P2), action(SlotTarget::Foe(0))],
        PASS,
    );
    let mut paused = apply(&state, &paused[0]);
    assert!(paused
        .side_one
        .volatile_statuses
        .contains(&Volatile::NEWLYSWITCHED));
    paused = reload(&paused);

    let resumed = turn(
        &mut paused,
        [SlotChoice::NONE, switch(PokemonIndex::P3)],
        PASS,
    );

    let after = apply(&paused, &resumed[0]);
    assert_eq!(after.side_one.speed_boost, 0);
    assert!(!after
        .side_one
        .volatile_statuses
        .contains(&Volatile::NEWLYSWITCHED));
}

#[test]
fn speed_boost_acts_on_a_doubles_replacement_at_the_end_of_its_first_full_turn() {
    let mut state = speed_boost_in_reserve();
    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    let replacement = turn(
        &mut state,
        [SlotChoice::NONE, switch(PokemonIndex::P2)],
        PASS,
    );
    let mut after = apply(&state, &replacement[0]);

    let next = turn(&mut after, PASS, PASS);

    assert_eq!(boosts(&after, &next), [(1, 0)]);
}
