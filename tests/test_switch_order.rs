#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::{Abilities, WEATHER_ABILITY_TURNS};
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, Terrain, Weather};
use poke_engine::instruction::{
    BoostInstruction, ChangeItemInstruction, ChangeTerrain, ChangeWeather, DamageInstruction,
    HealInstruction, Instruction, StateInstructions, SwitchInstruction,
};
use poke_engine::state::{
    PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, SideReference, State,
};

#[cfg(feature = "gen9")]
use poke_engine::engine::state::PokemonVolatileStatus;
#[cfg(feature = "gen9")]
use poke_engine::instruction::ApplyVolatileStatusInstruction;

use SideReference::{SideOne, SideTwo};

const SWITCH: MoveChoice = MoveChoice::Switch(PokemonIndex::P1);

fn branches(
    state: &mut State,
    side_one: &MoveChoice,
    side_two: &MoveChoice,
) -> Vec<StateInstructions> {
    let before = format!("{state:?}");
    let branches = generate_instructions_from_move_pair(state, side_one, side_two, false);
    assert_eq!(format!("{state:?}"), before);
    for branch in &branches {
        state.apply_instructions(&branch.instruction_list);
        state.reverse_instructions(&branch.instruction_list);
        assert_eq!(format!("{state:?}"), before);
    }
    branches
}

fn turn(state: &mut State, side_one: &MoveChoice, side_two: &MoveChoice) -> Vec<Instruction> {
    let mut branches = branches(state, side_one, side_two);
    assert_eq!(branches.len(), 1, "{branches:?}");
    assert_eq!(branches[0].percentage, 100.0);
    branches.remove(0).instruction_list
}

fn switching(leaving_speeds: [i16; 2], entering: [(i16, Abilities); 2]) -> State {
    let mut state = State::default();
    for (side_ref, leaving_speed, (speed, ability)) in [
        (SideOne, leaving_speeds[0], entering[0]),
        (SideTwo, leaving_speeds[1], entering[1]),
    ] {
        let side = state.get_side(&side_ref);
        side.get_active().speed = leaving_speed;
        side.pokemon[PokemonIndex::P1].speed = speed;
        side.pokemon[PokemonIndex::P1].ability = ability;
    }
    state
}

fn replacing(leaving_speeds: [i16; 2], entering: [(i16, Abilities); 2]) -> State {
    let mut state = switching(leaving_speeds, entering);
    state.side_one.get_active().hp = 0;
    state.side_two.get_active().hp = 0;
    state
}

fn switch(side_ref: SideReference) -> Instruction {
    Instruction::Switch(SwitchInstruction {
        side_ref,
        previous_index: PokemonIndex::P0,
        next_index: PokemonIndex::P1,
    })
}

fn weather(new_weather: Weather, previous_weather: Weather) -> Instruction {
    Instruction::ChangeWeather(ChangeWeather {
        new_weather,
        new_weather_turns_remaining: WEATHER_ABILITY_TURNS,
        previous_weather,
        previous_weather_turns_remaining: if previous_weather == Weather::NONE {
            -1
        } else {
            WEATHER_ABILITY_TURNS
        },
    })
}

fn weather_end_of_turn() -> Vec<Instruction> {
    if WEATHER_ABILITY_TURNS > 0 {
        vec![Instruction::DecrementWeatherTurnsRemaining]
    } else {
        vec![]
    }
}

fn boost(side_ref: SideReference, stat: PokemonBoostableStat, amount: i8) -> Instruction {
    Instruction::Boost(BoostInstruction {
        side_ref,
        stat,
        amount,
    })
}

fn damage(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

fn outcomes(state: &mut State) -> Vec<(String, String, String, String)> {
    let mut outcomes = Vec::new();
    for branch in branches(state, &SWITCH, &SWITCH) {
        state.apply_instructions(&branch.instruction_list);
        outcomes.push((
            format!("{:.3}", branch.percentage),
            format!("{:?}", state.side_one),
            format!("{:?}", state.side_two),
            format!("{:?}", state.weather),
        ));
        state.reverse_instructions(&branch.instruction_list);
    }
    outcomes.sort();
    outcomes
}

#[test]
fn faster_leaving_pokemon_switches_first_and_trick_room_reverses_it() {
    for (trick_room, first, second) in [
        (false, (SideTwo, Weather::SUN), (SideOne, Weather::RAIN)),
        (true, (SideOne, Weather::RAIN), (SideTwo, Weather::SUN)),
    ] {
        let mut state = switching(
            [100, 101],
            [(100, Abilities::DRIZZLE), (100, Abilities::DROUGHT)],
        );
        state.trick_room.active = trick_room;
        state.trick_room.turns_remaining = if trick_room { 3 } else { 0 };
        let mut expected = vec![
            switch(first.0),
            weather(first.1, Weather::NONE),
            switch(second.0),
            weather(second.1, first.1),
        ];
        expected.extend(weather_end_of_turn());
        if trick_room {
            expected.push(Instruction::DecrementTrickRoomTurnsRemaining);
        }

        assert_eq!(turn(&mut state, &SWITCH, &SWITCH), expected);
    }
}

#[test]
fn tied_switches_split_in_two_halves_when_the_order_changes_the_result() {
    let mut state = switching(
        [100, 100],
        [(100, Abilities::DRIZZLE), (100, Abilities::DROUGHT)],
    );

    let branches = branches(&mut state, &SWITCH, &SWITCH);

    let expected: Vec<_> = [
        [(SideOne, Weather::RAIN), (SideTwo, Weather::SUN)],
        [(SideTwo, Weather::SUN), (SideOne, Weather::RAIN)],
    ]
    .iter()
    .map(|[first, second]| {
        let mut instruction_list = vec![
            switch(first.0),
            weather(first.1, Weather::NONE),
            switch(second.0),
            weather(second.1, first.1),
        ];
        instruction_list.extend(weather_end_of_turn());
        StateInstructions {
            percentage: 50.0,
            instruction_list,
        }
    })
    .collect();
    assert_eq!(branches, expected);
}

#[test]
fn tied_switches_without_entry_effects_split_too() {
    let mut state = switching([100, 100], [(100, Abilities::NONE), (100, Abilities::NONE)]);

    let branches = branches(&mut state, &SWITCH, &SWITCH);

    let expected: Vec<_> = [[SideOne, SideTwo], [SideTwo, SideOne]]
        .iter()
        .map(|order| StateInstructions {
            percentage: 50.0,
            instruction_list: order.iter().map(|&side_ref| switch(side_ref)).collect(),
        })
        .collect();
    assert_eq!(branches, expected);
}

#[test]
fn intimidate_of_the_slower_switch_reaches_the_incoming_foe() {
    let mut state = switching(
        [100, 101],
        [(100, Abilities::INTIMIDATE), (100, Abilities::NONE)],
    );

    let instructions = turn(&mut state, &SWITCH, &SWITCH);

    assert_eq!(
        instructions,
        vec![
            switch(SideTwo),
            switch(SideOne),
            boost(SideTwo, PokemonBoostableStat::Attack, -1),
        ]
    );
}

#[test]
fn replacements_activate_abilities_by_the_speed_of_the_incoming_pokemon() {
    for (trick_room, first, second) in [
        (false, Weather::SUN, Weather::RAIN),
        (true, Weather::RAIN, Weather::SUN),
    ] {
        let mut state = replacing(
            [300, 10],
            [(50, Abilities::DRIZZLE), (200, Abilities::DROUGHT)],
        );
        state.trick_room.active = trick_room;
        state.trick_room.turns_remaining = if trick_room { 3 } else { 0 };

        let instructions = turn(&mut state, &SWITCH, &SWITCH);

        assert_eq!(
            instructions,
            vec![
                switch(SideOne),
                switch(SideTwo),
                weather(first, Weather::NONE),
                weather(second, first),
            ]
        );
    }
}

#[test]
fn tied_replacements_split_in_two_halves() {
    let mut state = replacing(
        [300, 10],
        [(100, Abilities::DRIZZLE), (100, Abilities::DROUGHT)],
    );

    let branches = branches(&mut state, &SWITCH, &SWITCH);

    let expected: Vec<_> = [(Weather::RAIN, Weather::SUN), (Weather::SUN, Weather::RAIN)]
        .iter()
        .map(|&(first, second)| StateInstructions {
            percentage: 50.0,
            instruction_list: vec![
                switch(SideOne),
                switch(SideTwo),
                weather(first, Weather::NONE),
                weather(second, first),
            ],
        })
        .collect();
    assert_eq!(branches, expected);
}

#[test]
fn replacement_intimidate_reaches_the_other_replacement() {
    for (intimidator, foe) in [(SideOne, SideTwo), (SideTwo, SideOne)] {
        let mut state = replacing([100, 100], [(100, Abilities::NONE), (100, Abilities::NONE)]);
        let pokemon = &mut state.get_side(&intimidator).pokemon[PokemonIndex::P1];
        pokemon.ability = Abilities::INTIMIDATE;
        pokemon.speed = 200;

        let instructions = turn(&mut state, &SWITCH, &SWITCH);

        assert_eq!(
            instructions,
            vec![
                switch(SideOne),
                switch(SideTwo),
                boost(foe, PokemonBoostableStat::Attack, -1),
            ]
        );
    }
}

#[test]
fn replacements_take_their_hazards_before_their_abilities() {
    for &(hp, survives) in &[(12, false), (13, true)] {
        let mut state = replacing(
            [100, 100],
            [(200, Abilities::DRIZZLE), (100, Abilities::DROUGHT)],
        );
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_one.pokemon[PokemonIndex::P1].hp = hp;

        let instructions = turn(&mut state, &SWITCH, &SWITCH);

        let mut expected = vec![switch(SideOne), switch(SideTwo)];
        let damaged_at = if cfg!(feature = "gen4") { 1 } else { 2 };
        expected.insert(damaged_at, damage(SideOne, 12));
        if survives {
            expected.push(weather(Weather::RAIN, Weather::NONE));
            expected.push(weather(Weather::SUN, Weather::RAIN));
        } else {
            expected.push(weather(Weather::SUN, Weather::NONE));
        }
        assert_eq!(instructions, expected);
    }
}

#[test]
fn white_herb_of_the_leaving_pokemon_reacts_to_the_faster_switch() {
    let mut state = switching(
        [101, 100],
        [(100, Abilities::INTIMIDATE), (100, Abilities::NONE)],
    );
    state.side_two.get_active().item = Items::WHITEHERB;

    let instructions = turn(&mut state, &SWITCH, &SWITCH);

    assert_eq!(
        instructions,
        vec![
            switch(SideOne),
            boost(SideTwo, PokemonBoostableStat::Attack, -1),
            boost(SideTwo, PokemonBoostableStat::Attack, 1),
            Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: SideTwo,
                current_item: Items::WHITEHERB,
                new_item: Items::NONE,
            }),
            switch(SideTwo),
        ]
    );
}

#[cfg(feature = "gen9")]
#[test]
fn replacement_protosynthesis_waits_for_the_sun_of_a_slower_replacement() {
    let mut state = replacing(
        [100, 100],
        [(200, Abilities::PROTOSYNTHESIS), (50, Abilities::DROUGHT)],
    );
    state.side_one.pokemon[PokemonIndex::P1].item = Items::BOOSTERENERGY;

    let instructions = turn(&mut state, &SWITCH, &SWITCH);

    assert_eq!(
        instructions,
        vec![
            switch(SideOne),
            switch(SideTwo),
            weather(Weather::SUN, Weather::NONE),
            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                side_ref: SideOne,
                volatile_status: PokemonVolatileStatus::PROTOSYNTHESISSPE,
            }),
        ]
    );
}

#[test]
fn swapping_sides_mirrors_the_outcomes_of_simultaneous_switches() {
    let abilities = [
        Abilities::NONE,
        Abilities::DRIZZLE,
        Abilities::DROUGHT,
        Abilities::INTIMIDATE,
    ];
    for leaving_speeds in [[100, 101], [100, 100]] {
        for (first, second) in abilities
            .iter()
            .flat_map(|&first| abilities.iter().map(move |&second| (first, second)))
        {
            for mut state in [
                switching(leaving_speeds, [(100, first), (100, second)]),
                replacing(
                    [100, 100],
                    [(leaving_speeds[0], first), (leaving_speeds[1], second)],
                ),
            ] {
                let mut swapped = state.clone();
                std::mem::swap(&mut swapped.side_one, &mut swapped.side_two);
                let mut expected: Vec<_> = outcomes(&mut swapped)
                    .into_iter()
                    .map(|(percentage, side_one, side_two, weather)| {
                        (percentage, side_two, side_one, weather)
                    })
                    .collect();
                expected.sort();

                assert_eq!(outcomes(&mut state), expected, "{state:?}");
            }
        }
    }
}

fn hazard_state(ability: Abilities, stealth_rock: i8, spikes: i8, hp: i16) -> State {
    let mut state = State::default();
    state.side_one.side_conditions.stealth_rock = stealth_rock;
    state.side_one.side_conditions.spikes = spikes;
    state.side_one.pokemon[PokemonIndex::P1].ability = ability;
    state.side_one.pokemon[PokemonIndex::P1].hp = hp;
    state
}

fn entry_effects(ability: Abilities) -> Vec<Instruction> {
    match ability {
        Abilities::DRIZZLE => {
            let mut effects = vec![weather(Weather::RAIN, Weather::NONE)];
            effects.extend(weather_end_of_turn());
            effects
        }
        Abilities::INTIMIDATE => vec![boost(SideTwo, PokemonBoostableStat::Attack, -1)],
        _ => vec![Instruction::ChangeTerrain(ChangeTerrain {
            new_terrain: Terrain::GRASSYTERRAIN,
            new_terrain_turns_remaining: 5,
            previous_terrain: Terrain::NONE,
            previous_terrain_turns_remaining: 0,
        })],
    }
}

#[test]
fn entry_abilities_do_not_activate_when_the_hazards_knock_out_the_entrant() {
    for ability in [
        Abilities::DRIZZLE,
        Abilities::INTIMIDATE,
        Abilities::GRASSYSURGE,
    ] {
        for (stealth_rock, spikes) in [(1, 0), (0, 1)] {
            let mut state = hazard_state(ability, stealth_rock, spikes, 12);

            let instructions = turn(&mut state, &SWITCH, &MoveChoice::None);

            assert_eq!(instructions, vec![switch(SideOne), damage(SideOne, 12)]);
        }
    }
}

#[test]
fn entry_abilities_activate_when_the_entrant_survives_the_hazards() {
    for ability in [
        Abilities::DRIZZLE,
        Abilities::INTIMIDATE,
        Abilities::GRASSYSURGE,
    ] {
        for (stealth_rock, spikes, hp) in [(1, 0, 13), (0, 1, 13), (0, 0, 1)] {
            let mut state = hazard_state(ability, stealth_rock, spikes, hp);
            let mut expected = vec![switch(SideOne)];
            if stealth_rock + spikes > 0 {
                expected.push(damage(SideOne, 12));
            }
            expected.extend(entry_effects(ability));
            if ability == Abilities::GRASSYSURGE {
                expected.push(Instruction::Heal(HealInstruction {
                    side_ref: SideOne,
                    heal_amount: 6,
                }));
                expected.push(Instruction::DecrementTerrainTurnsRemaining);
            }

            let instructions = turn(&mut state, &SWITCH, &MoveChoice::None);

            assert_eq!(instructions, expected);
        }
    }
}

fn pursuit_state(pursuer: SideReference) -> State {
    let mut state = State::default();
    for side_ref in [SideOne, SideTwo] {
        let side = state.get_side(&side_ref);
        side.get_active().speed = 100;
        side.pokemon[PokemonIndex::P1].speed = 100;
        for pokemon in [PokemonIndex::P0, PokemonIndex::P1] {
            side.pokemon[pokemon].hp = 400;
            side.pokemon[pokemon].maxhp = 640;
            side.pokemon[pokemon].item = Items::LEFTOVERS;
        }
    }
    state
        .get_side(&pursuer)
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::PURSUIT);
    state
}

fn pursuit_actions(pursuer: SideReference, pursuit: MoveChoice) -> (MoveChoice, MoveChoice) {
    match pursuer {
        SideOne => (pursuit, SWITCH),
        SideTwo => (SWITCH, pursuit),
    }
}

#[test]
fn end_of_turn_after_pursuit_starts_with_the_pursuer_on_a_speed_tie() {
    for pursuer in [SideOne, SideTwo] {
        let prey = pursuer.get_other_side();
        let mut state = pursuit_state(pursuer);
        let (side_one, side_two) = pursuit_actions(pursuer, MoveChoice::Move(PokemonMoveIndex::M0));

        let instructions = turn(&mut state, &side_one, &side_two);

        let heals: Vec<_> = instructions
            .iter()
            .filter_map(|instruction| match instruction {
                Instruction::Heal(heal) => Some((heal.side_ref, heal.heal_amount)),
                _ => None,
            })
            .collect();
        assert_eq!(heals, vec![(pursuer, 40), (prey, 40)]);
    }
}

#[cfg(feature = "terastallization")]
#[test]
fn pursuit_terastallizes_only_its_user() {
    for pursuer in [SideOne, SideTwo] {
        let mut state = pursuit_state(pursuer);
        let (side_one, side_two) =
            pursuit_actions(pursuer, MoveChoice::MoveTera(PokemonMoveIndex::M0));
        let before = state.serialize();

        let branches = branches(&mut state, &side_one, &side_two);

        assert_eq!(state.serialize(), before);
        for branch in branches {
            let toggled: Vec<_> = branch
                .instruction_list
                .iter()
                .filter_map(|instruction| match instruction {
                    Instruction::ToggleTerastallized(toggle) => Some(toggle.side_ref),
                    _ => None,
                })
                .collect();
            assert_eq!(toggled, vec![pursuer]);
            state.apply_instructions(&branch.instruction_list);
            assert!(state.get_side(&pursuer).get_active().terastallized);
            assert!(
                !state
                    .get_side(&pursuer.get_other_side())
                    .get_active()
                    .terastallized
            );
            state.reverse_instructions(&branch.instruction_list);
            assert_eq!(state.serialize(), before);
        }
    }
}
