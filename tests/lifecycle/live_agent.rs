//! A delegate on a task whose agent is still open applies `worker.agent` as it reads now: another model of the same
//! program restarts it in its own conversation, another program takes the task over with the hand-over prompt, and the
//! same one is simply told to continue. An agent in a turn, or one that does not end, refuses the delegate and nothing
//! changes. `show` and `details` say what the live agent runs while it is not what the setting gives.
use super::relaunch::saved;
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::actions::settings::{settings_command, Where};
use sw::agents::models::same::same_model;
use sw::json::*;
use sw::store::handovers::{handover_line, handovers};
use sw::store::settings::change::set_value;
use sw::store::settings::lookup::Scope;

/// A task whose claude agent is at rest (its turn ended: the task waits for approval), its conversation saved, on
/// `model` and with its last message as its turns said.
fn at_rest(w: &World, model: &str) -> (String, String) {
    let id = to_approval(w, "Live agent");
    sw::store::tasks::set(&id, json!({ "model": model, "said": "Did v1." })).unwrap();
    saved(&task(&id));
    let pane = task(&id).at("link").t("pane");
    (id, pane)
}
fn world_on(agent: &str) -> World { world_with(Opts { repo: true, settings: json!({ "review.when": "never", "worker.agent": agent }), ..Default::default() }) }
fn log_of(id: &str) -> String { read(&sw::store::files::dir_of(id).join("runner.log")) }
/// Its agent moves to `status` in herdr, before the board has looked.
fn status(w: &World, pane: &str, status: &str) { w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["status"] = json!(status); } } }); }
fn delegate_err(id: &str, agent: &str) -> String { sw::actions::start::delegate(id, vec![("worker.agent".into(), json!(agent))]).unwrap_err().msg }

#[test]
fn a_short_model_name_is_the_full_one_the_program_runs() {
    let _w = world();
    assert!(same_model("claude", "opus", "claude-opus-5-5"));
    assert!(same_model("claude", "sonnet[1m]", "claude-sonnet-4-5"));
    assert!(same_model("claude", "opusplan", "claude-opus-5-5"));
    assert!(same_model("claude", "claude-haiku-4-5", "claude-haiku-4-5-20251001"), "a full name with its date after it");
    assert!(!same_model("claude", "sonnet", "claude-opus-5-5"));
    assert!(!same_model("claude", "claude-opus-4-8", "claude-opus-5-5"));
    assert!(!same_model("codex", "gpt-6.1", "gpt-6.1-sol"));
    assert!(same_model("pi", "anthropic/claude-opus-5-5:high", "claude-opus-5-5"), "after a provider, before a thinking level");
    assert!(same_model("claude", "", "claude-opus-5-5") && same_model("claude", "default", "claude-opus-5-5"), "no model asks for none");
    assert!(same_model("claude", "sonnet", ""), "a model not known yet is not told apart");
}

#[test]
fn another_model_of_its_program_restarts_the_agent_in_its_own_conversation_and_the_log_says_so() {
    let w = world_on("claude/opus");
    let (id, pane) = at_rest(&w, "claude-opus-5-5");
    let session = task(&id).t("session");
    let words = "worker.agent changed: claude/claude-opus-5-5 → claude/sonnet: restarted with its conversation";
    let t = delegate_with(&id, json!({ "worker.agent": "claude/sonnet" }));
    assert!(agent_of(&w, &pane).is_null(), "ended as the delegate was made: {}", agent_of(&w, &pane));
    assert_eq!(sw::flow::live_agent::applied(&t), words, "the delegate's answer says it");
    let t = settle(&id);
    let s = super::relaunch::starts(&w);
    assert_eq!(s.len(), 2, "{s:?}");
    assert!(s[1].contains(&format!("--resume {session}")) && s[1].contains("--model sonnet") && !s[1].contains("--model opus"), "{}", s[1]);
    assert_eq!((t.t("session"), t.t("agent")), (session, "claude".to_string()));
    assert!(log_of(&id).contains(words), "{}", log_of(&id));
    let said = prompts(&w, &pane);
    assert!(said[0].starts_with("Continue where you left off."), "{said:?}");
}

#[test]
fn another_program_ends_the_agent_and_takes_the_task_over_with_the_hand_over_prompt() {
    let w = world_on("claude");
    let (id, pane) = at_rest(&w, "claude-opus-5-5");
    let session = task(&id).t("session");
    delegate_with(&id, json!({ "worker.agent": "codex" }));
    let t = settle(&id);
    assert_eq!(starts(&w), ["claude", "codex"]);
    assert_eq!((t.s("agent"), t.s("on")), ("codex", "codex"));
    assert_ne!(t.t("session"), session, "the conversation was claude's: cleared");
    assert_eq!(handovers(&t).iter().map(handover_line).collect::<Vec<_>>(), ["codex took over from claude: worker.agent now names codex"]);
    let told = prompts(&w, &pane)[0].clone();
    assert!(told.contains("You are taking this task over from another agent (claude), which could not go on: worker.agent now names codex."), "{told}");
    assert!(told.contains("Its commits on this branch so far, newest first:\n- ") && told.contains("Its last message was:\nDid v1."), "what was done, and its last message: {told}");
    assert!(log_of(&id).contains("worker.agent changed: claude/claude-opus-5-5 → codex: handed over to codex with what was done"), "{}", log_of(&id));
    assert!(!t.at("liveChange").b("handOver"), "made once");
}

#[test]
fn the_program_and_model_it_runs_already_are_simply_continued() {
    let w = world_on("claude/opus");
    let (id, pane) = at_rest(&w, "claude-opus-5-5");
    let t = delegate_with(&id, json!({}));
    assert!(!t.has("liveChange") && sw::flow::live_agent::applied(&t).is_empty(), "{}", t.at("liveChange"));
    assert_eq!(sw::flow::live_agent::live_line(&task(&id)), "");
    settle(&id);
    assert_eq!(starts(&w), ["claude"], "nothing restarts");
    let said = prompts(&w, &pane);
    assert!(said.last().unwrap().starts_with("Continue this task."), "{said:?}");
    assert!(!log_of(&id).contains("worker.agent changed"), "{}", log_of(&id));
}

#[test]
fn an_agent_in_a_turn_or_one_that_does_not_end_refuses_the_delegate_and_nothing_changes() {
    let w = world_on("claude/opus");
    let (id, pane) = at_rest(&w, "claude-opus-5-5");
    let before = task(&id);
    // you typed in its terminal, and the board has not looked yet
    status(&w, &pane, "working");
    assert_eq!(delegate_err(&id, "claude/sonnet"), format!("{id}: its agent is working on claude claude-opus-5-5; stop it, then delegate again"));
    assert_eq!(task(&id), before);
    assert_eq!(agent_of(&w, &pane).s("status"), "working", "left at its work");
    // at rest, and its program does not end
    status(&w, &pane, "done");
    w.patch(|s| s["processInfoFails"] = json!(true));
    assert_eq!(delegate_err(&id, "codex"), format!("{id}: its agent (claude claude-opus-5-5) did not end; nothing changed"));
    assert_eq!(task(&id), before);
    assert!(agent_of(&w, &pane).is_object(), "still there");
    assert!(!log_of(&id).contains("worker.agent changed"));
}

#[test]
fn show_and_details_say_what_the_live_agent_runs_only_while_the_setting_gives_another() {
    let w = world_on("claude/opus");
    let (id, _) = at_rest(&w, "claude-opus-5-5");
    let show = || settings_command("show", &["show".into(), id.clone()], &Where { task: None, repo: None, automation: None, coord: None }, None).unwrap();
    let under = |text: &str| { let l: Vec<&str> = text.lines().collect(); l.iter().position(|x| x.contains(" worker.agent ")).map(|i| l[i + 1].trim().to_string()).unwrap_or_default() };
    let details = || sw::actions::finish_line::details(&id).unwrap();
    let (v, text) = show();
    assert!(!text.contains("its live agent") && v.at("liveAgent").is_null(), "{text}");
    assert_eq!(details().at("liveAgent"), &Value::Null);
    // its setting changes under it: another model, then another program
    let line = "its live agent runs claude claude-opus-5-5; the setting applies when it next starts (a delegate restarts it)";
    for agent in ["claude/sonnet", "codex"] {
        set_value("worker.agent", &json!(agent), &Scope::task(&task(&id))).unwrap();
        let (v, text) = show();
        assert_eq!((under(&text), v.s("liveAgent")), (line.to_string(), line), "{text}");
        assert_eq!(details().s("liveAgent"), line);
    }
    // a pane herdr restored with a bare --resume runs the program's own default, not the model the setting names
    set_value("worker.agent", &json!("claude/opus"), &Scope::task(&task(&id))).unwrap();
    sw::store::tasks::set(&id, json!({ "model": "claude-sonnet-4-5" })).unwrap();
    assert_eq!(details().s("liveAgent"), "its live agent runs claude claude-sonnet-4-5; the setting applies when it next starts (a delegate restarts it)");
    // the model of an error's message is no model: not told apart
    sw::store::tasks::set(&id, json!({ "model": "<synthetic>" })).unwrap();
    assert_eq!(details().at("liveAgent"), &Value::Null);
}
