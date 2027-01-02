use poke_engine::choices::Choices;
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{PokemonMoveIndex, State};
use std::io::{Read, Write};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

fn run_with_timeout(args: &[&str], input: &str, timeout: Duration) -> (ExitStatus, String, String) {
    let (status, stdout, stderr) = run_with_bytes(args, input.as_bytes(), timeout);
    (
        status,
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

fn run_with_bytes(
    args: &[&str],
    input: &[u8],
    timeout: Duration,
) -> (ExitStatus, Vec<u8>, Vec<u8>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_poke-engine"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input).unwrap();
    drop(stdin);

    let mut stdout_pipe = child.stdout.take().unwrap();
    let mut stderr_pipe = child.stderr.take().unwrap();
    let stdout_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut buf);
        buf
    });
    let stderr_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr_pipe.read_to_end(&mut buf);
        buf
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait().unwrap() {
            Some(status) => break status,
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                panic!("poke-engine did not exit within {:?}", timeout);
            }
            None => thread::sleep(Duration::from_millis(20)),
        }
    };

    (
        status,
        stdout_handle.join().unwrap(),
        stderr_handle.join().unwrap(),
    )
}

fn state_for_moves(hp_one: i16, hp_two: i16, move_one: Choices, move_two: Choices) -> State {
    let mut state = State::default();
    for (side, hp, mv, speed) in [
        (&mut state.side_one, hp_one, move_one, 300),
        (&mut state.side_two, hp_two, move_two, 200),
    ] {
        let active = side.get_active();
        active.id = PokemonName::PIKACHU;
        active.hp = hp;
        active.maxhp = 300;
        active.attack = 300;
        active.defense = 300;
        active.speed = speed;
        active.replace_move(PokemonMoveIndex::M0, mv);
    }
    state
}

fn serialized_lines(stdout: &str, expected: &str) -> usize {
    stdout.matches(expected).count()
}

fn has_serialized_output(stdout: &str, expected: &str) -> bool {
    let prompt_line = format!("> {}", expected);
    stdout
        .lines()
        .any(|line| line == expected || line == prompt_line)
}

#[test]
fn repl_exits_zero_on_eof_and_keeps_session_open_on_empty_line() {
    let default_serialized = State::default().serialize();
    let timeout = Duration::from_secs(5);

    let (status, stdout, _) = run_with_timeout(&[], "ser\n", timeout);
    assert_eq!(status.code(), Some(0), "{}", stdout);
    assert_eq!(
        serialized_lines(&stdout, &default_serialized),
        1,
        "{}",
        stdout
    );

    let (status, stdout, _) = run_with_timeout(&[], "\n\nser\n", timeout);
    assert_eq!(status.code(), Some(0), "{}", stdout);
    assert_eq!(
        serialized_lines(&stdout, &default_serialized),
        1,
        "{}",
        stdout
    );

    let (status, stdout, _) = run_with_timeout(&[], "", timeout);
    assert_eq!(status.code(), Some(0), "{}", stdout);
}

#[test]
fn repl_state_command_clears_history_and_generated_instructions() {
    let state_a = state_for_moves(300, 300, Choices::TACKLE, Choices::TACKLE).serialize();
    let state_b = state_for_moves(1, 10, Choices::SPLASH, Choices::SPLASH).serialize();
    let timeout = Duration::from_secs(5);

    let pop_input = format!(
        "s {}\ng tackle tackle\na 0\ns {}\np\nser\n",
        state_a, state_b
    );
    let (status, stdout, _) = run_with_timeout(&[], &pop_input, timeout);
    assert_eq!(status.code(), Some(0), "{}", stdout);
    assert!(
        stdout.contains("Applied instructions at index 0"),
        "{}",
        stdout
    );
    assert!(stdout.contains("No instructions to pop"), "{}", stdout);
    assert!(
        !stdout.contains("Popped last applied instructions"),
        "{}",
        stdout
    );
    assert!(has_serialized_output(&stdout, &state_b), "{}", stdout);

    let apply_input = format!("s {}\ng tackle tackle\ns {}\na 0\nser\n", state_a, state_b);
    let (status, stdout, _) = run_with_timeout(&[], &apply_input, timeout);
    assert_eq!(status.code(), Some(0), "{}", stdout);
    assert!(
        !stdout.contains("Applied instructions at index 0"),
        "{}",
        stdout
    );
    assert!(
        stdout.contains("Usage: apply <instruction index>"),
        "{}",
        stdout
    );
    assert!(has_serialized_output(&stdout, &state_b), "{}", stdout);

    let invalid_preserves_pop = format!(
        "s {}\ng tackle tackle\na 0\ns not-a-valid-state\np\nser\n",
        state_a
    );
    let (status, stdout, _) = run_with_timeout(&[], &invalid_preserves_pop, timeout);
    assert_eq!(status.code(), Some(0), "{}", stdout);
    assert!(stdout.contains("Invalid state:"), "{}", stdout);
    assert!(
        stdout.contains("Popped last applied instructions"),
        "{}",
        stdout
    );
    assert!(has_serialized_output(&stdout, &state_a), "{}", stdout);

    let invalid_preserves_generated = format!(
        "s {}\ng tackle tackle\ns not-a-valid-state\na 0\np\nser\n",
        state_a
    );
    let (status, stdout, _) = run_with_timeout(&[], &invalid_preserves_generated, timeout);
    assert_eq!(status.code(), Some(0), "{}", stdout);
    assert!(stdout.contains("Invalid state:"), "{}", stdout);
    assert!(
        stdout.contains("Applied instructions at index 0"),
        "{}",
        stdout
    );
    assert!(
        stdout.contains("Popped last applied instructions"),
        "{}",
        stdout
    );
    assert!(has_serialized_output(&stdout, &state_a), "{}", stdout);
}

#[test]
fn cli_global_state_option_works_before_and_after_subcommand() {
    let serialized = state_for_moves(300, 300, Choices::TACKLE, Choices::TACKLE).serialize();
    let timeout = Duration::from_secs(5);

    let (before_status, before_out, before_err) = run_with_timeout(
        &[
            "--state",
            &serialized,
            "generate-instructions",
            "-o",
            "tackle",
            "-t",
            "tackle",
        ],
        "",
        timeout,
    );
    let (after_status, after_out, after_err) = run_with_timeout(
        &[
            "generate-instructions",
            "--state",
            &serialized,
            "-o",
            "tackle",
            "-t",
            "tackle",
        ],
        "",
        timeout,
    );
    let (short_before_status, short_before_out, _) = run_with_timeout(
        &[
            "-s",
            &serialized,
            "generate-instructions",
            "-o",
            "tackle",
            "-t",
            "tackle",
        ],
        "",
        timeout,
    );
    let (short_after_status, short_after_out, _) = run_with_timeout(
        &[
            "generate-instructions",
            "-s",
            &serialized,
            "-o",
            "tackle",
            "-t",
            "tackle",
        ],
        "",
        timeout,
    );
    assert_eq!(before_status.code(), Some(0), "{}", before_err);
    assert_eq!(after_status.code(), Some(0), "{}", after_err);
    assert_eq!(short_before_status.code(), Some(0));
    assert_eq!(short_after_status.code(), Some(0));
    assert!(before_out.contains("StateInstruction:"), "{}", before_out);
    assert_eq!(before_out, after_out);
    assert_eq!(before_out, short_before_out);
    assert_eq!(before_out, short_after_out);

    let (dmg_before_status, dmg_before_out, _) = run_with_timeout(
        &[
            "--state",
            &serialized,
            "calculate-damage",
            "-o",
            "tackle",
            "-t",
            "tackle",
        ],
        "",
        timeout,
    );
    let (dmg_after_status, dmg_after_out, _) = run_with_timeout(
        &[
            "calculate-damage",
            "--state",
            &serialized,
            "-o",
            "tackle",
            "-t",
            "tackle",
        ],
        "",
        timeout,
    );
    assert_eq!(dmg_before_status.code(), Some(0));
    assert_eq!(dmg_after_status.code(), Some(0));
    assert_eq!(dmg_before_out, dmg_after_out);

    let (em_before_status, em_before_out, _) = run_with_timeout(
        &["--state", &serialized, "expectiminimax", "-d", "1"],
        "",
        timeout,
    );
    let (em_after_status, em_after_out, _) = run_with_timeout(
        &["expectiminimax", "--state", &serialized, "-d", "1"],
        "",
        timeout,
    );
    assert_eq!(em_before_status.code(), Some(0));
    assert_eq!(em_after_status.code(), Some(0));
    assert_eq!(em_before_out, em_after_out);

    let (missing_status, _, missing_err) = run_with_timeout(
        &["generate-instructions", "-o", "tackle", "-t", "tackle"],
        "",
        timeout,
    );
    assert!(!missing_status.success());
    assert!(missing_err.contains("--state"), "{}", missing_err);

    let (missing_em_status, _, missing_em_err) =
        run_with_timeout(&["expectiminimax", "-d", "1"], "", timeout);
    assert!(!missing_em_status.success());
    assert!(missing_em_err.contains("--state"), "{}", missing_em_err);

    let (repl_status, repl_out, repl_err) =
        run_with_timeout(&["--state", &serialized], "ser\n", timeout);
    assert_eq!(repl_status.code(), Some(0), "{}", repl_err);
    assert_eq!(serialized_lines(&repl_out, &serialized), 1, "{}", repl_out);
}

#[test]
fn cli_state_and_action_errors_use_stderr_and_keep_stdout_empty() {
    let timeout = Duration::from_secs(5);
    let (status, stdout, stderr) = run_with_timeout(
        &[
            "generate-instructions",
            "-s",
            "basura",
            "-o",
            "tackle",
            "-t",
            "tackle",
        ],
        "",
        timeout,
    );
    assert_eq!(status.code(), Some(1));
    assert!(stdout.is_empty(), "{}", stdout);
    assert!(stderr.starts_with("Invalid state:"), "{}", stderr);

    let serialized = state_for_moves(300, 300, Choices::TACKLE, Choices::SPLASH).serialize();
    let (status, stdout, stderr) = run_with_timeout(
        &[
            "generate-instructions",
            "-s",
            &serialized,
            "-o",
            "notamove",
            "-t",
            "splash",
        ],
        "",
        timeout,
    );
    assert_eq!(status.code(), Some(1));
    assert!(stdout.is_empty(), "{}", stdout);
    assert!(
        stderr.contains("Invalid move choice for side one: notamove"),
        "{}",
        stderr
    );

    let (status, stdout, stderr) = run_with_timeout(
        &[
            "generate-instructions",
            "-s",
            &serialized,
            "-o",
            "tackle",
            "-t",
            "notamove",
        ],
        "",
        timeout,
    );
    assert_eq!(status.code(), Some(1));
    assert!(stdout.is_empty(), "{}", stdout);
    assert!(
        stderr.contains("Invalid move choice for side two: notamove"),
        "{}",
        stderr
    );

    let (status, stdout, stderr) = run_with_timeout(
        &[
            "generate-instructions",
            "-s",
            &serialized,
            "-o",
            "tackle",
            "-t",
            "splash",
        ],
        "",
        timeout,
    );
    assert_eq!(status.code(), Some(0));
    assert!(stdout.contains("StateInstruction:"), "{}", stdout);
    assert!(stderr.is_empty(), "{}", stderr);
}

#[test]
fn repl_continues_after_invalid_utf8_line_and_exits_zero_on_eof() {
    let default_serialized = State::default().serialize();
    let timeout = Duration::from_secs(5);
    let mut input = vec![0xff, b'\n'];
    input.extend_from_slice(b"ser\n");
    let (status, stdout, stderr) = run_with_bytes(&[], &input, timeout);
    let stdout = String::from_utf8_lossy(&stdout);
    let stderr = String::from_utf8_lossy(&stderr);
    assert_eq!(status.code(), Some(0), "{}", stdout);
    assert!(stdout.contains("Error reading input:"), "{}", stdout);
    assert_eq!(
        serialized_lines(&stdout, &default_serialized),
        1,
        "{}",
        stdout
    );
    assert!(stderr.is_empty(), "{}", stderr);
}

#[cfg(unix)]
#[test]
fn repl_exits_nonzero_on_persistent_read_error() {
    use std::fs::File;

    let stdin = File::open(".").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_poke-engine"))
        .stdin(Stdio::from(stdin))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout_pipe = child.stdout.take().unwrap();
    let mut stderr_pipe = child.stderr.take().unwrap();
    let stdout_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut buf);
        buf
    });
    let stderr_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr_pipe.read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        match child.try_wait().unwrap() {
            Some(status) => break status,
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                panic!("poke-engine did not exit after a persistent read error");
            }
            None => thread::sleep(Duration::from_millis(20)),
        }
    };
    let stdout = String::from_utf8_lossy(&stdout_handle.join().unwrap()).into_owned();
    let stderr = String::from_utf8_lossy(&stderr_handle.join().unwrap()).into_owned();
    assert_eq!(status.code(), Some(1), "{}", stdout);
    assert_eq!(
        stdout.matches("Error reading input:").count(),
        1,
        "{}",
        stdout
    );
    assert!(stderr.is_empty(), "{}", stderr);
}
