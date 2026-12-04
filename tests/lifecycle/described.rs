//! A task whose description changed while its agent was open: the next message the board delivers to that agent (the
//! continue text, the resume prompt, a tell) starts with the new description, once. A fresh start's first prompt holds
//! it as it always did, with nothing added.
use super::relaunch::{exits, saved, starts};
use crate::common;
use common::*;
use serde_json::json;
use sw::actions::filing::{describe, old_description};
use sw::json::*;

const NEWS: &str = "Your task's description changed at ";
const OLD: &str = " Its agent still has the old description: the next delegate or tell sends it the new one.";

/// A task whose agent is at rest, waiting for approval, with turns to play after it; then its description changes.
fn described(w: &World) -> (String, String) {
    w.script(json!({ "worker": [step(1), step(2), step(3)] }));
    let id = to_approval(w, "Described");
    saved(&task(&id));
    sw::clock::advance(60_000); // a while after its start
    let t = describe(&id, "Use the new endpoint.").unwrap();
    assert_eq!(old_description(&t), OLD, "its agent is open");
    (id, t.at("link").t("pane"))
}
fn quiet() -> World { world_with(Opts { repo: true, settings: json!({ "review.when": "never" }), ..Default::default() }) }

#[test]
fn describe_then_delegate_gives_the_live_agent_the_new_description_once() {
    let w = quiet();
    let (id, pane) = described(&w);
    delegate(&id);
    settle(&id);
    let last = prompts(&w, &pane).last().cloned().unwrap();
    assert!(last.starts_with(NEWS) && last.contains(". It replaces the one you started with:\n\nUse the new endpoint.\n\nContinue this task."), "{last}");
    assert_eq!(old_description(&task(&id)), "", "it has the new one");
    // the next delegate does not say it again
    delegate(&id);
    settle(&id);
    let last = prompts(&w, &pane).last().cloned().unwrap();
    assert!(last.starts_with("Continue this task.") && !last.contains(NEWS), "{last}");
}

#[test]
fn describe_then_tell_carries_it_once() {
    let w = quiet();
    let (id, pane) = described(&w);
    sw::actions::talk::reply(&id, "Also update the docs.", "you").unwrap();
    settle(&id);
    let last = prompts(&w, &pane).last().cloned().unwrap();
    assert!(last.starts_with(NEWS) && last.ends_with("It replaces the one you started with:\n\nUse the new endpoint.\n\nAlso update the docs."), "{last}");
    sw::actions::talk::reply(&id, "One more thing.", "you").unwrap();
    settle(&id);
    assert_eq!(prompts(&w, &pane).last().unwrap(), "One more thing.");
}

#[test]
fn an_agent_started_again_in_its_conversation_gets_it_in_its_resume_prompt() {
    let w = quiet();
    let (id, pane) = described(&w);
    let session = task(&id).t("session");
    exits(&w, &id);
    delegate(&id);
    settle(&id);
    let s = starts(&w);
    assert!(s.len() == 2 && s[1].contains(&format!("--resume {session}")), "{s:?}");
    let first = prompts(&w, &pane)[0].clone();
    assert!(first.starts_with(NEWS) && first.contains("Use the new endpoint.\n\nContinue where you left off."), "{first}");
    delegate(&id);
    settle(&id);
    assert!(!prompts(&w, &pane).last().unwrap().contains(NEWS), "once");
}

#[test]
fn a_fresh_start_after_describe_has_it_in_its_first_prompt_with_nothing_added() {
    let w = quiet();
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Fresh");
    let t = describe(&id, "All of it, from the start.").unwrap();
    assert_eq!(old_description(&t), "", "no agent on it yet");
    delegate(&id);
    let t = settle(&id);
    let first = prompts(&w, t.at("link").s("pane"))[0].clone();
    assert!(first.contains("All of it, from the start.") && !first.contains(NEWS), "{first}");
}
