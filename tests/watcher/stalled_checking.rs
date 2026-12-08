//! A task stuck in the board's check: a step of its finish before the review hangs for `stall.after`. An automation that
//! waits for a stall and a coordinator on autopilot hear of it once and its row says so; a reviewer that started makes
//! no such stall, and the mark goes when the stage changes.
use crate::common;
use common::pilot::{ok, pilot_world, prompts_of, proj, record};
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::{cell::RefCell, rc::Rc};
use sw::automations::list::{self as l, Add};
use sw::automations::triggers::parse_event;
use sw::json::*;
use sw::store::automations::{events_seen, firings_of};
use sw::usage::words::hm;

const MIN: i64 = 60_000;

/// An automation that waits for a stall of any task of the repo.
fn on_stall(w: &World) -> String {
    l::add(Add { name: "Look at a stall", prompt: "See why it stopped.", trigger: Some(parse_event("stalled", false).unwrap()), repo: "", folder: &w.root, settings: Obj::new(), research: None }).unwrap().t("id")
}
fn stalls_of(a: &str, id: &str) -> usize { firings_of(a).iter().filter(|f| f.s("what").starts_with(&format!("{id} "))).count() }
/// What the keeper's looks do each second for the automations and the coordinators on autopilot: a few, seconds apart,
/// so one skipped (a look of the test before, just then) is caught up. The jobs a firing starts (an agent put on the task
/// it made) are dropped: what they do is not what is tested here; a wake's (`coordinator`) and the task's own are kept.
fn looks(socket: &str, id: &str) {
    for _ in 0..3 {
        sw::automations::tick::automations_tick(sw::clock::now());
        sw::autopilot::tick::autopilot_tick(socket, sw::clock::now());
        sw::runner::JOBS.with(|j| j.borrow_mut().retain(|(job, jid, _)| job == "coordinator" || jid == id));
        sw::clock::advance(3000);
    }
}
/// The keeper's whole tick, then the jobs it started (a wake typed in).
fn pilot_keeper(w: &World) {
    for _ in 0..1_000_000 { if sw::keeper::tick_once(&w.socket, true).is_some() { break; } std::thread::yield_now(); }
    common::pilot::drain();
}
fn lock(id: &str) -> PathBuf {
    let tree = PathBuf::from(task(id).t("worktree"));
    let file = tree.join(git(&tree, &["rev-parse", "--git-path", "index.lock"]));
    std::fs::write(&file, "").unwrap();
    file
}
/// `settle`, with the worktree's index locked just as the agent's turn ends: the finish's commit waits for it, still in
/// the check, and `held` happens at each of its waits (with how many came before).
fn settle_held(id: &str, held: impl Fn(&Path, usize) + 'static) -> Obj {
    let made: Rc<RefCell<Option<PathBuf>>> = Rc::default();
    let n = Rc::new(RefCell::new(0));
    { let made = made.clone(); sw::clock::meanwhile(move || if let Some(f) = made.borrow().as_ref() { let k = *n.borrow(); *n.borrow_mut() += 1; held(f, k) }); }
    for _ in 0..12 {
        flush();
        sw::runner::drain_jobs(&|job, jid, extra| { if job == "finish" && made.borrow().is_none() { *made.borrow_mut() = Some(lock(id)); } sw::jobs::run_job(job, jid, extra); flush(); });
        if made.borrow().is_some() { break; }
        let t = task(id);
        if t.at("link").b("pane") { sw::hook::on_pane(&sw::herdr::cli::current_socket(), t.at("link").s("pane")); }
    }
    assert!(made.borrow().is_some(), "the agent's turn ended");
    settle(id)
}
/// What a look found while the finish was held.
struct Seen { stage: String, since: i64, now: i64, marks: Vec<String>, note: String, firings: usize }

#[test]
fn a_finish_step_that_hangs_past_stall_after_gives_one_mark_and_one_wake_and_the_mark_goes_with_its_stage() {
    let w = pilot_world();
    let co = proj(&w);
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "1m", "--autopilot.when", "stalled"]);
    pilot_keeper(&w); pilot_keeper(&w);
    assert_eq!(prompts_of(&w, &co).len(), 1, "the wake of turning on");
    let a = on_stall(&w);
    // the agent leaves its work uncommitted: the finish commits it, and waits while another Git process holds the index
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "note": "Did v1." }] }));
    let id = sw::autopilot::add::add(&co, &w.root, "Its own", Default::default(), &[], false).unwrap().task.t("id");
    delegate(&id);
    let seen: Rc<RefCell<Vec<Seen>>> = Rc::default();
    let held = { let (id, a, socket, seen) = (id.clone(), a.clone(), w.socket.clone(), seen.clone()); move |lock: &Path, n: usize| {
        // twenty-one minutes in the check at its first wait, ten more at its second; then the lock goes
        sw::clock::advance(if n == 0 { 21 * MIN } else { 10 * MIN });
        let (t, now) = (task(&id), sw::clock::now());
        let (marks, note) = (sw::stalled::marks(&t, now), row(&id).t("note"));
        looks(&socket, &id);
        seen.borrow_mut().push(Seen { stage: t.t("stage"), since: t.i("at"), now, marks, note, firings: stalls_of(&a, &id) });
        if n == 1 { let _ = std::fs::remove_file(lock); }
    }};
    let t = settle_held(&id, held);
    assert_ne!(t.s("stage"), "checking", "{} {}", t.s("msg"), t.at("failure"));
    let seen = seen.borrow();
    assert_eq!(seen.len(), 2, "two waits, then it committed");
    let (first, since) = (&seen[0], seen[0].since);
    assert_eq!(first.stage, "checking");
    assert_eq!(first.marks, [format!("stalled:checking:{since}:{}", since + 20 * MIN)]);
    assert_eq!(first.note, format!("Checking since {}, no reviewer yet", hm(since, first.now)));
    assert_eq!(first.firings, 1, "{:?}", firings_of(&a));
    // ten minutes on, still held: the same stall, heard of no second time
    assert_eq!((seen[1].since, seen[1].marks.clone(), seen[1].firings), (since, first.marks.clone(), 1));
    // the wake the stall queued is typed in: one, in its words
    pilot_keeper(&w);
    let said = prompts_of(&w, &co);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[1].starts_with(&format!("Autopilot: {} has been checking since {}, no reviewer yet", short(&id), hm(since, first.now))), "{}", said[1]);
    // its stage changed: the mark goes, from the task, its row and what each of them keeps as seen
    looks(&w.socket, &id);
    assert!(sw::stalled::marks(&task(&id), sw::clock::now()).is_empty(), "{:?}", task(&id));
    assert!(!row(&id).s("note").contains("no reviewer yet"), "{}", row(&id).s("note"));
    assert!(!strings(events_seen().unwrap_or_default().at(&id)).iter().any(|m| m.starts_with("stalled:")), "{:?}", events_seen());
    assert!(!strings(record(&co).at("seen").at(&id)).iter().any(|m| m.starts_with("stalled:")), "{:?}", record(&co).at("seen"));
    pilot_keeper(&w);
    assert_eq!((stalls_of(&a, &id), prompts_of(&w, &co).len()), (1, 2));
}

#[test]
fn a_reviewer_that_started_makes_no_stall_in_the_check_however_long_it_takes() {
    let w = world();
    sw::clock::set(Some(sw::clock::now()));
    let a = on_stall(&w);
    w.script(json!({ "worker": [{ "files": { "f.txt": "v1\n" }, "commit": "v1", "note": "Did v1." }], "reviewer": [{ "verdict": { "meets": true, "findings": [], "text": "Fine." } }] }));
    let id = w.add("Reviewed slowly");
    delegate(&id);
    // as the board starts the reviewer, half an hour passes
    let found: Rc<RefCell<Option<(String, Vec<String>, String)>>> = Rc::default();
    let armed = RefCell::new(false);
    for _ in 0..12 {
        flush();
        sw::runner::drain_jobs(&|job, jid, extra| {
            if job == "finish" && !*armed.borrow() {
                *armed.borrow_mut() = true;
                let (id, socket, found) = (id.clone(), w.socket.clone(), found.clone());
                w.during("agent start", move || {
                    sw::clock::advance(30 * MIN);
                    let t = task(&id);
                    *found.borrow_mut() = Some((t.t("stage"), sw::stalled::marks(&t, sw::clock::now()), row(&id).t("note")));
                    looks(&socket, &id);
                });
            }
            sw::jobs::run_job(job, jid, extra); flush();
        });
        if *armed.borrow() { break; }
        let t = task(&id);
        if t.at("link").b("pane") { on_pane(&w, t.at("link").s("pane")); }
    }
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    let (stage, marks, note) = found.borrow().clone().expect("the reviewer started");
    assert_eq!(stage, "reviewing");
    assert!(marks.is_empty(), "{marks:?}");
    assert!(!note.contains("no reviewer yet"), "{note}");
    assert_eq!(stalls_of(&a, &id), 0, "{:?}", firings_of(&a));
}

#[test]
fn a_stall_in_the_check_is_judged_off_when_its_stage_changed_and_stands_until_it_changes_again() {
    use sw::automations::events::new_events;
    let _w = world();
    let now = 100 * MIN;
    sw::clock::set(Some(now));
    let since = now - 21 * MIN;
    let t = |stage: &str, at: i64, more: serde_json::Value| { let mut o = obj(json!({ "id": "proj/1", "stage": stage, "at": at, "link": { "pane": "p1" } })); for (k, v) in obj(more) { o.put(&k, v); } o };
    let mark = format!("stalled:checking:{since}:{}", since + 20 * MIN);
    assert_eq!(sw::stalled::marks(&t("checking", since, json!({})), now), [mark.clone()]);
    assert!(sw::stalled::marks(&t("checking", now - 19 * MIN, json!({})), now).is_empty(), "not yet");
    for stage in ["reviewing", "reviewneeds", "pushing", "merging", "approval"] { assert!(sw::stalled::marks(&t(stage, since, json!({})), now).is_empty(), "{stage}"); }
    assert!(sw::stalled::marks(&t("checking", since, json!({ "host": "vm-str" })), now).is_empty(), "judged on its own machine");
    assert!(sw::stalled::marks(&t("checking", since, json!({ "attemptOf": "proj/9" })), now).is_empty(), "one attempt of several");
    assert_eq!(sw::stalled::say(&mark, now), format!("has been checking since {}, no reviewer yet", hm(since, now)));
    // heard of once; a longer stall.after since does not make it new, nor end it
    let mut before = Obj::new(); before.put("proj/1", vec!["added"]);
    let stalled = |e: &[sw::automations::events::Happened]| e.iter().filter(|x| x.event == "stalled").count();
    let (first, seen, _) = new_events(&[t("checking", since, json!({}))], Some(&before));
    assert_eq!(stalled(&first), 1);
    ok(&["set", "stall.after", "45m"]);
    let (again, seen, _) = new_events(&[t("checking", since, json!({}))], Some(&seen));
    assert_eq!(stalled(&again), 0);
    assert!(strings(seen.at("proj/1")).contains(&mark), "{seen:?}");
    // its stage changes: the mark goes; a new stretch in the check is a new stall
    let (_, seen, _) = new_events(&[t("pushing", now, json!({}))], Some(&seen));
    assert!(!strings(seen.at("proj/1")).iter().any(|m| m.starts_with("stalled:")), "{seen:?}");
    ok(&["set", "stall.after", "20m"]);
    sw::clock::set(Some(now + 30 * MIN));
    assert_eq!(stalled(&new_events(&[t("checking", now + MIN, json!({}))], Some(&seen)).0), 1);
}
