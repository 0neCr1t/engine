use clap::Parser;
use poke_engine::decision::root_get_all_side_options;
use poke_engine::mcts::perform_mcts_with_seed;
use poke_engine::mcts_threaded::perform_mcts_shared_tree_with_seed;
use poke_engine::state::State;
use std::panic::{catch_unwind, set_hook, take_hook};
use std::process::ExitCode;

const SEED: u64 = 1;

#[derive(Parser)]
struct Args {
    #[clap(short, long)]
    file_name: String,

    #[clap(short = 'i', long, default_value_t = 250000)]
    iterations: u32,

    #[clap(short = 'n', long, default_value_t = 1)]
    threads: usize,
}

#[cfg(not(feature = "doubles"))]
fn load_state(serialized: &str) -> Result<State, String> {
    load_legacy_state(serialized)
}

#[cfg(feature = "doubles")]
fn load_state(serialized: &str) -> Result<State, String> {
    let fields = poke_engine::state::SINGLES_SIDE_FIELDS;
    let parts: Vec<&str> = serialized.split('/').take(7).collect();
    let singles_text = parts.len() == 6
        && parts[..2]
            .iter()
            .all(|side| side.split('=').take(fields + 1).count() == fields);
    if singles_text {
        return load_legacy_state(serialized);
    }
    State::try_deserialize(serialized)
}

fn load_legacy_state(serialized: &str) -> Result<State, String> {
    let hook = take_hook();
    set_hook(Box::new(|_| {}));
    let result = catch_unwind(|| State::deserialize(serialized));
    set_hook(hook);
    result.map_err(|error| {
        error
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| error.downcast_ref::<&str>().copied())
            .unwrap_or("could not deserialize legacy state")
            .to_owned()
    })
}

fn run(args: Args) -> Result<(), String> {
    if args.file_name.is_empty() {
        return Err("File name is required".to_owned());
    }

    let file_path = {
        let this_file = std::path::Path::new(file!());
        let this_dir = this_file.parent().unwrap();
        this_dir.join(&args.file_name)
    };
    let contents = std::fs::read_to_string(&file_path)
        .map_err(|error| format!("{}: {}", file_path.display(), error))?;

    let mut states = Vec::new();
    for (index, line) in contents.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        let state = load_state(line)
            .map_err(|error| format!("Invalid state on line {}: {}", index + 1, error))?;
        states.push(state);
    }

    let start_time = std::time::Instant::now();
    for (i, state) in states.iter_mut().enumerate() {
        let (side_one_options, side_two_options) = root_get_all_side_options(state);

        if args.threads > 1 {
            perform_mcts_shared_tree_with_seed(
                state,
                side_one_options,
                side_two_options,
                std::time::Duration::from_millis(0),
                args.iterations,
                args.threads,
                Some(SEED),
            );
        } else {
            perform_mcts_with_seed(
                state,
                side_one_options,
                side_two_options,
                std::time::Duration::from_millis(0),
                args.iterations,
                Some(SEED),
            );
        }
        println!("{}", i);
    }

    let elapsed_time = start_time.elapsed().as_secs_f64();
    println!("Took: {} seconds", elapsed_time);
    Ok(())
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", error);
            ExitCode::FAILURE
        }
    }
}
