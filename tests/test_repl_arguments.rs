use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn repl_stays_open_after_invalid_command_arguments() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_poke-engine"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = concat!(
        "calculate-damage invalid tackle true\n",
        "calculate-damage tackle tackle invalid\n",
        "iterative-deepening invalid\n",
        "monte-carlo-tree-search invalid\n",
        "monte-carlo-tree-search-parallel invalid 10\n",
        "monte-carlo-tree-search-parallel 2 invalid\n",
        "monte-carlo-tree-search-parallel 0 10\n",
        "apply invalid\n",
        "apply 100\n",
        "expectiminimax invalid\n",
        "expectiminimax 1 invalid\n",
        "evaluate\n",
        "quit\n",
    );
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.matches("Usage:").count(), 11, "{}", stdout);
    assert!(stdout.contains("Evaluation:"), "{}", stdout);
}
