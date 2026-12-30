use poke_engine::decision::{
    generate_instructions_from_side_actions, get_all_side_options, side_action_from_string,
    side_action_to_string,
};
use poke_engine::instruction::StateInstructions;
use poke_engine::state::{pokemon_index_iter, State};
use std::io::{self, BufRead, Write};
use std::panic::{self, AssertUnwindSafe};
use std::sync::Mutex;

static LOCATION: Mutex<String> = Mutex::new(String::new());

fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 32 => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn list(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().map(|item| quote(item)).collect();
    format!("[{}]", quoted.join(","))
}

#[derive(Default)]
struct Live {
    state: Option<State>,
    branches: Vec<StateInstructions>,
}

fn texts(state: &mut State, branches: &[StateInstructions]) -> Vec<(f32, String)> {
    branches
        .iter()
        .map(|branch| {
            state.apply_instructions(&branch.instruction_list);
            let after = state.serialize();
            state.reverse_instructions(&branch.instruction_list);
            (branch.percentage, after)
        })
        .collect()
}

fn summary(mut items: Vec<(f32, String)>) -> Vec<(i64, String)> {
    items.sort_by(|a, b| a.1.cmp(&b.1));
    let mut out: Vec<(f32, String)> = Vec::new();
    for (pct, text) in items {
        match out.last_mut() {
            Some(last) if last.1 == text => last.0 += pct,
            _ => out.push((pct, text)),
        }
    }
    out.into_iter()
        .map(|(pct, text)| ((pct * 100.0).round() as i64, text))
        .collect()
}

fn step(live: &mut Live, parts: &[&str]) -> Result<String, String> {
    let state = live.state.as_mut().ok_or("no live state")?;
    let body = run_on(state, parts, &mut live.branches)?;
    let before = state.serialize();
    let mut reloaded = State::try_deserialize(&before).map_err(|e| format!("reload: {}", e))?;
    let mut other = Vec::new();
    let same = match run_on(&mut reloaded, parts, &mut other) {
        Ok(_) => {
            summary(texts(state, &live.branches)) == summary(texts(&mut reloaded, &other))
        }
        Err(_) => false,
    };
    Ok(format!("{},\"rt\":{},\"own\":{}", body, same, quote(&before)))
}

fn load(live: &mut Live, text: &str) -> Result<String, String> {
    let state = State::try_deserialize(text).map_err(|e| format!("state: {}", e))?;
    let own = state.serialize();
    live.state = Some(state);
    live.branches.clear();
    Ok(format!("\"own\":{}", quote(&own)))
}

fn pick(live: &mut Live, index: &str, hp: &str) -> Result<String, String> {
    let index: usize = index.parse().map_err(|_| "index")?;
    let state = live.state.as_mut().ok_or("no live state")?;
    let branch = live.branches.get(index).ok_or("no branch")?;
    state.apply_instructions(&branch.instruction_list);
    let values: Vec<i16> = hp.split(',').filter_map(|v| v.parse().ok()).collect();
    if values.len() == 16 {
        for (n, side) in [&mut state.side_one, &mut state.side_two].into_iter().enumerate() {
            for (i, index) in pokemon_index_iter().enumerate() {
                side.pokemon[index].hp = values[n * 8 + i];
            }
            side.substitute_health = values[n * 8 + 6];
            if let Some(slot) = side.slot_b.as_mut() {
                slot.substitute_health = values[n * 8 + 7];
            }
        }
    }
    Ok(format!("\"own\":{}", quote(&state.serialize())))
}

fn dispatch(live: &mut Live, parts: &[&str]) -> Result<String, String> {
    match (parts[0], parts.len()) {
        ("G", 6) => {
            let mut state =
                State::try_deserialize(parts[2]).map_err(|e| format!("state: {}", e))?;
            run_on(&mut state, parts, &mut Vec::new())
        }
        ("S", 6) => step(live, parts),
        ("L", 3) => load(live, parts[2]),
        ("P", 4) => pick(live, parts[2], parts[3]),
        _ => Err("bad request".to_string()),
    }
}

fn run_on(
    state: &mut State,
    parts: &[&str],
    kept: &mut Vec<StateInstructions>,
) -> Result<String, String> {
    let (o1, o2) = get_all_side_options(state);
    let s1: Vec<String> = o1
        .iter()
        .map(|a| side_action_to_string(a, &state.side_one))
        .collect();
    let s2: Vec<String> = o2
        .iter()
        .map(|a| side_action_to_string(a, &state.side_two))
        .collect();
    let mut out = format!("\"o1\":{},\"o2\":{}", list(&s1), list(&s2));
    if parts[3] == "-" {
        return Ok(out);
    }
    let a1 = match side_action_from_string(parts[3], &state.side_one) {
        Ok(a) => a,
        Err(e) => return Ok(format!("{},\"aerr\":{}", out, quote(&format!("a1: {}", e)))),
    };
    let a2 = match side_action_from_string(parts[4], &state.side_two) {
        Ok(a) => a,
        Err(e) => return Ok(format!("{},\"aerr\":{}", out, quote(&format!("a2: {}", e)))),
    };
    out.push_str(&format!(
        ",\"l1\":{},\"l2\":{}",
        o1.contains(&a1),
        o2.contains(&a2)
    ));
    let before = state.serialize();
    let branch_on_damage = parts[5] == "1";
    let instructions =
        generate_instructions_from_side_actions(state, &a1, &a2, branch_on_damage);
    let mut branches = Vec::with_capacity(instructions.len());
    for branch in &instructions {
        state.apply_instructions(&branch.instruction_list);
        let after = state.serialize();
        state.reverse_instructions(&branch.instruction_list);
        branches.push(format!("[{},{}]", branch.percentage, quote(&after)));
    }
    let restored = state.serialize() == before;
    out.push_str(&format!(
        ",\"restored\":{},\"b\":[{}]",
        restored,
        branches.join(",")
    ));
    *kept = instructions;
    Ok(out)
}

fn main() {
    panic::set_hook(Box::new(|info| {
        if let (Some(location), Ok(mut slot)) = (info.location(), LOCATION.lock()) {
            *slot = format!("{}:{}", location.file(), location.line());
        }
    }));
    let mut live = Live::default();
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        let id = parts.get(1).copied().unwrap_or("");
        let result = panic::catch_unwind(AssertUnwindSafe(|| dispatch(&mut live, &parts)));
        let body = match result {
            Ok(Ok(body)) => body,
            Ok(Err(error)) => format!("\"err\":{}", quote(&error)),
            Err(payload) => {
                let message = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "panic".to_string());
                let location = LOCATION.lock().map(|slot| slot.clone()).unwrap_or_default();
                format!("\"panic\":{}", quote(&format!("{} @ {}", message, location)))
            }
        };
        let _ = writeln!(out, "{{\"id\":{},{}}}", quote(id), body);
        let _ = out.flush();
    }
}
