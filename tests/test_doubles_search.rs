#![cfg(feature = "doubles")]

use poke_engine::choices::Choices;
use poke_engine::decision::{
    generate_instructions_from_side_actions, get_all_side_options, root_get_all_side_options,
    side_action_from_string, SideAction,
};
use poke_engine::engine::evaluate::evaluate;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, SlotChoice, SlotTarget};
use poke_engine::mcts::{perform_mcts, MctsResult};
use poke_engine::mcts_threaded::perform_mcts_shared_tree;
use poke_engine::pokemon::PokemonName;
use poke_engine::search::{expectiminimax_search, iterative_deepen_expectiminimax, pick_safest};
use poke_engine::state::{ActiveSlot, PokemonIndex, PokemonMoveIndex, Side, State};
use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ITERATIONS: u32 = 128;

fn set_team(side: &mut Side, names: [PokemonName; 3], speeds: [i16; 3]) {
    for (index, (id, speed)) in [PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2]
        .iter()
        .zip(names.iter().zip(speeds.iter()))
    {
        let pokemon = &mut side.pokemon[*index];
        pokemon.id = *id;
        pokemon.speed = *speed;
        pokemon.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
        pokemon.replace_move(PokemonMoveIndex::M1, Choices::SWORDSDANCE);
    }
    for index in [PokemonIndex::P3, PokemonIndex::P4, PokemonIndex::P5] {
        side.pokemon[index].hp = 0;
    }
}

fn legacy_state() -> State {
    let mut state = State::default();
    set_team(
        &mut state.side_one,
        [
            PokemonName::PIKACHU,
            PokemonName::CHARIZARD,
            PokemonName::BLASTOISE,
        ],
        [110, 100, 80],
    );
    set_team(
        &mut state.side_two,
        [
            PokemonName::VENUSAUR,
            PokemonName::SNORLAX,
            PokemonName::GENGAR,
        ],
        [90, 30, 120],
    );
    state
}

fn doubles_state() -> State {
    let mut state = legacy_state();
    for side in [&mut state.side_one, &mut state.side_two] {
        side.slot_b = Some(ActiveSlot {
            active_index: PokemonIndex::P1,
            ..ActiveSlot::default()
        });
    }
    state
}

fn full_team_state() -> State {
    let mut state = doubles_state();
    for (side, names) in [
        (
            &mut state.side_one,
            [
                PokemonName::RAICHU,
                PokemonName::ALAKAZAM,
                PokemonName::MACHAMP,
            ],
        ),
        (
            &mut state.side_two,
            [PokemonName::ONIX, PokemonName::LAPRAS, PokemonName::JOLTEON],
        ),
    ] {
        for (index, id) in [PokemonIndex::P3, PokemonIndex::P4, PokemonIndex::P5]
            .iter()
            .zip(names.iter())
        {
            side.pokemon[*index].id = *id;
            side.pokemon[*index].hp = 100;
        }
    }
    state
}

fn slot_b(side: &mut Side) -> &mut ActiveSlot {
    side.slot_b.as_mut().unwrap()
}

fn root_options(state: &State) -> (Vec<SideAction>, Vec<SideAction>) {
    let (s1, s2) = root_get_all_side_options(state);
    assert!(
        !s1.is_empty() && !s2.is_empty(),
        "doubles options are not implemented"
    );
    (s1, s2)
}

fn assert_legal_mcts_result(state: &State, result: &MctsResult) {
    let (s1_legal, s2_legal) = get_all_side_options(state);
    assert_eq!(result.iteration_count, ITERATIONS);
    assert_eq!(result.s1.iter().map(|r| r.visits).sum::<u32>(), ITERATIONS);
    assert_eq!(result.s2.iter().map(|r| r.visits).sum::<u32>(), ITERATIONS);
    assert!(result.s1.iter().all(|r| s1_legal.contains(&r.move_choice)));
    assert!(result.s2.iter().all(|r| s2_legal.contains(&r.move_choice)));
    let best = result.s1.iter().max_by_key(|r| r.visits).unwrap();
    assert!(best.visits > 0);
}

fn assert_safest_is_legal(state: &State, result: &Vec<f32>, s1: &[SideAction], s2_len: usize) {
    assert_eq!(s1.len() * s2_len, result.len());
    let (index, _) = pick_safest(result, s1.len(), s2_len);
    assert!(get_all_side_options(state).0.contains(&s1[index]));
}

#[test]
fn test_mcts_returns_legal_doubles_actions() {
    let mut state = doubles_state();
    let before = state.serialize();
    let (s1, s2) = root_options(&state);
    let result = perform_mcts(&mut state, s1, s2, Duration::from_millis(0), ITERATIONS);
    assert_eq!(before, state.serialize());
    assert_legal_mcts_result(&state, &result);
}

#[test]
fn test_threaded_mcts_returns_legal_doubles_actions() {
    let mut state = doubles_state();
    let before = state.serialize();
    let (s1, s2) = root_options(&state);
    let result =
        perform_mcts_shared_tree(&mut state, s1, s2, Duration::from_millis(0), ITERATIONS, 2);
    assert_eq!(before, state.serialize());
    assert_legal_mcts_result(&state, &result);
}

#[test]
fn test_expectiminimax_returns_legal_doubles_action() {
    let mut state = doubles_state();
    let before = state.serialize();
    let (s1, s2) = root_options(&state);
    let result = expectiminimax_search(
        &mut state,
        1,
        s1.clone(),
        s2.clone(),
        false,
        &Arc::new(Mutex::new(true)),
    );
    assert_eq!(before, state.serialize());
    assert_safest_is_legal(&state, &result, &s1, s2.len());
}

#[test]
fn test_iterative_deepening_returns_legal_doubles_action() {
    let mut state = doubles_state();
    let before = state.serialize();
    let (s1, s2) = root_options(&state);
    let (s1, s2, result, depth) =
        iterative_deepen_expectiminimax(&mut state, s1, s2, Duration::from_millis(50));
    assert_eq!(before, state.serialize());
    assert!(depth >= 0);
    if depth == 0 {
        assert_eq!(result, vec![evaluate(&state); s1.len() * s2.len()]);
    }
    assert_safest_is_legal(&state, &result, &s1, s2.len());
}

#[test]
fn test_any_search_cutoff_restores_the_doubles_state() {
    let mut state = full_team_state();
    let before = format!("{:?}", state);
    let (mut s1, mut s2) = root_options(&state);
    s1.truncate(2);
    s2.truncate(2);
    for exponent in 0..17 {
        let budget = Duration::from_micros(1 << exponent);
        let (returned_s1, returned_s2, scores, depth) =
            iterative_deepen_expectiminimax(&mut state, s1.clone(), s2.clone(), budget);
        assert_eq!(before, format!("{:?}", state));
        assert_eq!(s1.len(), returned_s1.len());
        assert!(s1.iter().all(|action| returned_s1.contains(action)));
        assert_eq!(s2, returned_s2);
        assert_eq!(s1.len() * s2.len(), scores.len());
        assert!(depth >= 0);

        perform_mcts(&mut state, s1.clone(), s2.clone(), budget, 0);
        assert_eq!(before, format!("{:?}", state));
    }
}

fn assert_cut_before_depth_one(
    state: &mut State,
    s1: Vec<SideAction>,
    s2: Vec<SideAction>,
    budget: Duration,
) {
    let before = format!("{:?}", state);
    let expected = vec![evaluate(state); s1.len() * s2.len()];
    let result = iterative_deepen_expectiminimax(state, s1.clone(), s2.clone(), budget);
    assert_eq!((s1, s2, expected, 0), result);
    assert_eq!(before, format!("{:?}", state));
}

#[test]
fn test_depth_one_checks_the_clock_between_action_pairs() {
    let mut state = full_team_state();
    let (s1, s2) = root_options(&state);
    assert!(s1.len() * s2.len() >= 3600);
    assert_cut_before_depth_one(&mut state, s1, s2, Duration::from_millis(1));
}

#[test]
fn test_depth_one_checks_the_clock_between_outcomes() {
    let mut state = doubles_state();
    for side in [&mut state.side_one, &mut state.side_two] {
        for index in [PokemonIndex::P0, PokemonIndex::P1] {
            let pokemon = &mut side.pokemon[index];
            pokemon.speed = 100;
            pokemon.hp = 1000;
            pokemon.maxhp = 1000;
            pokemon.replace_move(PokemonMoveIndex::M0, Choices::ROCKSLIDE);
        }
    }
    let slot = SlotChoice {
        choice: MoveChoice::Move(PokemonMoveIndex::M0),
        target: SlotTarget::None,
    };
    let action = vec![[slot, slot]];
    assert_cut_before_depth_one(
        &mut state,
        action.clone(),
        action,
        Duration::from_micros(100),
    );
}

fn doubles_pivot_state() -> State {
    let mut state = doubles_state();
    let user = &mut state.side_one.pokemon[PokemonIndex::P0];
    user.speed = 200;
    user.replace_move(PokemonMoveIndex::M0, Choices::UTURN);
    state
}

fn first_moves(first: SlotTarget, second: SlotTarget) -> SideAction {
    [first, second].map(|target| SlotChoice {
        choice: MoveChoice::Move(PokemonMoveIndex::M0),
        target,
    })
}

#[test]
fn test_expectiminimax_finishes_the_turn_of_a_doubles_pivot_at_the_horizon() {
    for pivot_slot in 0..2 {
        let mut state = doubles_pivot_state();
        state.side_two.pokemon[PokemonIndex::P0]
            .replace_move(PokemonMoveIndex::M1, Choices::SPLASH);
        let mut own = first_moves(SlotTarget::Foe(1), SlotTarget::Foe(1));
        if pivot_slot == 1 {
            state.side_one.swap_slots();
            own.swap(0, 1);
        }
        let before = state.serialize();
        let attack = first_moves(SlotTarget::Foe(pivot_slot), SlotTarget::Foe(1 - pivot_slot));
        let mut splash = attack;
        splash[0] = SlotChoice {
            choice: MoveChoice::Move(PokemonMoveIndex::M1),
            target: SlotTarget::None,
        };

        let result = expectiminimax_search(
            &mut state,
            1,
            vec![own],
            vec![attack, splash],
            false,
            &Arc::new(Mutex::new(true)),
        );

        assert!(result[0] < result[1], "slot {}: {:?}", pivot_slot, result);
        assert_eq!(before, state.serialize());
    }
}

#[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
#[test]
fn test_expectiminimax_resolves_an_end_of_turn_emergency_exit_at_the_horizon() {
    use poke_engine::engine::abilities::Abilities;
    use poke_engine::state::PokemonStatus;

    let mut state = doubles_state();
    let user = &mut state.side_one.pokemon[PokemonIndex::P0];
    user.ability = Abilities::EMERGENCYEXIT;
    user.hp = 51;
    user.status = PokemonStatus::POISON;
    state.side_one.attack_boost = 2;
    for side in [&mut state.side_one, &mut state.side_two] {
        for index in [PokemonIndex::P0, PokemonIndex::P1] {
            side.pokemon[index].replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
        }
    }
    let splash = first_moves(SlotTarget::None, SlotTarget::None);
    let turn = generate_instructions_from_side_actions(&mut state, &splash, &splash, false);
    assert_eq!(1, turn.len());
    state.apply_instructions(&turn[0].instruction_list);
    assert!(state.side_one.force_switch);
    let (s1, s2) = root_options(&state);
    assert_eq!((1, 1), (s1.len(), s2.len()));
    let exit = generate_instructions_from_side_actions(&mut state, &s1[0], &s2[0], false);
    assert_eq!(1, exit.len());
    state.apply_instructions(&exit[0].instruction_list);
    let expected = evaluate(&state);
    state.reverse_instructions(&exit[0].instruction_list);
    let paused = evaluate(&state);
    state.reverse_instructions(&turn[0].instruction_list);
    assert_ne!(expected, paused);

    let result = expectiminimax_search(
        &mut state,
        1,
        vec![splash],
        vec![splash],
        false,
        &Arc::new(Mutex::new(true)),
    );

    assert_eq!(vec![expected], result);
}

#[test]
fn test_depth_one_checks_the_clock_inside_a_pivot() {
    let mut state = doubles_pivot_state();
    state.side_one.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, Choices::ROCKSLIDE);
    for index in [PokemonIndex::P0, PokemonIndex::P1] {
        state.side_two.pokemon[index].replace_move(PokemonMoveIndex::M0, Choices::ROCKSLIDE);
    }
    for side in [&mut state.side_one, &mut state.side_two] {
        for pokemon in side.pokemon.pkmn.iter_mut() {
            pokemon.hp = 1000;
            pokemon.maxhp = 1000;
        }
    }
    let own = first_moves(SlotTarget::Foe(0), SlotTarget::None);
    let foe = first_moves(SlotTarget::None, SlotTarget::None);
    let first_half = (0..5)
        .map(|_| {
            let start = Instant::now();
            generate_instructions_from_side_actions(&mut state, &own, &foe, false);
            start.elapsed()
        })
        .min()
        .unwrap();

    assert_cut_before_depth_one(&mut state, vec![own], vec![foe], first_half * 5);
}

#[test]
fn test_expectiminimax_resolves_doubles_turns_from_given_actions() {
    let mut state = doubles_state();
    let before = state.serialize();
    let action = |m0: PokemonMoveIndex, t0: SlotTarget, m1: PokemonMoveIndex, t1: SlotTarget| {
        [
            SlotChoice {
                choice: MoveChoice::Move(m0),
                target: t0,
            },
            SlotChoice {
                choice: MoveChoice::Move(m1),
                target: t1,
            },
        ]
    };
    let options = vec![
        action(
            PokemonMoveIndex::M0,
            SlotTarget::Foe(0),
            PokemonMoveIndex::M0,
            SlotTarget::Foe(1),
        ),
        action(
            PokemonMoveIndex::M1,
            SlotTarget::None,
            PokemonMoveIndex::M1,
            SlotTarget::None,
        ),
    ];
    let result = expectiminimax_search(
        &mut state,
        1,
        options.clone(),
        options.clone(),
        false,
        &Arc::new(Mutex::new(true)),
    );
    assert_eq!(before, state.serialize());
    assert_eq!(4, result.len());
    assert!(result[1] < 0.0 && result[2] > 0.0);
    assert!(result[3].abs() < 1e-3);
}

#[test]
fn test_legacy_state_search_matches_singles() {
    let mut state = legacy_state();
    let (singles_s1, singles_s2) = state.root_get_all_options();
    let (s1, s2) = root_get_all_side_options(&state);
    for (actions, singles) in [(&s1, &singles_s1), (&s2, &singles_s2)] {
        let unwrapped: Vec<MoveChoice> = actions.iter().map(|a| a[0].choice).collect();
        assert_eq!(singles, &unwrapped);
        assert!(actions.iter().all(|a| a[1] == SlotChoice::NONE));
    }

    let result = expectiminimax_search(
        &mut state,
        1,
        s1.clone(),
        s2.clone(),
        false,
        &Arc::new(Mutex::new(true)),
    );
    let mut expected = Vec::new();
    for s1_move in singles_s1.iter() {
        for s2_move in singles_s2.iter() {
            let mut score = 0.0;
            for branch in generate_instructions_from_move_pair(&mut state, s1_move, s2_move, false)
            {
                state.apply_instructions(&branch.instruction_list);
                score += branch.percentage * evaluate(&state) / 100.0;
                state.reverse_instructions(&branch.instruction_list);
            }
            expected.push(score);
        }
    }
    assert_eq!(expected, result);

    let before = state.serialize();
    let mcts = perform_mcts(&mut state, s1.clone(), s2, Duration::from_millis(0), 1000);
    assert_eq!(before, state.serialize());
    assert_eq!(
        s1,
        mcts.s1.iter().map(|r| r.move_choice).collect::<Vec<_>>()
    );
    assert_eq!(1000, mcts.iteration_count);
}

#[test]
fn test_evaluate_counts_the_roster_once() {
    let doubles = doubles_state();
    let mut legacy = doubles.clone();
    legacy.side_one.slot_b = None;
    legacy.side_two.slot_b = None;
    assert_eq!(evaluate(&legacy), evaluate(&doubles));
}

#[test]
fn test_evaluate_counts_slot_b_boosts_and_volatiles() {
    let mut state = doubles_state();
    let base = evaluate(&state);

    slot_b(&mut state.side_one).attack_boost = 2;
    assert!((evaluate(&state) - (base + 60.0)).abs() < 1e-3);

    slot_b(&mut state.side_two).speed_boost = 1;
    assert!((evaluate(&state) - (base + 30.0)).abs() < 1e-3);

    slot_b(&mut state.side_one)
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    assert!((evaluate(&state) - (base + 105.0)).abs() < 1e-3);
}

#[test]
fn test_evaluate_ignores_fainted_slot_b() {
    let mut state = doubles_state();
    state.side_one.pokemon[PokemonIndex::P1].hp = 0;
    let base = evaluate(&state);
    slot_b(&mut state.side_one).attack_boost = 6;
    assert_eq!(base, evaluate(&state));
}

fn run_cli(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_poke-engine"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n")
}

#[test]
fn test_cli_rejects_malformed_doubles_state() {
    let malformed = doubles_state().serialize().replacen("/", "=extra/", 1);
    let output = run_cli(&["expectiminimax", "-s", &malformed, "-d", "1"], "");
    assert_eq!(Some(1), output.status.code());
    assert!(stdout(&output).is_empty());
    assert!(stderr(&output).starts_with("Invalid state: "));
}

#[test]
fn test_cli_rejects_invalid_doubles_action() {
    let state = doubles_state().serialize();
    let output = run_cli(
        &[
            "generate-instructions",
            "-s",
            &state,
            "-o",
            "notamove",
            "-t",
            "none;none",
        ],
        "",
    );
    assert_eq!(Some(1), output.status.code());
    assert!(stdout(&output).is_empty());
    assert_eq!(
        "Invalid move choice for side one: notamove\n",
        stderr(&output)
    );
}

#[test]
fn test_repl_keeps_switch_target_with_its_keyword() {
    let output = run_cli(
        &["-s", &doubles_state().serialize()],
        "g switch notapokemon;allyswitch none;none\nq\n",
    );
    assert_eq!(Some(0), output.status.code());
    assert!(stdout(&output)
        .contains("Invalid move choice for side one: switch notapokemon;allyswitch\n"));
}

#[test]
fn test_cli_lists_doubles_options_one_per_line() {
    let state = doubles_state();
    let output = run_cli(&["expectiminimax", "-s", &state.serialize(), "-d", "1"], "");
    assert_eq!(Some(0), output.status.code());
    let text = stdout(&output);
    let lines: Vec<&str> = text.lines().collect();
    let s2_header = lines
        .iter()
        .position(|l| *l == "side two options:")
        .unwrap();
    let matrix = lines
        .iter()
        .position(|l| l.starts_with("matrix: "))
        .unwrap();
    assert_eq!("side one options:", lines[0]);
    let (s1, s2) = root_options(&state);
    assert_eq!(s1.len(), s2_header - 1);
    assert_eq!(s2.len(), matrix - s2_header - 1);
    for (line, side) in lines[1..s2_header]
        .iter()
        .map(|l| (l, &state.side_one))
        .chain(
            lines[s2_header + 1..matrix]
                .iter()
                .map(|l| (l, &state.side_two)),
        )
    {
        assert!(side_action_from_string(line, side).is_ok(), "{}", line);
    }
    let choice = lines[matrix + 1].strip_prefix("choice: ").unwrap();
    assert!(s1.contains(&side_action_from_string(choice, &state.side_one).unwrap()));
}

#[test]
fn test_mcts_indexes_more_than_255_side_actions() {
    let mut state = full_team_state();
    for (index, id, item) in [
        (PokemonIndex::P0, PokemonName::VENUSAUR, Items::VENUSAURITE),
        (
            PokemonIndex::P1,
            PokemonName::CHARIZARD,
            Items::CHARIZARDITEX,
        ),
    ] {
        let pokemon = &mut state.side_one.pokemon[index];
        pokemon.id = id;
        pokemon.item = item;
        for (move_index, choice) in [
            (PokemonMoveIndex::M0, Choices::TACKLE),
            (PokemonMoveIndex::M1, Choices::WATERGUN),
            (PokemonMoveIndex::M2, Choices::EMBER),
            (PokemonMoveIndex::M3, Choices::VINEWHIP),
        ] {
            pokemon.replace_move(move_index, choice);
        }
    }
    let before = state.serialize();
    let (s1, s2) = root_options(&state);
    assert!(s1.len() > 255, "{} options", s1.len());
    let iterations = 2 * s1.len() as u32;
    let result = perform_mcts(&mut state, s1, s2, Duration::from_millis(0), iterations);
    assert_eq!(before, state.serialize());
    assert!(result.s1.iter().all(|r| r.visits > 0));
    assert_eq!(
        result.iteration_count,
        result.s1.iter().map(|r| r.visits).sum::<u32>()
    );
}

#[test]
fn test_expectiminimax_prefers_the_winning_knockout_in_doubles() {
    let mut state = doubles_state();
    for side in [&mut state.side_one, &mut state.side_two] {
        for index in [PokemonIndex::P1, PokemonIndex::P2] {
            side.pokemon[index].hp = 0;
        }
    }
    let foe = &mut state.side_two.pokemon[PokemonIndex::P0];
    foe.hp = 1;
    foe.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    foe.replace_move(PokemonMoveIndex::M1, Choices::SPLASH);
    state.validate().unwrap();
    let before = state.serialize();
    let (s1, s2) = root_options(&state);

    for depth in 1..=3 {
        let result = expectiminimax_search(
            &mut state,
            depth,
            s1.clone(),
            s2.clone(),
            false,
            &Arc::new(Mutex::new(true)),
        );

        let (index, _) = pick_safest(&result, s1.len(), s2.len());
        assert_eq!(
            MoveChoice::Move(PokemonMoveIndex::M0),
            s1[index][0].choice,
            "depth {depth}: {result:?}"
        );
        assert_eq!(before, state.serialize());
    }
}

#[test]
fn test_replacing_a_fainted_pokemon_does_not_delay_a_doubles_win() {
    use poke_engine::state::PokemonStatus;

    let mut state = doubles_state();
    state.side_one.pokemon[PokemonIndex::P0].replace_move(PokemonMoveIndex::M0, Choices::MEMENTO);
    for index in [PokemonIndex::P0, PokemonIndex::P1] {
        state.side_one.pokemon[index].replace_move(PokemonMoveIndex::M1, Choices::SPLASH);
    }
    state.side_one.pokemon[PokemonIndex::P1].replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    for index in [PokemonIndex::P1, PokemonIndex::P2] {
        state.side_two.pokemon[index].hp = 0;
    }
    let foe = &mut state.side_two.pokemon[PokemonIndex::P0];
    foe.hp = 36;
    foe.status = PokemonStatus::POISON;
    for index in [PokemonMoveIndex::M0, PokemonMoveIndex::M1] {
        foe.replace_move(index, Choices::SPLASH);
    }
    let splash = SlotChoice {
        choice: MoveChoice::Move(PokemonMoveIndex::M1),
        target: SlotTarget::None,
    };
    let memento = SlotChoice {
        choice: MoveChoice::Move(PokemonMoveIndex::M0),
        target: SlotTarget::Foe(0),
    };

    for depth in [3, 4] {
        let result = expectiminimax_search(
            &mut state,
            depth,
            vec![[memento, splash], [splash, splash]],
            vec![[splash, SlotChoice::NONE]],
            false,
            &Arc::new(Mutex::new(true)),
        );

        assert!(result[1] > 9_000.0, "depth {}: {:?}", depth, result);
        assert!(
            result[0] > result[1] + 90.0,
            "depth {}: {:?}",
            depth,
            result
        );
    }
}

#[test]
fn test_expectiminimax_depth_two_on_doubles_state() {
    let mut state = doubles_state();
    for side in [&mut state.side_one, &mut state.side_two] {
        side.pokemon[PokemonIndex::P2].hp = 0;
        for index in [PokemonIndex::P0, PokemonIndex::P1] {
            side.pokemon[index].replace_move(PokemonMoveIndex::M0, Choices::IRONDEFENSE);
        }
    }
    let before = state.serialize();
    let (s1, s2) = root_options(&state);
    let search = |state: &mut State, depth: i8| {
        expectiminimax_search(
            state,
            depth,
            s1.clone(),
            s2.clone(),
            true,
            &Arc::new(Mutex::new(true)),
        )
    };
    let depth_one = search(&mut state, 1);
    let depth_two = search(&mut state, 2);
    assert_eq!(before, state.serialize());
    assert_ne!(depth_one, depth_two);
    assert_safest_is_legal(&state, &depth_two, &s1, s2.len());
}

#[test]
fn test_repl_parses_switch_actions_only_for_generate_instructions() {
    let output = run_cli(
        &["-s", &full_team_state().serialize()],
        "g switch raichu;tackle,0 tackle,0;tackle,0
         g tackle,0;switch raichu tackle,0;tackle,0
         g switch raichu;switch alakazam tackle,0;tackle,0
         d switch tackle true
         q
",
    );
    assert_eq!(Some(0), output.status.code());
    let text = stdout(&output);
    assert!(!text.contains("Invalid"), "{}", text);
    assert!(!text.contains("Usage"), "{}", text);
    assert_eq!(
        3,
        text.matches(
            "Index: 0
"
        )
        .count()
    );
    assert_eq!(2, text.matches("Damage Rolls: ").count());
}

fn malformed_states() -> Vec<String> {
    let side = "=".repeat(28);
    vec![
        side.clone(),
        format!("{0}/{0}", side),
        format!("{}/extra", legacy_state().serialize()),
        format!("{}/", doubles_state().serialize()),
    ]
}

#[test]
fn test_cli_and_repl_reject_truncated_states() {
    for malformed in malformed_states() {
        let output = run_cli(&["expectiminimax", "-s", &malformed, "-d", "1"], "");
        assert_eq!(Some(1), output.status.code(), "{}", malformed);
        assert!(stdout(&output).is_empty(), "{}", malformed);
        assert!(stderr(&output).starts_with("Invalid state: "));

        let output = run_cli(
            &[],
            &format!(
                "s {}
q
",
                malformed
            ),
        );
        assert_eq!(Some(0), output.status.code(), "{}", malformed);
        assert!(stdout(&output).contains("Invalid state: "));
    }
}

#[test]
fn test_cli_mcts_lists_doubles_results_one_per_line() {
    let state = doubles_state();
    let output = run_cli(
        &[
            "monte-carlo-tree-search",
            "-s",
            &state.serialize(),
            "-i",
            "1000",
        ],
        "",
    );
    assert_eq!(Some(0), output.status.code());
    let text = stdout(&output);
    let lines: Vec<&str> = text.lines().collect();
    let iterations: u32 = lines[0]
        .strip_prefix("Total Iterations: ")
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!("side one:", lines[1]);
    let s2_header = lines.iter().position(|l| *l == "side two:").unwrap();
    let (s1, s2) = root_options(&state);
    for (rows, side, options) in [
        (&lines[2..s2_header], &state.side_one, &s1),
        (&lines[s2_header + 1..], &state.side_two, &s2),
    ] {
        assert_eq!(options.len(), rows.len());
        let mut visits = 0;
        for row in rows {
            let mut fields = row.rsplitn(3, ',');
            visits += fields.next().unwrap().parse::<u32>().unwrap();
            fields.next().unwrap().parse::<f32>().unwrap();
            let action = side_action_from_string(fields.next().unwrap(), side).unwrap();
            assert!(options.contains(&action), "{}", row);
        }
        assert_eq!(iterations, visits);
    }
}

#[test]
fn test_cli_expectiminimax_default_depth_doubles() {
    let doubles_text = doubles_state().serialize();
    let default_out = run_cli(&["expectiminimax", "-s", &doubles_text], "");
    let depth1_out = run_cli(&["expectiminimax", "-s", &doubles_text, "-d", "1"], "");
    assert!(default_out.status.success() && depth1_out.status.success());
    assert_eq!(stdout(&depth1_out), stdout(&default_out));
}

#[test]
fn test_cli_expectiminimax_default_depth_singles() {
    let singles_text = legacy_state().serialize();
    let default_out = run_cli(&["expectiminimax", "-s", &singles_text], "");
    let depth2_out = run_cli(&["expectiminimax", "-s", &singles_text, "-d", "2"], "");
    assert!(default_out.status.success() && depth2_out.status.success());
    assert_eq!(depth2_out.stdout, default_out.stdout);

    let help = run_cli(&["expectiminimax", "--help"], "");
    assert!(help.status.success());
    assert!(stdout(&help).contains("[default: 2; 1 for doubles states]"));
}

#[test]
fn test_benchmark_reports_invalid_state_line() {
    for (name, state) in [("doubles", doubles_state()), ("singles", legacy_state())] {
        let valid = state.serialize();
        let (prefix, _) = valid.rsplit_once('/').unwrap();
        let path = std::env::temp_dir().join(format!(
            "poke-engine-benchmark-{}-{}.txt",
            name,
            std::process::id()
        ));
        std::fs::write(&path, format!("{}\n\n{}/invalid\n", valid, prefix)).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_benchmark"))
            .arg("--file-name")
            .arg(&path)
            .output();
        std::fs::remove_file(&path).unwrap();
        let output = output.unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(Some(1), output.status.code());
        assert!(output.stdout.is_empty());
        assert!(
            stderr.starts_with("Invalid state on line 3: "),
            "{}",
            stderr
        );
        assert_eq!(1, stderr.lines().count(), "{}", stderr);
    }
}

#[test]
fn test_doubles_champions_vgc_fixture_valid() {
    let contents = std::fs::read_to_string("data/doubles_champions_vgc.txt")
        .expect("data/doubles_champions_vgc.txt must exist");
    let lines: Vec<&str> = contents.lines().filter(|l| !l.is_empty()).collect();
    assert!(
        lines.len() >= 20,
        "expected >= 20 doubles Champions fixture states, got {}",
        lines.len()
    );
    for (idx, line) in lines.iter().enumerate() {
        let state = State::try_deserialize(line)
            .unwrap_or_else(|e| panic!("fixture line {} invalid: {}", idx, e));
        assert_eq!(
            *line,
            state.serialize(),
            "fixture line {} not canonical",
            idx
        );
        assert!(
            state.side_one.slot_b.is_some() && state.side_two.slot_b.is_some(),
            "fixture line {} missing slot_b",
            idx
        );
        assert_eq!(
            0.0,
            state.battle_is_over(),
            "fixture line {} is already terminal",
            idx
        );
        let (s1, s2) = root_get_all_side_options(&state);
        assert!(
            !s1.is_empty() && !s2.is_empty(),
            "fixture line {} has empty options",
            idx
        );
    }
}
