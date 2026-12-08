//! A message of yours after the wake's own, in its turn: queued while the coordinator works, or sent at its prompt, it
//! makes the rest of that turn yours, and what runs after it is checked as yours. A helper's news is no message of
//! yours, and neither is a wake queued as a person's words (`origin.kind: human`).
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use sw::coordinator::co::Co;
use sw::json::*;

const RESTART: [&str; 4] = ["coordinator", "restart", "--project", "proj"];
/// On, its first wake answered; then a task of yours wakes it, and its turn goes on: the wake's message is saved.
fn in_wake(w: &World) -> (Co, String) {
    let co = proj(w);
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "1m"]);
    tick(w); tick(w);
    let id = w.add("One");
    w.script(json!({ "coordinator": [{ "said": "Shall I restart my chat?", "status": "working" }] }));
    minutes(2); tick(w);
    let wake = format!("Autopilot: {} was added", short(&id));
    assert_eq!(prompts_of(w, &co).last().unwrap(), &wake);
    in_pane(w, &pane_of(&co));
    (co, wake)
}
/// What Claude Code writes next into the coordinator's saved conversation.
fn saved(co: &Co, rows: &[Value]) {
    let c = sw::coordinator::state::get(co).unwrap();
    let file = sw::agents::talk::file_of("claude", c.so("transcript").map(std::path::Path::new), c.s("session"), &sw::coordinator::state::home(co)).unwrap();
    let mut f = std::fs::OpenOptions::new().append(true).open(file).unwrap();
    for r in rows { writeln!(f, "{r}").unwrap(); }
}
fn queued(prompt: &str, origin: &str, mode: &str) -> Value {
    json!({ "type": "attachment", "timestamp": sw::clock::iso(sw::clock::now()), "attachment": { "type": "queued_command", "commandMode": mode, "origin": { "kind": origin }, "humanTurn": true, "prompt": prompt } })
}
fn typed(text: &str) -> Value { json!({ "type": "user", "timestamp": sw::clock::iso(sw::clock::now()), "promptSource": "typed", "origin": { "kind": "human" }, "message": { "role": "user", "content": text } }) }

#[test]
fn a_message_of_yours_queued_after_the_wake_makes_the_rest_of_its_turn_yours() {
    let w = pilot_world();
    let (co, _) = in_wake(&w);
    assert!(refused(&RESTART).contains("Refused in an autopilot wake"));
    saved(&co, &[queued("yes", "human", "prompt")]);
    assert!(!sw::autopilot::turn::autopilot_turn(&co));
    assert!(ok(&RESTART).contains("is restarting"));
    in_pane(&w, "");
    // the wake went in all the same: it counts, and only the rest of its turn is yours
    let ap = record(&co);
    assert!(ap.at("turn").b("yours"), "{ap:?}");
    assert_eq!((ap.i("woke"), ap.arr("wakes").len()), (2, 2));
}

#[test]
fn without_a_message_of_yours_the_turn_stays_the_wakes_and_one_sent_at_its_prompt_is_yours_too() {
    let w = pilot_world();
    let (co, _) = in_wake(&w);
    // a helper's news, queued while it works, is no message of yours
    saved(&co, &[queued("<task-notification>a helper finished</task-notification>", "task-notification", "task-notification")]);
    assert!(refused(&RESTART).contains("Refused in an autopilot wake"));
    assert!(sw::autopilot::turn::autopilot_turn(&co));
    saved(&co, &[typed("go ahead")]);
    assert!(ok(&RESTART).contains("is restarting"));
    in_pane(&w, "");
}

#[test]
fn a_wake_queued_as_a_persons_words_is_no_message_of_yours() {
    let w = pilot_world();
    let (co, wake) = in_wake(&w);
    saved(&co, &[queued("Autopilot: X finished", "human", "prompt")]);
    assert!(refused(&RESTART).contains("Refused in an autopilot wake"));
    // the wake's own words queued again: the last of them is its message, and nothing of yours came after
    saved(&co, &[queued(&wake, "human", "prompt")]);
    assert!(refused(&RESTART).contains("Refused in an autopilot wake"));
    assert!(sw::autopilot::turn::autopilot_turn(&co));
    in_pane(&w, "");
}
