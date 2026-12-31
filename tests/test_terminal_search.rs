use poke_engine::choices::Choices;
use poke_engine::decision::{root_get_all_side_options, side_action_to_string, SideAction};
use poke_engine::engine::evaluate::evaluate;
use poke_engine::search::{expectiminimax_search, pick_safest};
use poke_engine::state::{PokemonIndex, PokemonMoveIndex, PokemonStatus, Side, State};
use std::sync::{Arc, Mutex};

fn set_last_pokemon(side: &mut Side, hp: i16, speed: i16, moves: [Choices; 2]) {
    for pokemon in side.pokemon.pkmn.iter_mut().skip(1) {
        pokemon.hp = 0;
    }
    let active = side.get_active();
    active.hp = hp;
    active.speed = speed;
    active.terastallized = true;
    active.replace_move(PokemonMoveIndex::M0, moves[0]);
    active.replace_move(PokemonMoveIndex::M1, moves[1]);
    active.moves[&PokemonMoveIndex::M2].disabled = true;
    active.moves[&PokemonMoveIndex::M3].disabled = true;
}

fn side_one_can_win(setup: Choices, foe_move: Choices) -> State {
    let mut state = State::default();
    set_last_pokemon(&mut state.side_one, 100, 200, [setup, Choices::TACKLE]);
    set_last_pokemon(&mut state.side_two, 1, 50, [foe_move, foe_move]);
    state
}

fn side_two_can_win() -> State {
    let mut state = side_one_can_win(Choices::SWORDSDANCE, Choices::SPLASH);
    std::mem::swap(&mut state.side_one, &mut state.side_two);
    state
}

fn scores(state: &mut State, depth: i8, one: &[SideAction], two: &[SideAction]) -> Vec<f32> {
    let before = state.serialize();
    let scores = expectiminimax_search(
        state,
        depth,
        one.to_vec(),
        two.to_vec(),
        false,
        &Arc::new(Mutex::new(true)),
    );
    assert_eq!(before, state.serialize());
    scores
}

fn search(state: &mut State, depth: i8) -> (Vec<f32>, String) {
    let (one, two) = root_get_all_side_options(state);
    let scores = scores(state, depth, &one, &two);
    assert_eq!(4, scores.len());
    let safest = pick_safest(&scores, one.len(), two.len()).0;
    let choice = side_action_to_string(&one[safest], &state.side_one);
    (scores, choice)
}

fn best_ongoing_score() -> f32 {
    let mut state = State::default();
    let side = &mut state.side_one;
    side.attack_boost = 6;
    side.defense_boost = 6;
    side.special_attack_boost = 6;
    side.special_defense_boost = 6;
    side.speed_boost = 6;
    side.side_conditions.reflect = 8;
    side.side_conditions.light_screen = 8;
    side.side_conditions.aurora_veil = 8;
    side.side_conditions.safeguard = 5;
    side.side_conditions.tailwind = 5;
    let foe = &mut state.side_two;
    foe.attack_boost = -6;
    foe.defense_boost = -6;
    foe.special_attack_boost = -6;
    foe.special_defense_boost = -6;
    foe.speed_boost = -6;
    for pokemon in foe.pokemon.pkmn.iter_mut().skip(1) {
        pokemon.hp = 0;
    }
    foe.get_active().hp = 1;
    assert_eq!(0.0, state.battle_is_over());
    evaluate(&state)
}

#[test]
fn winning_knockout_is_chosen_over_a_boost_at_every_depth() {
    for (setup, foe_move) in [
        (Choices::SWORDSDANCE, Choices::SPLASH),
        #[cfg(not(feature = "gen1"))]
        (Choices::SHELLSMASH, Choices::TACKLE),
    ] {
        for depth in 1..=4 {
            let (scores, choice) = search(&mut side_one_can_win(setup, foe_move), depth);

            assert_eq!("tackle", choice, "{setup:?} at depth {depth}: {scores:?}");
        }
    }
}

#[test]
fn finished_battles_outweigh_every_ongoing_one_at_the_horizon() {
    let best = best_ongoing_score();

    let (win, _) = search(
        &mut side_one_can_win(Choices::SWORDSDANCE, Choices::SPLASH),
        1,
    );
    let (loss, _) = search(&mut side_two_can_win(), 1);

    assert!(win[2..].iter().all(|score| *score > best), "{:?}", win);
    for row in loss.chunks(2) {
        assert!(row[1] < -best, "{:?}", loss);
        assert!(row[0].abs() < best, "{:?}", loss);
    }
}

#[test]
fn faster_wins_and_slower_losses_score_higher() {
    for depth in [2, 3] {
        let (wins, _) = search(
            &mut side_one_can_win(Choices::SWORDSDANCE, Choices::SPLASH),
            depth,
        );
        let (losses, _) = search(&mut side_two_can_win(), depth);

        assert!(wins[2] > wins[0] && wins[3] > wins[1], "{:?}", wins);
        assert!(wins[0] > best_ongoing_score(), "{:?}", wins);
        assert!(
            losses[1] < losses[0] && losses[3] < losses[2],
            "{:?}",
            losses
        );
        assert!(losses[0] < -best_ongoing_score(), "{:?}", losses);
    }
}

fn side_one_wins_with_or_without_a_replacement() -> State {
    let mut state = State::default();
    set_last_pokemon(
        &mut state.side_one,
        100,
        200,
        [Choices::MEMENTO, Choices::SPLASH],
    );
    let reserve = &mut state.side_one.pokemon[PokemonIndex::P1];
    reserve.hp = 100;
    reserve.speed = 200;
    reserve.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    let foe_hp = if cfg!(feature = "gen1") { 18 } else { 36 };
    set_last_pokemon(
        &mut state.side_two,
        foe_hp,
        50,
        [Choices::SPLASH, Choices::SPLASH],
    );
    state.side_two.get_active().status = PokemonStatus::POISON;
    state
}

#[test]
fn replacing_a_fainted_pokemon_does_not_delay_a_win() {
    for depth in [3, 4] {
        let mut state = side_one_wins_with_or_without_a_replacement();
        let (one, two) = root_get_all_side_options(&state);

        let wins = scores(&mut state, depth, &one[..2], &two[..1]);

        assert!(wins[1] > best_ongoing_score(), "{:?}", wins);
        assert!(wins[0] > wins[1] + 90.0, "{:?}", wins);
    }
}

#[test]
fn replacing_a_fainted_pokemon_does_not_delay_a_loss() {
    for depth in [3, 4] {
        let mut state = side_one_wins_with_or_without_a_replacement();
        std::mem::swap(&mut state.side_one, &mut state.side_two);
        let (one, two) = root_get_all_side_options(&state);

        let losses = scores(&mut state, depth, &one[..1], &two[..2]);

        assert!(losses[1] < -best_ongoing_score(), "{:?}", losses);
        assert!(losses[0] < losses[1] - 90.0, "{:?}", losses);
    }
}
