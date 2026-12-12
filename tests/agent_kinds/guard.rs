//! The guard on an agent's shell commands (agents/guard.rs, upstream Shepherdr #1302): a Claude agent's launch settings
//! ask it before each Bash command, and the program's `guard` answers as Claude Code's `PreToolUse` hook expects.
use crate::common;
use common::*;
use serde_json::{json, Value};

/// The program's `guard`, given one Bash call on stdin: its exit code and what it said on stderr.
fn guard(stdin: &str) -> (i32, String) {
    use std::io::Write;
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_herdr-projects")).arg("guard")
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stderr).into_owned())
}
fn bash(command: &str) -> String { json!({ "hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": { "command": command } }).to_string() }

#[test]
fn the_program_refuses_what_takes_down_every_agent_and_lets_the_rest_run() {
    let (code, said) = guard(&bash("cd /tmp && HERDR_SESSION=test herdr server stop"));
    assert_eq!(code, 2, "exit 2: Claude Code refuses the command and shows the agent why");
    assert!(said.contains("`HERDR_SESSION=test herdr server stop` would stop herdr's server") && said.contains("ask the person to run it themselves"), "{said}");
    assert_eq!(guard(&bash("pkill -f herdr-projects")).0, 2);
    assert_eq!(guard(&bash("grep -rn 'herdr server stop' docs")), (0, String::new()), "a command that only names one runs");
    assert_eq!(guard("not json").0, 0, "what it cannot read runs: the guard never stops work it cannot judge");
    assert_eq!(guard("").0, 0);
}

#[test]
fn a_claude_task_agent_and_a_coordinator_are_started_with_the_guard() {
    let w = world(); // a test world starts agents without their hooks: the launch settings are asked for here
    let h = sw::agents::adapter::Hook { shim: "/bin/my board".into(), id: "repo/1".into(), role: "agent".into(), token: "t".into(), round: 0, dir: w.base.clone() };
    let args = sw::agents::adapter::hook_args("claude", &h).unwrap().unwrap();
    let file = &args[args.iter().position(|a| a == "--settings").unwrap() + 1];
    let s: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let want = json!([{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "'/bin/my board' guard", "timeout": 10 }] }]);
    assert_eq!(s["hooks"]["PreToolUse"], want, "asked before each Bash command, and not asynchronous: it must answer before the command runs");
    // A coordinator gets the turn-end hook from no launch flag: a settings file that holds only the guard.
    let args = sw::agents::adapter::guard_args("claude", "/bin/my board", &w.base).unwrap();
    assert_eq!(args[0], "--settings");
    let s: Value = serde_json::from_str(&std::fs::read_to_string(&args[1]).unwrap()).unwrap();
    assert_eq!(s, json!({ "hooks": { "PreToolUse": want } }));
    assert!(sw::agents::adapter::guard_args("codex", "/bin/my board", &w.base).unwrap().is_empty(), "Claude Code only: a hook Codex has not seen stops it at its review screen");
}
