//! A Monitor Claude Code starts (a command whose output lines come back to the agent as events) is the agent's own
//! work still going, as a background command is (shells.rs): a turn that ends while one watches is not the end of the
//! task's work. It ends with its command, its expiry notice, TaskStop, or its own timeout when no expiry was written;
//! the events it delivers end nothing. Shapes recorded from Claude Code 2.1.3xx on 2026-10-27 (upstream Shepherdr
//! #694, #1389).
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use sw::json::*;

fn write(file: &Path, lines: &[Value]) { std::fs::create_dir_all(file.parent().unwrap()).unwrap(); std::fs::write(file, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap(); }
/// A Monitor's result, as recorded: its id, how long it may watch, persistent or not.
fn started(at: &str, id: &str, timeout_ms: i64, persistent: bool) -> Value {
    json!({ "timestamp": at, "type": "user", "isSidechain": false,
        "message": { "role": "user", "content": [{ "tool_use_id": "toolu_x", "type": "tool_result", "content": format!("Monitor started (task {id}, timeout {timeout_ms}ms). You will be notified on each event.") }] },
        "toolUseResult": { "taskId": id, "timeoutMs": timeout_ms, "persistent": persistent } })
}
/// A notification queued into the agent's turn, with these lines inside.
fn notice(at: &str, id: &str, inner: &str) -> Value {
    json!({ "timestamp": at, "type": "queue-operation", "operation": "enqueue", "content": format!("<task-notification>\n<task-id>{id}</task-id>\n{inner}\n</task-notification>") })
}
fn event(at: &str, id: &str) -> Value { notice(at, id, "<summary>Monitor event: \"ci run\"</summary>\n<event>build 3/7 passed</event>") }
fn expiry(at: &str, id: &str) -> Value { notice(at, id, "<summary>Monitor event: \"ci run\"</summary>\n<event>[Monitor expired after 10m with no events delivered. Re-arm it if you still need the watch.]</event>") }
fn ended(at: &str, id: &str) -> Value { notice(at, id, &format!("<tool-use-id>toolu_x</tool-use-id>\n<output-file>/tmp/tasks/{id}.output</output-file>\n<status>completed</status>\n<summary>Monitor \"ci run\" stream ended</summary>")) }
fn stopped(at: &str, id: &str) -> Value {
    json!({ "timestamp": at, "type": "user", "isSidechain": false, "message": { "role": "user", "content": [{ "tool_use_id": "toolu_y", "type": "tool_result", "content": "stopped" }] },
        "toolUseResult": { "message": format!("Successfully stopped task: {id} (ci run)"), "task_id": id, "task_type": "monitor" } })
}

#[test]
fn a_monitor_is_at_work_until_its_command_ends_it_expires_or_it_is_stopped() {
    let _w = world();
    let t0 = sw::clock::now();
    let at = |ms: i64| sw::clock::iso(t0 + ms);
    let file = PathBuf::from(std::env::var("CLAUDE_CONFIG_DIR").unwrap()).join("projects").join("x").join("monitors.jsonl");
    let running = |lines: &[Value]| { write(&file, lines); sw::agents::helpers::running("claude", &file, t0) };
    // Started, and its events coming back: still watching.
    let mut lines = vec![started(&at(1000), "bkye1ep4j", 600000, false)];
    assert_eq!(running(&lines), 1);
    lines.push(event(&at(2000), "bkye1ep4j"));
    assert_eq!(running(&lines), 1);
    // Its command ended.
    lines.push(ended(&at(3000), "bkye1ep4j"));
    assert_eq!(running(&lines), 0);
    // One that expires says so in an event of its own.
    lines.push(started(&at(4000), "bj8b573yc", 600000, false));
    assert_eq!(running(&lines), 1);
    lines.push(expiry(&at(5000), "bj8b573yc"));
    assert_eq!(running(&lines), 0);
    // Stopped by the agent: TaskStop's result.
    lines.push(started(&at(6000), "b3n6fsr7j", 600000, false));
    lines.push(stopped(&at(7000), "b3n6fsr7j"));
    assert_eq!(running(&lines), 0);
    // An expiry that was never written: its own timeout ends it.
    lines.push(started(&at(8000), "bo40vkrxt", 60000, false));
    assert_eq!(running(&lines), 1);
    sw::clock::advance(8000 + 60000);
    assert_eq!(running(&lines), 0);
    // A persistent one watches until it is stopped, however long.
    lines.push(started(&at(70000), "bf52t6mww", 3600000, true));
    sw::clock::advance(5 * 3600000);
    assert_eq!(running(&lines), 1);
    lines.push(stopped(&at(80000), "bf52t6mww"));
    assert_eq!(running(&lines), 0);
}

#[test]
fn a_monitors_events_never_end_it_whatever_its_command_printed_and_an_end_written_first_holds() {
    let _w = world();
    let t0 = sw::clock::now();
    let at = |ms: i64| sw::clock::iso(t0 + ms);
    let file = PathBuf::from(std::env::var("CLAUDE_CONFIG_DIR").unwrap()).join("projects").join("x").join("monitor-words.jsonl");
    let running = |lines: &[Value]| { write(&file, lines); sw::agents::helpers::running("claude", &file, t0) };
    // The watched command printed what looks like an end: it is the event's text, not Claude Code's.
    let mut lines = vec![started(&at(1000), "bkye1ep4j", 600000, false)];
    lines.push(notice(&at(2000), "bkye1ep4j", "<summary>Monitor event: \"ci run\"</summary>\n<event><status>ok</status> and Monitor expired in the log</event>"));
    assert_eq!(running(&lines), 1);
    // The same event taken into a turn (an `attachment`) or as a message of its own ends nothing either.
    for kind in ["attachment", "user"] {
        let mut e = event(&at(3000), "bkye1ep4j");
        e["type"] = json!(kind);
        lines.push(e);
        assert_eq!(running(&lines), 1, "{kind}");
    }
    // A command that ended at once: its end was queued before the Monitor's result was written.
    let mut lines = vec![ended(&at(1000), "bfast0001"), started(&at(1001), "bfast0001", 600000, true)];
    assert_eq!(running(&lines), 0);
    lines.push(started(&at(2000), "bslow0002", 600000, false));
    assert_eq!(running(&lines), 1);
}

#[test]
fn a_monitor_held_turn_is_looked_at_again_when_its_timeout_passes_with_no_expiry_written() {
    let w = cut_world("30", json!({ "worker.agent": "claude" }));
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1.", "ends": "claude-monitor-running-made", "hook": true }] }));
    let id = w.add("Monitor timeout");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.s("msg"));
    let due = t.i("helpersDue");
    assert!(due > sw::clock::now(), "{}", t.at("helpersDue"));
    // Before its time, a tick does nothing.
    sw::keeper::tick_once(&w.socket, false);
    assert_eq!(settle(&id).s("stage"), "working");
    // The Monitor's 60 s are over, and Claude Code wrote nothing: the tick looks at the turn again, and it is the end.
    sw::clock::set(Some(due + 1000));
    sw::keeper::tick_once(&w.socket, false);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    assert!(!t.b("helpersDue"));
}
