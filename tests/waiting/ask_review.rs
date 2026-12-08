//! A question's options checked by the reviewer before they reach you (`ask.review`, docs/question-options.md): the
//! reviewer runs in a read-only mount with your `reviewer.instructions`, the task and the question, and says which rules
//! each option keeps or breaks; the question then waits for you with that verdict beside it, nothing else changed. No
//! look under `none`, nor for a question with no options; under `usage.extra defer` it waits like a review. And a plan's
//! review is told the same rules.
use crate::common;
use common::board::open;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use sw::json::*;

const RULE: &str = "Never delete a file a user keeps their settings in.";
const Q: &str = "The old settings file is in the way. (a) remove it now (b) keep it for one more version";

fn has(text: &str, re: &str) -> bool { regex::Regex::new(re).unwrap().is_match(text) }
fn line(file: &Path, o: Value) { use std::io::Write; let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap(); writeln!(f, "{o}").unwrap(); }
fn prompt(file: &Path, at: i64, text: &str) { line(file, json!({ "type": "user", "uuid": format!("u{at}"), "timestamp": sw::clock::iso(at), "message": { "role": "user", "content": text } })); }
fn says(file: &Path, at: i64, text: &str) { line(file, json!({ "type": "assistant", "uuid": format!("a{at}"), "timestamp": sw::clock::iso(at), "message": { "id": format!("msg_{at}"), "role": "assistant", "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] } })); }
fn pane(w: &World, id: &str) {
    let p = task(id).at("link").t("pane");
    w.patch(|s| { let seq = s.i("seq") + 1; s["seq"] = json!(seq); for x in s["panes"].as_array_mut().unwrap() { if x.s("pane_id") == p { x["agent"]["status"] = json!("done"); x["agent"]["seq"] = json!(seq); x["agent"]["completion"] = json!(seq); } } });
    on_pane(w, &p);
}
fn reported(id: &str, file: &Path) { sw::turn::turn_ended(id, "agent", "tok", 0, &[json!({ "session_id": "s1", "transcript_path": file.display().to_string() }).to_string()]); }
fn reviewers(w: &World) -> usize { calls(w).iter().filter(|c| c.starts_with("tab create") && c.contains("Question review")).count() }
fn briefs(w: &World) -> Vec<String> { calls(w).into_iter().filter(|c| c.starts_with("agent prompt") && c.contains("role: reviewer.")).collect() }
fn verdict() -> Value {
    json!({ "verdict": { "text": "Removing the file breaks the repo's rule; keeping it breaks none.", "options": [
        { "option": "remove it now", "keeps": [], "breaks": [{ "rule": RULE, "proof": "grep -rn settings.json src/ shows it is read at start" }] },
        { "option": "keep it for one more version", "keeps": [{ "rule": RULE, "proof": "" }], "breaks": [] }] } })
}
fn ask_world(settings: Value) -> World {
    let w = world_with(Opts { repo: true, settings, ..Default::default() });
    unsafe { std::env::set_var("HERDR_PROJECTS_SANDBOX", "bwrap") };
    w
}
/// A task whose agent is at work, its conversation holding its first prompt from a minute ago.
fn at_work(w: &World, reviewer: Value) -> (String, PathBuf) {
    w.script(json!({ "worker": vec![json!({ "status": "working" }); 3], "reviewer": [reviewer] }));
    let id = sw::actions::filing::add(&w.root, "Move the settings", sw::actions::filing::AddOpts { description: "Move the settings to the new place.".into(), ..Default::default() }).unwrap().t("id");
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "working");
    sw::store::marks::set_token(&id, "agent", "tok", 0).unwrap();
    let file = w.base.join("conversation.jsonl");
    prompt(&file, sw::clock::now() - 60000, "Go on.");
    (id, file)
}
/// Its agent asks, from its own pane, and ends its turn: both signals of that end.
fn asks(w: &World, id: &str, file: &Path, msg: &str) -> Obj {
    sw::actions::filing::report(id, sw::actions::filing::Report { state: "blocked".into(), kind: "question".into(), msg: msg.into(), own: "agent", ..Default::default() }).unwrap();
    says(file, task(id).at("blocked").i("at") + 1, "I stopped before touching the old settings file: which way?");
    pane(w, id); reported(id, file);
    settle(id)
}
fn waits(t: &Obj, msg: &str) { assert_eq!((t.s("stage"), t.s("kind"), t.s("msg")), ("asks", "question", msg), "{}", t.at("failure")); }

#[test]
fn the_reviewer_checks_a_questions_options_against_your_rules_and_names_the_one_that_breaks_one() {
    let w = ask_world(json!({ "ask.review": "reviewer", "reviewer.instructions": RULE }));
    let (id, file) = at_work(&w, verdict());
    sw::store::tasks::patch(&id, |t| { t.put("hooked", true); }).unwrap(); // its own turn-end report starts the finish line, which looks
    assert!(sw::delegate::rules::rules(&task(&id)).contains("name each option in that one line, each with its mark"), "the agent is told how to write its options");
    let t = asks(&w, &id, &file, Q);
    waits(&t, Q);
    assert_eq!(reviewers(&w), 1);
    // It ran in a read-only mount, and was told your rules, the task, the question with its options and the agent's words.
    assert!(calls(&w).iter().any(|c| c.starts_with("pane run") && c.contains("bwrap") && c.contains("--ro-bind")), "{:?}", calls(&w));
    let b = briefs(&w).join("\n");
    for want in [RULE, "Move the settings to the new place.", Q, "- (a) remove it now", "- (b) keep it for one more version", "which way?"] { assert!(b.contains(want), "{want}: {b}"); }
    assert!(sw::ask::brief::brief(&t, Path::new("/tmp/look")).contains("save your verdict as JSON in /tmp/look/verdict.json"));
    // The verdict, beside the question: the option that breaks the rule is named, with the rule quoted.
    let a = t.at("ask");
    assert_eq!((a.i("at"), a.b("looking"), a.s("by")), (t.at("blocked").i("at"), false, "codex"));
    let d = sw::actions::finish_line::details(&id).unwrap().at("question").clone();
    assert_eq!(d["verdict"][0].s("option"), "(a) remove it now");
    assert_eq!(&d["verdict"][0]["rules"][0], &json!(format!("breaks \"{RULE}\" (grep -rn settings.json src/ shows it is read at start)")));
    assert_eq!(&d["verdict"][1]["rules"][0], &json!(format!("keeps \"{RULE}\"")));
    assert!(d.s("words").starts_with("1 option breaks a rule."), "{d}");
    // It changed nothing else: no round of reviews, nothing sent to the agent, and it is yours to answer.
    assert_eq!((t.arr("reviews").len(), t.i("reviewRound")), (0, 0));
    assert_eq!(prompts(&w, t.at("link").s("pane")).len(), 1);
    assert_eq!(sw::notify::event_of(&t), "needs you");
    let mut board = open(&w.root, 100); board.s.sel = id.clone(); board.load(); board.press(&["alt+t"]);
    let text = board.text();
    assert!(has(&text, r"Reviewer\s+1 option breaks a rule") && text.contains("✗ breaks \"Never delete a file") && text.contains("✓ keeps"), "{text}");
    // Your answer ends the question, and its look with it.
    sw::actions::talk::tell(&id, "Keep it.", false).unwrap();
    assert!(task(&id).at("ask").is_null());
    assert!(sw::actions::finish_line::details(&id).unwrap().at("question").is_null());
}

#[test]
fn ask_review_none_adds_nothing_and_a_question_with_no_options_gets_no_look() {
    let w = ask_world(json!({ "reviewer.instructions": RULE }));
    let (id, file) = at_work(&w, verdict());
    assert!(!sw::delegate::rules::rules(&task(&id)).contains("name each option"));
    let t = asks(&w, &id, &file, Q);
    waits(&t, Q);
    assert_eq!((reviewers(&w), t.at("ask").is_null()), (0, true));
    assert!(sw::actions::finish_line::details(&id).unwrap().at("question").is_null());
    // With the look on, a question that offers no choice is yours at once.
    sw::store::settings::change::set_value("ask.review", &json!("reviewer"), &sw::store::settings::lookup::Scope::you()).unwrap();
    sw::actions::talk::tell(&id, "Go on.", false).unwrap();
    prompt(&file, sw::clock::now() - 1000, "Go on.");
    let t = asks(&w, &id, &file, "Waiting for the Coordinator");
    waits(&t, "Waiting for the Coordinator");
    assert_eq!((reviewers(&w), t.at("ask").is_null()), (0, true));
    assert_eq!(sw::notify::event_of(&t), "needs you");
}

#[test]
fn an_agent_with_no_turn_end_report_of_its_own_has_its_question_looked_at_all_the_same() {
    let w = ask_world(json!({ "ask.review": "reviewer", "reviewer.instructions": RULE }));
    let (id, file) = at_work(&w, verdict());
    let f = file.display().to_string();
    sw::store::tasks::patch(&id, |t| { t.put("hooked", false); t.put("transcript", f); }).unwrap();
    sw::actions::filing::report(&id, sw::actions::filing::Report { state: "blocked".into(), kind: "question".into(), msg: Q.into(), own: "agent", ..Default::default() }).unwrap();
    // Until its look, the question does not reach you.
    assert_eq!(sw::notify::event_of(&task(&id)), "");
    says(&file, task(&id).at("blocked").i("at") + 1, "Which way?");
    pane(&w, &id);
    let t = settle(&id);
    waits(&t, Q);
    assert_eq!((reviewers(&w), t.at("ask").at("review").arr("options").len()), (1, 2));
    assert!(briefs(&w).join("\n").contains("Which way?"), "its last words, read from its conversation");
}

#[test]
fn under_usage_extra_defer_the_look_waits_for_the_reviewers_window_like_a_review() {
    use crate::usage::{at, limits, HOUR};
    let w = ask_world(json!({ "ask.review": "reviewer", "usage.extra": "defer" }));
    let (id, file) = at_work(&w, verdict());
    let t0 = sw::clock::now();
    let resets = t0 + HOUR;
    at(t0);
    let windows = vec![sw::agents::read_window::Window { name: "5h".into(), pct: 100.0, resets }, sw::agents::read_window::Window { name: "week".into(), pct: 60.0, resets: resets + 100 * HOUR }];
    sw::store::usage::fold("codex", &sw::agents::read_window::Reading { at: t0 - 60_000, extra: true, resets, windows, ..Default::default() }, t0 - 60_000);
    let t = asks(&w, &id, &file, Q);
    let ls = t.at("limitStop");
    assert_eq!((t.s("stage"), ls.s("what"), ls.s("role"), ls.s("limit")), ("stopped", "usage", "reviewer", "codex"), "{} {}", t.s("msg"), t.at("failure"));
    assert_eq!(t.s("msg"), format!("Reviewing: waiting for the usage window: resets {}", sw::usage::words::hm(resets, t0)));
    assert_eq!((reviewers(&w), sw::notify::event_of(&t)), (0, ""), "no look on extra usage, and it waits by itself");
    assert!(sw::actions::finish_line::details(&id).unwrap().at("question").s("words").contains("once the task carries on"));
    limits(&w, resets - 5000);
    assert_eq!(settle(&id).s("stage"), "stopped");
    limits(&w, resets + 1000);
    let t = settle(&id);
    waits(&t, Q);
    assert_eq!((reviewers(&w), t.at("limitStop").is_null(), t.at("ask").at("review").arr("options").len()), (1, true, 2));
}

#[test]
fn a_plans_review_is_told_the_repos_reviewer_instructions() {
    let w = ask_world(json!({ "reviewer.instructions": RULE }));
    let id = w.add("Plan it");
    let pb = sw::plan::review::plan_brief(&task(&id), Path::new("/tmp/review"));
    assert!(pb.contains("adversarial reviewer of a plan") && pb.contains("reviewer.instructions") && pb.contains(RULE), "{pb}");
    sw::store::settings::change::set_value("reviewer.instructions", &json!("none"), &sw::store::settings::lookup::Scope::task(&task(&id))).unwrap();
    assert!(!sw::plan::review::plan_brief(&task(&id), Path::new("/tmp/review")).contains(RULE));
}

#[test]
fn a_questions_options_are_read_out_of_its_one_line_in_each_way_of_marking_them() {
    let o = |m: &str| sw::ask::options::options(m).into_iter().map(|(a, b)| format!("{a}|{b}")).collect::<Vec<_>>();
    assert_eq!(o(Q), vec!["(a)|remove it now", "(b)|keep it for one more version"]);
    assert_eq!(o("Which index? (1) btree, or (2) hash. I lean to 1."), vec!["(1)|btree", "(2)|hash"]);
    assert_eq!(o("Pick one: a) squash the history, b) keep every commit; c) rebase?"), vec!["a)|squash the history", "b)|keep every commit", "c)|rebase"]);
    assert_eq!(o("Two ways: 1. move it 2. copy it"), vec!["1.|move it", "2.|copy it"]);
    assert_eq!(o("Option A: drop the column. Option B: keep it nullable."), vec!["Option A:|drop the column", "Option B:|keep it nullable"]);
    for none in ["Waiting for the Coordinator", "Should the old settings file be removed", "Need your OK for v1.2 (a)", "f(a) or f(b)?", "(b) first (c) then"] { assert!(o(none).is_empty(), "{none}: {:?}", o(none)); }
}

#[test]
fn your_reply_while_the_reviewer_still_looks_answers_the_question_and_ends_the_look() {
    let w = ask_world(json!({ "ask.review": "reviewer", "reviewer.instructions": RULE }));
    let (id, file) = at_work(&w, verdict());
    sw::store::tasks::patch(&id, |t| { t.put("hooked", true); }).unwrap();
    let i = id.clone();
    w.during("agent prompt", move || { sw::actions::talk::tell(&i, "Keep it.", false).unwrap(); });
    let t = asks(&w, &id, &file, Q);
    assert_eq!((t.s("stage"), t.at("ask").is_null(), reviewers(&w)), ("working", true, 1), "{} {}", t.s("msg"), t.at("ask"));
    assert!(prompts(&w, t.at("link").s("pane")).last().is_some_and(|p| p.contains("Keep it.")));
    assert!(calls(&w).iter().any(|c| c.starts_with("tab close")), "the reviewer's tab closes: {:?}", calls(&w));
    assert!(sw::actions::finish_line::details(&id).unwrap().at("question").is_null());
}

#[test]
fn a_reply_while_the_reviewer_looks_at_a_question_answers_it_and_is_no_chat_beside_a_review() {
    let w = ask_world(json!({}));
    w.script(json!({ "worker": [{ "status": "working" }] }));
    let id = w.add("Chat");
    delegate(&id);
    let mut t = settle(&id);
    t.put("stage", "reviewing");
    let mut beside = t.clone();
    assert_eq!(sw::flow::chat::begin(&mut beside, "board", true), sw::flow::chat::Began::During, "a review of work goes on while you chat");
    t.put("ask", json!({ "at": 1, "looking": 2 }));
    assert_eq!(sw::flow::chat::begin(&mut t, "board", true), sw::flow::chat::Began::No);
}
