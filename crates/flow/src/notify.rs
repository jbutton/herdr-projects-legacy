//! Telling you that a task needs you, is ready to approve, or failed, and once that its agent is on extra usage
//! (usage/): the `board.notify` setting. `bell` rings the terminal bell where a board is open; a command is run once per
//! event, with the task's id, its title and what happened in its environment; `none` does neither.
use crate::clock::now;
use crate::json::*;
use crate::store::attempts::attempts_of;
use crate::store::settings::lookup::setting_text;
use crate::store::tasks::{update, Change};
use crate::sync::held_for_now;

/// What happened, from where the task stands; "" for a task nobody needs to hear about.
pub fn event_of(t: &Obj) -> &'static str {
    if t.b("archivedAt") { return ""; }
    let st = t.s("stage");
    let waits_window = crate::limits::run::waits_by_itself(t); // stopped for extra usage or for its run window: carried on by itself
    if crate::ask::look::holds(t) { return ""; } // its options are looked at first: you hear of it then (ask/look.rs)
    if ["asks", "reviewneeds", "plan", "pick"].contains(&st) || (st == "stopped" && t.b("limitStop") && !waits_window) || (st == "after" && t.b("afterBlocked")) || crate::usage::words::start_asks(t) { return "needs you"; }
    if st == "attempts" { return if attempts_of(t).iter().any(|c| ["asks", "reviewneeds"].contains(&c.s("stage"))) { "needs you" } else { "" }; }
    if st == "failed" || st == "nosummary" { return "failed"; }
    if st == "approval" && held_for_now(t) && !t.b("failure") && !t.b("prFailure") { return ""; } // main could not be fetched, for now: the board tries again
    if st == "approval" { return if t.b("failure") || t.b("prFailure") || t.b("syncBlocked") { "needs you" } else { "ready to approve" }; }
    if crate::usage::words::untold(t) { return crate::usage::words::EVENT; } // once per task and episode of extra usage
    ""
}
fn noted(t: &Obj, event: &str) -> bool { t.at("notice").s("event") == event && (event.is_empty() || t.at("notice").s("stage") == t.s("stage")) }
/// A task held behind main for now is passed over, its notice as it was: what it was told stays told, so the hold's end
/// (main fetched again, the same work ready to approve) is no news either.
fn passed_over(t: &Obj) -> bool { event_of(t).is_empty() && held_for_now(t) }
/// The housekeeping pass: each event is noted on its task once (`notice`), and the command is run for it.
pub fn notify_pass(tasks: &[Obj]) {
    let how = setting_text("board.notify", None);
    for seen in tasks {
        if passed_over(seen) || noted(seen, event_of(seen)) { continue; }
        let mut fresh = false;
        let Ok(t) = update(seen.s("id"), |t| {
            let ev = event_of(t);
            if passed_over(t) || noted(t, ev) { return Ok(Change::Keep); }
            t.put("notice", if ev.is_empty() { Value::Null } else { json!({ "event": ev, "stage": t.s("stage"), "at": now() }) });
            if ev == crate::usage::words::EVENT { let w = t.at("extra").at("window").clone(); t.put("extraTold", w); }
            fresh = !ev.is_empty();
            Ok(Change::Write)
        }) else { continue };
        if !fresh || how == "none" || how == "bell" { continue; }
        let env = [("HERDR_PROJECTS_ID", t.t("id")), ("HERDR_PROJECTS_TITLE", t.t("title")), ("HERDR_PROJECTS_EVENT", t.at("notice").t("event"))];
        crate::runner::detached_sh(&how, &env);
    }
}
