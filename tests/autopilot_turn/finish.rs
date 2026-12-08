//! `finish` in a wake's turn: on a task it looks after whose row says Finishing, its agent at rest (the board missed
//! the end of its agent's turn); never while its agent works, nor on a chat-only task, which ends when you say so.
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::json::*;

/// Its agent at rest by herdr's word, its turn's end missed by the board: the row says "Finishing".
fn missed(w: &World, id: &str) {
    let pane = task(id).at("link").t("pane");
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!("idle"); } } });
    let now = sw::clock::now();
    sw::store::tasks::set(id, json!({ "stage": "working", "armedAt": now - 1000, "workedAt": now, "sent": null, "said": "Did the index." })).unwrap();
}

#[test]
fn finish_takes_a_task_it_looks_after_stuck_at_finishing_and_never_one_at_work_nor_a_chat() {
    let w = pilot_world();
    let _co = super::in_wake(&w, &["--autopilot.startAtOnce", "no"]);
    ok(&["add", "Mine", "--repo", "proj"]);
    let id = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == "Mine").unwrap().t("id");
    let mut sc = w.fake.script.borrow().clone(); sc["worker"] = json!([{ "status": "working" }]); w.script(sc);
    ok(&["delegate", &id]);
    settle(&id);
    assert!(refused(&["finish", &id]).contains("only while its row says Finishing"), "its agent is at work");
    missed(&w, &id);
    assert_eq!(row(&id).s("note"), "Finishing");
    // a chat-only task's end is yours
    sw::store::tasks::set(&id, json!({ "chatRun": true })).unwrap();
    assert!(refused(&["finish", &id]).contains("A chat-only task ends when the human says so"));
    sw::store::tasks::set(&id, json!({ "chatRun": false })).unwrap();
    // a task of yours: not its to finish
    in_pane(&w, "");
    let yours = w.add("Yours");
    in_pane(&w, &pane_of(&_co));
    assert!(refused(&["finish", &yours]).contains("tasks it may look after"));
    assert!(ok(&["finish", &id]).contains("finishing with what its agent said last"));
    assert_eq!(task(&id).s("stage"), "checking");
    in_pane(&w, "");
}
