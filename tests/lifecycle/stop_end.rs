//! `stop` says that the agent it keeps stays open at rest; `stop --end` ends its program too and keeps its
//! conversation, so that the next delegate starts it on the settings as they are then, in that conversation.
use super::relaunch::{exits, saved, starts};
use super::stop::KEPT;
use crate::common;
use common::*;
use serde_json::json;
use sw::json::*;
use sw::store::settings::change::set_value;
use sw::store::settings::lookup::Scope;

/// A task whose agent is at work, its conversation saved: its id and its pane.
fn working(w: &World, title: &str) -> (String, String) {
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add(title);
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "working", "{}", t.at("failure"));
    saved(&t);
    (id, t.at("link").t("pane"))
}
fn quiet() -> World { world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() }) }

#[test]
fn a_stop_says_its_agent_stays_open_only_when_one_was_kept() {
    let w = quiet();
    let (id, pane) = working(&w, "Kept");
    assert_eq!(sw::actions::talk::stop(&id).unwrap().msg, KEPT);
    assert!(agent_of(&w, &pane).is_object(), "kept for a tell or a delegate");
    // its program had exited: no agent was kept, and none is named
    let (id, _) = working(&w, "Gone");
    exits(&w, &id);
    let said = sw::actions::talk::stop(&id).unwrap();
    assert_eq!((said.task.s("stage"), said.msg.as_str()), ("stopped", ""));
}

#[test]
fn stop_end_ends_its_program_and_the_next_delegate_starts_it_on_the_current_settings_in_its_conversation() {
    let w = quiet();
    let (id, pane) = working(&w, "Ended");
    let session = task(&id).t("session");
    let said = sw::actions::talk::stop_with(&id, true).unwrap();
    assert_eq!(said.msg, "Its agent (claude) was ended; the next delegate starts it with the current settings.");
    assert!(agent_of(&w, &pane).is_null(), "its program is ended: {}", agent_of(&w, &pane));
    assert_eq!((said.task.s("stage"), said.task.t("session")), ("stopped", session.clone()), "its conversation is kept");
    // the settings change meanwhile: the delegate starts it on them, through the start, not by a continue
    set_value("worker.agent", &json!("claude/sonnet"), &Scope::task(&task(&id))).unwrap();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    delegate(&id);
    let t = settle(&id);
    let s = starts(&w);
    assert_eq!(s.len(), 2, "{s:?}");
    assert!(s[1].contains(&format!("--resume {session}")) && s[1].contains("--model sonnet"), "{}", s[1]);
    let told = prompts(&w, &pane);
    assert!(told[0].starts_with("Continue where you left off.") && told.iter().all(|p| !p.contains("Continue this task.")), "{told:?}");
    assert_eq!((t.s("stage"), t.t("session")), ("working", session));
}

#[test]
fn stop_end_asked_from_another_machine_ends_its_program_too() {
    let w = quiet();
    let (id, pane) = working(&w, "Far");
    let a = sw::remote::door("do", &json!({ "action": "stop", "id": id, "end": true })).unwrap();
    assert_eq!(a.s("msg"), format!("{id}: stopped. Its agent (claude) was ended; the next delegate starts it with the current settings."));
    assert!(agent_of(&w, &pane).is_null(), "{}", agent_of(&w, &pane));
}
