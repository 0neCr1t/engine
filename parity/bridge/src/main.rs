use poke_engine::decision::{
    generate_instructions_from_side_actions, get_all_side_options, side_action_from_string,
    side_action_to_string, SideAction,
};
use poke_engine::state::{Side, State};
use serde_json::{json, Value};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

const PROTOCOL: u32 = 1;
const ORPHAN_CHECK: Duration = Duration::from_secs(10);
const MAX_ALLOCATIONS: u64 = 150_000;
const TOO_MUCH_WORK_EXIT_CODE: i32 = 3;

static LAST_PANIC: Mutex<String> = Mutex::new(String::new());
static ANSWERED: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static ALLOCATIONS_LEFT: Cell<u64> = const { Cell::new(u64::MAX) };
}

struct CountingAllocator;

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        System.dealloc(pointer, layout)
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count_allocation();
        System.realloc(pointer, layout, size)
    }
}

fn count_allocation() {
    let left = ALLOCATIONS_LEFT.get();
    if left == 0 {
        ALLOCATIONS_LEFT.set(u64::MAX);
        std::process::exit(TOO_MUCH_WORK_EXIT_CODE);
    }
    ALLOCATIONS_LEFT.set(left - 1);
}

struct Request<'a> {
    state: &'a str,
    actions: [&'a str; 2],
    branch_on_damage: bool,
}

fn parse_request(line: &str) -> Result<Request<'_>, String> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [_id, state, action_one, action_two, branch_on_damage] = fields[..] else {
        return Err(format!("request has {} fields, expected 5", fields.len()));
    };
    let branch_on_damage = match branch_on_damage {
        "0" => false,
        "1" => true,
        other => return Err(format!("branch_on_damage is {:?}, expected 0 or 1", other)),
    };
    Ok(Request {
        state,
        actions: [action_one, action_two],
        branch_on_damage,
    })
}

fn option_texts(options: &[SideAction], side: &Side) -> Vec<String> {
    options
        .iter()
        .map(|option| side_action_to_string(option, side))
        .collect()
}

fn evaluate(request: &Request) -> Result<Value, String> {
    let mut state = State::try_deserialize(request.state).map_err(|e| format!("state: {}", e))?;
    let action_one = side_action_from_string(request.actions[0], &state.side_one)
        .map_err(|e| format!("action one: {}", e))?;
    let action_two = side_action_from_string(request.actions[1], &state.side_two)
        .map_err(|e| format!("action two: {}", e))?;
    let (options_one, options_two) = get_all_side_options(&state);
    let options = [
        option_texts(&options_one, &state.side_one),
        option_texts(&options_two, &state.side_two),
    ];

    let before = state.serialize();
    ALLOCATIONS_LEFT.set(MAX_ALLOCATIONS);
    let instructions = generate_instructions_from_side_actions(
        &mut state,
        &action_one,
        &action_two,
        request.branch_on_damage,
    );
    ALLOCATIONS_LEFT.set(u64::MAX);
    let mut branches = Vec::with_capacity(instructions.len());
    for branch in &instructions {
        if !branch.percentage.is_finite() {
            return Err(format!("branch percentage is {}", branch.percentage));
        }
        state.apply_instructions(&branch.instruction_list);
        let after = state.serialize();
        state.reverse_instructions(&branch.instruction_list);
        branches.push(json!([f64::from(branch.percentage), after]));
    }

    Ok(json!({
        "options": options,
        "legal": [options_one.contains(&action_one), options_two.contains(&action_two)],
        "restored": state.serialize() == before,
        "branches": branches,
    }))
}

fn respond(line: &str, evaluate: impl FnOnce(&Request) -> Result<Value, String>) -> Value {
    let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
        parse_request(line).and_then(|request| evaluate(&request))
    }));
    ALLOCATIONS_LEFT.set(u64::MAX);
    let mut answer = match outcome {
        Ok(Ok(answer)) => answer,
        Ok(Err(error)) => json!({ "error": error }),
        Err(_) => json!({ "panic": *LAST_PANIC.lock().unwrap() }),
    };
    answer["id"] = json!(line.split('\t').next());
    answer
}

fn public_path(file: &str) -> String {
    let file = file.replace('\\', "/");
    let bridge = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
    let repository = bridge.trim_end_matches("parity/bridge");
    if let Some(relative) = file.strip_prefix(repository) {
        return relative.to_string();
    }
    if file.starts_with("src/") {
        return format!("parity/bridge/{}", file);
    }
    let crate_end = file.rfind("/src/").unwrap_or(file.len());
    let crate_start = file[..crate_end].rfind('/').map_or(0, |slash| slash + 1);
    file[crate_start..].to_string()
}

fn record_panics() {
    panic::set_hook(Box::new(|info| {
        let message = info.payload_as_str().unwrap_or("panic");
        let location = info.location().map_or(String::new(), |location| {
            format!(" @ {}:{}", public_path(location.file()), location.line())
        });
        *LAST_PANIC.lock().unwrap() = format!("{}{}", message, location);
    }));
}

fn read_requests(requests: Sender<Vec<u8>>) {
    for line in io::stdin().lock().split(b'\n').map_while(Result::ok) {
        if requests.send(line).is_err() {
            return;
        }
    }
    drop(requests);
    exit_when_stuck();
}

fn exit_when_stuck() {
    let mut answered = ANSWERED.load(Ordering::Relaxed);
    loop {
        thread::sleep(ORPHAN_CHECK);
        let now = ANSWERED.load(Ordering::Relaxed);
        if now == answered {
            std::process::exit(1);
        }
        answered = now;
    }
}

fn write_line(out: &mut impl Write, value: &Value) -> io::Result<()> {
    out.write_all(format!("{}\n", value).as_bytes())?;
    out.flush()
}

fn main() -> io::Result<()> {
    record_panics();
    let mut out = io::stdout().lock();
    write_line(
        &mut out,
        &json!({ "protocol": PROTOCOL, "features": ["champions", "doubles"] }),
    )?;
    let (sender, requests) = mpsc::channel();
    thread::spawn(move || read_requests(sender));
    for line in requests {
        let line = String::from_utf8_lossy(&line);
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        write_line(&mut out, &respond(line, evaluate))?;
        ANSWERED.fetch_add(1, Ordering::Relaxed);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATES: &str = include_str!("../../../data/doubles_champions_vgc.txt");

    fn battle_state() -> &'static str {
        STATES.lines().nth(3).unwrap()
    }

    fn request(state: &str, action_one: &str, action_two: &str, view: &str) -> String {
        [r#"7"q"#, state, action_one, action_two, view].join("\t")
    }

    fn error_of(line: &str) -> String {
        let answer = respond(line, evaluate);

        assert_eq!(answer.as_object().unwrap().len(), 2);
        answer["error"].as_str().unwrap().to_string()
    }

    #[test]
    fn parses_the_five_fields() {
        let parsed = parse_request("1\tstate\tone\ttwo\t1").unwrap();

        assert_eq!(parsed.state, "state");
        assert_eq!(parsed.actions, ["one", "two"]);
        assert!(parsed.branch_on_damage);
        assert!(!parse_request("1\ts\ta\tb\t0").unwrap().branch_on_damage);
    }

    #[test]
    fn rejects_malformed_requests() {
        assert_eq!(error_of("7"), "request has 1 fields, expected 5");
        assert_eq!(
            error_of("7\ta\tb\tc\t0\t"),
            "request has 6 fields, expected 5"
        );
        assert_eq!(
            error_of("7\ta\tb\tc\tyes"),
            "branch_on_damage is \"yes\", expected 0 or 1"
        );
    }

    #[test]
    fn rejects_an_invalid_state_and_invalid_actions() {
        let state = battle_state();

        assert!(error_of(&request("bad", "none", "none", "0")).starts_with("state: "));
        assert!(error_of(&request(state, "bad", "none;none", "0")).starts_with("action one: "));
        assert!(error_of(&request(state, "none;none", "bad", "0")).starts_with("action two: "));
    }

    #[test]
    fn answers_a_real_state() {
        let text = battle_state();
        let state = State::try_deserialize(text).unwrap();
        let (options_one, options_two) = get_all_side_options(&state);
        let action_one = side_action_to_string(&options_one[0], &state.side_one);
        let action_two = side_action_to_string(&options_two[0], &state.side_two);

        for view in ["0", "1"] {
            let answer = respond(&request(text, &action_one, &action_two, view), evaluate);

            assert_eq!(answer["id"], r#"7"q"#);
            assert_eq!(answer["legal"], json!([true, true]));
            assert_eq!(answer["restored"], true);
            assert_eq!(
                answer["options"][0].as_array().unwrap().len(),
                options_one.len()
            );
            let total: f64 = answer["branches"]
                .as_array()
                .unwrap()
                .iter()
                .map(|branch| branch[0].as_f64().unwrap())
                .sum();
            assert!((total - 100.0).abs() < 0.01, "{}", total);
        }
    }

    #[test]
    fn reports_an_engine_panic_with_a_relative_location() {
        record_panics();

        let answer = respond("7\ts\ta\tb\t0", |_| {
            State::deserialize("bad");
            Ok(json!({}))
        });

        let message = answer["panic"].as_str().unwrap();
        assert!(message.contains(" @ src/"), "{}", message);
    }

    #[test]
    fn hides_absolute_paths() {
        let root = env!("CARGO_MANIFEST_DIR").replace("parity\\bridge", "parity/bridge");
        let root = root.trim_end_matches("parity/bridge");

        assert_eq!(
            public_path(&format!("{}src\\state.rs", root)),
            "src/state.rs"
        );
        assert_eq!(
            public_path("/home/someone/.cargo/registry/src/index-1/dashmap-6.1.0/src/lib.rs"),
            "dashmap-6.1.0/src/lib.rs"
        );
        assert_eq!(
            public_path("/rustc/abc/library/core/src/num/mod.rs"),
            "core/src/num/mod.rs"
        );
    }
}
