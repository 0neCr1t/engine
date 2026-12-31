#![cfg(any(feature = "gen2", feature = "gen3"))]

use poke_engine::choices::Choices;
#[cfg(feature = "gen3")]
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::evaluate::evaluate;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Weather};
use poke_engine::instruction::{
    DamageInstruction, HealInstruction, Instruction, SwitchInstruction,
};
use poke_engine::mcts::perform_mcts;
use poke_engine::mcts_threaded::perform_mcts_shared_tree;
use poke_engine::search::expectiminimax_search;
use poke_engine::state::{PokemonIndex, PokemonMoveIndex, PokemonStatus, SideReference, State};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const MOVE: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);
const SWITCH: MoveChoice = MoveChoice::Switch(PokemonIndex::P1);
const SAND_DAMAGE: i16 = if cfg!(feature = "gen2") { 20 } else { 10 };

fn damage(side_ref: SideReference, damage_amount: i16) -> Instruction {
    Instruction::Damage(DamageInstruction {
        side_ref,
        damage_amount,
    })
}

fn switch(side_ref: SideReference) -> Instruction {
    Instruction::Switch(SwitchInstruction {
        side_ref,
        previous_index: PokemonIndex::P0,
        next_index: PokemonIndex::P1,
    })
}

fn heal(side_ref: SideReference, heal_amount: i16) -> Instruction {
    Instruction::Heal(HealInstruction {
        side_ref,
        heal_amount,
    })
}

fn sand_battle() -> State {
    let mut state = State::default();
    state.weather.weather_type = Weather::SAND;
    state.weather.turns_remaining = 3;
    for side in [&mut state.side_one, &mut state.side_two] {
        side.get_active().hp = 1;
        side.get_active()
            .replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
        side.pokemon[PokemonIndex::P1].hp = 80;
        side.pokemon[PokemonIndex::P1].maxhp = 160;
        side.pokemon[PokemonIndex::P1].status = PokemonStatus::POISON;
    }
    state
}

fn resolve(state: &mut State, one: MoveChoice, two: MoveChoice) -> Vec<Instruction> {
    let before = format!("{state:?}");
    let mut branches = generate_instructions_from_move_pair(state, &one, &two, false);
    assert_eq!(branches.len(), 1);
    let branch = branches.pop().unwrap();
    assert_eq!(branch.percentage, 100.0);
    assert_eq!(format!("{state:?}"), before);
    state.apply_instructions(&branch.instruction_list);
    state.reverse_instructions(&branch.instruction_list);
    assert_eq!(format!("{state:?}"), before);
    state.apply_instructions(&branch.instruction_list);
    branch.instruction_list
}

fn resolve_first_branch(state: &mut State) {
    let branches = generate_instructions_from_move_pair(state, &MOVE, &MOVE, false);
    state.apply_instructions(&branches[0].instruction_list);
}

#[test]
fn move_ko_defers_residuals_until_the_replacement() {
    let mut state = sand_battle();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::DEFENSECURL);
    let attacker = state.side_two.get_active();
    attacker.replace_move(PokemonMoveIndex::M0, Choices::SEISMICTOSS);
    attacker.hp = 80;
    attacker.maxhp = 160;
    attacker.item = Items::LEFTOVERS;
    attacker.status = PokemonStatus::POISON;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::LEECHSEED);
    state.side_one.pokemon[PokemonIndex::P1].item = Items::LEFTOVERS;

    let outgoing = resolve(&mut state, MOVE, MOVE);

    assert_eq!(
        outgoing,
        vec![
            damage(SideReference::SideOne, 1),
            Instruction::ToggleEndOfTurnPending,
        ]
    );
    assert_eq!(state.weather.turns_remaining, 3);
    assert_eq!(state.side_two.get_active_immutable().hp, 80);

    let incoming = resolve(&mut state, SWITCH, MoveChoice::None);
    let mut expected = vec![
        switch(SideReference::SideOne),
        Instruction::ToggleEndOfTurnPending,
        Instruction::DecrementWeatherTurnsRemaining,
        damage(SideReference::SideTwo, SAND_DAMAGE),
        damage(SideReference::SideOne, SAND_DAMAGE),
        heal(SideReference::SideTwo, 10),
    ];
    if cfg!(feature = "gen3") {
        expected.extend([
            damage(SideReference::SideTwo, 20),
            heal(SideReference::SideOne, 20),
            damage(SideReference::SideTwo, 20),
        ]);
    }
    expected.push(heal(SideReference::SideOne, 10));
    if cfg!(feature = "gen3") {
        expected.push(damage(SideReference::SideOne, 20));
    }
    assert_eq!(incoming, expected);
    assert_eq!(state.weather.turns_remaining, 2);
}

#[test]
fn double_replacement_after_residual_kos_only_switches() {
    let mut state = sand_battle();

    assert_eq!(
        resolve(&mut state, MOVE, MOVE),
        vec![
            Instruction::DecrementWeatherTurnsRemaining,
            damage(SideReference::SideTwo, 1),
            damage(SideReference::SideOne, 1),
        ]
    );
    assert_eq!(
        resolve(&mut state, SWITCH, SWITCH),
        vec![
            switch(SideReference::SideTwo),
            switch(SideReference::SideOne)
        ]
    );
    assert_eq!(state.weather.turns_remaining, 2);
}

#[test]
fn double_replacement_after_move_kos_finishes_the_turn_once() {
    let mut state = sand_battle();
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::EXPLOSION);

    assert_eq!(
        resolve(&mut state, MOVE, MOVE),
        vec![
            damage(SideReference::SideTwo, 1),
            damage(SideReference::SideOne, 1),
            Instruction::ToggleEndOfTurnPending,
        ]
    );
    assert_eq!(state.weather.turns_remaining, 3);

    let mut expected = vec![
        switch(SideReference::SideTwo),
        switch(SideReference::SideOne),
        Instruction::ToggleEndOfTurnPending,
        Instruction::DecrementWeatherTurnsRemaining,
        damage(SideReference::SideTwo, SAND_DAMAGE),
        damage(SideReference::SideOne, SAND_DAMAGE),
    ];
    if cfg!(feature = "gen3") {
        expected.extend([
            damage(SideReference::SideTwo, 20),
            damage(SideReference::SideOne, 20),
        ]);
    }
    assert_eq!(resolve(&mut state, SWITCH, SWITCH), expected);
    assert_eq!(state.weather.turns_remaining, 2);
}

#[test]
fn pending_residuals_survive_state_text_and_entry_kos() {
    let mut state = sand_battle();
    state.side_one.side_conditions.spikes = 1;
    state.side_one.pokemon[PokemonIndex::P1].hp = 1;
    let attacker = state.side_two.get_active();
    attacker.replace_move(PokemonMoveIndex::M0, Choices::SEISMICTOSS);
    attacker.hp = 80;

    let original = state.serialize();
    assert!(!original.ends_with("/eot"));
    assert_eq!(State::deserialize(&original).serialize(), original);
    resolve(&mut state, MOVE, MOVE);
    let pending = state.serialize();
    let legacy = pending.strip_suffix("/eot").unwrap();
    assert!(!State::deserialize(legacy).end_of_turn_pending);
    assert_eq!(State::deserialize(legacy).serialize(), legacy);
    state = State::deserialize(&pending);
    assert!(state.end_of_turn_pending);
    assert_eq!(state.serialize(), pending);

    assert_eq!(
        resolve(&mut state, SWITCH, MoveChoice::None),
        vec![
            switch(SideReference::SideOne),
            damage(SideReference::SideOne, 1)
        ]
    );
    assert!(state.end_of_turn_pending);
    assert_eq!(state.weather.turns_remaining, 3);

    let second_switch = MoveChoice::Switch(PokemonIndex::P2);
    let expected = vec![
        Instruction::Switch(SwitchInstruction {
            side_ref: SideReference::SideOne,
            previous_index: PokemonIndex::P1,
            next_index: PokemonIndex::P2,
        }),
        damage(SideReference::SideOne, 12),
        Instruction::ToggleEndOfTurnPending,
        Instruction::DecrementWeatherTurnsRemaining,
        damage(SideReference::SideTwo, SAND_DAMAGE * 100 / 160),
        damage(SideReference::SideOne, SAND_DAMAGE * 100 / 160),
    ];
    assert_eq!(
        resolve(&mut state, second_switch, MoveChoice::None),
        expected
    );
    assert!(!state.end_of_turn_pending);
    assert!(!state.serialize().ends_with("/eot"));
    assert_eq!(state.weather.turns_remaining, 2);
}

#[test]
fn searches_replay_and_finish_the_pending_turn() {
    let mut state = sand_battle();
    let attacker = state.side_two.get_active();
    attacker.replace_move(PokemonMoveIndex::M0, Choices::SEISMICTOSS);
    attacker.hp = 80;
    state.side_one.pokemon[PokemonIndex::P2].hp = 0;
    state.side_one.pokemon[PokemonIndex::P3].hp = 0;
    state.side_one.pokemon[PokemonIndex::P4].hp = 0;
    state.side_one.pokemon[PokemonIndex::P5].hp = 0;

    let initial = format!("{state:?}");
    let mut resolved = state.clone();
    resolve(&mut resolved, MOVE, MOVE);
    assert_eq!(
        resolved.get_all_options(),
        (vec![SWITCH], vec![MoveChoice::None])
    );
    resolve(&mut resolved, SWITCH, MoveChoice::None);

    assert_eq!(
        expectiminimax_search(
            &mut state,
            1,
            vec![MOVE],
            vec![MOVE],
            false,
            &Arc::new(Mutex::new(true))
        ),
        vec![evaluate(&resolved)]
    );
    assert_eq!(format!("{state:?}"), initial);
    let result = perform_mcts(&mut state, vec![MOVE], vec![MOVE], Duration::ZERO, 4);
    assert_eq!(result.iteration_count, 4);
    assert_eq!(format!("{state:?}"), initial);
    let result = perform_mcts_shared_tree(&mut state, vec![MOVE], vec![MOVE], Duration::ZERO, 4, 2);
    assert_eq!(result.iteration_count, 4);
    assert_eq!(format!("{state:?}"), initial);
}

#[test]
fn an_action_cancelled_by_a_self_ko_still_finishes_a_charge() {
    for (charge, volatile) in [
        (Choices::SOLARBEAM, PokemonVolatileStatus::SOLARBEAM),
        (Choices::DIG, PokemonVolatileStatus::DIG),
    ] {
        let mut state = State::default();
        let survivor = state.side_one.get_active();
        survivor.hp = 3000;
        survivor.maxhp = 3000;
        survivor.replace_move(PokemonMoveIndex::M0, charge);
        state.side_one.volatile_statuses.insert(volatile);
        state
            .side_two
            .get_active()
            .replace_move(PokemonMoveIndex::M0, Choices::EXPLOSION);

        resolve_first_branch(&mut state);

        assert!(state.end_of_turn_pending);
        assert_eq!(state.side_two.get_active_immutable().hp, 0);
        assert!(!state.side_one.volatile_statuses.contains(&volatile));
    }
}

#[cfg(feature = "gen3")]
#[test]
fn an_action_cancelled_by_a_self_ko_still_spends_the_truant_turn() {
    let mut state = State::default();
    let survivor = state.side_one.get_active();
    survivor.hp = 3000;
    survivor.maxhp = 3000;
    survivor.ability = Abilities::TRUANT;
    survivor.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TRUANT);
    state
        .side_two
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::EXPLOSION);

    resolve_first_branch(&mut state);
    assert!(state.end_of_turn_pending);
    resolve(&mut state, MoveChoice::None, SWITCH);

    assert!(!state.end_of_turn_pending);
    assert!(!state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRUANT));
}
