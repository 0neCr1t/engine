#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::Choices;
use poke_engine::decision::{
    generate_instructions_from_side_actions, root_get_all_side_options, side_action_to_string,
    SideAction,
};
#[cfg(feature = "doubles")]
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::PokemonVolatileStatus as V;
use poke_engine::pokemon::PokemonName;
#[cfg(feature = "doubles")]
use poke_engine::state::PokemonType;
use poke_engine::state::{
    pokemon_index_iter, LastUsedMove, PokemonIndex::*, PokemonMoveIndex, PokemonMoveIndex::*,
    PokemonStatus, Side, SideReference, State,
};

const A: SideReference = SideReference::SideOne;
const B: SideReference = SideReference::SideTwo;
const SPECIES: [PokemonName; 6] = [
    PokemonName::BULBASAUR,
    PokemonName::PIKACHU,
    PokemonName::EEVEE,
    PokemonName::SNORLAX,
    PokemonName::DITTO,
    PokemonName::MEW,
];
const LEGACY_DURATIONS: &str = "0;0;0;0;0;0";
const DISABLE_TURNS: i8 = 4;
const TRAP_TURNS: i8 = if cfg!(feature = "gen4") { 3 } else { 5 };
const TRAP_DURATIONS: usize = if cfg!(feature = "gen4") { 4 } else { 2 };

fn battle() -> State {
    let mut state = State::default();
    for (side, speed) in [(&mut state.side_one, 200), (&mut state.side_two, 100)] {
        for index in pokemon_index_iter() {
            let pokemon = &mut side.pokemon[index];
            pokemon.id = SPECIES[index as usize];
            pokemon.hp = 500;
            pokemon.maxhp = 500;
            pokemon.speed = speed - index as i16;
            pokemon.replace_move(M0, Choices::SPLASH);
            for slot in [M1, M2, M3] {
                pokemon.moves[&slot].pp = 0;
            }
        }
        #[cfg(feature = "terastallization")]
        {
            side.pokemon[P5].terastallized = true;
        }
    }
    state.use_last_used_move = true;
    state
}

fn teach(side: &mut Side, index: usize, slot: PokemonMoveIndex, id: Choices) {
    let pokemon = &mut side.pokemon.pkmn[index];
    pokemon.replace_move(slot, id);
    pokemon.moves[&slot].pp = 5;
}

fn legal(state: &State, side: SideReference) -> Vec<(String, SideAction)> {
    let (one, two) = root_get_all_side_options(state);
    let (options, side) = match side {
        SideReference::SideOne => (one, &state.side_one),
        SideReference::SideTwo => (two, &state.side_two),
    };
    options
        .into_iter()
        .map(|action| (side_action_to_string(&action, side).to_lowercase(), action))
        .collect()
}

fn texts(state: &State, side: SideReference) -> Vec<String> {
    legal(state, side)
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

fn select(state: &State, side: SideReference, text: &str) -> SideAction {
    let options = legal(state, side);
    options
        .iter()
        .find(|(option, _)| option == text)
        .or_else(|| options.iter().find(|(option, _)| option.starts_with(text)))
        .unwrap_or_else(|| panic!("{text} is not in {:?}", texts(state, side)))
        .1
        .clone()
}

fn outcomes(state: &mut State, one: &str, two: &str) -> Vec<(f32, State)> {
    let (one, two) = (select(state, A, one), select(state, B, two));
    let before = format!("{state:?}");
    let branches = generate_instructions_from_side_actions(state, &one, &two, false);
    assert_eq!(format!("{state:?}"), before);
    let total: f32 = branches.iter().map(|branch| branch.percentage).sum();
    assert!((total - 100.0).abs() < 0.01, "{}", total);
    branches
        .iter()
        .map(|branch| {
            state.apply_instructions(&branch.instruction_list);
            let after = state.clone();
            #[cfg(feature = "doubles")]
            if after.side_one.slot_b.is_some() {
                after.validate().unwrap();
                let text = after.serialize();
                assert_eq!(State::try_deserialize(&text).unwrap().serialize(), text);
            }
            state.reverse_instructions(&branch.instruction_list);
            assert_eq!(format!("{state:?}"), before);
            (branch.percentage, after)
        })
        .collect()
}

fn play_until(state: &mut State, one: &str, two: &str, wanted: impl Fn(&State) -> bool) {
    *state = outcomes(state, one, two)
        .into_iter()
        .map(|(_, after)| after)
        .find(|after| wanted(after))
        .expect("no branch reaches the wanted state");
}

fn play(state: &mut State, one: &str, two: &str) {
    play_until(state, one, two, |_| true);
}

fn timer(side: &Side, status: V) -> i8 {
    let index = [
        V::DISABLE,
        V::THROATCHOP,
        V::HEALBLOCK,
        V::MAGNETRISE,
        V::EMBARGO,
        V::PARTIALLYTRAPPED,
    ]
    .iter()
    .position(|timed| *timed == status)
    .unwrap();
    let value = side.volatile_status_durations.timed[index];
    if status == V::DISABLE {
        value & 15
    } else {
        value
    }
}

const EFFECTS: [(Choices, V, i8); 7] = [
    (Choices::DISABLE, V::DISABLE, DISABLE_TURNS),
    (Choices::THROATCHOP, V::THROATCHOP, 2),
    (Choices::PSYCHICNOISE, V::HEALBLOCK, 2),
    (Choices::HEALBLOCK, V::HEALBLOCK, 5),
    (Choices::EMBARGO, V::EMBARGO, 5),
    (Choices::MAGNETRISE, V::MAGNETRISE, 5),
    (Choices::FIRESPIN, V::PARTIALLYTRAPPED, TRAP_TURNS),
];

#[test]
fn singles_timers_expire_after_full_turns() {
    for caster in [A, B] {
        for (id, status, turns) in EFFECTS {
            let mut state = battle();
            let (user, foe) = state.get_both_sides(&caster);
            user.pokemon[P0].speed = 300;
            teach(user, 0, M1, id);
            teach(foe, 0, M2, Choices::TACKLE);
            foe.last_used_move = LastUsedMove::Move(M2);
            let affected = if id == Choices::MAGNETRISE {
                caster
            } else {
                caster.get_other_side()
            };
            let cast = format!("{id:?}").to_lowercase();
            let (one, two) = if caster == A {
                (cast.as_str(), "splash")
            } else {
                ("splash", cast.as_str())
            };
            play_until(&mut state, one, two, |after| {
                timer(after.get_side_immutable(&affected), status) == turns - 1
            });
            for elapsed in 1..=turns {
                let side = state.get_side_immutable(&affected);
                assert_eq!(timer(side, status), turns - elapsed, "{id:?} {elapsed}");
                assert_eq!(side.volatile_statuses.contains(&status), elapsed < turns);
                play(&mut state, "splash", "splash");
            }
        }
    }
}

#[test]
fn blocked_moves_are_filtered_and_stopped_without_side_effects() {
    for (effect, blocked) in [
        (Choices::THROATCHOP, Choices::HYPERVOICE),
        (Choices::HEALBLOCK, Choices::RECOVER),
        (Choices::DISABLE, Choices::TACKLE),
    ] {
        let mut state = battle();
        teach(&mut state.side_one, 0, M1, effect);
        teach(&mut state.side_two, 0, M1, blocked);
        state.side_two.last_used_move = LastUsedMove::Move(M1);
        state.side_two.pokemon[P0].item = Items::CHOICESCARF;
        state.side_two.pokemon[P0].speed = 10;
        let cast = format!("{effect:?}").to_lowercase();
        let selected = format!("{blocked:?}").to_lowercase();
        assert!(texts(&state, B).contains(&selected));
        play_until(&mut state, &cast, &selected, |after| {
            after.side_two.volatile_status_durations.timed != [0; 7]
        });
        assert_eq!(state.side_one.pokemon[P0].hp, 500);
        let target = &state.side_two.pokemon[P0];
        assert_eq!(target.moves[&M1].pp, 5);
        assert!(!target.moves[&M0].disabled);
        let options = texts(&state, B);
        assert!(options.contains(&"splash".to_string()), "{:?}", options);
        assert!(!options.contains(&selected), "{:?}", options);
    }
}

#[test]
fn disabling_a_charging_move_frees_the_user_after_one_aborted_turn() {
    let mut state = battle();
    teach(&mut state.side_one, 0, M1, Choices::SOLARBEAM);
    teach(&mut state.side_two, 0, M1, Choices::DISABLE);
    play_until(&mut state, "solarbeam", "disable", |after| {
        after.side_one.volatile_statuses.contains(&V::DISABLE)
    });
    assert!(state.side_one.volatile_statuses.contains(&V::SOLARBEAM));
    assert_eq!(texts(&state, A), ["solarbeam"]);
    play(&mut state, "solarbeam", "splash");
    assert!(!state.side_one.volatile_statuses.contains(&V::SOLARBEAM));
    assert_eq!(state.side_two.pokemon[P0].hp, 500);
    let options = texts(&state, A);
    assert!(options.contains(&"splash".to_string()), "{:?}", options);
    assert!(options.contains(&"pikachu".to_string()));
    assert!(!options.contains(&"solarbeam".to_string()), "{:?}", options);
}

#[test]
fn a_pause_keeps_the_blocked_charging_move_pending() {
    let mut state = battle();
    teach(&mut state.side_one, 0, M1, Choices::UTURN);
    teach(&mut state.side_two, 0, M1, Choices::SOLARBEAM);
    let side = &mut state.side_two;
    side.volatile_statuses.insert(V::SOLARBEAM);
    side.volatile_statuses.insert(V::DISABLE);
    side.volatile_status_durations.timed[0] = 0x13;
    side.last_used_move = LastUsedMove::Move(M1);
    play(&mut state, "uturn", "solarbeam");
    assert_eq!(texts(&state, B), ["solarbeam"]);
    play(&mut state, "pikachu", "solarbeam");
    assert!(!state.side_two.volatile_statuses.contains(&V::SOLARBEAM));
    assert!(texts(&state, B).contains(&"splash".to_string()));
}

#[test]
fn disabling_a_rampage_ends_its_lock() {
    for (previous_turns, confused) in [(1, false), (2, true)] {
        let mut state = battle();
        teach(&mut state.side_one, 0, M1, Choices::OUTRAGE);
        teach(&mut state.side_two, 0, M1, Choices::DISABLE);
        for _ in 1..previous_turns {
            play(&mut state, "outrage", "splash");
        }
        play_until(&mut state, "outrage", "disable", |after| {
            after.side_one.volatile_statuses.contains(&V::DISABLE)
        });
        assert_eq!(texts(&state, A), ["outrage"]);
        let hp = state.side_two.pokemon[P0].hp;
        play(&mut state, "outrage", "splash");
        assert_eq!(state.side_two.pokemon[P0].hp, hp);
        let side = &state.side_one;
        assert!(!side.volatile_statuses.contains(&V::LOCKEDMOVE));
        assert_eq!(side.volatile_status_durations.lockedmove, 0);
        assert_eq!(side.volatile_statuses.contains(&V::CONFUSION), confused);
        let options = texts(&state, A);
        assert!(options.contains(&"splash".to_string()), "{:?}", options);
        assert!(!options.contains(&"outrage".to_string()), "{:?}", options);
        assert!(options.contains(&"pikachu".to_string()));
    }
}

#[test]
fn disabling_a_finished_rampage_leaves_the_other_moves_usable() {
    let mut state = battle();
    teach(&mut state.side_one, 0, M1, Choices::OUTRAGE);
    teach(&mut state.side_two, 0, M1, Choices::DISABLE);
    play(&mut state, "outrage", "splash");
    play(&mut state, "outrage", "splash");
    play_until(&mut state, "outrage", "disable", |after| {
        after.side_one.volatile_statuses.contains(&V::DISABLE)
    });
    let options = texts(&state, A);
    assert!(options.contains(&"splash".to_string()), "{:?}", options);
}

#[test]
fn baton_pass_copies_every_timer_except_disable() {
    let mut state = battle();
    let side = &mut state.side_one;
    teach(side, 0, M1, Choices::BATONPASS);
    side.last_used_move = LastUsedMove::Move(M0);
    side.volatile_status_durations.timed = [0x04, 2, 5, 5, 5, 5, 0];
    for status in [
        V::DISABLE,
        V::THROATCHOP,
        V::HEALBLOCK,
        V::MAGNETRISE,
        V::EMBARGO,
        V::PARTIALLYTRAPPED,
    ] {
        side.volatile_statuses.insert(status);
    }
    play(&mut state, "batonpass", "splash");
    play(&mut state, "pikachu", "splash");
    let side = &state.side_one;
    assert_ne!(side.active_index, P0);
    assert_eq!(side.volatile_status_durations.timed, [0, 1, 4, 4, 4, 4, 0]);
    assert!(!side.volatile_statuses.contains(&V::DISABLE));
    for status in [
        V::THROATCHOP,
        V::HEALBLOCK,
        V::MAGNETRISE,
        V::EMBARGO,
        V::PARTIALLYTRAPPED,
    ] {
        assert!(side.volatile_statuses.contains(&status), "{:?}", status);
    }
}

#[test]
fn singles_trap_ends_when_either_side_switches() {
    for (one, two) in [("pikachu", "splash"), ("splash", "pikachu")] {
        let mut state = battle();
        teach(&mut state.side_one, 0, M1, Choices::FIRESPIN);
        play_until(&mut state, "firespin", "splash", |after| {
            timer(&after.side_two, V::PARTIALLYTRAPPED) > 0
        });
        assert!(!texts(&state, B).contains(&"pikachu".to_string()));
        if two == "pikachu" {
            state.side_two.pokemon[P0].item = Items::SHEDSHELL;
        }
        play(&mut state, one, two);
        assert!(!state
            .side_two
            .volatile_statuses
            .contains(&V::PARTIALLYTRAPPED));
        assert_eq!(state.side_two.volatile_status_durations.timed, [0; 7]);
    }
}

#[test]
fn random_durations_split_their_branch_evenly() {
    let mut state = battle();
    teach(&mut state.side_one, 0, M1, Choices::FIRESPIN);
    let mut chances: Vec<(i8, f32)> = Vec::new();
    for (chance, after) in outcomes(&mut state, "firespin", "splash") {
        let turns = timer(&after.side_two, V::PARTIALLYTRAPPED);
        match chances.iter_mut().find(|(known, _)| *known == turns) {
            Some((_, total)) => *total += chance,
            None => chances.push((turns, chance)),
        }
    }
    chances.retain(|(turns, _)| *turns > 0);
    chances.sort_by_key(|(turns, _)| *turns);
    let turns: Vec<i8> = chances.iter().map(|(turns, _)| *turns).collect();
    let expected: Vec<i8> = (0..TRAP_DURATIONS as i8)
        .map(|extra| TRAP_TURNS - 1 + extra)
        .collect();
    assert_eq!(turns, expected);
    assert!(chances
        .iter()
        .all(|(_, chance)| (chance - chances[0].1).abs() < 0.001));
}

fn sleeper(blocked: Choices) -> State {
    let mut state = battle();
    teach(&mut state.side_two, 0, M1, blocked);
    state.side_two.pokemon[P0].status = PokemonStatus::SLEEP;
    state.side_two.last_used_move = LastUsedMove::Move(M1);
    state
}

#[test]
fn blocked_moves_still_spend_the_sleep_turn() {
    for (effect, blocked) in [
        (Choices::THROATCHOP, Choices::HYPERVOICE),
        (Choices::DISABLE, Choices::TACKLE),
    ] {
        let mut state = sleeper(blocked);
        teach(&mut state.side_one, 0, M1, effect);
        let cast = format!("{effect:?}").to_lowercase();
        let selected = format!("{blocked:?}").to_lowercase();
        for (_, after) in outcomes(&mut state, &cast, &selected) {
            assert_eq!(after.side_two.pokemon[P0].sleep_turns, 1, "{effect:?}");
            assert_eq!(after.side_two.pokemon[P0].status, PokemonStatus::SLEEP);
        }

        state.side_one.pokemon[P0].moves[&M1].choice.accuracy = 100.0;
        state.side_two.pokemon[P0].status = PokemonStatus::FREEZE;
        let mut thawed = 0.0;
        for (chance, after) in outcomes(&mut state, &cast, &selected) {
            assert_eq!(after.side_one.pokemon[P0].hp, 500);
            if after.side_two.pokemon[P0].status == PokemonStatus::NONE {
                thawed += chance;
            }
        }
        assert!((20.0..=25.0).contains(&thawed), "{}", thawed);
    }

    let mut state = sleeper(Choices::FLAMEWHEEL);
    state.side_two.pokemon[P0].status = PokemonStatus::FREEZE;
    teach(&mut state.side_one, 0, M1, Choices::DISABLE);
    state.side_one.pokemon[P0].moves[&M1].choice.accuracy = 100.0;
    for (_, after) in outcomes(&mut state, "disable", "flamewheel") {
        assert_eq!(after.side_two.pokemon[P0].status, PokemonStatus::FREEZE);
    }
}

#[test]
fn sleep_talk_ignores_disable_but_not_throat_chop() {
    for (status, index, value, hits) in [(V::DISABLE, 0, 0x13, true), (V::THROATCHOP, 1, 2, false)]
    {
        let mut state = sleeper(Choices::HYPERVOICE);
        state.side_two.pokemon[P0].replace_move(M0, Choices::NONE);
        teach(&mut state.side_two, 0, M2, Choices::SLEEPTALK);
        state.side_two.volatile_statuses.insert(status);
        state.side_two.volatile_status_durations.timed[index] = value;
        for (_, after) in outcomes(&mut state, "splash", "sleeptalk") {
            assert_eq!(after.side_one.pokemon[P0].hp < 500, hits, "{status:?}");
            assert_eq!(after.side_two.pokemon[P0].sleep_turns, 1);
        }
    }
}

#[test]
fn transform_keeps_the_timers_and_disable_follows_the_move() {
    for copied_slot in [M0, M2] {
        for copied in [Choices::TACKLE, Choices::LEER] {
            let mut state = battle();
            let user = &mut state.side_one;
            teach(user, 0, M0, Choices::TRANSFORM);
            teach(user, 0, M1, Choices::TACKLE);
            user.last_used_move = LastUsedMove::Move(M1);
            for status in [
                V::DISABLE,
                V::THROATCHOP,
                V::HEALBLOCK,
                V::MAGNETRISE,
                V::EMBARGO,
                V::PARTIALLYTRAPPED,
            ] {
                user.volatile_statuses.insert(status);
            }
            user.volatile_status_durations.timed = [0x14, 3, 3, 3, 3, 3, 0];
            for (slot, id) in [
                (M0, Choices::SPLASH),
                (M1, Choices::POUND),
                (M2, Choices::HYPERVOICE),
                (M3, Choices::RECOVER),
            ] {
                teach(&mut state.side_two, 0, slot, id);
            }
            teach(&mut state.side_two, 0, copied_slot, copied);
            let idle = if copied_slot == M0 { "pound" } else { "splash" };
            play(&mut state, "transform", idle);
            let user = &state.side_one;
            assert!(user.pokemon[P0].transform_original.is_some());
            assert_eq!(
                user.volatile_status_durations.timed[1..],
                [2, 2, 2, 2, 2, 0]
            );
            let kept = copied == Choices::TACKLE;
            let disable = if kept { copied_slot as i8 * 16 + 3 } else { 0 };
            assert_eq!(user.volatile_status_durations.timed[0], disable);
            assert_eq!(user.volatile_statuses.contains(&V::DISABLE), kept);
            let options = texts(&state, A);
            for blocked in ["tackle", "hypervoice", "recover"] {
                assert!(!options.contains(&blocked.to_string()), "{:?}", options);
            }
            assert!(options.contains(&"pound".to_string()), "{:?}", options);
            assert_eq!(options.contains(&"leer".to_string()), !kept);

            state
                .side_one
                .volatile_statuses
                .remove(&V::PARTIALLYTRAPPED);
            state.side_one.volatile_status_durations.timed[5] = 0;
            play(&mut state, "pikachu", idle);
            let user = &state.side_one;
            assert_eq!(user.volatile_status_durations.timed, [0; 7]);
            assert_eq!(user.pokemon[P0].moves[&M1].id, Choices::TACKLE);
        }
    }
}

#[test]
fn disable_ignores_the_slot_of_transform_until_a_copied_move_is_used() {
    let mut state = battle();
    teach(&mut state.side_one, 0, M0, Choices::TRANSFORM);
    teach(&mut state.side_two, 0, M0, Choices::DISABLE);
    teach(&mut state.side_two, 0, M1, Choices::GROWL);
    state.side_two.pokemon[P0].moves[&M0].choice.accuracy = 100.0;
    play(&mut state, "transform", "disable");
    for (_, after) in outcomes(&mut state, "growl", "growl") {
        assert_eq!(after.side_one.volatile_status_durations.timed, [0; 7]);
    }
    state.side_one.pokemon[P0].speed = 1;
    for (_, after) in outcomes(&mut state, "growl", "disable") {
        assert!(!after.side_one.volatile_statuses.contains(&V::DISABLE));
    }
    play(&mut state, "growl", "growl");
    play(&mut state, "growl", "disable");
    assert_eq!(state.side_one.volatile_status_durations.timed[0] >> 4, 1);
    assert!(!texts(&state, A).contains(&"growl".to_string()));
    assert!(texts(&state, A).contains(&"disable".to_string()));
}

#[test]
fn state_text_keeps_timers_and_reads_untimed_states() {
    let mut state = battle();
    assert!(!state.serialize().contains(";t:"));
    state.side_two.volatile_statuses.insert(V::THROATCHOP);
    let untimed = state.serialize();
    assert!(!untimed.contains(";t:"));
    let mut restored = State::deserialize(&untimed);
    for _ in 0..3 {
        play(&mut restored, "splash", "splash");
    }
    assert!(restored.side_two.volatile_statuses.contains(&V::THROATCHOP));

    state.side_two.volatile_status_durations.timed = [0x34, 1, 2, 3, 4, 5, 0];
    let text = state.serialize();
    assert!(text.contains(&format!("{LEGACY_DURATIONS};t:52:1:2:3:4:5=")));
    let restored = State::deserialize(&text);
    assert_eq!(
        restored.side_two.volatile_status_durations.timed,
        state.side_two.volatile_status_durations.timed
    );
    assert_eq!(
        restored.side_two.volatile_status_durations.serialize(),
        state.side_two.volatile_status_durations.serialize()
    );
}

#[cfg(feature = "doubles")]
mod doubles {
    use super::*;
    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    use poke_engine::engine::state::SlotTarget;
    use poke_engine::state::ActiveSlot;

    fn double_battle() -> State {
        let mut state = battle();
        for side in [&mut state.side_one, &mut state.side_two] {
            side.slot_b = Some(ActiveSlot {
                active_index: P1,
                ..ActiveSlot::default()
            });
        }
        state
    }

    fn focused(state: &State, side: SideReference, slot: usize) -> Side {
        let mut side = state.get_side_immutable(&side).clone();
        if slot == 1 {
            side.swap_slots();
        }
        side
    }

    fn with_slot(state: &mut State, side: SideReference, slot: usize, edit: impl Fn(&mut Side)) {
        let side = state.get_side(&side);
        if slot == 1 {
            side.swap_slots();
        }
        edit(side);
        if slot == 1 {
            side.swap_slots();
        }
    }

    fn joint(slot: usize, action: &str) -> String {
        if slot == 0 {
            format!("{action};splash")
        } else {
            format!("splash;{action}")
        }
    }

    fn turn(caster: SideReference, slot: usize, action: &str) -> (String, String) {
        let idle = "splash;splash".to_string();
        if caster == A {
            (joint(slot, action), idle)
        } else {
            (idle, joint(slot, action))
        }
    }

    fn trap(state: &mut State, target: usize) {
        teach(&mut state.side_one, 0, M1, Choices::FIRESPIN);
        play_until(
            state,
            &format!("firespin,{target};splash"),
            "splash;splash",
            |after| timer(&focused(after, B, target), V::PARTIALLYTRAPPED) == TRAP_TURNS - 1,
        );
        assert_eq!(
            focused(state, B, target).volatile_status_durations.timed[6],
            1
        );
    }

    fn assert_free(state: &State) {
        for slot in 0..2 {
            let side = focused(state, B, slot);
            assert!(!side.volatile_statuses.contains(&V::PARTIALLYTRAPPED));
            assert_eq!(side.volatile_status_durations.timed, [0; 7]);
        }
    }

    #[test]
    fn timers_expire_in_both_slots_of_both_sides() {
        for caster in [A, B] {
            for caster_slot in 0..2 {
                for target_slot in 0..2 {
                    for (id, status, turns) in EFFECTS {
                        let mut state = double_battle();
                        let (user, foe) = state.get_both_sides(&caster);
                        teach(user, caster_slot, M1, id);
                        user.pokemon.pkmn[caster_slot].speed = 300;
                        teach(foe, target_slot, M2, Choices::TACKLE);
                        with_slot(&mut state, caster.get_other_side(), target_slot, |side| {
                            side.last_used_move = LastUsedMove::Move(M2)
                        });
                        let name = format!("{id:?}").to_lowercase();
                        let (affected, slot, cast) = match id {
                            Choices::MAGNETRISE => (caster, caster_slot, name),
                            Choices::HEALBLOCK => (caster.get_other_side(), target_slot, name),
                            _ => (
                                caster.get_other_side(),
                                target_slot,
                                format!("{name},{target_slot}"),
                            ),
                        };
                        let (one, two) = turn(caster, caster_slot, &cast);
                        play_until(&mut state, &one, &two, |after| {
                            timer(&focused(after, affected, slot), status) == turns - 1
                        });
                        for elapsed in 1..=turns {
                            let side = focused(&state, affected, slot);
                            assert_eq!(timer(&side, status), turns - elapsed, "{id:?} {elapsed}");
                            assert_eq!(side.volatile_statuses.contains(&status), elapsed < turns);
                            state.validate().unwrap();
                            assert_eq!(
                                State::try_deserialize(&state.serialize())
                                    .unwrap()
                                    .serialize(),
                                state.serialize()
                            );
                            play(&mut state, "splash;splash", "splash;splash");
                        }
                        assert_eq!(
                            focused(&state, affected, slot)
                                .volatile_status_durations
                                .timed,
                            [0; 7]
                        );
                    }
                }
            }
        }
    }

    #[cfg(not(feature = "gen4"))]
    #[test]
    fn timers_follow_the_occupant_on_ally_switch() {
        let mut state = double_battle();
        teach(&mut state.side_two, 1, M1, Choices::ALLYSWITCH);
        trap(&mut state, 0);
        with_slot(&mut state, B, 0, |side| {
            side.volatile_statuses.insert(V::THROATCHOP);
            side.volatile_status_durations.timed[1] = 2;
        });
        play(&mut state, "splash;splash", "splash;allyswitch");
        assert_eq!(
            focused(&state, B, 0).volatile_status_durations.timed,
            [0; 7]
        );
        assert_eq!(
            focused(&state, B, 1).volatile_status_durations.timed,
            [0, 1, 0, 0, 0, TRAP_TURNS - 2, 1]
        );
        play(&mut state, "splash;splash", "splash;splash");
        assert!(!focused(&state, B, 1)
            .volatile_statuses
            .contains(&V::THROATCHOP));
        play(&mut state, "switch", "splash;splash");
        assert_free(&state);
    }

    #[test]
    fn a_trap_ends_only_with_its_source() {
        for target in 0..2 {
            let mut state = double_battle();
            trap(&mut state, target);
            play(&mut state, "splash;switch", "splash;splash");
            assert!(focused(&state, B, target)
                .volatile_statuses
                .contains(&V::PARTIALLYTRAPPED));
            play(&mut state, "switch", "splash;splash");
            assert_free(&state);

            let mut state = double_battle();
            trap(&mut state, target);
            let hp = state.side_two.pokemon.pkmn[target].hp;
            state.side_one.pokemon[P0].hp = 1;
            teach(&mut state.side_two, 1 - target, M1, Choices::TACKLE);
            play(&mut state, "splash;splash", &joint(1 - target, "tackle,0"));
            assert_eq!(state.side_one.pokemon[P0].hp, 0);
            assert_free(&state);
            assert_eq!(state.side_two.pokemon.pkmn[target].hp, hp);
        }
    }

    #[test]
    fn a_departed_source_prevents_retrapping_until_the_residual() {
        use poke_engine::instruction::Instruction;

        for source_faints in [false, true] {
            let mut state = double_battle();
            trap(&mut state, 0);
            teach(&mut state.side_one, 1, M1, Choices::WHIRLPOOL);

            let mut inactive_source = state.clone();
            inactive_source.side_one.active_index = P2;
            inactive_source.validate().unwrap();
            assert!(texts(&inactive_source, B).contains(&"switch eevee;splash".to_string()));
            assert!(!texts(&state, B).contains(&"switch eevee;splash".to_string()));

            let (one, two) = if source_faints {
                state.side_one.pokemon[P0].hp = 1;
                state.side_two.pokemon[P1].speed = 300;
                teach(&mut state.side_two, 1, M1, Choices::TACKLE);
                ("splash;whirlpool,0", "splash;tackle,0")
            } else {
                ("switch eevee;whirlpool,0", "splash;splash")
            };
            state.validate().unwrap();
            let hp = state.side_two.pokemon[P0].hp;
            let original = format!("{state:?}");
            let one = select(&state, A, one);
            let two = select(&state, B, two);
            let branches = generate_instructions_from_side_actions(&mut state, &one, &two, false);
            let mut hits = 0;
            for branch in branches {
                let effects = &branch.instruction_list;
                assert!(!effects.iter().any(|i| matches!(
                    i,
                    Instruction::ApplyVolatileStatus(status)
                        if status.volatile_status == V::PARTIALLYTRAPPED
                )));
                assert_eq!(
                    effects
                        .iter()
                        .filter(|i| matches!(i, Instruction::RemoveVolatileStatus(status)
                            if status.side_ref == B && status.volatile_status == V::PARTIALLYTRAPPED))
                        .count(),
                    1
                );
                let target_damage: Vec<_> = effects
                    .iter()
                    .filter_map(|i| match i {
                        Instruction::Damage(damage) if damage.side_ref == B => {
                            Some(damage.damage_amount)
                        }
                        _ => None,
                    })
                    .collect();
                assert!(target_damage.len() <= 1);
                hits += usize::from(!target_damage.is_empty());
                state.apply_instructions(effects);
                assert_free(&state);
                assert_eq!(
                    state.side_two.pokemon[P0].hp,
                    hp - target_damage.iter().sum::<i16>()
                );
                state.reverse_instructions(effects);
                assert_eq!(format!("{state:?}"), original);
            }
            assert!(hits > 0);
        }
    }

    #[cfg(not(feature = "gen4"))]
    #[test]
    fn a_trap_survives_an_ally_switch_of_its_source() {
        let mut state = double_battle();
        teach(&mut state.side_one, 1, M1, Choices::ALLYSWITCH);
        trap(&mut state, 0);
        play(&mut state, "splash;allyswitch", "splash;splash");
        assert!(focused(&state, B, 0)
            .volatile_statuses
            .contains(&V::PARTIALLYTRAPPED));
        play(&mut state, "switch", "splash;splash");
        assert!(focused(&state, B, 0)
            .volatile_statuses
            .contains(&V::PARTIALLYTRAPPED));
        play(&mut state, "splash;switch", "splash;splash");
        assert_free(&state);
    }

    fn settle(state: &mut State) {
        while [A, B].iter().any(|side| {
            texts(state, *side)
                .iter()
                .all(|option| option.starts_with("switch") || option.ends_with("none;none"))
        }) {
            let (one, two) = (texts(state, A).remove(0), texts(state, B).remove(0));
            play(state, &one, &two);
        }
    }

    #[test]
    fn dragging_an_ally_only_ends_the_effects_of_that_ally() {
        for id in [
            Choices::ROAR,
            Choices::WHIRLWIND,
            Choices::DRAGONTAIL,
            Choices::CIRCLETHROW,
        ] {
            for dragger in 0..2 {
                let action = joint(dragger, &format!("{id:?},-{}", 2 - dragger).to_lowercase());
                for source in 1..=2 {
                    let mut state = double_battle();
                    teach(&mut state.side_two, dragger, M1, id);
                    with_slot(&mut state, B, dragger, |side| {
                        side.volatile_statuses.insert(V::PARTIALLYTRAPPED);
                        side.volatile_status_durations.timed = [0, 0, 0, 0, 0, 4, source];
                        side.volatile_statuses.insert(V::OCTOLOCK);
                        side.volatile_statuses.insert(V::SYRUPBOMB);
                        let effects = &mut side.damage_dealt.occupant_effects;
                        effects.octolock_source = source;
                        effects.syrup_bomb_source = source;
                        effects.syrup_bomb_turns = 3;
                    });
                    play_until(&mut state, "splash;splash", &action, |after| {
                        focused(after, B, 1 - dragger).active_index as usize > 1
                    });
                    let side = focused(&state, B, dragger);
                    assert_eq!(
                        side.volatile_status_durations.timed,
                        [0, 0, 0, 0, 0, 3, source]
                    );
                    assert!(side.volatile_statuses.contains(&V::OCTOLOCK));
                    let effects = &side.damage_dealt.occupant_effects;
                    assert_eq!(effects.octolock_source, source);
                    assert_eq!(effects.syrup_bomb_source, source);
                    assert_ne!(effects.syrup_bomb_turns, 0);
                }

                for target in 0..2 {
                    let mut state = double_battle();
                    teach(&mut state.side_two, dragger, M1, id);
                    let source = 8 - dragger as i8;
                    with_slot(&mut state, A, target, |side| {
                        side.volatile_statuses.insert(V::PARTIALLYTRAPPED);
                        side.volatile_status_durations.timed = [0, 0, 0, 0, 0, 4, source];
                        side.volatile_statuses.insert(V::OCTOLOCK);
                        side.volatile_statuses.insert(V::SYRUPBOMB);
                        let effects = &mut side.damage_dealt.occupant_effects;
                        effects.octolock_source = source;
                        effects.syrup_bomb_source = source;
                        effects.syrup_bomb_turns = 3;
                    });
                    play_until(&mut state, "splash;splash", &action, |after| {
                        focused(after, B, 1 - dragger).active_index as usize > 1
                    });
                    let side = focused(&state, A, target);
                    assert_eq!(side.volatile_status_durations.timed, [0; 7]);
                    for status in [V::PARTIALLYTRAPPED, V::OCTOLOCK, V::SYRUPBOMB] {
                        assert!(!side.volatile_statuses.contains(&status));
                    }
                    let effects = &side.damage_dealt.occupant_effects;
                    assert_eq!(effects.octolock_source, 0);
                    assert_eq!(effects.syrup_bomb_source, 0);
                    assert_eq!(effects.syrup_bomb_turns, 0);
                    play(&mut state, "splash;splash", "splash;splash");
                }
            }
        }
    }

    #[cfg(not(feature = "gen4"))]
    #[test]
    fn a_source_that_leaves_while_trapping_frees_its_target() {
        for (ability, item, target_ability, target_item) in [
            (
                Abilities::NONE,
                Items::NONE,
                Abilities::NONE,
                Items::REDCARD,
            ),
            (
                Abilities::NONE,
                Items::NONE,
                Abilities::NONE,
                Items::EJECTBUTTON,
            ),
            (
                Abilities::EMERGENCYEXIT,
                Items::NONE,
                Abilities::ROUGHSKIN,
                Items::NONE,
            ),
            (
                Abilities::NONE,
                Items::EJECTPACK,
                Abilities::TANGLINGHAIR,
                Items::NONE,
            ),
        ] {
            if item == Items::EJECTPACK
                && cfg!(any(feature = "gen5", feature = "gen6", feature = "gen7"))
            {
                continue;
            }
            for slot in 0..2 {
                let mut state = double_battle();
                teach(&mut state.side_one, slot, M1, Choices::WRAP);
                let source = &mut state.side_one.pokemon.pkmn[slot];
                source.ability = ability;
                source.item = item;
                source.hp = 260;
                let target = &mut state.side_two.pokemon.pkmn[1 - slot];
                target.ability = target_ability;
                target.item = target_item;
                let action = joint(slot, &format!("wrap,{}", 1 - slot));
                let mut left = 0;
                for (_, mut after) in outcomes(&mut state, &action, "splash;splash") {
                    settle(&mut after);
                    if after.side_two.pokemon.pkmn[1 - slot].hp == 500 {
                        continue;
                    }
                    left += 1;
                    assert_ne!(
                        (
                            focused(&after, A, slot).active_index as usize,
                            focused(&after, B, 1 - slot).active_index as usize
                        ),
                        (slot, 1 - slot)
                    );
                    assert_free(&after);
                    assert!(texts(&after, B)
                        .iter()
                        .any(|option| option.contains("switch")));
                }
                assert!(left > 0);
            }
        }
    }

    #[test]
    fn a_trap_ends_when_its_source_pivots_or_is_ejected() {
        for case in ["uturn", "ejectbutton"] {
            if case == "ejectbutton" && cfg!(feature = "gen4") {
                continue;
            }
            let mut state = double_battle();
            trap(&mut state, 0);
            let (one, two) = if case == "uturn" {
                teach(&mut state.side_one, 0, M2, Choices::UTURN);
                ("uturn,1;splash", "splash;splash")
            } else {
                state.side_one.pokemon[P0].item = Items::EJECTBUTTON;
                teach(&mut state.side_two, 1, M1, Choices::TACKLE);
                ("splash;splash", "splash;tackle,0")
            };
            play(&mut state, one, two);
            settle(&mut state);
            assert_ne!(state.side_one.active_index, P0);
            assert_free(&state);
        }
    }

    #[cfg(feature = "gen9")]
    #[test]
    fn a_trap_without_damage_keeps_its_source() {
        let mut state = double_battle();
        teach(&mut state.side_one, 0, M1, Choices::WRAP);
        let target = &mut state.side_two.pokemon[P0];
        target.id = PokemonName::EISCUE;
        target.ability = Abilities::ICEFACE;
        play_until(&mut state, "wrap,0;splash", "splash;splash", |after| {
            timer(&after.side_two, V::PARTIALLYTRAPPED) == TRAP_TURNS - 1
        });
        assert_eq!(state.side_two.volatile_status_durations.timed[6], 1);
        play(&mut state, "switch", "splash;splash");
        assert_free(&state);
    }

    #[test]
    fn blocked_actors_still_spend_the_sleep_turn() {
        for (status, blocked, index, value) in [
            (V::THROATCHOP, Choices::HYPERVOICE, Some(1), 2),
            (V::DISABLE, Choices::TACKLE, Some(0), 0x13),
            (V::HEALBLOCK, Choices::RECOVER, Some(2), 2),
            (V::TAUNT, Choices::GROWL, None, 0),
        ] {
            for slot in 0..2 {
                let mut state = double_battle();
                teach(&mut state.side_one, 0, M1, Choices::SPLASH);
                teach(&mut state.side_two, slot, M1, blocked);
                state.side_two.pokemon.pkmn[slot].status = PokemonStatus::SLEEP;
                let text = match blocked {
                    Choices::TACKLE => "tackle,0".to_string(),
                    _ => format!("{blocked:?}").to_lowercase(),
                };
                let chosen = select(&state, B, &joint(slot, &text));
                let idle = select(&state, A, "splash;splash");
                with_slot(&mut state, B, slot, |side| {
                    side.last_used_move = LastUsedMove::Move(M1);
                    side.volatile_statuses.insert(status);
                    if let Some(index) = index {
                        side.volatile_status_durations.timed[index] = value;
                    }
                });
                let before = format!("{state:?}");
                let branches =
                    generate_instructions_from_side_actions(&mut state, &idle, &chosen, false);
                for branch in &branches {
                    state.apply_instructions(&branch.instruction_list);
                    let actor = &state.side_two.pokemon.pkmn[slot];
                    assert_eq!(actor.sleep_turns, 1, "{status:?}");
                    assert_eq!(state.side_one.pokemon[P0].hp, 500);
                    state.reverse_instructions(&branch.instruction_list);
                }
                assert_eq!(format!("{state:?}"), before);
            }
        }
    }

    #[test]
    fn sleep_talk_ignores_disable_but_not_throat_chop_in_doubles() {
        for (status, index, value, hits) in
            [(V::DISABLE, 0, 0x13, true), (V::THROATCHOP, 1, 2, false)]
        {
            for slot in 0..2 {
                let mut state = double_battle();
                state.side_two.pokemon.pkmn[slot].replace_move(M0, Choices::NONE);
                teach(&mut state.side_two, slot, M1, Choices::HYPERVOICE);
                teach(&mut state.side_two, slot, M2, Choices::SLEEPTALK);
                state.side_two.pokemon.pkmn[slot].status = PokemonStatus::SLEEP;
                with_slot(&mut state, B, slot, |side| {
                    side.volatile_statuses.insert(status);
                    side.volatile_status_durations.timed[index] = value;
                });
                for (_, after) in outcomes(&mut state, "splash;splash", &joint(slot, "sleeptalk")) {
                    assert_eq!(after.side_one.pokemon[P0].hp < 500, hits, "{status:?}");
                    let user = &after.side_two.pokemon.pkmn[slot];
                    assert_eq!((user.sleep_turns, user.moves[&M2].pp), (1, 4));
                }
            }
        }
    }

    #[test]
    fn a_trap_follows_its_transformed_source() {
        let mut state = double_battle();
        teach(&mut state.side_one, 0, M2, Choices::TRANSFORM);
        trap(&mut state, 0);
        play(&mut state, "transform,1;splash", "splash;splash");
        assert!(state.side_one.pokemon[P0].transform_original.is_some());
        assert_eq!(
            state.side_two.volatile_status_durations.timed[5..],
            [TRAP_TURNS - 2, 1]
        );
        play(&mut state, "switch", "splash;splash");
        assert!(state.side_one.pokemon[P0].transform_original.is_none());
        assert_free(&state);
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    #[test]
    fn instruct_respects_blocks_and_names_the_trapping_user() {
        for blocked in [false, true] {
            let mut state = double_battle();
            teach(&mut state.side_one, 0, M1, Choices::INSTRUCT);
            teach(&mut state.side_one, 1, M1, Choices::FIRESPIN);
            with_slot(&mut state, A, 1, |side| {
                side.last_used_move = LastUsedMove::Move(M1);
                side.volatile_status_durations.last_move_target = SlotTarget::Foe(0);
                if blocked {
                    side.volatile_statuses.insert(V::DISABLE);
                    side.volatile_status_durations.timed[0] = 0x13;
                }
            });
            let mut trapped = false;
            for (_, after) in outcomes(&mut state, "instruct,-2;splash", "splash;splash") {
                let timed = after.side_two.volatile_status_durations.timed;
                if timed[5] != 0 {
                    trapped = true;
                    assert_eq!(timed[6], 2);
                }
            }
            assert_eq!(trapped, !blocked);
        }
    }

    #[test]
    fn a_saved_action_is_checked_again_after_a_pause() {
        for (effect, blocked, target) in [
            (Choices::THROATCHOP, Choices::HYPERVOICE, 0),
            (Choices::DISABLE, Choices::TACKLE, 1),
        ] {
            let mut state = double_battle();
            teach(&mut state.side_one, 0, M1, effect);
            teach(&mut state.side_one, 1, M1, Choices::UTURN);
            teach(&mut state.side_two, target, M1, blocked);
            with_slot(&mut state, B, target, |side| {
                side.last_used_move = LastUsedMove::Move(M1);
            });
            let one = format!("{effect:?},{target};uturn,{}", 1 - target).to_lowercase();
            let action = if blocked == Choices::TACKLE {
                "tackle,0"
            } else {
                "hypervoice"
            };
            play_until(&mut state, &one, &joint(target, action), |after| {
                focused(after, B, target).volatile_status_durations.timed != [0; 7]
            });
            assert!(state.side_one.slot_b.as_ref().unwrap().force_switch);
            let text = state.serialize();
            state = State::try_deserialize(&text).unwrap();
            state.use_last_used_move = true;
            settle(&mut state);
            assert_eq!(state.side_one.pokemon[P0].hp, 500);
            assert_eq!(state.side_two.pokemon.pkmn[target].moves[&M1].pp, 5);
            let timed = focused(&state, B, target).volatile_status_durations.timed;
            assert_eq!(timed[0] & 15 | timed[1], if timed[1] == 0 { 3 } else { 1 });
        }
    }

    #[test]
    fn an_ingrained_source_that_cannot_be_dragged_keeps_its_effects() {
        for id in [Choices::ROAR, Choices::DRAGONTAIL] {
            let mut state = double_battle();
            teach(&mut state.side_two, 0, M1, id);
            with_slot(&mut state, B, 1, |side| {
                side.volatile_statuses.insert(V::INGRAIN);
            });
            state.side_one.volatile_statuses.insert(V::PARTIALLYTRAPPED);
            state.side_one.volatile_status_durations.timed = [0, 0, 0, 0, 0, 4, 8];
            let action = format!("{id:?},-2;splash").to_lowercase();
            for (_, after) in outcomes(&mut state, "splash;splash", &action) {
                assert_eq!(focused(&after, B, 1).active_index, P1);
                assert_eq!(
                    after.side_one.volatile_status_durations.timed,
                    [0, 0, 0, 0, 0, 3, 8]
                );
            }
        }
    }

    #[test]
    fn heal_block_stops_a_called_healing_wish() {
        let mut state = double_battle();
        state.side_two.pokemon[P0].replace_move(M0, Choices::NONE);
        teach(&mut state.side_two, 0, M1, Choices::HEALINGWISH);
        teach(&mut state.side_two, 0, M2, Choices::SLEEPTALK);
        state.side_two.pokemon[P0].status = PokemonStatus::SLEEP;
        state.side_two.volatile_statuses.insert(V::HEALBLOCK);
        state.side_two.volatile_status_durations.timed[2] = 3;
        for (_, after) in outcomes(&mut state, "splash;splash", "sleeptalk;splash") {
            assert_eq!(after.side_two.pokemon[P0].hp, 500);
            assert_eq!(after.side_two.pokemon[P0].sleep_turns, 1);
        }
    }

    #[test]
    fn an_ally_can_be_trapped() {
        let mut state = double_battle();
        teach(&mut state.side_one, 0, M1, Choices::FIRESPIN);
        play_until(&mut state, "firespin,-2;splash", "splash;splash", |after| {
            timer(&focused(after, A, 1), V::PARTIALLYTRAPPED) == TRAP_TURNS - 1
        });
        assert_eq!(focused(&state, A, 1).volatile_status_durations.timed[6], 1);
        play(&mut state, "switch", "splash;splash");
        assert_eq!(
            focused(&state, A, 1).volatile_status_durations.timed,
            [0; 7]
        );
    }

    #[test]
    fn baton_pass_keeps_the_trap_source() {
        let mut state = double_battle();
        teach(&mut state.side_two, 0, M1, Choices::BATONPASS);
        trap(&mut state, 0);
        play(&mut state, "splash;splash", "batonpass;splash");
        play(&mut state, "none", "switch");
        let side = focused(&state, B, 0);
        assert_ne!(side.active_index, P0);
        assert_eq!(side.volatile_status_durations.timed[5], TRAP_TURNS - 2);
        assert_eq!(side.volatile_status_durations.timed[6], 1);
        play(&mut state, "switch", "splash;splash");
        assert_free(&state);
    }

    #[test]
    fn a_new_trap_keeps_every_duration_when_the_partners_expires() {
        for target in 0..2 {
            let mut state = double_battle();
            teach(&mut state.side_one, 0, M1, Choices::FIRESPIN);
            with_slot(&mut state, B, 1 - target, |side| {
                side.volatile_statuses.insert(V::PARTIALLYTRAPPED);
                side.volatile_status_durations.timed[5] = 1;
                side.volatile_status_durations.timed[6] = 2;
            });
            let mut turns: Vec<i8> = outcomes(
                &mut state,
                &format!("firespin,{target};splash"),
                "splash;splash",
            )
            .iter()
            .map(|(_, after)| {
                assert!(!focused(after, B, 1 - target)
                    .volatile_statuses
                    .contains(&V::PARTIALLYTRAPPED));
                timer(&focused(after, B, target), V::PARTIALLYTRAPPED)
            })
            .filter(|turns| *turns > 0)
            .collect();
            turns.sort();
            turns.dedup();
            assert_eq!(turns.len(), TRAP_DURATIONS, "{turns:?}");
        }
    }

    #[test]
    fn an_aborted_charge_frees_both_slots() {
        for slot in 0..2 {
            let mut state = double_battle();
            teach(&mut state.side_one, slot, M1, Choices::SOLARBEAM);
            teach(&mut state.side_two, 0, M1, Choices::DISABLE);
            play_until(
                &mut state,
                &joint(slot, "solarbeam,0"),
                &format!("disable,{slot};splash"),
                |after| {
                    focused(after, A, slot)
                        .volatile_statuses
                        .contains(&V::DISABLE)
                },
            );
            play(&mut state, &joint(slot, "solarbeam,0"), "splash;splash");
            assert!(!focused(&state, A, slot)
                .volatile_statuses
                .contains(&V::SOLARBEAM));
            assert_eq!(state.side_two.pokemon[P0].hp, 500);
            let options = texts(&state, A);
            assert!(options.contains(&"splash;splash".to_string()));
            assert!(!options.iter().any(|option| option.contains("solarbeam")));

            let mut state = double_battle();
            teach(&mut state.side_one, slot, M1, Choices::SOLARBEAM);
            state.side_one.pokemon.pkmn[slot].status = PokemonStatus::PARALYZE;
            with_slot(&mut state, A, slot, |side| {
                side.volatile_statuses.insert(V::SOLARBEAM);
            });
            for (_, after) in outcomes(&mut state, &joint(slot, "solarbeam,0"), "splash;splash") {
                assert!(!focused(&after, A, slot)
                    .volatile_statuses
                    .contains(&V::SOLARBEAM));
            }
        }
    }

    #[test]
    fn a_finished_rampage_frees_both_slots() {
        for slot in 0..2 {
            let mut state = double_battle();
            for (move_slot, id) in [
                (M1, Choices::OUTRAGE),
                (M2, Choices::TACKLE),
                (M3, Choices::ROOST),
            ] {
                teach(&mut state.side_one, slot, move_slot, id);
            }
            for _ in 0..3 {
                play(&mut state, &joint(slot, "outrage"), "splash;splash");
            }
            let side = focused(&state, A, slot);
            assert!(!side.volatile_statuses.contains(&V::LOCKEDMOVE));
            assert!(side.volatile_statuses.contains(&V::CONFUSION));
            let options = texts(&state, A);
            for action in ["splash", "outrage", "tackle,0", "roost", "switch eevee"] {
                assert!(options.contains(&joint(slot, action)));
            }
        }
    }

    #[test]
    fn fatigue_uses_lum_berry_in_either_slot() {
        use poke_engine::instruction::{
            ApplyVolatileStatusInstruction, BoostInstruction, ChangeItemInstruction,
            ChangeVolatileStatusDurationInstruction, Instruction, RemoveVolatileStatusInstruction,
        };
        use poke_engine::state::PokemonBoostableStat;

        let amnesia = Instruction::Boost(BoostInstruction {
            side_ref: B,
            stat: PokemonBoostableStat::SpecialDefense,
            amount: 2,
        });

        for slot in 0..2 {
            for item in [Items::LUMBERRY, Items::NONE] {
                let mut state = double_battle();
                teach(&mut state.side_one, slot, M1, Choices::PETALDANCE);
                teach(&mut state.side_two, 0, M1, Choices::AMNESIA);
                state.side_one.pokemon.pkmn[slot].item = item;
                state.validate().unwrap();
                let action = joint(slot, "petaldance");
                for _ in 0..2 {
                    play(&mut state, &action, "splash;splash");
                }
                let one = select(&state, A, &action);
                let two = select(&state, B, "amnesia;splash");
                let before = format!("{state:?}");
                let mut expected = vec![
                    Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: A,
                            volatile_status: V::LOCKEDMOVE,
                            amount: -2,
                        },
                    ),
                    Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                        side_ref: A,
                        volatile_status: V::LOCKEDMOVE,
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: A,
                        volatile_status: V::CONFUSION,
                    }),
                ];
                if item == Items::LUMBERRY {
                    expected.extend([
                        Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                            side_ref: A,
                            volatile_status: V::CONFUSION,
                        }),
                        Instruction::ChangeItem(ChangeItemInstruction {
                            side_ref: A,
                            current_item: Items::LUMBERRY,
                            new_item: Items::NONE,
                        }),
                    ]);
                }

                let branches =
                    generate_instructions_from_side_actions(&mut state, &one, &two, false);
                for branch in branches {
                    let effects = &branch.instruction_list;
                    let fatigue_start = effects.iter().position(|i| *i == expected[0]).unwrap();
                    let foe_boost = effects.iter().position(|i| *i == amnesia).unwrap();
                    assert_eq!(
                        &effects[fatigue_start..fatigue_start + expected.len()],
                        expected.as_slice()
                    );
                    assert_eq!(fatigue_start < foe_boost, !cfg!(feature = "gen4"));
                    state.apply_instructions(effects);
                    let user = focused(&state, A, slot);
                    assert_eq!(
                        user.volatile_statuses.contains(&V::CONFUSION),
                        item == Items::NONE
                    );
                    assert_eq!(user.get_active_immutable().item, Items::NONE);
                    state.reverse_instructions(effects);
                    assert_eq!(format!("{state:?}"), before);
                }
            }
        }
    }

    #[test]
    fn a_protected_rampage_locks_only_from_gen4_protect() {
        let mut state = double_battle();
        teach(&mut state.side_one, 0, M1, Choices::OUTRAGE);
        teach(&mut state.side_two, 0, M1, Choices::PROTECT);
        teach(&mut state.side_two, 1, M1, Choices::PROTECT);
        play(&mut state, "outrage;splash", "protect;protect");
        assert!(!state.side_one.volatile_statuses.contains(&V::LOCKEDMOVE));
        assert!(texts(&state, A).contains(&"splash;splash".to_string()));

        play(&mut state, "outrage;splash", "splash;splash");
        play(&mut state, "outrage;splash", "protect;protect");
        assert_eq!(
            state.side_one.volatile_statuses.contains(&V::LOCKEDMOVE),
            cfg!(feature = "gen4")
        );
        assert!(!state.side_one.volatile_statuses.contains(&V::CONFUSION));
    }

    #[test]
    fn sleep_talk_and_yawn_end_a_rampage_in_both_slots() {
        for slot in 0..2 {
            for move_id in [
                Choices::OUTRAGE,
                #[cfg(not(any(
                    feature = "gen4",
                    feature = "gen5",
                    feature = "gen6",
                    feature = "gen7",
                    feature = "gen8"
                )))]
                Choices::RAGINGFURY,
            ] {
                let mut state = double_battle();
                teach(&mut state.side_one, slot, M0, Choices::SLEEPTALK);
                teach(&mut state.side_one, slot, M1, move_id);
                let sleeper = &mut state.side_one.pokemon.pkmn[slot];
                sleeper.replace_move(M2, Choices::NONE);
                sleeper.replace_move(M3, Choices::NONE);
                sleeper.status = PokemonStatus::SLEEP;
                sleeper.rest_turns = 2;
                play(&mut state, &joint(slot, "sleeptalk"), "splash;splash");
                let side = focused(&state, A, slot);
                assert!(!side.volatile_statuses.contains(&V::LOCKEDMOVE));
                assert!(!side.volatile_statuses.contains(&V::CONFUSION));
                let called = format!("{move_id:?}").to_lowercase();
                assert!(texts(&state, A).contains(&joint(slot, &called)));
            }

            let mut state = double_battle();
            teach(&mut state.side_one, slot, M1, Choices::OUTRAGE);
            teach(&mut state.side_two, 0, M1, Choices::YAWN);
            play(
                &mut state,
                &joint(slot, "outrage"),
                &format!("yawn,{slot};splash"),
            );
            play(&mut state, &joint(slot, "outrage"), "splash;splash");
            let side = focused(&state, A, slot);
            assert_eq!(side.get_active_immutable().status, PokemonStatus::SLEEP);
            assert!(!side.volatile_statuses.contains(&V::LOCKEDMOVE));
            assert!(texts(&state, A).contains(&joint(slot, "switch eevee")));
            play(&mut state, &joint(slot, "splash"), "splash;splash");
            assert!(!focused(&state, A, slot)
                .volatile_statuses
                .contains(&V::CONFUSION));
        }
    }

    #[cfg(not(feature = "gen4"))]
    #[test]
    fn a_rampage_without_a_target_ends() {
        for slot in 0..2 {
            let mut state = double_battle();
            teach(&mut state.side_one, slot, M1, Choices::OUTRAGE);
            for foe in 0..2 {
                teach(&mut state.side_two, foe, M1, Choices::MEMENTO);
                state.side_two.pokemon.pkmn[foe].speed = 300;
            }
            play(&mut state, &joint(slot, "outrage"), "splash;splash");
            let memento = format!("memento,{slot};memento,{slot}");
            play(&mut state, &joint(slot, "outrage"), &memento);
            assert!(state.side_two.pokemon[P0].hp == 0 && state.side_two.pokemon[P1].hp == 0);
            let side = focused(&state, A, slot);
            assert!(!side.volatile_statuses.contains(&V::LOCKEDMOVE));
            assert!(!side.volatile_statuses.contains(&V::CONFUSION));
        }
    }

    #[cfg(not(any(
        feature = "gen4",
        feature = "gen5",
        feature = "gen6",
        feature = "gen7",
        feature = "gen8"
    )))]
    #[test]
    fn a_rampage_aimed_at_a_commanding_ally_ends() {
        let mut state = double_battle();
        teach(&mut state.side_one, 0, M1, Choices::OUTRAGE);
        play(&mut state, "outrage;splash", "splash;splash");
        state.side_two.volatile_statuses.insert(V::COMMANDED);
        let partner = state.side_two.slot_b.as_mut().unwrap();
        partner.volatile_statuses.insert(V::COMMANDING);
        let ended: f32 = outcomes(&mut state, "outrage;splash", "splash")
            .iter()
            .filter(|(_, after)| !after.side_one.volatile_statuses.contains(&V::LOCKEDMOVE))
            .map(|(percentage, _)| percentage)
            .sum();
        assert_eq!(
            ended,
            if cfg!(feature = "champions") {
                0.0
            } else {
                50.0
            }
        );
    }

    #[test]
    fn a_nullified_rampage_ends_its_lock() {
        for slot in 0..2 {
            let mut state = double_battle();
            teach(&mut state.side_one, slot, M1, Choices::OUTRAGE);
            play(&mut state, &joint(slot, "outrage"), "splash;splash");
            for target in 0..2 {
                state.side_two.pokemon.pkmn[target].ability = Abilities::WONDERGUARD;
            }
            for (_, after) in outcomes(&mut state, &joint(slot, "outrage"), "splash;splash") {
                let side = focused(&after, A, slot);
                assert!(!side.volatile_statuses.contains(&V::LOCKEDMOVE));
                assert!(!side.volatile_statuses.contains(&V::CONFUSION));
            }
        }
    }

    #[test]
    fn a_rampage_into_immune_foes_ends_its_lock() {
        for slot in 0..2 {
            for previous_turns in 0..2 {
                let mut state = double_battle();
                teach(&mut state.side_one, slot, M1, Choices::THRASH);
                for _ in 0..previous_turns {
                    play(&mut state, &joint(slot, "thrash"), "splash;splash");
                }
                for target in 0..2 {
                    state.side_two.pokemon.pkmn[target].types.0 = PokemonType::GHOST;
                }
                play(&mut state, &joint(slot, "thrash"), "splash;splash");
                let side = focused(&state, A, slot);
                assert!(!side.volatile_statuses.contains(&V::LOCKEDMOVE));
                assert!(!side.volatile_statuses.contains(&V::CONFUSION));
                assert!(texts(&state, A).contains(&joint(slot, "splash")));
            }
        }
    }

    #[test]
    fn a_paralyzed_slot_loses_its_rampage_without_fatigue() {
        for slot in 0..2 {
            let mut state = double_battle();
            teach(&mut state.side_one, slot, M1, Choices::OUTRAGE);
            play(&mut state, &joint(slot, "outrage"), "splash;splash");
            state.side_one.pokemon.pkmn[slot].status = PokemonStatus::PARALYZE;
            let foe_hp =
                |state: &State| state.side_two.pokemon[P0].hp + state.side_two.pokemon[P1].hp;
            let before = foe_hp(&state);
            let mut stopped = 0;
            for (_, after) in outcomes(&mut state, &joint(slot, "outrage"), "splash;splash") {
                let side = focused(&after, A, slot);
                let hit = foe_hp(&after) < before;
                assert_eq!(side.volatile_statuses.contains(&V::LOCKEDMOVE), hit);
                assert!(!side.volatile_statuses.contains(&V::CONFUSION));
                stopped += usize::from(!hit);
            }
            assert!(stopped > 0);
        }
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    #[test]
    fn a_dancer_copy_of_a_rampage_does_not_lock_the_dancer() {
        let mut state = double_battle();
        teach(&mut state.side_one, 0, M1, Choices::PETALDANCE);
        teach(&mut state.side_two, 0, M1, Choices::TACKLE);
        state.side_two.pokemon.pkmn[0].ability = Abilities::DANCER;
        for (_, after) in outcomes(&mut state, "petaldance;splash", "splash;splash") {
            assert!(after.side_one.volatile_statuses.contains(&V::LOCKEDMOVE));
            assert!(after.side_one.pokemon.pkmn[0].hp + after.side_one.pokemon.pkmn[1].hp < 1000);
            assert!(!after.side_two.volatile_statuses.contains(&V::LOCKEDMOVE));
            let options = texts(&after, B);
            assert!(options.contains(&"switch eevee;splash".to_string()));
            assert!(options.iter().any(|text| text.starts_with("tackle")));
        }
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    #[test]
    fn a_dancer_keeps_its_action_and_moves_after_copying_a_rampage() {
        for speed in [100, 300] {
            let mut state = double_battle();
            teach(&mut state.side_one, 0, M1, Choices::PETALDANCE);
            for (slot, id) in [
                (M1, Choices::NASTYPLOT),
                (M2, Choices::TACKLE),
                (M3, Choices::ROOST),
            ] {
                teach(&mut state.side_two, 0, slot, id);
            }
            state.side_two.pokemon.pkmn[0].ability = Abilities::DANCER;
            state.side_two.pokemon.pkmn[0].speed = speed;
            for (_, after) in outcomes(&mut state, "petaldance;splash", "nastyplot;splash") {
                assert!(after.side_one.volatile_statuses.contains(&V::LOCKEDMOVE));
                assert!(texts(&after, A)
                    .iter()
                    .all(|option| option.starts_with("petaldance")));
                assert!(
                    after.side_one.pokemon.pkmn[0].hp + after.side_one.pokemon.pkmn[1].hp < 1000
                );
                let dancer = &after.side_two.pokemon[P0];
                assert_eq!(after.side_two.special_attack_boost, 2);
                assert_eq!(dancer.moves[&M1].pp, 4);
                assert!([M0, M1, M2, M3]
                    .iter()
                    .all(|slot| !dancer.moves[slot].disabled));
                assert!(!after.side_two.volatile_statuses.contains(&V::LOCKEDMOVE));
                let options = texts(&after, B);
                for action in ["splash", "nastyplot", "tackle", "roost", "switch eevee"] {
                    assert!(options.iter().any(|option| option.starts_with(action)));
                }
            }
        }
    }

    #[test]
    fn a_forme_that_absorbs_the_hit_keeps_the_rampage_in_doubles() {
        for (move_id, forme, ability) in [
            (
                Choices::PETALDANCE,
                PokemonName::MIMIKYU,
                Abilities::DISGUISE,
            ),
            (Choices::OUTRAGE, PokemonName::EISCUE, Abilities::ICEFACE),
        ] {
            let mut state = double_battle();
            teach(&mut state.side_one, 0, M1, move_id);
            let action = format!("{move_id:?};splash").to_lowercase();
            for turn in 0..3 {
                for target in 0..2 {
                    state.side_two.pokemon.pkmn[target].ability = ability;
                    state.side_two.pokemon.pkmn[target].id = forme;
                }
                for (_, after) in outcomes(&mut state, &action, "splash;splash") {
                    let statuses = &after.side_one.volatile_statuses;
                    assert_eq!(statuses.contains(&V::LOCKEDMOVE), turn < 2, "{turn}");
                    assert_eq!(statuses.contains(&V::CONFUSION), turn == 2, "{turn}");
                }
                play(&mut state, &action, "splash;splash");
            }
        }
    }

    #[test]
    fn fatigue_still_confuses_a_paralyzed_slot_after_its_confusion_ends() {
        for slot in 0..2 {
            let mut state = double_battle();
            teach(&mut state.side_one, slot, M1, Choices::OUTRAGE);
            for _ in 0..2 {
                play(&mut state, &joint(slot, "outrage"), "splash;splash");
            }
            state.side_one.pokemon.pkmn[slot].status = PokemonStatus::PARALYZE;
            with_slot(&mut state, A, slot, |side| {
                side.volatile_statuses.insert(V::CONFUSION);
                side.volatile_status_durations.confusion = 1;
            });
            for (_, after) in outcomes(&mut state, &joint(slot, "outrage"), "splash;splash") {
                let side = focused(&after, A, slot);
                assert!(!side.volatile_statuses.contains(&V::LOCKEDMOVE));
                assert!(side.volatile_statuses.contains(&V::CONFUSION));
            }
        }
    }

    #[cfg(not(feature = "gen4"))]
    #[test]
    fn a_traded_choice_item_keeps_no_old_lock_in_doubles() {
        let mut state = double_battle();
        teach(&mut state.side_one, 0, M1, Choices::OUTRAGE);
        teach(&mut state.side_two, 0, M1, Choices::TRICK);
        state.side_one.pokemon.pkmn[0].item = Items::CHOICEBAND;
        play(&mut state, "outrage;splash", "splash;splash");
        state.side_two.pokemon.pkmn[0].item = Items::CHOICESCARF;
        state.side_two.pokemon.pkmn[0].speed = 400;
        state.side_one.pokemon.pkmn[0].status = PokemonStatus::PARALYZE;
        let mut stopped = 0;
        for (_, after) in outcomes(&mut state, "outrage;splash", "trick,0;splash") {
            let user = &after.side_one.pokemon[P0];
            assert_eq!(user.item, Items::CHOICESCARF);
            if !after.side_one.volatile_statuses.contains(&V::LOCKEDMOVE) {
                assert!([M0, M1, M2, M3]
                    .iter()
                    .all(|slot| !user.moves[slot].disabled));
                stopped += 1;
            }
        }
        assert!(stopped > 0);
    }

    #[test]
    fn a_locked_slot_keeps_its_move_after_a_slow_pivot() {
        for slot in 0..2 {
            let mut state = double_battle();
            teach(&mut state.side_one, slot, M1, Choices::OUTRAGE);
            play(&mut state, &joint(slot, "outrage"), "splash;splash");
            with_slot(&mut state, A, slot, |side| side.slow_uturn_move = true);
            state.side_two.pokemon[P0].hp = 0;
            let options = texts(&state, A);
            assert!(options
                .iter()
                .all(|option| option.split(';').nth(slot) == Some("outrage")),);
        }
    }

    #[test]
    fn a_disabled_rampage_ends_its_lock_in_both_slots() {
        for slot in 0..2 {
            let mut state = double_battle();
            teach(&mut state.side_one, slot, M1, Choices::OUTRAGE);
            teach(&mut state.side_two, 0, M1, Choices::DISABLE);
            play_until(
                &mut state,
                &joint(slot, "outrage"),
                &format!("disable,{slot};splash"),
                |after| {
                    focused(after, A, slot)
                        .volatile_statuses
                        .contains(&V::DISABLE)
                },
            );
            assert!(texts(&state, A)
                .iter()
                .all(|option| option.split(';').nth(slot).unwrap() == "outrage"));
            play(&mut state, &joint(slot, "outrage"), "splash;splash");
            assert!(!focused(&state, A, slot)
                .volatile_statuses
                .contains(&V::LOCKEDMOVE));
            let options = texts(&state, A);
            assert!(options.contains(&"splash;splash".to_string()));
            assert!(!options.iter().any(|option| option.contains("outrage")));
        }
    }

    #[test]
    fn locked_and_blocked_moves_leave_struggle_or_a_switch() {
        for encored in [false, true] {
            for (id, status, timed) in [
                (Choices::TACKLE, V::DISABLE, 0),
                (Choices::HYPERVOICE, V::THROATCHOP, 1),
                (Choices::RECOVER, V::HEALBLOCK, 2),
            ] {
                let mut state = double_battle();
                teach(&mut state.side_one, 0, M1, id);
                state.side_one.last_used_move = LastUsedMove::Move(M1);
                state.side_one.volatile_statuses.insert(status);
                state.side_one.volatile_status_durations.timed[timed] =
                    if timed == 0 { 0x12 } else { 2 };
                if encored {
                    state.side_one.volatile_statuses.insert(V::ENCORE);
                } else {
                    state.side_one.pokemon[P0].item = Items::CHOICEBAND;
                    state.side_one.pokemon[P0].moves[&M0].disabled = true;
                }
                assert!(texts(&state, A)
                    .iter()
                    .all(|option| option.starts_with("switch")));
                for index in [P2, P3, P4, P5] {
                    state.side_one.pokemon[index].hp = 0;
                }
                assert_eq!(texts(&state, A), ["struggle;splash"]);
                play(&mut state, "struggle;splash", "splash;splash");
                assert!(state.side_one.pokemon[P0].hp < 500);
            }
        }
    }

    #[cfg(not(feature = "gen4"))]
    #[test]
    fn mental_herb_clears_the_timers() {
        for (id, last_used) in [
            (Choices::DISABLE, LastUsedMove::Move(M2)),
            (Choices::HEALBLOCK, LastUsedMove::None),
        ] {
            for slot in 0..2 {
                let mut state = double_battle();
                teach(&mut state.side_one, 0, M1, id);
                teach(&mut state.side_two, slot, M2, Choices::TACKLE);
                state.side_two.pokemon.pkmn[slot].item = Items::MENTALHERB;
                with_slot(&mut state, B, slot, |side| side.last_used_move = last_used);
                let cast = if id == Choices::DISABLE {
                    format!("disable,{slot};splash")
                } else {
                    "healblock;splash".to_string()
                };
                play_until(&mut state, &cast, "splash;splash", |after| {
                    after.side_two.pokemon.pkmn[slot].item == Items::NONE
                });
                let side = focused(&state, B, slot);
                assert!(!side.volatile_statuses.contains(&V::DISABLE));
                assert!(!side.volatile_statuses.contains(&V::HEALBLOCK));
                assert_eq!(side.volatile_status_durations.timed, [0; 7]);
            }
        }
    }

    #[test]
    fn validation_and_the_parser_share_the_timer_ranges() {
        let valid = [
            [0, 0, 0, 0, 0, 0, 1],
            [0x01, 8, 8, 8, 8, 8, 12],
            [0x38, 1, 1, 1, 1, 1, 0],
        ];
        let invalid = [
            [0x09, 0, 0, 0, 0, 0, 0],
            [0x10, 0, 0, 0, 0, 0, 0],
            [0x41, 0, 0, 0, 0, 0, 0],
            [-1, 0, 0, 0, 0, 0, 0],
            [0, 9, 0, 0, 0, 0, 0],
            [0, 0, -1, 0, 0, 0, 0],
            [0, 0, 0, 100, 0, 0, 0],
            [0, 0, 0, 0, i8::MIN, 0, 0],
            [0, 0, 0, 0, 0, i8::MIN, 0],
            [0, 0, 0, 0, 0, 100, 0],
            [0, 0, 0, 0, 0, 0, 13],
            [0, 0, 0, 0, 0, 0, -1],
        ];
        for (timed, accepted) in valid
            .iter()
            .map(|timed| (timed, true))
            .chain(invalid.iter().map(|timed| (timed, false)))
        {
            for side in [A, B] {
                for slot in 0..2 {
                    let mut state = double_battle();
                    with_slot(&mut state, side, slot, |side| {
                        side.volatile_status_durations.timed = *timed
                    });
                    let text = state.serialize();
                    assert_eq!(state.validate().is_ok(), accepted, "{timed:?}");
                    match State::try_deserialize(&text) {
                        Ok(restored) => {
                            assert!(accepted, "{:?}", timed);
                            assert_eq!(restored.serialize(), text);
                        }
                        Err(_) => assert!(!accepted, "{:?}", timed),
                    }
                }
            }
        }
    }

    #[test]
    fn malformed_timer_text_is_an_error() {
        for state in [battle(), double_battle()] {
            let text = state.serialize();
            State::try_deserialize(&text).unwrap();
            for suffix in [
                ";t",
                ";t:",
                ";t:1",
                ";t:0:0:0:0:0",
                ";t:0:0:0:0:0:0:0:0",
                ";t:0:0:0:0:0:0:",
                ";t:0:0:x:0:0:0",
                ";t:0:0:0:0:0:300",
                ";t:0:1:0:0:0:0;t:0:1:0:0:0:0",
                ";t:0:1:0:0:0:0;1",
            ] {
                let malformed = text.replace(
                    &format!("={LEGACY_DURATIONS}="),
                    &format!("={LEGACY_DURATIONS}{suffix}="),
                );
                assert_ne!(malformed, text);
                assert!(State::try_deserialize(&malformed).is_err(), "{}", suffix);
            }
        }
    }
}
