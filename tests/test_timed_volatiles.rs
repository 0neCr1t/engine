#![cfg(not(any(feature = "gen1", feature = "gen2", feature = "gen3")))]

use poke_engine::choices::Choices;
use poke_engine::decision::{
    generate_instructions_from_side_actions, root_get_all_side_options, side_action_to_string,
    SideAction,
};
use poke_engine::engine::items::Items;
use poke_engine::engine::state::PokemonVolatileStatus as V;
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    pokemon_index_iter, LastUsedMove, PokemonIndex::*, PokemonMoveIndex, PokemonMoveIndex::*, Side,
    SideReference, State,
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
    use poke_engine::state::{ActiveSlot, PokemonStatus};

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
