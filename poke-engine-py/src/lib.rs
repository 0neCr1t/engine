use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyType;
use pyo3::{pyfunction, pymethods, pymodule, wrap_pyfunction, Bound, PyResult};
use std::collections::HashSet;
#[cfg(not(feature = "doubles"))]
use std::str::FromStr;
use std::time::{Duration, Instant};

use poke_engine::choices::{Choices, MoveCategory, MOVES};
use poke_engine::decision::{
    generate_instructions_from_side_actions, root_get_all_side_options, side_action_from_string,
    side_action_to_string, SideAction,
};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::calculate_both_damage_rolls;
use poke_engine::engine::items::Items;
#[cfg(feature = "doubles")]
use poke_engine::engine::state::SlotTarget;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Terrain, Weather};
use poke_engine::instruction::{Instruction, StateInstructions};
use poke_engine::mcts::{perform_mcts, MctsResult, MctsSideResult};
use poke_engine::mcts_threaded::perform_mcts_shared_tree;
use poke_engine::pokemon::PokemonName;
use poke_engine::search::iterative_deepen_expectiminimax;
#[cfg(feature = "doubles")]
use poke_engine::state::{pokemon_index_iter, ActiveSlot, DamageDealt, DoublesSideEffects};
use poke_engine::state::{
    LastUsedMove, Move, PartialTrapLock, Pokemon, PokemonIndex, PokemonMoves, PokemonNature,
    PokemonStatus, PokemonType, Side, SideConditions, SidePokemon, SideReference, State,
    StateTerrain, StateTrickRoom, StateWeather, TransformData, VolatileStatusBitset,
    VolatileStatusDurations, DEFAULT_EVS,
};

#[cfg(feature = "doubles")]
fn action_to_string(side: &Side, action: &SideAction) -> String {
    if side.slot_b.is_some() {
        return side_action_to_string(action, side);
    }

    match action[0].choice {
        MoveChoice::Switch(_) => format!("switch {}", side_action_to_string(action, side)),
        MoveChoice::None => "none".to_string(),
        _ => side_action_to_string(action, side),
    }
}

#[cfg(not(feature = "doubles"))]
fn legacy_switch_options(
    state: &State,
    side_ref: SideReference,
) -> impl Iterator<Item = SideAction> {
    let (s1, s2) = root_get_all_side_options(state);
    let (s1_legacy, s2_legacy) = state.root_get_all_options();
    let (actions, choices) = match side_ref {
        SideReference::SideOne => (s1, s1_legacy),
        SideReference::SideTwo => (s2, s2_legacy),
    };
    actions
        .into_iter()
        .zip(choices)
        .filter_map(|(action, choice)| matches!(choice, MoveChoice::Switch(_)).then_some(action))
}

fn action_formatter(state: &State, side_ref: SideReference) -> impl Fn(&SideAction) -> String + '_ {
    let side = state.get_side_immutable(&side_ref);
    #[cfg(not(feature = "doubles"))]
    let switches: HashSet<_> = legacy_switch_options(state, side_ref).collect();
    move |action| {
        #[cfg(feature = "doubles")]
        return action_to_string(side, action);
        #[cfg(not(feature = "doubles"))]
        {
            let text = side_action_to_string(action, side);
            if switches.contains(action) {
                format!("switch {}", text)
            } else {
                text
            }
        }
    }
}

#[cfg(feature = "doubles")]
fn parse_identifier<T>(
    parse: impl FnOnce(&str) -> Option<T>,
    field: &str,
    value: &str,
) -> PyResult<T> {
    let id: String = value
        .bytes()
        .filter(u8::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase() as char)
        .collect();
    parse(&id).ok_or_else(|| PyValueError::new_err(format!("invalid {}: {}", field, value)))
}

#[cfg(feature = "doubles")]
fn try_pokemon_index(value: &str) -> PyResult<PokemonIndex> {
    match value {
        "0" => Ok(PokemonIndex::P0),
        "1" => Ok(PokemonIndex::P1),
        "2" => Ok(PokemonIndex::P2),
        "3" => Ok(PokemonIndex::P3),
        "4" => Ok(PokemonIndex::P4),
        "5" => Ok(PokemonIndex::P5),
        _ => Err(PyValueError::new_err(format!(
            "invalid pokemon index: {}",
            value
        ))),
    }
}

#[cfg(feature = "doubles")]
fn merge_boost(side_boost: i8, pokemon_boost: i8) -> i8 {
    if pokemon_boost == 0 {
        side_boost
    } else {
        side_boost.saturating_add(pokemon_boost).clamp(-6, 6)
    }
}

#[cfg(feature = "doubles")]
const DEFAULT_FIELD_TURNS: i8 = 5;

#[cfg(feature = "doubles")]
fn normalize_field_turns(active: bool, turns_remaining: i8) -> i8 {
    if turns_remaining == -1 {
        if active {
            DEFAULT_FIELD_TURNS
        } else {
            0
        }
    } else {
        turns_remaining
    }
}

#[derive(Clone)]
#[pyclass(name = "State", module = "poke_engine", get_all, from_py_object)]
pub struct PyState {
    pub side_one: PySide,
    pub side_two: PySide,
    pub weather: String,
    pub weather_turns_remaining: i8,
    pub terrain: String,
    pub terrain_turns_remaining: i8,
    pub trick_room: bool,
    pub trick_room_turns_remaining: i8,
    pub team_preview: bool,
    pub end_of_turn_pending: bool,
}

impl From<State> for PyState {
    fn from(other: State) -> Self {
        PyState {
            side_one: PySide::from(other.side_one),
            side_two: PySide::from(other.side_two),
            weather: other.weather.weather_type.to_string(),
            weather_turns_remaining: other.weather.turns_remaining,
            terrain: other.terrain.terrain_type.to_string(),
            terrain_turns_remaining: other.terrain.turns_remaining,
            trick_room: other.trick_room.active,
            trick_room_turns_remaining: other.trick_room.turns_remaining,
            team_preview: other.team_preview,
            end_of_turn_pending: other.end_of_turn_pending,
        }
    }
}

#[cfg(not(feature = "doubles"))]
impl Into<State> for PyState {
    fn into(self) -> State {
        let mut state = State {
            side_one: self.side_one.into(),
            side_two: self.side_two.into(),
            weather: StateWeather {
                weather_type: Weather::from_str(&self.weather).unwrap(),
                turns_remaining: self.weather_turns_remaining,
            },
            terrain: StateTerrain {
                terrain_type: Terrain::from_str(&self.terrain).unwrap(),
                turns_remaining: self.terrain_turns_remaining,
            },
            trick_room: StateTrickRoom {
                active: self.trick_room,
                turns_remaining: self.trick_room_turns_remaining,
            },
            team_preview: self.team_preview,
            end_of_turn_pending: self.end_of_turn_pending,
            use_last_used_move: false,
            use_damage_dealt: false,
        };
        state.set_conditional_mechanics();
        state
    }
}

impl PyState {
    #[cfg(not(feature = "doubles"))]
    fn try_into_state(&self) -> PyResult<State> {
        Ok(self.clone().into())
    }

    #[cfg(feature = "doubles")]
    fn try_into_state(&self) -> PyResult<State> {
        let mut state = State {
            side_one: self.side_one.try_into_side()?,
            side_two: self.side_two.try_into_side()?,
            weather: StateWeather {
                weather_type: parse_identifier(Weather::try_from_str, "weather", &self.weather)?,
                turns_remaining: self.weather_turns_remaining,
            },
            terrain: StateTerrain {
                terrain_type: parse_identifier(Terrain::try_from_str, "terrain", &self.terrain)?,
                turns_remaining: self.terrain_turns_remaining,
            },
            trick_room: StateTrickRoom {
                active: self.trick_room,
                turns_remaining: self.trick_room_turns_remaining,
            },
            team_preview: self.team_preview,
            end_of_turn_pending: self.end_of_turn_pending,
            use_last_used_move: false,
            use_damage_dealt: false,
            ally_view_foes: [Abilities::NONE; 2],
        };
        state.set_conditional_mechanics();
        state.validate().map_err(PyValueError::new_err)?;
        Ok(state)
    }
}

#[pymethods]
impl PyState {
    #[cfg(not(feature = "doubles"))]
    #[new]
    #[pyo3(signature = (
        side_one=PySide::from(Side::default()),
        side_two=PySide::from(Side::default()),
        weather="none".to_string(),
        weather_turns_remaining=0,
        terrain="none".to_string(),
        terrain_turns_remaining=0,
        trick_room=false,
        trick_room_turns_remaining=0,
        team_preview=false,
    ))]
    fn new(
        side_one: PySide,
        side_two: PySide,
        weather: String,
        weather_turns_remaining: i8,
        terrain: String,
        terrain_turns_remaining: i8,
        trick_room: bool,
        trick_room_turns_remaining: i8,
        team_preview: bool,
    ) -> Self {
        PyState {
            side_one,
            side_two,
            weather,
            weather_turns_remaining,
            terrain,
            terrain_turns_remaining,
            trick_room,
            trick_room_turns_remaining,
            team_preview,
            end_of_turn_pending: false,
        }
    }

    #[cfg(feature = "doubles")]
    #[new]
    #[pyo3(signature = (
        side_one=PySide::from(Side::default()),
        side_two=PySide::from(Side::default()),
        weather="none".to_string(),
        weather_turns_remaining=-1,
        terrain="none".to_string(),
        terrain_turns_remaining=-1,
        trick_room=false,
        trick_room_turns_remaining=-1,
        team_preview=false,
    ))]
    fn new(
        side_one: PySide,
        side_two: PySide,
        weather: String,
        weather_turns_remaining: i8,
        terrain: String,
        terrain_turns_remaining: i8,
        trick_room: bool,
        trick_room_turns_remaining: i8,
        team_preview: bool,
    ) -> Self {
        let terrain_turns_remaining = parse_identifier(Terrain::try_from_str, "terrain", &terrain)
            .map_or(terrain_turns_remaining, |terrain_type| {
                normalize_field_turns(terrain_type != Terrain::NONE, terrain_turns_remaining)
            });
        let trick_room_turns_remaining =
            normalize_field_turns(trick_room, trick_room_turns_remaining);
        PyState {
            side_one,
            side_two,
            weather,
            weather_turns_remaining,
            terrain,
            terrain_turns_remaining,
            trick_room,
            trick_room_turns_remaining,
            team_preview,
            end_of_turn_pending: false,
        }
    }
    fn apply_instructions(&self, instructions: PyStateInstructions) -> PyResult<PyState> {
        let mut state: State = self.try_into_state()?;
        let instructions: StateInstructions = instructions.into();
        state.apply_instructions(&instructions.instruction_list);
        Ok(state.into())
    }
    fn reverse_instructions(&self, instructions: PyStateInstructions) -> PyResult<PyState> {
        let mut state: State = self.try_into_state()?;
        let instructions: StateInstructions = instructions.into();
        state.reverse_instructions(&instructions.instruction_list);
        Ok(state.into())
    }
    #[classmethod]
    fn from_string(_cls: &Bound<'_, PyType>, state_str: String) -> PyResult<Self> {
        #[cfg(feature = "doubles")]
        let state = State::try_deserialize(&state_str).map_err(PyValueError::new_err)?;
        #[cfg(not(feature = "doubles"))]
        let state: State = {
            for text in state_str.split(",t:").skip(1) {
                let snapshot = text.split('=').next().unwrap_or_default();
                TransformData::try_from_text(snapshot).map_err(PyValueError::new_err)?;
            }
            for field in state_str.split('=') {
                let (field, _) = VolatileStatusDurations::split_partial_trap_lock(field)
                    .map_err(PyValueError::new_err)?;
                VolatileStatusDurations::split_timed(field).map_err(PyValueError::new_err)?;
            }
            State::deserialize(&state_str)
        };
        Ok(PyState::from(state))
    }
    fn to_string(&self) -> PyResult<String> {
        let state: State = self.try_into_state()?;
        Ok(state.serialize())
    }
}

#[derive(Clone)]
#[pyclass(name = "Side", module = "poke_engine", from_py_object)]
pub struct PySide {
    #[pyo3(get)]
    pokemon: [PyPokemon; 6],
    #[pyo3(get)]
    side_conditions: PySideConditions,

    #[pyo3(get)]
    active_index: String,
    #[cfg(feature = "doubles")]
    #[pyo3(get)]
    active_indices: Option<Vec<String>>,
    #[pyo3(get)]
    baton_passing: bool,
    #[pyo3(get)]
    shed_tailing: bool,
    #[pyo3(get)]
    volatile_status_durations: PyVolatileStatusDurations,
    #[pyo3(get)]
    wish: (i8, i16),
    #[pyo3(get)]
    future_sight: (i8, String),
    #[pyo3(get)]
    force_switch: bool,
    #[pyo3(get)]
    force_trapped: bool,
    #[pyo3(get)]
    slow_uturn_move: bool,
    #[pyo3(get)]
    volatile_statuses: HashSet<String>,
    #[pyo3(get)]
    substitute_health: i16,
    #[pyo3(get)]
    attack_boost: i8,
    #[pyo3(get)]
    defense_boost: i8,
    #[pyo3(get)]
    special_attack_boost: i8,
    #[pyo3(get)]
    special_defense_boost: i8,
    #[pyo3(get)]
    speed_boost: i8,
    #[pyo3(get)]
    accuracy_boost: i8,
    #[pyo3(get)]
    evasion_boost: i8,
    #[pyo3(get)]
    last_used_move: String,
    #[pyo3(get)]
    switch_out_move_second_saved_move: String,
    #[cfg(feature = "doubles")]
    damage_dealt: DamageDealt,
    #[cfg(feature = "doubles")]
    slot_b: Option<ActiveSlot>,
    #[cfg(feature = "doubles")]
    saved_move_target: String,
    #[cfg(feature = "doubles")]
    doubles_effects: DoublesSideEffects,
    #[cfg(feature = "doubles")]
    ally_switch: (i8, SlotTarget),
}

impl From<Side> for PySide {
    fn from(other: Side) -> Self {
        #[cfg(not(feature = "doubles"))]
        let pokemon = other.pokemon.pkmn.map(|pokemon| pokemon.into());
        #[cfg(feature = "doubles")]
        let (pokemon, active_indices) = {
            let mut pokemon: [PyPokemon; 6] = other.pokemon.pkmn.map(|pokemon| pokemon.into());
            let s0 = other.active_index as usize;
            pokemon[s0].attack_boost = other.attack_boost;
            pokemon[s0].defense_boost = other.defense_boost;
            pokemon[s0].special_attack_boost = other.special_attack_boost;
            pokemon[s0].special_defense_boost = other.special_defense_boost;
            pokemon[s0].speed_boost = other.speed_boost;
            let active_indices = other.slot_b.as_ref().map(|slot_b| {
                let s1 = slot_b.active_index as usize;
                pokemon[s1].attack_boost = slot_b.attack_boost;
                pokemon[s1].defense_boost = slot_b.defense_boost;
                pokemon[s1].special_attack_boost = slot_b.special_attack_boost;
                pokemon[s1].special_defense_boost = slot_b.special_defense_boost;
                pokemon[s1].speed_boost = slot_b.speed_boost;
                vec![
                    other.active_index.serialize(),
                    slot_b.active_index.serialize(),
                ]
            });
            (pokemon, active_indices)
        };
        let mut volatile_statuses = HashSet::new();
        let mut remaining = other.volatile_statuses.0;
        while remaining != 0 {
            let bit_index = remaining.trailing_zeros() as u8;
            let vs = PokemonVolatileStatus::from(bit_index);
            volatile_statuses.insert(vs.to_string());
            remaining &= remaining - 1;
        }
        #[cfg(feature = "doubles")]
        let ally_switch = (
            other.volatile_status_durations.ally_switch_streak,
            other.volatile_status_durations.last_move_target,
        );
        PySide {
            pokemon,
            side_conditions: PySideConditions::from(other.side_conditions),
            active_index: other.active_index.serialize(),
            #[cfg(feature = "doubles")]
            active_indices,
            baton_passing: other.baton_passing,
            shed_tailing: other.shed_tailing,
            volatile_status_durations: PyVolatileStatusDurations::from(
                other.volatile_status_durations,
            ),
            wish: other.wish,
            future_sight: (other.future_sight.0, other.future_sight.1.serialize()),
            force_switch: other.force_switch,
            force_trapped: other.force_trapped,
            slow_uturn_move: other.slow_uturn_move,
            volatile_statuses,
            substitute_health: other.substitute_health,
            attack_boost: other.attack_boost,
            defense_boost: other.defense_boost,
            special_attack_boost: other.special_attack_boost,
            special_defense_boost: other.special_defense_boost,
            speed_boost: other.speed_boost,
            accuracy_boost: other.accuracy_boost,
            evasion_boost: other.evasion_boost,
            last_used_move: other.last_used_move.serialize(),
            switch_out_move_second_saved_move: other.switch_out_move_second_saved_move.to_string(),
            #[cfg(feature = "doubles")]
            damage_dealt: other.damage_dealt,
            #[cfg(feature = "doubles")]
            slot_b: other.slot_b,
            #[cfg(feature = "doubles")]
            saved_move_target: other.saved_move_target.serialize(),
            #[cfg(feature = "doubles")]
            doubles_effects: other.doubles_effects,
            #[cfg(feature = "doubles")]
            ally_switch,
        }
    }
}

#[cfg(not(feature = "doubles"))]
impl Into<Side> for PySide {
    fn into(self) -> Side {
        let mut volatile_statuses = VolatileStatusBitset::default();
        for s in &self.volatile_statuses {
            if let Ok(vs) = PokemonVolatileStatus::from_str(s) {
                volatile_statuses.insert(vs);
            }
        }
        Side {
            active_index: PokemonIndex::deserialize(&self.active_index),
            baton_passing: self.baton_passing,
            shed_tailing: self.shed_tailing,
            pokemon: SidePokemon {
                pkmn: [
                    self.pokemon[0].clone().into(),
                    self.pokemon[1].clone().into(),
                    self.pokemon[2].clone().into(),
                    self.pokemon[3].clone().into(),
                    self.pokemon[4].clone().into(),
                    self.pokemon[5].clone().into(),
                ],
            },
            side_conditions: self.side_conditions.into(),
            volatile_status_durations: VolatileStatusDurations::from(
                self.volatile_status_durations.into(),
            ),
            wish: self.wish,
            future_sight: (
                self.future_sight.0,
                PokemonIndex::deserialize(&self.future_sight.1),
            ),
            force_switch: self.force_switch,
            force_trapped: self.force_trapped,
            slow_uturn_move: self.slow_uturn_move,
            volatile_statuses,
            substitute_health: self.substitute_health,
            attack_boost: self.attack_boost,
            defense_boost: self.defense_boost,
            special_attack_boost: self.special_attack_boost,
            special_defense_boost: self.special_defense_boost,
            speed_boost: self.speed_boost,
            accuracy_boost: self.accuracy_boost,
            evasion_boost: self.evasion_boost,
            last_used_move: LastUsedMove::deserialize(&self.last_used_move),
            damage_dealt: Default::default(),
            switch_out_move_second_saved_move: Choices::from_str(
                &self.switch_out_move_second_saved_move,
            )
            .unwrap(),
            ..Side::default()
        }
    }
}

#[cfg(feature = "doubles")]
impl PySide {
    fn try_into_side(&self) -> PyResult<Side> {
        let mut volatile_statuses = VolatileStatusBitset::default();
        for s in &self.volatile_statuses {
            let vs = PokemonVolatileStatus::try_from_str(s)
                .ok_or_else(|| PyValueError::new_err(format!("invalid volatile status: {}", s)))?;
            volatile_statuses.insert(vs);
        }
        let active_index = try_pokemon_index(&self.active_index)?;
        let future_sight_index = try_pokemon_index(&self.future_sight.1)?;
        let last_used_move =
            LastUsedMove::try_deserialize(&self.last_used_move).map_err(PyValueError::new_err)?;
        let saved_move = parse_identifier(
            Choices::try_from_str,
            "saved move",
            &self.switch_out_move_second_saved_move,
        )?;
        let saved_move_target =
            SlotTarget::try_deserialize(&self.saved_move_target).map_err(PyValueError::new_err)?;
        Ok(Side {
            active_index,
            baton_passing: self.baton_passing,
            shed_tailing: self.shed_tailing,
            pokemon: SidePokemon {
                pkmn: [
                    self.pokemon[0].try_into_pokemon()?,
                    self.pokemon[1].try_into_pokemon()?,
                    self.pokemon[2].try_into_pokemon()?,
                    self.pokemon[3].try_into_pokemon()?,
                    self.pokemon[4].try_into_pokemon()?,
                    self.pokemon[5].try_into_pokemon()?,
                ],
            },
            side_conditions: self.side_conditions.clone().into(),
            volatile_status_durations: VolatileStatusDurations {
                ally_switch_streak: self.ally_switch.0,
                last_move_target: self.ally_switch.1,
                ..self.volatile_status_durations.clone().into()
            },
            wish: self.wish,
            future_sight: (self.future_sight.0, future_sight_index),
            force_switch: self.force_switch,
            force_trapped: self.force_trapped,
            slow_uturn_move: self.slow_uturn_move,
            volatile_statuses,
            substitute_health: self.substitute_health,
            attack_boost: self.attack_boost,
            defense_boost: self.defense_boost,
            special_attack_boost: self.special_attack_boost,
            special_defense_boost: self.special_defense_boost,
            speed_boost: self.speed_boost,
            accuracy_boost: self.accuracy_boost,
            evasion_boost: self.evasion_boost,
            last_used_move,
            damage_dealt: self.damage_dealt.clone(),
            switch_out_move_second_saved_move: saved_move,
            slot_b: self.slot_b.clone(),
            saved_move_target,
            doubles_effects: self.doubles_effects.clone(),
        })
    }
}

#[cfg(not(feature = "doubles"))]
#[pymethods]
impl PySide {
    #[new]
    #[pyo3(signature = (
        pokemon=Vec::<PyPokemon>::new(),
        side_conditions=PySideConditions::from(SideConditions::default()),
        active_index="0".to_string(),
        baton_passing=false,
        shed_tailing=false,
        volatile_status_durations=VolatileStatusDurations::default().into(),
        wish=(0, 0),
        future_sight=(0, "0".to_string()),
        force_switch=false,
        force_trapped=false,
        slow_uturn_move=false,
        volatile_statuses=HashSet::<String>::new(),
        substitute_health=0,
        attack_boost=0,
        defense_boost=0,
        special_attack_boost=0,
        special_defense_boost=0,
        speed_boost=0,
        accuracy_boost=0,
        evasion_boost=0,
        last_used_move="move:none".to_string(),
        switch_out_move_second_saved_move="none".to_string(),
    ))]
    fn new(
        mut pokemon: Vec<PyPokemon>,
        side_conditions: PySideConditions,

        active_index: String,
        baton_passing: bool,
        shed_tailing: bool,
        volatile_status_durations: PyVolatileStatusDurations,
        wish: (i8, i16),
        future_sight: (i8, String),
        force_switch: bool,
        force_trapped: bool,
        slow_uturn_move: bool,
        volatile_statuses: HashSet<String>,
        substitute_health: i16,
        attack_boost: i8,
        defense_boost: i8,
        special_attack_boost: i8,
        special_defense_boost: i8,
        speed_boost: i8,
        accuracy_boost: i8,
        evasion_boost: i8,
        last_used_move: String,
        switch_out_move_second_saved_move: String,
    ) -> Self {
        while pokemon.len() < 6 {
            pokemon.push(PyPokemon::create_fainted());
        }
        PySide {
            pokemon: [
                pokemon[0].clone(),
                pokemon[1].clone(),
                pokemon[2].clone(),
                pokemon[3].clone(),
                pokemon[4].clone(),
                pokemon[5].clone(),
            ],
            side_conditions,
            active_index,
            baton_passing,
            shed_tailing,
            volatile_status_durations,
            wish,
            future_sight,
            force_switch,
            force_trapped,
            slow_uturn_move,
            volatile_statuses,
            substitute_health,
            attack_boost,
            defense_boost,
            special_attack_boost,
            special_defense_boost,
            speed_boost,
            accuracy_boost,
            evasion_boost,
            last_used_move,
            switch_out_move_second_saved_move,
        }
    }
}

#[cfg(feature = "doubles")]
#[pymethods]
impl PySide {
    #[new]
    #[pyo3(signature = (
        pokemon=Vec::<PyPokemon>::new(),
        side_conditions=PySideConditions::from(SideConditions::default()),
        active_index="0".to_string(),
        baton_passing=false,
        shed_tailing=false,
        volatile_status_durations=VolatileStatusDurations::default().into(),
        wish=(0, 0),
        future_sight=(0, "0".to_string()),
        force_switch=false,
        force_trapped=false,
        slow_uturn_move=false,
        volatile_statuses=HashSet::<String>::new(),
        substitute_health=0,
        attack_boost=0,
        defense_boost=0,
        special_attack_boost=0,
        special_defense_boost=0,
        speed_boost=0,
        accuracy_boost=0,
        evasion_boost=0,
        last_used_move="move:none".to_string(),
        switch_out_move_second_saved_move="none".to_string(),
        active_indices=None,
    ))]
    fn new(
        mut pokemon: Vec<PyPokemon>,
        side_conditions: PySideConditions,

        active_index: String,
        baton_passing: bool,
        shed_tailing: bool,
        volatile_status_durations: PyVolatileStatusDurations,
        wish: (i8, i16),
        future_sight: (i8, String),
        force_switch: bool,
        force_trapped: bool,
        slow_uturn_move: bool,
        volatile_statuses: HashSet<String>,
        substitute_health: i16,
        attack_boost: i8,
        defense_boost: i8,
        special_attack_boost: i8,
        special_defense_boost: i8,
        speed_boost: i8,
        accuracy_boost: i8,
        evasion_boost: i8,
        last_used_move: String,
        switch_out_move_second_saved_move: String,
        active_indices: Option<Vec<String>>,
    ) -> PyResult<Self> {
        if pokemon.len() > 6 {
            return Err(PyValueError::new_err(format!(
                "side cannot have more than 6 pokemon, got {}",
                pokemon.len()
            )));
        }
        while pokemon.len() < 6 {
            pokemon.push(PyPokemon::create_fainted());
        }
        let mut pokemon_arr = [
            pokemon[0].clone(),
            pokemon[1].clone(),
            pokemon[2].clone(),
            pokemon[3].clone(),
            pokemon[4].clone(),
            pokemon[5].clone(),
        ];

        let (slot0_idx, resolved_active_indices, slot_b) = match active_indices {
            Some(indices) => {
                if indices.is_empty() || indices.len() > 2 {
                    return Err(PyValueError::new_err(format!(
                        "active_indices must have 1 or 2 entries, got {}",
                        indices.len()
                    )));
                }
                let idx0 = try_pokemon_index(&indices[0])?;
                let idx1 = if indices.len() == 2 {
                    let second = try_pokemon_index(&indices[1])?;
                    if second == idx0 {
                        return Err(PyValueError::new_err(format!(
                            "duplicate active_indices: {}",
                            indices[0]
                        )));
                    }
                    second
                } else {
                    pokemon_index_iter()
                        .find(|&idx| idx != idx0 && pokemon_arr[idx as usize].hp > 0)
                        .or_else(|| pokemon_index_iter().find(|&idx| idx != idx0))
                        .unwrap()
                };
                let mut slot = ActiveSlot::default();
                slot.active_index = idx1;
                let p1 = &mut pokemon_arr[idx1 as usize];
                slot.attack_boost = p1.attack_boost.clamp(-6, 6);
                slot.defense_boost = p1.defense_boost.clamp(-6, 6);
                slot.special_attack_boost = p1.special_attack_boost.clamp(-6, 6);
                slot.special_defense_boost = p1.special_defense_boost.clamp(-6, 6);
                slot.speed_boost = p1.speed_boost.clamp(-6, 6);
                p1.attack_boost = slot.attack_boost;
                p1.defense_boost = slot.defense_boost;
                p1.special_attack_boost = slot.special_attack_boost;
                p1.special_defense_boost = slot.special_defense_boost;
                p1.speed_boost = slot.speed_boost;
                (
                    idx0,
                    Some(vec![idx0.serialize(), idx1.serialize()]),
                    Some(slot),
                )
            }
            None => (try_pokemon_index(&active_index)?, None, None),
        };

        let p0 = &mut pokemon_arr[slot0_idx as usize];
        let attack_boost = merge_boost(attack_boost, p0.attack_boost);
        let defense_boost = merge_boost(defense_boost, p0.defense_boost);
        let special_attack_boost = merge_boost(special_attack_boost, p0.special_attack_boost);
        let special_defense_boost = merge_boost(special_defense_boost, p0.special_defense_boost);
        let speed_boost = merge_boost(speed_boost, p0.speed_boost);
        p0.attack_boost = attack_boost;
        p0.defense_boost = defense_boost;
        p0.special_attack_boost = special_attack_boost;
        p0.special_defense_boost = special_defense_boost;
        p0.speed_boost = speed_boost;

        Ok(PySide {
            pokemon: pokemon_arr,
            side_conditions,
            active_index: slot0_idx.serialize(),
            active_indices: resolved_active_indices,
            baton_passing,
            shed_tailing,
            volatile_status_durations,
            wish,
            future_sight,
            force_switch,
            force_trapped,
            slow_uturn_move,
            volatile_statuses,
            substitute_health,
            attack_boost,
            defense_boost,
            special_attack_boost,
            special_defense_boost,
            speed_boost,
            accuracy_boost,
            evasion_boost,
            last_used_move,
            switch_out_move_second_saved_move,
            damage_dealt: DamageDealt::default(),
            slot_b,
            saved_move_target: SlotTarget::None.serialize(),
            doubles_effects: DoublesSideEffects::default(),
            ally_switch: (0, SlotTarget::None),
        })
    }
}

#[derive(Clone)]
#[pyclass(
    name = "VolatileStatusDurations",
    module = "poke_engine",
    from_py_object
)]
pub struct PyVolatileStatusDurations {
    #[pyo3(get)]
    pub confusion: i8,
    #[pyo3(get)]
    pub encore: i8,
    #[pyo3(get)]
    pub lockedmove: i8,
    #[pyo3(get)]
    pub slowstart: i8,
    #[pyo3(get)]
    pub taunt: i8,
    #[pyo3(get)]
    pub yawn: i8,
    #[pyo3(get)]
    pub timed: [i8; 7],
    pub partial_trap_lock: Option<PartialTrapLock>,
}

impl From<VolatileStatusDurations> for PyVolatileStatusDurations {
    fn from(other: VolatileStatusDurations) -> Self {
        PyVolatileStatusDurations {
            confusion: other.confusion,
            encore: other.encore,
            lockedmove: other.lockedmove,
            slowstart: other.slowstart,
            taunt: other.taunt,
            yawn: other.yawn,
            timed: other.timed,
            partial_trap_lock: other.partial_trap_lock,
        }
    }
}

impl Into<VolatileStatusDurations> for PyVolatileStatusDurations {
    fn into(self) -> VolatileStatusDurations {
        VolatileStatusDurations {
            confusion: self.confusion,
            encore: self.encore,
            lockedmove: self.lockedmove,
            slowstart: self.slowstart,
            taunt: self.taunt,
            yawn: self.yawn,
            timed: self.timed,
            partial_trap_lock: self.partial_trap_lock,
            #[cfg(feature = "doubles")]
            ally_switch_streak: 0,
            #[cfg(feature = "doubles")]
            last_move_target: SlotTarget::None,
        }
    }
}

#[pymethods]
impl PyVolatileStatusDurations {
    #[new]
    #[pyo3(signature = (
        confusion=0,
        encore=0,
        lockedmove=0,
        slowstart=0,
        taunt=0,
        yawn=0,
        timed=None,
        partial_trap_lock=None,
    ))]
    fn new(
        confusion: i8,
        encore: i8,
        lockedmove: i8,
        slowstart: i8,
        taunt: i8,
        yawn: i8,
        timed: Option<[i8; 7]>,
        partial_trap_lock: Option<(i16, i16, i16)>,
    ) -> PyResult<Self> {
        let timed = timed.unwrap_or_default();
        if !VolatileStatusDurations::valid_timers(&timed) {
            return Err(PyValueError::new_err(format!(
                "invalid timed volatiles: {:?}",
                timed
            )));
        }
        let partial_trap_lock = partial_trap_lock
            .map(|(move_slot, uses, damage)| {
                PartialTrapLock::try_from_values(move_slot, uses, damage)
            })
            .transpose()
            .map_err(PyValueError::new_err)?;
        Ok(PyVolatileStatusDurations {
            confusion,
            encore,
            lockedmove,
            slowstart,
            taunt,
            yawn,
            timed,
            partial_trap_lock,
        })
    }

    #[getter]
    fn partial_trap_lock(&self) -> Option<(u8, i8, i16)> {
        self.partial_trap_lock
            .map(|lock| (lock.move_index as u8, lock.uses, lock.damage))
    }
}

#[derive(Clone)]
#[pyclass(
    name = "SideConditions",
    module = "poke_engine",
    get_all,
    from_py_object
)]
pub struct PySideConditions {
    pub aurora_veil: i8,
    pub crafty_shield: i8,
    pub healing_wish: i8,
    pub light_screen: i8,
    pub lucky_chant: i8,
    pub lunar_dance: i8,
    pub mat_block: i8,
    pub mist: i8,
    pub protect: i8,
    pub quick_guard: i8,
    pub reflect: i8,
    pub safeguard: i8,
    pub spikes: i8,
    pub stealth_rock: i8,
    pub sticky_web: i8,
    pub tailwind: i8,
    pub toxic_count: i8,
    pub toxic_spikes: i8,
    pub wide_guard: i8,
}

impl From<SideConditions> for PySideConditions {
    fn from(other: SideConditions) -> Self {
        PySideConditions {
            aurora_veil: other.aurora_veil,
            crafty_shield: other.crafty_shield,
            healing_wish: other.healing_wish,
            light_screen: other.light_screen,
            lucky_chant: other.lucky_chant,
            lunar_dance: other.lunar_dance,
            mat_block: other.mat_block,
            mist: other.mist,
            protect: other.protect,
            quick_guard: other.quick_guard,
            reflect: other.reflect,
            safeguard: other.safeguard,
            spikes: other.spikes,
            stealth_rock: other.stealth_rock,
            sticky_web: other.sticky_web,
            tailwind: other.tailwind,
            toxic_count: other.toxic_count,
            toxic_spikes: other.toxic_spikes,
            wide_guard: other.wide_guard,
        }
    }
}

impl Into<SideConditions> for PySideConditions {
    fn into(self) -> SideConditions {
        SideConditions {
            aurora_veil: self.aurora_veil,
            crafty_shield: self.crafty_shield,
            healing_wish: self.healing_wish,
            light_screen: self.light_screen,
            lucky_chant: self.lucky_chant,
            lunar_dance: self.lunar_dance,
            mat_block: self.mat_block,
            mist: self.mist,
            protect: self.protect,
            quick_guard: self.quick_guard,
            reflect: self.reflect,
            safeguard: self.safeguard,
            spikes: self.spikes,
            stealth_rock: self.stealth_rock,
            sticky_web: self.sticky_web,
            tailwind: self.tailwind,
            toxic_count: self.toxic_count,
            toxic_spikes: self.toxic_spikes,
            wide_guard: self.wide_guard,
        }
    }
}

#[pymethods]
impl PySideConditions {
    #[new]
    #[pyo3(signature = (
        spikes=0,
        toxic_spikes=0,
        stealth_rock=0,
        sticky_web=0,
        tailwind=0,
        lucky_chant=0,
        lunar_dance=0,
        reflect=0,
        light_screen=0,
        aurora_veil=0,
        crafty_shield=0,
        safeguard=0,
        mist=0,
        protect=0,
        healing_wish=0,
        mat_block=0,
        quick_guard=0,
        toxic_count=0,
        wide_guard=0,
    ))]
    fn new(
        spikes: i8,
        toxic_spikes: i8,
        stealth_rock: i8,
        sticky_web: i8,
        tailwind: i8,
        lucky_chant: i8,
        lunar_dance: i8,
        reflect: i8,
        light_screen: i8,
        aurora_veil: i8,
        crafty_shield: i8,
        safeguard: i8,
        mist: i8,
        protect: i8,
        healing_wish: i8,
        mat_block: i8,
        quick_guard: i8,
        toxic_count: i8,
        wide_guard: i8,
    ) -> Self {
        PySideConditions {
            spikes,
            toxic_spikes,
            stealth_rock,
            sticky_web,
            tailwind,
            lucky_chant,
            lunar_dance,
            reflect,
            light_screen,
            aurora_veil,
            crafty_shield,
            safeguard,
            mist,
            protect,
            healing_wish,
            mat_block,
            quick_guard,
            toxic_count,
            wide_guard,
        }
    }
}

#[derive(Clone)]
#[pyclass(name = "Pokemon", module = "poke_engine", get_all, from_py_object)]
pub struct PyPokemon {
    pub transform_original: Option<String>,
    pub id: String,
    pub level: i8,
    pub types: (String, String),
    pub base_types: (String, String),
    pub hp: i16,
    pub maxhp: i16,
    pub ability: String,
    pub base_ability: String,
    pub item: String,
    pub nature: String,
    pub evs: (u8, u8, u8, u8, u8, u8),
    pub attack: i16,
    pub defense: i16,
    pub special_attack: i16,
    pub special_defense: i16,
    pub speed: i16,
    pub status: String,
    pub rest_turns: i8,
    pub sleep_turns: i8,
    pub weight_kg: f32,
    pub mega_evolved: bool,
    pub terastallized: bool,
    pub tera_type: String,
    pub moves: Vec<PyMove>,
    #[cfg(feature = "doubles")]
    pub attack_boost: i8,
    #[cfg(feature = "doubles")]
    pub defense_boost: i8,
    #[cfg(feature = "doubles")]
    pub special_attack_boost: i8,
    #[cfg(feature = "doubles")]
    pub special_defense_boost: i8,
    #[cfg(feature = "doubles")]
    pub speed_boost: i8,
}

impl From<Pokemon> for PyPokemon {
    fn from(other: Pokemon) -> Self {
        Self {
            transform_original: other.transform_original.as_ref().map(|d| d.to_wire()),
            id: other.id.to_string(),
            level: other.level,
            types: (other.types.0.to_string(), other.types.1.to_string()),
            base_types: (
                other.base_types.0.to_string(),
                other.base_types.1.to_string(),
            ),
            hp: other.hp,
            maxhp: other.maxhp,
            ability: other.ability.to_string(),
            base_ability: other.base_ability.to_string(),
            item: other.item.to_string(),
            nature: other.nature.to_string(),
            evs: (
                other.evs.0,
                other.evs.1,
                other.evs.2,
                other.evs.3,
                other.evs.4,
                other.evs.5,
            ),
            attack: other.attack,
            defense: other.defense,
            special_attack: other.special_attack,
            special_defense: other.special_defense,
            speed: other.speed,
            status: other.status.to_string(),
            rest_turns: other.rest_turns,
            sleep_turns: other.sleep_turns,
            weight_kg: other.weight_kg,
            mega_evolved: other.mega_evolved,
            terastallized: other.terastallized,
            tera_type: other.tera_type.to_string(),
            moves: other
                .moves
                .into_iter()
                .map(|m| PyMove::from(m.clone()))
                .collect(),
            #[cfg(feature = "doubles")]
            attack_boost: 0,
            #[cfg(feature = "doubles")]
            defense_boost: 0,
            #[cfg(feature = "doubles")]
            special_attack_boost: 0,
            #[cfg(feature = "doubles")]
            special_defense_boost: 0,
            #[cfg(feature = "doubles")]
            speed_boost: 0,
        }
    }
}

#[cfg(not(feature = "doubles"))]
impl Into<Pokemon> for PyPokemon {
    fn into(self) -> Pokemon {
        let mut moves_vec = self.moves.clone();
        while moves_vec.len() < 4 {
            moves_vec.push(PyMove::create_empty_move());
        }
        Pokemon {
            transform_original: self
                .transform_original
                .map(|snapshot| Box::new(TransformData::from_wire(&snapshot))),
            id: PokemonName::from_str(&self.id).unwrap(),
            level: self.level,
            types: (
                PokemonType::from_str(&self.types.0).unwrap(),
                PokemonType::from_str(&self.types.1).unwrap(),
            ),
            base_types: (
                PokemonType::from_str(&self.base_types.0).unwrap(),
                PokemonType::from_str(&self.base_types.1).unwrap(),
            ),
            hp: self.hp,
            maxhp: self.maxhp,
            ability: Abilities::from_str(&self.ability).unwrap(),
            base_ability: Abilities::from_str(&self.base_ability).unwrap(),
            item: Items::from_str(&self.item).unwrap(),
            nature: PokemonNature::from_str(&self.nature).unwrap(),
            evs: (
                self.evs.0, self.evs.1, self.evs.2, self.evs.3, self.evs.4, self.evs.5,
            ),
            attack: self.attack,
            defense: self.defense,
            special_attack: self.special_attack,
            special_defense: self.special_defense,
            speed: self.speed,
            status: PokemonStatus::from_str(&self.status).unwrap(),
            rest_turns: self.rest_turns,
            sleep_turns: self.sleep_turns,
            weight_kg: self.weight_kg,
            mega_evolved: self.mega_evolved,
            terastallized: self.terastallized,
            tera_type: PokemonType::from_str(&self.tera_type).unwrap(),
            moves: PokemonMoves {
                m0: moves_vec[0].clone().into(),
                m1: moves_vec[1].clone().into(),
                m2: moves_vec[2].clone().into(),
                m3: moves_vec[3].clone().into(),
            },
        }
    }
}

#[cfg(feature = "doubles")]
impl PyPokemon {
    fn try_into_pokemon(&self) -> PyResult<Pokemon> {
        if self.moves.len() > 4 {
            return Err(PyValueError::new_err(format!(
                "pokemon cannot have more than 4 moves, got {}",
                self.moves.len()
            )));
        }
        let mut moves_vec = self.moves.clone();
        while moves_vec.len() < 4 {
            moves_vec.push(PyMove::create_empty_move());
        }
        let parse_type = |value| parse_identifier(PokemonType::try_from_str, "type", value);
        let transform_original = self
            .transform_original
            .as_deref()
            .map(TransformData::try_from_wire)
            .transpose()
            .map_err(PyValueError::new_err)?
            .map(Box::new);
        Ok(Pokemon {
            transform_original,
            id: parse_identifier(PokemonName::try_from_str, "species", &self.id)?,
            level: self.level,
            types: (parse_type(&self.types.0)?, parse_type(&self.types.1)?),
            base_types: (
                parse_type(&self.base_types.0)?,
                parse_type(&self.base_types.1)?,
            ),
            hp: self.hp,
            maxhp: self.maxhp,
            ability: parse_identifier(Abilities::try_from_str, "ability", &self.ability)?,
            base_ability: parse_identifier(
                Abilities::try_from_str,
                "base ability",
                &self.base_ability,
            )?,
            item: parse_identifier(Items::try_from_str, "item", &self.item)?,
            nature: parse_identifier(PokemonNature::try_from_str, "nature", &self.nature)?,
            evs: (
                self.evs.0, self.evs.1, self.evs.2, self.evs.3, self.evs.4, self.evs.5,
            ),
            attack: self.attack,
            defense: self.defense,
            special_attack: self.special_attack,
            special_defense: self.special_defense,
            speed: self.speed,
            status: parse_identifier(PokemonStatus::try_from_str, "status", &self.status)?,
            rest_turns: self.rest_turns,
            sleep_turns: self.sleep_turns,
            weight_kg: self.weight_kg,
            mega_evolved: self.mega_evolved,
            terastallized: self.terastallized,
            tera_type: parse_type(&self.tera_type)?,
            moves: PokemonMoves {
                m0: moves_vec[0].try_into_move()?,
                m1: moves_vec[1].try_into_move()?,
                m2: moves_vec[2].try_into_move()?,
                m3: moves_vec[3].try_into_move()?,
            },
        })
    }
}

#[pymethods]
impl PyPokemon {
    #[cfg(not(feature = "doubles"))]
    #[new]
    #[pyo3(signature = (
        id="pikachu".to_string(),
        level=50,
        types=("normal".to_string(), "typeless".to_string()),
        base_types=("normal".to_string(), "typeless".to_string()),
        hp=100,
        maxhp=100,
        ability="none".to_string(),
        base_ability="".to_string(),
        item="none".to_string(),
        nature="serious".to_string(),
        evs=DEFAULT_EVS,
        attack=100,
        defense=100,
        special_attack=100,
        special_defense=100,
        speed=100,
        status="none".to_string(),
        rest_turns=0,
        sleep_turns=0,
        weight_kg=0.0,
        moves=Vec::<PyMove>::new(),
        mega_evolved=false,
        terastallized=false,
        tera_type="typeless".to_string(),
        transform_original=None,
    ))]
    fn new(
        id: String,
        level: i8,
        types: (String, String),
        base_types: (String, String),
        hp: i16,
        maxhp: i16,
        ability: String,
        mut base_ability: String,
        item: String,
        nature: String,
        evs: (u8, u8, u8, u8, u8, u8),
        attack: i16,
        defense: i16,
        special_attack: i16,
        special_defense: i16,
        speed: i16,
        status: String,
        rest_turns: i8,
        sleep_turns: i8,
        weight_kg: f32,
        moves: Vec<PyMove>,
        mega_evolved: bool,
        terastallized: bool,
        tera_type: String,
        transform_original: Option<String>,
    ) -> PyResult<Self> {
        if let Some(snapshot) = &transform_original {
            TransformData::try_from_wire(snapshot).map_err(PyValueError::new_err)?;
        }
        if base_ability == "" {
            base_ability = ability.clone();
        }
        Ok(PyPokemon {
            transform_original,
            id,
            level,
            types,
            base_types,
            hp,
            maxhp,
            ability,
            base_ability,
            item,
            nature,
            evs,
            attack,
            defense,
            special_attack,
            special_defense,
            speed,
            status,
            rest_turns,
            sleep_turns,
            weight_kg,
            mega_evolved,
            terastallized,
            tera_type,
            moves,
        })
    }

    #[cfg(feature = "doubles")]
    #[new]
    #[pyo3(signature = (
        id="pikachu".to_string(),
        level=50,
        types=("normal".to_string(), "typeless".to_string()),
        base_types=("normal".to_string(), "typeless".to_string()),
        hp=100,
        maxhp=100,
        ability="none".to_string(),
        base_ability="".to_string(),
        item="none".to_string(),
        nature="serious".to_string(),
        evs=DEFAULT_EVS,
        attack=100,
        defense=100,
        special_attack=100,
        special_defense=100,
        speed=100,
        status="none".to_string(),
        rest_turns=0,
        sleep_turns=0,
        weight_kg=0.0,
        moves=Vec::<PyMove>::new(),
        mega_evolved=false,
        terastallized=false,
        tera_type="typeless".to_string(),
        attack_boost=0,
        defense_boost=0,
        special_attack_boost=0,
        special_defense_boost=0,
        speed_boost=0,
        transform_original=None,
    ))]
    fn new(
        id: String,
        level: i8,
        types: (String, String),
        base_types: (String, String),
        hp: i16,
        maxhp: i16,
        ability: String,
        mut base_ability: String,
        item: String,
        nature: String,
        evs: (u8, u8, u8, u8, u8, u8),
        attack: i16,
        defense: i16,
        special_attack: i16,
        special_defense: i16,
        speed: i16,
        status: String,
        rest_turns: i8,
        sleep_turns: i8,
        weight_kg: f32,
        moves: Vec<PyMove>,
        mega_evolved: bool,
        terastallized: bool,
        tera_type: String,
        attack_boost: i8,
        defense_boost: i8,
        special_attack_boost: i8,
        special_defense_boost: i8,
        speed_boost: i8,
        transform_original: Option<String>,
    ) -> PyResult<Self> {
        if moves.len() > 4 {
            return Err(PyValueError::new_err(format!(
                "pokemon cannot have more than 4 moves, got {}",
                moves.len()
            )));
        }
        if base_ability == "" {
            base_ability = ability.clone();
        }
        Ok(PyPokemon {
            transform_original,
            id,
            level,
            types,
            base_types,
            hp,
            maxhp,
            ability,
            base_ability,
            item,
            nature,
            evs,
            attack,
            defense,
            special_attack,
            special_defense,
            speed,
            status,
            rest_turns,
            sleep_turns,
            weight_kg,
            mega_evolved,
            terastallized,
            tera_type,
            moves,
            attack_boost,
            defense_boost,
            special_attack_boost,
            special_defense_boost,
            speed_boost,
        })
    }

    #[staticmethod]
    pub fn create_fainted() -> PyPokemon {
        let pkmn = Pokemon::default();
        let mut py_pkmn = PyPokemon::from(pkmn);
        py_pkmn.hp = 0;
        py_pkmn
    }
}

#[derive(Clone)]
#[pyclass(name = "Move", module = "poke_engine", get_all, from_py_object)]
pub struct PyMove {
    pub id: String,
    pub disabled: bool,
    pub pp: i8,
}

impl From<Move> for PyMove {
    fn from(other: Move) -> Self {
        PyMove {
            id: other.id.to_string(),
            disabled: other.disabled,
            pp: other.pp,
        }
    }
}

#[cfg(not(feature = "doubles"))]
impl Into<Move> for PyMove {
    fn into(self) -> Move {
        Move {
            id: Choices::from_str(&self.id).unwrap(),
            disabled: self.disabled,
            pp: self.pp,
            choice: MOVES
                .get(&Choices::from_str(&self.id).unwrap())
                .unwrap()
                .clone(),
        }
    }
}

impl PyMove {
    fn create_empty_move() -> PyMove {
        PyMove {
            id: String::new(),
            disabled: true,
            pp: 0,
        }
    }

    #[cfg(feature = "doubles")]
    fn try_into_move(&self) -> PyResult<Move> {
        let id = if self.id.is_empty() {
            Choices::NONE
        } else {
            parse_identifier(Choices::try_from_str, "move", &self.id)?
        };
        let choice = MOVES
            .get(&id)
            .ok_or_else(|| PyValueError::new_err(format!("invalid move: {}", self.id)))?
            .clone();
        Ok(Move {
            id,
            disabled: self.disabled,
            pp: self.pp,
            choice,
        })
    }
}

#[pymethods]
impl PyMove {
    #[new]
    #[pyo3(signature = (
        id="none".to_string(),
        pp=16,
        disabled=false,
    ))]
    fn new(id: String, pp: i8, disabled: bool) -> Self {
        PyMove { id, disabled, pp }
    }
}

#[derive(Clone)]
#[pyclass(get_all, from_py_object)]
struct PyMctsSideResult {
    pub move_choice: String,
    pub total_score: f32,
    pub visits: u32,
}

impl PyMctsSideResult {
    fn from_mcts_side_result(
        result: MctsSideResult,
        format: &impl Fn(&SideAction) -> String,
    ) -> Self {
        PyMctsSideResult {
            move_choice: format(&result.move_choice),
            total_score: result.total_score,
            visits: result.visits,
        }
    }
}

#[derive(Clone)]
#[pyclass(get_all, from_py_object)]
struct PyMctsResult {
    s1: Vec<PyMctsSideResult>,
    s2: Vec<PyMctsSideResult>,
    iteration_count: u32,
}

impl PyMctsResult {
    fn from_mcts_result(result: MctsResult, state: &State) -> Self {
        let format_s1 = action_formatter(state, SideReference::SideOne);
        let format_s2 = action_formatter(state, SideReference::SideTwo);
        PyMctsResult {
            s1: result
                .s1
                .iter()
                .map(|r| PyMctsSideResult::from_mcts_side_result(r.clone(), &format_s1))
                .collect(),
            s2: result
                .s2
                .iter()
                .map(|r| PyMctsSideResult::from_mcts_side_result(r.clone(), &format_s2))
                .collect(),
            iteration_count: result.iteration_count,
        }
    }
}

#[derive(Clone)]
#[pyclass(get_all, from_py_object)]
struct PyIterativeDeepeningResult {
    s1: Vec<String>,
    s2: Vec<String>,
    matrix: Vec<f32>,
    depth_searched: i8,
}

impl PyIterativeDeepeningResult {
    fn from_iterative_deepening_result(
        result: (Vec<SideAction>, Vec<SideAction>, Vec<f32>, i8),
        state: &State,
    ) -> Self {
        PyIterativeDeepeningResult {
            s1: result
                .0
                .iter()
                .map(action_formatter(state, SideReference::SideOne))
                .collect(),
            s2: result
                .1
                .iter()
                .map(action_formatter(state, SideReference::SideTwo))
                .collect(),
            matrix: result.2,
            depth_searched: result.3,
        }
    }
}

#[cfg(not(feature = "doubles"))]
#[pyfunction]
fn mcts(
    py: Python<'_>,
    py_state: PyState,
    duration_ms: u64,
    iterations: u32,
    threads: usize,
) -> PyResult<PyMctsResult> {
    run_mcts(py, py_state, duration_ms, iterations, threads)
}

#[cfg(feature = "doubles")]
#[pyfunction]
fn mcts(
    py: Python<'_>,
    py_state: PyState,
    duration_ms: u64,
    iterations: u32,
    threads: &Bound<'_, PyAny>,
) -> PyResult<PyMctsResult> {
    let max_threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(64);
    let threads = threads
        .extract::<usize>()
        .ok()
        .filter(|threads| (1..=max_threads).contains(threads))
        .ok_or_else(|| PyValueError::new_err(format!("threads must be in 1..={}", max_threads)))?;
    run_mcts(py, py_state, duration_ms, iterations, threads)
}

fn run_mcts(
    py: Python<'_>,
    py_state: PyState,
    duration_ms: u64,
    mut iterations: u32,
    threads: usize,
) -> PyResult<PyMctsResult> {
    let mut state: State = py_state.try_into_state()?;
    let start = Instant::now();
    let duration = Duration::from_millis(duration_ms);
    let (s1_options, s2_options) = root_get_all_side_options(&state);
    let duration = if iterations == 0 {
        duration.saturating_sub(start.elapsed())
    } else {
        duration
    };
    if iterations > 0 && s1_options.len() <= 1 {
        iterations = iterations.min(100);
    }
    let (mcts_result, state) = py.detach(move || {
        let result = if threads > 1 {
            perform_mcts_shared_tree(
                &mut state, s1_options, s2_options, duration, iterations, threads,
            )
        } else {
            perform_mcts(&mut state, s1_options, s2_options, duration, iterations)
        };
        (result, state)
    });

    let py_mcts_result = PyMctsResult::from_mcts_result(mcts_result, &state);
    Ok(py_mcts_result)
}

#[pyfunction]
fn id(py: Python<'_>, py_state: PyState, duration_ms: u64) -> PyResult<PyIterativeDeepeningResult> {
    let mut state: State = py_state.try_into_state()?;
    let start = Instant::now();
    let duration = Duration::from_millis(duration_ms);
    let (s1_options, s2_options) = root_get_all_side_options(&state);
    let duration = duration.saturating_sub(start.elapsed());
    let (id_result, state) = py.detach(move || {
        let result = iterative_deepen_expectiminimax(&mut state, s1_options, s2_options, duration);
        (result, state)
    });

    let py_id_result =
        PyIterativeDeepeningResult::from_iterative_deepening_result(id_result, &state);
    Ok(py_id_result)
}

#[pyfunction]
fn get_options(py_state: PyState) -> PyResult<(Vec<String>, Vec<String>)> {
    let state: State = py_state.try_into_state()?;
    let (s1_options, s2_options) = root_get_all_side_options(&state);
    let s1 = s1_options
        .iter()
        .map(action_formatter(&state, SideReference::SideOne))
        .collect();
    let s2 = s2_options
        .iter()
        .map(action_formatter(&state, SideReference::SideTwo))
        .collect();
    Ok((s1, s2))
}

#[pyfunction]
fn battle_is_over(py_state: PyState) -> PyResult<f32> {
    let state: State = py_state.try_into_state()?;
    Ok(state.battle_is_over())
}

#[derive(Clone)]
#[pyclass(
    name = "StateInstructions",
    module = "poke_engine",
    get_all,
    from_py_object
)]
struct PyStateInstructions {
    pub percentage: f32,
    pub instruction_list: Vec<PyInstruction>,
}

impl From<StateInstructions> for PyStateInstructions {
    fn from(other: StateInstructions) -> Self {
        PyStateInstructions {
            percentage: other.percentage,
            instruction_list: other
                .instruction_list
                .into_iter()
                .map(|i| PyInstruction::from(i))
                .collect(),
        }
    }
}

impl Into<StateInstructions> for PyStateInstructions {
    fn into(self) -> StateInstructions {
        StateInstructions {
            percentage: self.percentage,
            instruction_list: self
                .instruction_list
                .into_iter()
                .map(|i| i.into())
                .collect(),
        }
    }
}

#[pymethods]
impl PyStateInstructions {
    fn __repr__(&self) -> PyResult<String> {
        Ok(format!(
            "{}: {:?}",
            self.percentage,
            self.instruction_list
                .iter()
                .map(|x| format!("{:?}", x.instruction))
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
}

#[derive(Clone)]
#[pyclass(module = "poke_engine", from_py_object)]
struct PyInstruction {
    instruction: Instruction,
}

impl From<Instruction> for PyInstruction {
    fn from(instruction: Instruction) -> Self {
        PyInstruction { instruction }
    }
}

impl Into<Instruction> for PyInstruction {
    fn into(self) -> Instruction {
        self.instruction
    }
}

#[pymethods]
impl PyInstruction {
    fn __repr__(&self) -> PyResult<String> {
        Ok(format!("{:?}", self.instruction))
    }
}

#[pyfunction]
fn generate_instructions(
    py_state: PyState,
    side_one_move: String,
    side_two_move: String,
) -> PyResult<Vec<PyStateInstructions>> {
    let mut state: State = py_state.try_into_state()?;
    let parse = |text: &str, side: &Side, name: &str| {
        side_action_from_string(text, side).map_err(|e| {
            PyValueError::new_err(format!("Invalid move for {}: {} ({})", name, text, e))
        })
    };
    #[cfg(not(feature = "doubles"))]
    let (s1_move, s2_move) = {
        let find_action = |text: &str, side_ref: SideReference, name: &str| {
            let side = state.get_side_immutable(&side_ref);
            if text == "No Move" {
                return parse("none", side, name);
            }
            if let Some(species) = text.strip_prefix("switch ") {
                if let Some(action) = legacy_switch_options(&state, side_ref).find(|action| {
                    side_action_to_string(action, side).eq_ignore_ascii_case(species)
                }) {
                    return Ok(action);
                }
            }
            parse(text, side, name)
        };
        (
            find_action(&side_one_move, SideReference::SideOne, "s1")?,
            find_action(&side_two_move, SideReference::SideTwo, "s2")?,
        )
    };
    #[cfg(feature = "doubles")]
    let (s1_move, s2_move) = {
        let (s1_options, s2_options) = root_get_all_side_options(&state);
        let find_legal = |text: &str, options: Vec<SideAction>, side: &Side, name: &str| {
            if side.slot_b.is_none() {
                let text = if text.eq_ignore_ascii_case("No Move") {
                    "none"
                } else {
                    text
                };
                if let Some(option) = options
                    .iter()
                    .find(|option| action_to_string(side, option).eq_ignore_ascii_case(text))
                {
                    return Ok(*option);
                }
            }
            let choice = parse(text, side, name)?;
            options
                .into_iter()
                .find(|option| *option == choice)
                .ok_or_else(|| PyValueError::new_err(format!("Illegal move choice for {}", name)))
        };
        (
            find_legal(&side_one_move, s1_options, &state.side_one, "s1")?,
            find_legal(&side_two_move, s2_options, &state.side_two, "s2")?,
        )
    };
    let instructions =
        generate_instructions_from_side_actions(&mut state, &s1_move, &s2_move, true);
    let py_instructions = instructions.iter().map(|i| i.clone().into()).collect();

    Ok(py_instructions)
}

#[pyfunction]
fn calculate_damage(
    py_state: PyState,
    side_one_move: String,
    side_two_move: String,
    side_one_moves_first: bool,
) -> PyResult<(Vec<i16>, Vec<i16>)> {
    let state: State = py_state.try_into_state()?;
    let parse_choice = |move_str: &str,
                        side_name: &str|
     -> PyResult<poke_engine::choices::Choice> {
        if move_str == "switch" {
            let mut choice = MOVES
                .get(&Choices::NONE)
                .ok_or_else(|| {
                    PyValueError::new_err(format!("Invalid move for {}: {}", side_name, move_str))
                })?
                .to_owned();
            choice.category = MoveCategory::Switch;
            return Ok(choice);
        }
        #[cfg(feature = "doubles")]
        let choice_id = parse_identifier(Choices::try_from_str, "move", move_str)?;
        #[cfg(not(feature = "doubles"))]
        let choice_id = Choices::from_str(move_str).unwrap_or(Choices::NONE);
        MOVES.get(&choice_id).cloned().ok_or_else(|| {
            PyValueError::new_err(format!("Invalid move for {}: {}", side_name, move_str))
        })
    };
    let s1_choice = parse_choice(&side_one_move, "s1")?;
    let s2_choice = parse_choice(&side_two_move, "s2")?;

    let (s1_damage_rolls, s2_damage_rolls) =
        calculate_both_damage_rolls(&state, s1_choice, s2_choice, side_one_moves_first);

    let s1_py_rolls = s1_damage_rolls.unwrap_or_else(|| vec![0, 0]);
    let s2_py_rolls = s2_damage_rolls.unwrap_or_else(|| vec![0, 0]);

    Ok((s1_py_rolls, s2_py_rolls))
}

#[pymodule]
#[pyo3(name = "poke_engine")]
fn py_poke_engine(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("DOUBLES_ENABLED", cfg!(feature = "doubles"))?;
    m.add_function(wrap_pyfunction!(battle_is_over, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_damage, m)?)?;
    m.add_function(wrap_pyfunction!(generate_instructions, m)?)?;
    m.add_function(wrap_pyfunction!(get_options, m)?)?;
    m.add_function(wrap_pyfunction!(id, m)?)?;
    m.add_function(wrap_pyfunction!(mcts, m)?)?;
    m.add_class::<PyState>()?;
    m.add_class::<PySide>()?;
    m.add_class::<PySideConditions>()?;
    m.add_class::<PyVolatileStatusDurations>()?;
    m.add_class::<PyPokemon>()?;
    m.add_class::<PyMove>()?;
    m.add_class::<PyStateInstructions>()?;
    m.add_class::<PyInstruction>()?;
    Ok(())
}
