use crate::choices::{Choice, Choices, MoveCategory, MOVES};
use crate::decision::{
    generate_instructions_from_side_actions, root_get_all_side_options, side_action_from_string,
    side_action_to_string, SideAction,
};
use crate::engine::evaluate::evaluate;
use crate::engine::generate_instructions::calculate_both_damage_rolls;
use crate::instruction::{Instruction, StateInstructions};
use crate::mcts::{perform_mcts, MctsResult};
use crate::mcts_threaded::perform_mcts_shared_tree;
use crate::search::{expectiminimax_search, iterative_deepen_expectiminimax, pick_safest};
#[cfg(feature = "doubles")]
use crate::state::is_doubles_state;
use crate::state::{Side, State};
use clap::Parser;
use std::io;
use std::io::Write;
use std::process::exit;
use std::str::FromStr;
use std::sync::{Arc, Mutex};

struct IOData {
    state: State,
    instruction_list: Vec<Vec<Instruction>>,
    last_instructions_generated: Vec<StateInstructions>,
}

#[derive(Parser)]
struct Cli {
    #[clap(short, long, default_value = "")]
    state: String,

    #[clap(subcommand)]
    subcmd: Option<SubCommand>,
}

#[derive(Parser)]
enum SubCommand {
    Expectiminimax(Expectiminimax),
    IterativeDeepening(IterativeDeepening),
    MonteCarloTreeSearch(MonteCarloTreeSearch),
    CalculateDamage(CalculateDamage),
    GenerateInstructions(GenerateInstructions),
}

#[derive(Parser)]
struct Expectiminimax {
    #[clap(short, long, required = true)]
    state: String,

    #[clap(short, long, default_value_t = false)]
    ab_prune: bool,

    #[cfg(not(feature = "doubles"))]
    #[clap(short, long, default_value_t = 2)]
    depth: i8,

    #[cfg(feature = "doubles")]
    #[clap(short, long, help = "Search depth [default: 2; 1 for doubles states]")]
    depth: Option<i8>,
}

#[derive(Parser)]
struct IterativeDeepening {
    #[clap(short, long, required = true)]
    state: String,

    #[clap(short, long, default_value_t = 5000)]
    time_to_search_ms: u64,
}

#[derive(Parser)]
struct MonteCarloTreeSearch {
    #[clap(short, long, required = true)]
    state: String,

    #[clap(short = 't', long, default_value_t = 5000)]
    time_to_search_ms: u64,

    #[clap(short = 'i', long, default_value_t = 0)]
    iterations: u32,

    #[clap(short = 'n', long, default_value_t = 1)]
    threads: usize,
}

#[derive(Parser)]
struct CalculateDamage {
    #[clap(short, long, required = true)]
    state: String,

    #[clap(short = 'o', long, required = true)]
    side_one_move: String,

    #[clap(short = 't', long, required = true)]
    side_two_move: String,

    #[clap(short = 'm', long, required = false, default_value_t = false)]
    side_one_moves_first: bool,
}

#[derive(Parser)]
struct GenerateInstructions {
    #[clap(short, long, required = true)]
    state: String,

    #[clap(short = 'o', long, required = true)]
    side_one_move: String,

    #[clap(short = 't', long, required = true)]
    side_two_move: String,
}

impl Default for IOData {
    fn default() -> Self {
        IOData {
            state: State::default(),
            instruction_list: Vec::new(),
            last_instructions_generated: Vec::new(),
        }
    }
}

#[cfg(not(feature = "doubles"))]
fn load_state(serialized: &str) -> Result<State, String> {
    Ok(State::deserialize(serialized))
}

#[cfg(feature = "doubles")]
fn load_state(serialized: &str) -> Result<State, String> {
    let fields = crate::state::SINGLES_SIDE_FIELDS;
    let parts: Vec<&str> = serialized.split('/').take(7).collect();
    let singles_text = parts.len() == 6
        && parts[..2]
            .iter()
            .all(|side| side.split('=').take(fields + 1).count() == fields);
    if singles_text {
        return Ok(State::deserialize(serialized));
    }
    State::try_deserialize(serialized).map_err(|error| format!("Invalid state: {}", error))
}

fn or_exit<T>(result: Result<T, String>) -> T {
    result.unwrap_or_else(|error| {
        println!("{}", error);
        exit(1);
    })
}

fn parse_side_action(s: &str, side: &Side, side_name: &str) -> Result<SideAction, String> {
    side_action_from_string(s, side)
        .map_err(|_| format!("Invalid move choice for {}: {}", side_name, s))
}

fn validate_turn_actions(
    _state: &State,
    s1: SideAction,
    s2: SideAction,
) -> Result<(SideAction, SideAction), String> {
    #[cfg(feature = "doubles")]
    if is_doubles_state(_state) {
        let (s1_options, s2_options) = root_get_all_side_options(_state);
        let legal = |choice: SideAction, options: Vec<SideAction>, side: &Side, name: &str| {
            options
                .into_iter()
                .find(|option| {
                    *option == choice
                        || (side.slot_b.is_none() && option[0].choice == choice[0].choice)
                })
                .ok_or_else(|| format!("Illegal move choice for {}", name))
        };
        return Ok((
            legal(s1, s1_options, &_state.side_one, "side one")?,
            legal(s2, s2_options, &_state.side_two, "side two")?,
        ));
    }
    Ok((s1, s2))
}

fn join_options(_state: &State, options: Vec<String>, separator: &str) -> String {
    #[cfg(feature = "doubles")]
    if is_doubles_state(_state) {
        return format!("\n{}", options.join("\n"));
    }
    format!(" {}", options.join(separator))
}

fn repl_args(input: &str, _state: &State) -> Vec<String> {
    let mut tokens = input.split_whitespace();
    let command = tokens.next().unwrap_or("");
    #[cfg(feature = "doubles")]
    let takes_side_actions =
        is_doubles_state(_state) && matches!(command, "generate-instructions" | "g");
    let mut args = vec![command.to_string()];
    for token in tokens {
        match args.last_mut() {
            #[cfg(feature = "doubles")]
            Some(last)
                if takes_side_actions
                    && last
                        .rsplit(';')
                        .next()
                        .map_or(false, |slot| slot.eq_ignore_ascii_case("switch")) =>
            {
                last.push(' ');
                last.push_str(token);
            }
            _ => args.push(token.to_string()),
        }
    }
    args
}

fn pprint_expectiminimax_result(
    result: &Vec<f32>,
    s1_options: &Vec<SideAction>,
    s2_options: &Vec<SideAction>,
    safest_choice: &(usize, f32),
    state: &State,
) {
    #[cfg(feature = "doubles")]
    if is_doubles_state(state) {
        print_subcommand_result(result, safest_choice, s1_options, s2_options, state);
        return;
    }
    let s1_len = s1_options.len();
    let s2_len = s2_options.len();

    print!("{: <12}", " ");

    for s2_move in s2_options.iter() {
        print!("{: >12}", side_action_to_string(s2_move, &state.side_two));
    }
    print!("\n");

    for i in 0..s1_len {
        print!(
            "{:<12}",
            side_action_to_string(&s1_options[i], &state.side_one)
        );
        for j in 0..s2_len {
            let index = i * s2_len + j;
            print!("{number:>11.2} ", number = result[index]);
        }
        print!("\n");
    }
    print!(
        "{:<12}",
        side_action_to_string(&s1_options[safest_choice.0], &state.side_one)
    );
}

fn print_mcts_result(state: &State, result: MctsResult) {
    let s1_joined_options = result
        .s1
        .iter()
        .map(|x| {
            format!(
                "{},{:.2},{}",
                side_action_to_string(&x.move_choice, &state.side_one),
                x.total_score,
                x.visits
            )
        })
        .collect::<Vec<String>>();
    let s2_joined_options = result
        .s2
        .iter()
        .map(|x| {
            format!(
                "{},{:.2},{}",
                side_action_to_string(&x.move_choice, &state.side_two),
                x.total_score,
                x.visits
            )
        })
        .collect::<Vec<String>>();

    println!("Total Iterations: {}", result.iteration_count);
    println!("side one:{}", join_options(state, s1_joined_options, "|"));
    println!("side two:{}", join_options(state, s2_joined_options, "|"));
}

fn pprint_mcts_result(state: &State, result: MctsResult) {
    println!("\nTotal Iterations: {}\n", result.iteration_count);
    println!("Side One:");
    println!(
        "\t{:<40}{:>12}{:>12}{:>10}{:>10}",
        "Move", "Total Score", "Avg Score", "Visits", "% Visits"
    );
    let mut s1_sorted = result.s1.clone();
    s1_sorted.sort_by(|a, b| b.visits.cmp(&a.visits));
    for x in s1_sorted.iter().take(20) {
        println!(
            "\t{:<40}{:>12.2}{:>12.2}{:>10}{:>10.2}",
            side_action_to_string(&x.move_choice, &state.side_one),
            x.total_score,
            x.total_score / x.visits as f32,
            x.visits,
            (x.visits as f32 / result.iteration_count as f32) * 100.0
        );
    }

    println!("Side Two:");
    println!(
        "\t{:<40}{:>12}{:>12}{:>10}{:>10}",
        "Move", "Total Score", "Avg Score", "Visits", "% Visits"
    );
    let mut s2_sorted = result.s2.clone();
    s2_sorted.sort_by(|a, b| b.visits.cmp(&a.visits));
    for x in s2_sorted.iter().take(20) {
        println!(
            "\t{:<40}{:>12.2}{:>12.2}{:>10}{:>10.2}",
            side_action_to_string(&x.move_choice, &state.side_two),
            x.total_score,
            x.total_score / x.visits as f32,
            x.visits,
            (x.visits as f32 / result.iteration_count as f32) * 100.0
        );
    }
}

fn pprint_state_instruction_vector(instructions: &Vec<StateInstructions>) {
    for (i, instruction) in instructions.iter().enumerate() {
        println!("Index: {}", i);
        println!("StateInstruction: {:?}", instruction);
    }
}

fn print_subcommand_result(
    result: &Vec<f32>,
    safest: &(usize, f32),
    side_one_options: &Vec<SideAction>,
    side_two_options: &Vec<SideAction>,
    state: &State,
) {
    let move_choice = &side_one_options[safest.0];

    let joined_side_one_options = side_one_options
        .iter()
        .map(|x| side_action_to_string(x, &state.side_one))
        .collect::<Vec<String>>();
    println!(
        "side one options:{}",
        join_options(state, joined_side_one_options, ",")
    );

    let joined_side_two_options = side_two_options
        .iter()
        .map(|x| side_action_to_string(x, &state.side_two))
        .collect::<Vec<String>>();
    println!(
        "side two options:{}",
        join_options(state, joined_side_two_options, ",")
    );

    let joined = result
        .iter()
        .map(|x| format!("{:.2}", x))
        .collect::<Vec<String>>()
        .join(",");
    println!("matrix: {}", joined);
    println!(
        "choice: {}",
        side_action_to_string(move_choice, &state.side_one)
    );
    println!("evaluation: {}", safest.1);
}

pub fn main() {
    let args = Cli::parse();
    let mut io_data = IOData::default();

    if args.state != "" {
        io_data.state = or_exit(load_state(args.state.as_str()));
    }

    let result;
    let mut state;
    let mut side_one_options;
    let mut side_two_options;
    match args.subcmd {
        None => {
            command_loop(io_data);
            exit(0);
        }
        Some(subcmd) => match subcmd {
            SubCommand::Expectiminimax(expectiminimax) => {
                state = or_exit(load_state(expectiminimax.state.as_str()));
                (side_one_options, side_two_options) = root_get_all_side_options(&state);
                #[cfg(feature = "doubles")]
                let depth = expectiminimax.depth.unwrap_or_else(|| {
                    if is_doubles_state(&state) {
                        1
                    } else {
                        2
                    }
                });
                #[cfg(not(feature = "doubles"))]
                let depth = expectiminimax.depth;
                result = expectiminimax_search(
                    &mut state,
                    depth,
                    side_one_options.clone(),
                    side_two_options.clone(),
                    expectiminimax.ab_prune,
                    &Arc::new(Mutex::new(true)),
                );
                let safest = pick_safest(&result, side_one_options.len(), side_two_options.len());
                print_subcommand_result(
                    &result,
                    &safest,
                    &side_one_options,
                    &side_two_options,
                    &state,
                );
            }
            SubCommand::IterativeDeepening(iterative_deepending) => {
                state = or_exit(load_state(iterative_deepending.state.as_str()));
                (side_one_options, side_two_options) = root_get_all_side_options(&state);
                (side_one_options, side_two_options, result, _) = iterative_deepen_expectiminimax(
                    &mut state,
                    side_one_options.clone(),
                    side_two_options.clone(),
                    std::time::Duration::from_millis(iterative_deepending.time_to_search_ms),
                );
                let safest = pick_safest(&result, side_one_options.len(), side_two_options.len());
                print_subcommand_result(
                    &result,
                    &safest,
                    &side_one_options,
                    &side_two_options,
                    &state,
                );
            }
            SubCommand::MonteCarloTreeSearch(mcts) => {
                state = or_exit(load_state(mcts.state.as_str()));
                (side_one_options, side_two_options) = root_get_all_side_options(&state);
                let result = if mcts.threads > 1 {
                    perform_mcts_shared_tree(
                        &mut state,
                        side_one_options.clone(),
                        side_two_options.clone(),
                        std::time::Duration::from_millis(mcts.time_to_search_ms),
                        mcts.iterations,
                        mcts.threads,
                    )
                } else {
                    perform_mcts(
                        &mut state,
                        side_one_options.clone(),
                        side_two_options.clone(),
                        std::time::Duration::from_millis(mcts.time_to_search_ms),
                        mcts.iterations,
                    )
                };
                print_mcts_result(&state, result);
            }
            SubCommand::CalculateDamage(calculate_damage) => {
                state = or_exit(load_state(calculate_damage.state.as_str()));
                let mut s1_choice = MOVES
                    .get(&Choices::from_str(calculate_damage.side_one_move.as_str()).unwrap())
                    .unwrap()
                    .to_owned();
                let mut s2_choice = MOVES
                    .get(&Choices::from_str(calculate_damage.side_two_move.as_str()).unwrap())
                    .unwrap()
                    .to_owned();
                let s1_moves_first = calculate_damage.side_one_moves_first;
                if calculate_damage.side_one_move == "switch" {
                    s1_choice.category = MoveCategory::Switch
                }
                if calculate_damage.side_two_move == "switch" {
                    s2_choice.category = MoveCategory::Switch
                }
                calculate_damage_io(&state, s1_choice, s2_choice, s1_moves_first);
            }
            SubCommand::GenerateInstructions(generate_instructions) => {
                state = or_exit(load_state(generate_instructions.state.as_str()));
                let s1_action = or_exit(parse_side_action(
                    generate_instructions.side_one_move.as_str(),
                    &state.side_one,
                    "side one",
                ));
                let s2_action = or_exit(parse_side_action(
                    generate_instructions.side_two_move.as_str(),
                    &state.side_two,
                    "side two",
                ));
                let (s1_action, s2_action) =
                    or_exit(validate_turn_actions(&state, s1_action, s2_action));
                let instructions = generate_instructions_from_side_actions(
                    &mut state, &s1_action, &s2_action, true,
                );
                pprint_state_instruction_vector(&instructions);
            }
        },
    }

    exit(0);
}

fn calculate_damage_io(
    state: &State,
    s1_choice: Choice,
    s2_choice: Choice,
    side_one_moves_first: bool,
) {
    let (damages_dealt_s1, damages_dealt_s2) =
        calculate_both_damage_rolls(state, s1_choice, s2_choice, side_one_moves_first);

    for dmg in [damages_dealt_s1, damages_dealt_s2] {
        match dmg {
            Some(damages_vec) => {
                let joined = damages_vec
                    .iter()
                    .map(|x| format!("{:?}", x))
                    .collect::<Vec<String>>()
                    .join(",");
                println!("Damage Rolls: {}", joined);
            }
            None => {
                println!("Damage Rolls: 0");
            }
        }
    }
}

fn command_loop(mut io_data: IOData) {
    loop {
        print!("> ");
        let _ = io::stdout().flush();

        let mut input = String::new();
        match io::stdin().read_line(&mut input) {
            Ok(_) => {}
            Err(error) => {
                println!("Error reading input: {}", error);
                continue;
            }
        }
        let parts = repl_args(&input, &io_data.state);
        let mut args = parts.iter().map(String::as_str);
        let command = args.next().unwrap_or("");

        match command {
            "state" | "s" => {
                let state_string;
                match args.next() {
                    Some(s) => {
                        state_string = s;
                        match load_state(state_string) {
                            Ok(state) => {
                                io_data.state = state;
                                println!("state initialized");
                            }
                            Err(error) => println!("{}", error),
                        }
                    }
                    None => {
                        println!("Expected state string");
                    }
                }
                println!("{:?}", io_data.state);
            }
            "serialize" | "ser" => {
                println!("{}", io_data.state.serialize());
            }
            "matchup" | "m" => {
                println!("{}", io_data.state.pprint());
            }
            "generate-instructions" | "g" => {
                let (s1_move, s2_move);
                match args.next() {
                    Some(s) => match parse_side_action(s, &io_data.state.side_one, "side one") {
                        Ok(m) => {
                            s1_move = m;
                        }
                        Err(error) => {
                            println!("{}", error);
                            continue;
                        }
                    },
                    None => {
                        println!("Usage: generate-instructions <side-1 move> <side-2 move>");
                        continue;
                    }
                }
                match args.next() {
                    Some(s) => match parse_side_action(s, &io_data.state.side_two, "side two") {
                        Ok(m) => {
                            s2_move = m;
                        }
                        Err(error) => {
                            println!("{}", error);
                            continue;
                        }
                    },
                    None => {
                        println!("Usage: generate-instructions <side-1 choice> <side-2 choice>");
                        continue;
                    }
                }
                let (s1_move, s2_move) =
                    match validate_turn_actions(&io_data.state, s1_move, s2_move) {
                        Ok(actions) => actions,
                        Err(error) => {
                            println!("{}", error);
                            continue;
                        }
                    };
                let instructions = generate_instructions_from_side_actions(
                    &mut io_data.state,
                    &s1_move,
                    &s2_move,
                    true,
                );
                pprint_state_instruction_vector(&instructions);
                io_data.last_instructions_generated = instructions;
            }
            "calculate-damage" | "d" => {
                let (mut s1_choice, mut s2_choice);
                match args.next() {
                    Some(s) => {
                        s1_choice = MOVES
                            .get(&Choices::from_str(s).unwrap())
                            .unwrap()
                            .to_owned();
                        if s == "switch" {
                            s1_choice.category = MoveCategory::Switch
                        }
                    }
                    None => {
                        println!("Usage: calculate-damage <side-1 move> <side-2 move> <side-1-moves-first>");
                        continue;
                    }
                }
                match args.next() {
                    Some(s) => {
                        s2_choice = MOVES
                            .get(&Choices::from_str(s).unwrap())
                            .unwrap()
                            .to_owned();
                        if s == "switch" {
                            s2_choice.category = MoveCategory::Switch
                        }
                    }
                    None => {
                        println!("Usage: calculate-damage <side-1 move> <side-2 move> <side-1-moves-first>");
                        continue;
                    }
                }
                let s1_moves_first: bool;
                match args.next() {
                    Some(s) => {
                        s1_moves_first = s.parse::<bool>().unwrap();
                    }
                    None => {
                        println!("Usage: calculate-damage <side-1 move> <side-2 move> <side-1-moves-first>");
                        continue;
                    }
                }
                calculate_damage_io(&io_data.state, s1_choice, s2_choice, s1_moves_first);
            }
            "instructions" | "i" => {
                println!("{:?}", io_data.last_instructions_generated);
            }
            "evaluate" | "ev" => {
                println!("Evaluation: {}", evaluate(&io_data.state));
            }
            "iterative-deepening" | "id" => match args.next() {
                Some(s) => {
                    let max_time_ms = s.parse::<u64>().unwrap();
                    let (side_one_options, side_two_options) =
                        root_get_all_side_options(&io_data.state);

                    let start_time = std::time::Instant::now();
                    let (s1_moves, s2_moves, result, depth_searched) =
                        iterative_deepen_expectiminimax(
                            &mut io_data.state,
                            side_one_options.clone(),
                            side_two_options.clone(),
                            std::time::Duration::from_millis(max_time_ms),
                        );
                    let elapsed = start_time.elapsed();

                    let safest_choice = pick_safest(&result, s1_moves.len(), s2_moves.len());

                    pprint_expectiminimax_result(
                        &result,
                        &s1_moves,
                        &s2_moves,
                        &safest_choice,
                        &io_data.state,
                    );
                    println!("Took: {:?}", elapsed);
                    println!("Depth Searched: {}", depth_searched);
                }
                None => {
                    println!("Usage: iterative-deepening <timeout_ms>");
                    continue;
                }
            },
            "monte-carlo-tree-search" | "mcts" => match args.next() {
                Some(s) => {
                    let max_time_ms = s.parse::<u64>().unwrap();
                    let (side_one_options, side_two_options) =
                        root_get_all_side_options(&io_data.state);

                    let start_time = std::time::Instant::now();
                    let result = perform_mcts(
                        &mut io_data.state,
                        side_one_options.clone(),
                        side_two_options.clone(),
                        std::time::Duration::from_millis(max_time_ms),
                        0,
                    );
                    let elapsed = start_time.elapsed();
                    pprint_mcts_result(&io_data.state, result);

                    println!("\nTook: {:?}", elapsed);
                }
                None => {
                    println!("Usage: monte-carlo-tree-search <timeout_ms>");
                    continue;
                }
            },
            "monte-carlo-tree-search-parallel" | "mctsp" => {
                let worker_count = match args.next() {
                    Some(s) => s.parse::<usize>().unwrap(),
                    None => {
                        println!(
                            "Usage: monte-carlo-tree-search-parallel <worker_count> <timeout_ms>"
                        );
                        continue;
                    }
                };
                let max_time_ms = match args.next() {
                    Some(s) => s.parse::<u64>().unwrap(),
                    None => {
                        println!(
                            "Usage: monte-carlo-tree-search-parallel <worker_count> <timeout_ms>"
                        );
                        continue;
                    }
                };
                let (side_one_options, side_two_options) =
                    root_get_all_side_options(&io_data.state);
                let start_time = std::time::Instant::now();
                let result = perform_mcts_shared_tree(
                    &mut io_data.state,
                    side_one_options.clone(),
                    side_two_options.clone(),
                    std::time::Duration::from_millis(max_time_ms),
                    0,
                    worker_count,
                );
                let elapsed = start_time.elapsed();
                pprint_mcts_result(&io_data.state, result);
                println!("\nTook: {:?}", elapsed);
            }
            "apply" | "a" => match args.next() {
                Some(s) => {
                    let index = s.parse::<usize>().unwrap();
                    let instructions = io_data.last_instructions_generated.remove(index);
                    io_data
                        .state
                        .apply_instructions(&instructions.instruction_list);
                    io_data.instruction_list.push(instructions.instruction_list);
                    io_data.last_instructions_generated = Vec::new();
                    println!("Applied instructions at index {}", index)
                }
                None => {
                    println!("Usage: apply <instruction index>");
                    continue;
                }
            },
            "pop" | "p" => {
                if io_data.instruction_list.is_empty() {
                    println!("No instructions to pop");
                    continue;
                }
                let instructions = io_data.instruction_list.pop().unwrap();
                io_data.state.reverse_instructions(&instructions);
                println!("Popped last applied instructions");
            }
            "pop-all" | "pa" => {
                for i in io_data.instruction_list.iter().rev() {
                    io_data.state.reverse_instructions(i);
                }
                io_data.instruction_list.clear();
                println!("Popped all applied instructions");
            }
            "expectiminimax" | "e" => match args.next() {
                Some(s) => {
                    let mut ab_prune = false;
                    match args.next() {
                        Some(s) => ab_prune = s.parse::<bool>().unwrap(),
                        None => {}
                    }
                    let depth = s.parse::<i8>().unwrap();
                    let (side_one_options, side_two_options) =
                        root_get_all_side_options(&io_data.state);
                    let start_time = std::time::Instant::now();
                    let result = expectiminimax_search(
                        &mut io_data.state,
                        depth,
                        side_one_options.clone(),
                        side_two_options.clone(),
                        ab_prune,
                        &Arc::new(Mutex::new(true)),
                    );
                    let elapsed = start_time.elapsed();

                    let safest_choice =
                        pick_safest(&result, side_one_options.len(), side_two_options.len());
                    pprint_expectiminimax_result(
                        &result,
                        &side_one_options,
                        &side_two_options,
                        &safest_choice,
                        &io_data.state,
                    );
                    println!("\nTook: {:?}", elapsed);
                }
                None => {
                    println!("Usage: expectiminimax <depth> <ab_prune=false>");
                    continue;
                }
            },
            "" => {
                continue;
            }
            "exit" | "quit" | "q" => {
                break;
            }
            command => {
                println!("Unknown command: {}", command);
            }
        }
    }
}
