//! The turns after a wake: a helper's news, queued while the coordinator works, keeps the turn the wake's, and what it
//! may do to a task of yours is what the wake may; a message of yours makes the rest of it yours.
use super::{answer_yours, verdict};
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use sw::coordinator::co::Co;
use sw::json::*;

/// On, its first wake answered; then a task of yours wakes it, and its turn goes on: the wake's message is saved.
fn in_wake(w: &World) -> (Co, String) {
    let co = proj(w);
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "1m"]);
    tick(w); tick(w);
    let id = w.add("One");
    w.script(json!({ "coordinator": [{ "said": "Shall I answer it?", "status": "working" }] }));
    minutes(2); tick(w);
    assert_eq!(prompts_of(w, &co).last().unwrap(), &format!("Autopilot: {} was added", short(&id)));
    in_pane(w, &pane_of(&co));
    (co, id)
}
/// What Claude Code writes next into the coordinator's saved conversation.
fn saved(co: &Co, rows: &[Value]) {
    let c = sw::coordinator::state::get(co).unwrap();
    let file = sw::agents::talk::file_of("claude", c.so("transcript").map(std::path::Path::new), c.s("session"), &sw::coordinator::state::home(co)).unwrap();
    let mut f = std::fs::OpenOptions::new().append(true).open(file).unwrap();
    for r in rows { writeln!(f, "{r}").unwrap(); }
}
fn news(text: &str) -> Value {
    json!({ "type": "attachment", "timestamp": sw::clock::iso(sw::clock::now()), "attachment": { "type": "queued_command", "commandMode": "task-notification", "origin": { "kind": "task-notification" }, "humanTurn": true, "prompt": text } })
}
fn typed(text: &str) -> Value { json!({ "type": "user", "timestamp": sw::clock::iso(sw::clock::now()), "promptSource": "typed", "origin": { "kind": "human" }, "message": { "role": "user", "content": text } }) }

#[test]
fn after_a_helpers_news_the_turn_is_the_wakes_and_answers_your_question_only_under_yes() {
    let w = pilot_world();
    let (co, id) = in_wake(&w);
    sw::store::tasks::set(&id, json!({ "stage": "asks", "kind": "question", "msg": "Which index?" })).unwrap();
    saved(&co, &[news("<task-notification>a helper finished</task-notification>")]);
    assert!(sw::autopilot::turn::autopilot_turn(&co), "still the wake's");
    let tell = ["tell", id.as_str(), "Use the new index."];
    assert!(verdict(&tell).contains("autopilot.answerYours yes would allow it"), "{}", verdict(&tell));
    assert!(verdict(&["describe", &id, "Rebuild it."]).contains("autopilot.answerYours yes would allow it"));
    answer_yours(&w, &co, "yes");
    saved(&co, &[news("<task-notification>another helper finished</task-notification>")]);
    assert!(sw::autopilot::turn::autopilot_turn(&co), "still the wake's");
    assert_eq!(verdict(&tell), "ok");
    assert_eq!(verdict(&["describe", &id, "Rebuild it."]), "ok");
    for c in ["approve", "retry", "stop"] { assert!(verdict(&[c, &id]).starts_with("Refused in an autopilot wake"), "{c}"); }
    sw::store::tasks::set(&id, json!({ "stage": "asks", "kind": "permission", "msg": "Allow it?" })).unwrap();
    assert!(verdict(&tell).contains("never a permission or approval prompt"));
    // your message: the rest of the turn is yours, and nothing in it is refused as the wake's
    saved(&co, &[typed("leave that one, I'll look myself")]);
    assert!(!sw::autopilot::turn::autopilot_turn(&co));
    assert_eq!(verdict(&["stop", &id]), "ok");
    in_pane(&w, "");
}
