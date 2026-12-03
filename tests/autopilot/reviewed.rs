//! The wakes of a board review's end that autopilot cannot settle by itself: a review that ended with an error instead
//! of a verdict (`review timed out`) and one that passed while autopilot may not give the yes (`passed review, waits
//! for your word`), for its own tasks and for one it added in a turn of the human's (news only: no new rights). Each
//! review wakes once; only a new review round wakes again. A review that passes is a scripted reviewer's; one that
//! times out is saved as the board saves it (its waits are on the real clock: tests/review_timeout.rs).
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::{json, Value};
use sw::autopilot::record::task_rec;
use sw::coordinator::co::Co;
use sw::json::*;
use sw::store::reviews::{log_review, review_history, review_round};

/// Reviews on, and never sent back by themselves.
fn reviewed_world() -> World { pilot_world_with(json!({ "review.when": "always", "review.rounds": 0 })) }
fn on_and_quiet(w: &World, co: &Co, extra: &[&str]) {
    let mut a = vec!["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "1m", "--autopilot.startAtOnce", "no"];
    a.extend_from_slice(extra);
    ok(&a);
    tick(w); tick(w);
    assert_eq!(prompts_of(w, co).len(), 1, "{:?}", prompts_of(w, co));
}
fn last_prompt(w: &World, co: &Co) -> String { prompts_of(w, co).last().cloned().unwrap_or_default() }
fn wakes_with(w: &World, co: &Co, words: &str) -> usize { prompts_of(w, co).iter().filter(|p| p.contains(words)).count() }
/// What the task's agent and its reviewer do next; the coordinator's own steps kept.
fn agents(w: &World, worker: Value, reviewer: Value) { let mut sc = w.fake.script.borrow().clone(); sc["worker"] = worker; sc["reviewer"] = reviewer; w.script(sc); }
/// Its next review runs past `review.timeout`: a new round, saved with its error and no verdict, and the task failed
/// for it, as the board does (finish/pipeline_end.rs).
fn review_times_out(id: &str) {
    let mut t = task(id);
    let round = review_round(&t) + 1;
    t.put("reviewRound", round);
    log_review(&mut t, &json!({ "error": "review timed out after 40m (review.timeout)" }));
    sw::store::tasks::set(id, json!({ "reviewRound": round, "reviews": t.at("reviews"), "review": null, "stage": "failed", "msg": "Review failed: review timed out after 40m (review.timeout). Retry the task to review again" })).unwrap();
}
fn passes() -> Value { json!([{ "verdict": { "meets": true, "text": "Fine.", "findings": [] } }]) }
fn own_task(w: &World, co: &Co, title: &str) -> String { sw::autopilot::add::add(co, &w.root, title, Default::default(), &[], false).unwrap().task.t("id") }
/// The coordinator answers the wake of turning on, then the human's message, and is still at work in the wake after.
fn talks(w: &World) { w.script(json!({ "coordinator": [{}, { "said": "Added it." }, { "status": "working" }] })); }
/// The human asks the coordinator for a task, and it adds it from its own pane in that turn, which then ends.
fn added_in_your_turn(w: &World, co: &Co, title: &str) -> String {
    ok(&["coordinator", "tell", "--project", "proj", "add a task for the docs index"]);
    tick(w);
    in_pane(w, &pane_of(co));
    assert!(!sw::autopilot::turn::autopilot_turn(co), "the human's turn");
    let id = ok(&["add", title, "--repo", "proj"]).split(':').next().unwrap().to_string();
    in_pane(w, "");
    assert_eq!(task(&id).s("coordinator"), "project:proj");
    tick(w);
    id
}
/// Three more chances to wake, its turn ended first.
fn quiet_ticks(w: &World, co: &Co) { end_turn(w, co); for _ in 0..3 { minutes(2); tick(w); } }

#[test]
fn a_task_added_in_the_humans_turn_whose_review_timed_out_wakes_it_once_also_with_no_room_and_stays_not_its_own() {
    let w = reviewed_world();
    let co = proj(&w);
    talks(&w);
    on_and_quiet(&w, &co, &[]);
    ok(&["set", "autopilot.tasksPerDay", "0", "--project-coordinator", "proj"]);
    let id = added_in_your_turn(&w, &co, "Fix the docs index");
    review_times_out(&id);
    let t = task(&id);
    assert_eq!(review_history(&t).iter().map(|e| (e.i("round"), e.b("error"), e.at("pass").is_null())).collect::<Vec<_>>(), vec![(1, true, true)], "an error, no verdict");
    assert_eq!(sw::autopilot::care::need_of(&t, true), Some("failed"), "failed, but not its own to look after");
    minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} review timed out", short(&id)), "at today's limit all the same");
    // news for the human: it reads it and says so, and may not retry it
    assert!(task_rec(&record(&co), &id).is_none());
    assert!(ok(&["autopilot", "show", "--project", "proj"]).contains(&format!("Review ended, added in the human's turn (read it and tell the human; not yours to act on): {} (review timed out)", short(&id))));
    in_pane(&w, &pane_of(&co));
    assert!(sw::autopilot::turn::autopilot_turn(&co), "the wake's turn");
    assert!(refused(&["retry", &id]).contains("It may only retry tasks it may look after."));
    in_pane(&w, "");
    quiet_ticks(&w, &co);
    assert_eq!(wakes_with(&w, &co, "review timed out"), 1, "once: {:?}", prompts_of(&w, &co));
}

#[test]
fn a_task_of_its_own_whose_review_timed_out_says_why_beside_is_stuck_and_only_a_new_review_wakes_it_again() {
    let w = reviewed_world();
    let co = proj(&w);
    on_and_quiet(&w, &co, &["--autopilot.retries", "3"]);
    let id = own_task(&w, &co, "Its own");
    minutes(2); tick(&w);
    review_times_out(&id);
    minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {0} is stuck, {0} review timed out", short(&id)));
    quiet_ticks(&w, &co);
    assert_eq!(wakes_with(&w, &co, "review timed out"), 1, "once: {:?}", prompts_of(&w, &co));
    // retried: at work again, the same review wakes nothing
    sw::store::tasks::set(&id, json!({ "stage": "working" })).unwrap();
    for _ in 0..2 { minutes(2); tick(&w); }
    assert_eq!(wakes_with(&w, &co, "review timed out"), 1);
    // its next review times out too: a new round, one more wake
    review_times_out(&id);
    assert_eq!(review_round(&task(&id)), 2);
    minutes(2); tick(&w);
    assert_eq!(wakes_with(&w, &co, "review timed out"), 2, "{:?}", prompts_of(&w, &co));
    quiet_ticks(&w, &co);
    assert_eq!(wakes_with(&w, &co, "review timed out"), 2, "and no more");
}

#[test]
fn a_review_that_passed_while_it_may_not_say_yes_wakes_it_once_and_only_a_new_round_wakes_it_again() {
    let w = reviewed_world();
    let co = proj(&w);
    on_and_quiet(&w, &co, &[]);
    let id = own_task(&w, &co, "Its own");
    agents(&w, json!([step(1)]), passes());
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "approval");
    let words = format!("{} passed review, waits for your word", short(&id));
    minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {words}"));
    quiet_ticks(&w, &co);
    assert_eq!(wakes_with(&w, &co, &words), 1, "once: {:?}", prompts_of(&w, &co));
    // back to work on the same review, then waiting again: the same review wakes nothing
    sw::store::tasks::set(&id, json!({ "stage": "working" })).unwrap(); minutes(2); tick(&w);
    sw::store::tasks::set(&id, json!({ "stage": "approval" })).unwrap();
    for _ in 0..3 { minutes(2); tick(&w); }
    assert_eq!(wakes_with(&w, &co, &words), 1, "the same review: {:?}", prompts_of(&w, &co));
    // a new review round that passes: once more
    let mut reviews = task(&id).arr("reviews").to_vec();
    let mut again = reviews[0].clone(); again["round"] = json!(2); reviews.push(again);
    sw::store::tasks::set(&id, json!({ "reviews": reviews, "reviewRound": 2 })).unwrap();
    minutes(2); tick(&w);
    assert_eq!(wakes_with(&w, &co, &words), 2, "{:?}", prompts_of(&w, &co));
    quiet_ticks(&w, &co);
    assert_eq!(wakes_with(&w, &co, &words), 2, "and no more");
}

#[test]
fn under_approve_yes_work_landed_through_code_review_waits_for_your_word_and_work_the_board_lands_is_ready_to_approve() {
    let w = reviewed_world();
    let co = proj(&w);
    on_and_quiet(&w, &co, &["--autopilot.approve", "yes", "--autopilot.tasksAtOnce", "5"]);
    let landed = own_task(&w, &co, "Landed by the board");
    agents(&w, json!([step(1)]), passes());
    delegate(&landed);
    assert_eq!(settle(&landed).s("stage"), "approval");
    minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} is ready to approve", short(&landed)));
    end_turn(&w, &co); tick(&w);
    let on_github = own_task(&w, &co, "Reviewed on GitHub");
    agents(&w, json!([step(2)]), passes());
    delegate_with(&on_github, json!({ "merge.by": "none" }));
    let t = settle(&on_github);
    assert!(t.s("msg").starts_with("Review passed: ready for code review"), "{}", t.s("msg"));
    minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} passed review, waits for your word", short(&on_github)));
    quiet_ticks(&w, &co);
    let all = prompts_of(&w, &co).join("\n");
    assert!(!all.contains(&format!("{} passed review", short(&landed))) && !all.contains(&format!("{} is ready to approve", short(&on_github))), "{all}");
}

#[test]
fn a_task_added_in_the_humans_turn_whose_review_passed_waits_for_your_word_even_under_approve_yes_and_may_not_be_approved() {
    let w = reviewed_world();
    let co = proj(&w);
    talks(&w);
    on_and_quiet(&w, &co, &["--autopilot.approve", "yes"]);
    let id = added_in_your_turn(&w, &co, "Fix the docs index");
    agents(&w, json!([step(1)]), passes());
    delegate(&id);
    assert_eq!(settle(&id).s("stage"), "approval");
    minutes(2); tick(&w);
    assert_eq!(last_prompt(&w, &co), format!("Autopilot: {} passed review, waits for your word", short(&id)));
    assert!(ok(&["autopilot", "show", "--project", "proj"]).contains(&format!("{} (passed review, waits for your word)", short(&id))));
    in_pane(&w, &pane_of(&co));
    assert!(refused(&["approve", &id]).contains("It may say yes only for a task it may look after"));
    in_pane(&w, "");
    quiet_ticks(&w, &co);
    assert_eq!(wakes_with(&w, &co, "passed review"), 1, "once: {:?}", prompts_of(&w, &co));
}
