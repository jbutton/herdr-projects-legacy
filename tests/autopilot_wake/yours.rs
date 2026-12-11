//! A coordinator on autopilot and the questions of your tasks (`autopilot.answerYours`): with `yes`, a wake's turn,
//! and the turns after it until you type, may `tell` a task of yours in its area that waits with a question and
//! `describe` it, each kept on the task as autopilot's (`details`); never a permission or approval prompt, and nothing
//! else of yours. With `no` every such command is refused as before, and the refusal names the setting. Its own tasks
//! are the same either way. `autopilot show` says it, and the setting is the human's: a coordinator's own, never a
//! task's or a repo's, and never set by a task's agent or in a wake.
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::{json, Value};
use sw::coordinator::co::Co;
use sw::json::*;

/// The turns after a wake: a helper's news, then your message.
mod after;

/// The states a task is put in, each by name.
fn states() -> Vec<(&'static str, Value)> {
    vec![
        ("question", json!({ "stage": "asks", "kind": "question", "msg": "Which index?" })),
        ("permission prompt", json!({ "stage": "asks", "kind": "permission", "msg": "Allow rm -rf build?" })),
        ("approval", json!({ "stage": "approval", "kind": "permission", "msg": "Ready to merge" })),
        ("working", json!({ "stage": "working", "kind": null, "msg": "" })),
        ("to do", json!({ "stage": "todo", "kind": null, "msg": "" })),
        ("done", json!({ "stage": "done", "kind": null, "msg": "" })),
    ]
}
const COMMANDS: [&str; 5] = ["tell", "describe", "approve", "retry", "stop"];
fn args<'a>(cmd: &'a str, id: &'a str) -> Vec<&'a str> {
    match cmd { "tell" => vec![cmd, id, "Use the new index."], "describe" => vec![cmd, id, "Rebuild the docs index."], _ => vec![cmd, id] }
}
/// What the board says to a command before it runs, as from whoever's pane is set: "ok", or why it is refused.
pub fn verdict(a: &[&str]) -> String {
    let p = sw::cli::flags::parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    match sw::autopilot::allow::guard(&p.pos[0], &p.pos, &p.flags, None) { Ok(_) => "ok".into(), Err(e) => e.msg }
}
/// Each command on the task in each state: (state, command, verdict).
fn matrix(id: &str) -> Vec<(String, String, String)> {
    let mut out = vec![];
    for (name, rec) in states() {
        sw::store::tasks::set(id, rec).unwrap();
        for c in COMMANDS { out.push((name.to_string(), c.to_string(), verdict(&args(c, id)))); }
    }
    out
}
fn of<'a>(m: &'a [(String, String, String)], state: &str, cmd: &str) -> &'a str { &m.iter().find(|(s, c, _)| s == state && c == cmd).unwrap().2 }
/// Its own setting, said by the human from their shell; then back in its pane.
pub fn answer_yours(w: &World, co: &Co, v: &str) {
    in_pane(w, "");
    ok(&["set", "autopilot.answerYours", v, "--project-coordinator", "proj"]);
    in_pane(w, &pane_of(co));
}
/// On, its wake typed in and its turn still going: what follows runs in its pane, in that turn.
fn in_wake(w: &World, extra: &[&str]) -> Co {
    let co = proj(w);
    let mut sc = w.fake.script.borrow().clone(); sc["coordinator"] = json!([{ "status": "working" }, { "status": "working" }, { "status": "working" }]); w.script(sc);
    let mut a = vec!["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.startAtOnce", "no"];
    a.extend_from_slice(extra);
    ok(&a); tick(w);
    in_pane(w, &pane_of(&co));
    assert!(sw::autopilot::turn::autopilot_turn(&co));
    co
}
/// A task of yours whose agent works, then reports a question.
fn yours_asking(w: &World, title: &str) -> String {
    let id = w.add(title);
    let mut sc = w.fake.script.borrow().clone(); sc["worker"] = json!([{ "status": "working" }, { "status": "working" }, { "status": "working" }]); w.script(sc);
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), kind: "question".into(), msg: "Which index: the old or the new?".into(), own: "agent", ..Default::default() }).unwrap();
    assert_eq!((task(&id).s("stage"), task(&id).s("kind")), ("asks", "question"));
    id
}

#[test]
fn a_task_of_yours_in_each_state_with_answer_yours_no_and_yes() {
    let w = pilot_world();
    let id = w.add("Yours");
    let co = in_wake(&w, &[]);
    let no = matrix(&id);
    answer_yours(&w, &co, "yes");
    let yes = matrix(&id);
    in_pane(&w, "");
    for (state, _) in states() {
        // `no`: all refused; tell and describe name the setting that would allow them
        for c in ["tell", "describe"] {
            let r = of(&no, state, c);
            assert!(r.starts_with(&format!("Refused in an autopilot wake: {c} proj/1.")) && r.contains("autopilot.answerYours yes would allow it"), "{state} {c}: {r}");
        }
        assert!(of(&no, state, "approve").contains("autopilot.approve yes would allow it"), "{state}");
        assert!(of(&no, state, "retry").contains("It may only retry tasks it may look after."), "{state}");
        assert!(of(&no, state, "stop").contains("It may stop or archive only the tasks it added."), "{state}");
        // `yes`: tell and describe only while its agent waits with a question; nothing else changes
        let asks = state == "question";
        assert_eq!(of(&yes, state, "tell") == "ok", asks, "{state}: {}", of(&yes, state, "tell"));
        assert_eq!(of(&yes, state, "describe") == "ok", asks, "{state}: {}", of(&yes, state, "describe"));
        if !asks {
            assert!(of(&yes, state, "tell").contains("It may only answer an agent that waits with a question, never a permission or approval prompt."), "{state}");
            assert!(of(&yes, state, "describe").contains("only while its agent waits with a question, never at a permission or approval prompt"), "{state}");
            assert!(!of(&yes, state, "tell").contains("answerYours"), "{state}: the setting is on already");
        }
        for c in ["approve", "retry", "stop"] { assert_eq!(of(&yes, state, c), of(&no, state, c), "{state} {c}"); }
    }
}

#[test]
fn its_own_task_is_the_same_whatever_answer_yours_says() {
    let w = pilot_world();
    let co = in_wake(&w, &[]);
    ok(&["add", "Mine", "--repo", "proj"]);
    let id = sw::store::tasks::list(Default::default()).into_iter().find(|t| t.s("title") == "Mine").unwrap().t("id");
    let no = matrix(&id);
    answer_yours(&w, &co, "yes");
    let yes = matrix(&id);
    in_pane(&w, "");
    assert_eq!(no, yes);
    // what it may do with its own: answer its question, describe it, retry it, stop it unless it waits for your yes
    for (state, _) in states() {
        assert_eq!(of(&no, state, "tell") == "ok", state == "question", "{state}: {}", of(&no, state, "tell"));
        assert_eq!(of(&no, state, "describe"), "ok", "{state}");
        assert!(of(&no, state, "approve").contains("autopilot.approve yes would allow it"), "{state}");
        assert_eq!(of(&no, state, "retry"), "ok", "{state}");
        assert_eq!(of(&no, state, "stop") == "ok", state != "approval", "{state}: {}", of(&no, state, "stop"));
    }
}

#[test]
fn with_yes_its_answer_reaches_your_tasks_agent_and_your_task_keeps_it_as_autopilots() {
    let w = pilot_world();
    let id = yours_asking(&w, "Rebuild the docs index");
    let pane = task(&id).at("link").t("pane");
    let co = in_wake(&w, &[]);
    assert!(refused(&["tell", &id, "Use the new index."]).contains("autopilot.answerYours yes would allow it"));
    let show = ok(&["autopilot", "show", "--project", "proj"]);
    assert!(show.contains("May touch: only its own tasks\n") && !show.contains("wait with a question"), "{show}");
    answer_yours(&w, &co, "yes");
    let show = ok(&["autopilot", "show", "--project", "proj"]);
    assert!(show.contains("May touch: its own tasks, and answers the questions of your tasks"), "{show}");
    assert!(show.contains(&format!("The human's tasks that wait with a question (autopilot.answerYours yes: yours to answer once decided; re-read each first, then tell the human in one line what you sent): {}", short(&id))), "{show}");
    assert!(ok(&["describe", &id, "Rebuild the docs index from the new one."]).contains("updated (description)"));
    ok(&["tell", &id, "Use the new index."]);
    assert!(prompts(&w, &pane).iter().any(|p| p.contains("Use the new index.")), "{:?}", prompts(&w, &pane));
    // its agent went back to work: no question to answer now
    sw::store::tasks::set(&id, json!({ "stage": "working", "kind": null })).unwrap();
    assert!(refused(&["tell", &id, "And the other one."]).contains("waits with a question"));
    assert!(refused(&["approve", &id]).contains("autopilot.approve yes would allow it"));
    assert!(refused(&["stop", &id]).contains("only the tasks it added"));
    in_pane(&w, "");
    // `details`: each, as autopilot's, oldest first
    let d = sw::actions::finish_line::details(&id).unwrap();
    let sent: Vec<(String, String, String)> = d.at("sentByAutopilot").as_array().unwrap().iter().map(|e| (e.t("sent"), e.t("by"), e.t("words"))).collect();
    let by = "the proj coordinator's autopilot".to_string();
    assert_eq!(sent, vec![("describe".into(), by.clone(), "Rebuild the docs index from the new one.".into()), ("tell".into(), by, "Use the new index.".into())]);
    assert!(ok(&["details", &id]).contains("\"sentByAutopilot\""));
    // a task nobody's autopilot spoke to has none
    let other = w.add("Untouched");
    assert!(sw::actions::finish_line::details(&other).unwrap().at("sentByAutopilot").is_null());
}

#[test]
fn with_yes_a_question_outside_its_area_or_of_another_autopilot_stays_refused() {
    let w = pilot_world();
    let co = in_wake(&w, &["--autopilot.answerYours", "yes"]);
    // your task in another repo: not its area
    let other = w.base.join("other"); std::fs::create_dir_all(&other).unwrap(); git(&other, &["init", "-q", "-b", "main"]); sw::store::repos::repo_of(&other).unwrap();
    let far = sw::actions::filing::add(&other, "Elsewhere", Default::default()).unwrap().t("id");
    sw::store::tasks::set(&far, json!({ "stage": "asks", "kind": "question", "msg": "Which?" })).unwrap();
    let r = refused(&["tell", &far, "This one."]);
    assert!(r.contains("It may only talk to the agents of tasks it may look after.") && !r.contains("answerYours"), "{r}");
    assert!(refused(&["describe", &far, "x"]).contains("It may describe only the tasks it added."));
    // the main Coordinator's autopilot task in its repo: not yours, not its own
    let mains = sw::autopilot::add::add(&Co::top(&w.socket), &w.root, "The Coordinator's", Default::default(), &[], false).unwrap().task.t("id");
    sw::store::tasks::set(&mains, json!({ "stage": "asks", "kind": "question", "msg": "Which?" })).unwrap();
    assert!(refused(&["tell", &mains, "This one."]).contains("tasks it may look after"));
    // a task of yours it started under `scope all` and left to you: not to touch
    let left = w.add("Left");
    sw::autopilot::record::change(&co, |ap, _| { sw::autopilot::record::own_task(ap, &left, "started", sw::clock::now()); sw::autopilot::record::with_task(ap, &left, |r| { r.put("left", true); }); true }).unwrap();
    sw::store::tasks::set(&left, json!({ "stage": "asks", "kind": "question", "msg": "Which?" })).unwrap();
    assert!(refused(&["tell", &left, "This one."]).contains("tasks it may look after"));
    assert!(refused(&["describe", &left, "x"]).contains("left to the human"));
    in_pane(&w, "");
}

#[test]
fn with_yes_a_chat_of_yours_at_rest_between_turns_is_no_question_to_answer() {
    let w = pilot_world();
    let mut sc = w.fake.script.borrow().clone(); sc["worker"] = json!([{ "note": "Here is how I see it.\nThree options: A, B and C." }]); w.script(sc);
    let id = sw::actions::filing::add(&w.root, "Talk the design through", sw::actions::filing::AddOpts { settings: vec![("chat.only".into(), json!(true))], ..Default::default() }).unwrap().t("id");
    delegate(&id);
    let t = settle(&id);
    assert_eq!((t.s("stage"), t.s("kind")), ("asks", "question"), "a chat rests so after its turn");
    let _co = in_wake(&w, &["--autopilot.answerYours", "yes"]);
    for a in [vec!["tell", id.as_str(), "Go with B."], vec!["describe", id.as_str(), "Settle on B."]] {
        let r = refused(&a);
        assert!(!r.contains("answerYours"), "{a:?}: no setting allows it: {r}");
    }
    assert!(!ok(&["autopilot", "show", "--project", "proj"]).contains(&short(&id)));
    in_pane(&w, "");
    assert!(sw::actions::finish_line::details(&id).unwrap().at("sentByAutopilot").is_null());
}

#[test]
fn only_the_human_sets_it_and_only_for_a_coordinator() {
    let w = pilot_world();
    let id = w.add("Yours");
    let co = proj(&w);
    assert!(refused(&["set", "autopilot.answerYours", "yes", "--task", &id]).contains("is a coordinator's setting: it cannot be set on a task"));
    assert!(refused(&["set", "autopilot.answerYours", "yes", "--repo", "proj"]).contains("is a coordinator's setting: it cannot be set for a repo"));
    assert!(refused(&["set", "autopilot.answerYours", "maybe", "--main-coordinator"]).contains("yes"));
    for flags in [vec!["--main-coordinator"], vec!["--machine-coordinator"], vec!["--project-coordinator", "proj"]] {
        let mut a = vec!["set", "autopilot.answerYours", "yes"]; a.extend(flags.iter().copied());
        ok(&a);
    }
    assert_eq!(sw::autopilot::record::words(&co, "autopilot.answerYours"), "yes");
    ok(&["unset", "autopilot.answerYours", "--project-coordinator", "proj"]); ok(&["unset", "autopilot.answerYours", "--machine-coordinator"]); ok(&["unset", "autopilot.answerYours", "--main-coordinator"]);
    assert_eq!(sw::autopilot::record::words(&co, "autopilot.answerYours"), "no", "built in: no");
    // a task's agent: never, also not through autopilot on
    let pane = to_approval(&w, "Some work");
    let pane = task(&pane).at("link").t("pane");
    in_pane(&w, &pane);
    assert!(refused(&["set", "autopilot.answerYours", "yes", "--project-coordinator", "proj"]).contains("can never switch autopilot or change a coordinator's settings"));
    assert!(refused(&["autopilot", "on", "--project", "proj", "--autopilot.answerYours", "yes"]).contains("can never switch autopilot"));
    // nor a wake's turn for itself
    in_pane(&w, "");
    let co = in_wake(&w, &[]);
    assert!(refused(&["set", "autopilot.answerYours", "yes", "--project-coordinator", "proj"]).contains("An autopilot turn cannot change settings"));
    assert!(refused(&["autopilot", "on", "--project", "proj", "--autopilot.answerYours", "yes"]).contains("cannot widen its own powers"));
    in_pane(&w, "");
    assert_eq!(sw::autopilot::record::words(&co, "autopilot.answerYours"), "no");
    let _ = id;
}

#[test]
fn its_rules_say_how_to_use_it() {
    let rules = sw::coordinator::rules_autopilot::autopilot_rules(&Co::project("/tmp/x.sock", "proj"));
    assert!(rules.contains("autopilot.answerYours yes") && rules.contains("re-read the task's latest messages") && rules.contains("tell the human in one line what you sent"), "{rules}");
    assert!(rules.contains("never answer a permission or approval prompt"), "{rules}");
}
