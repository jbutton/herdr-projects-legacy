//! A turn that ended while a helper was at work is looked at again once that helper ends by the clock alone: a Claude
//! Code Monitor that is not persistent ends at its own timeout, and its expiry is not always written, so no new turn
//! would come to say so (agents/helpers.rs `ends_by_clock`). The look is a turn-end report of the board's own, which the
//! finish runner judges as it judges the agent's. Run by whoever ticks, beside the limits'.
use crate::agents::{helpers::ends_by_clock, read_turn::Turn};
use crate::json::*;
use crate::runner::{runner_alive, spawn_runner};
use crate::store::marks::pending_events;
use crate::store::tasks::{update_wait, Change, Task};

/// On the task: when to look at its turn again.
pub const KEY: &str = "helpersDue";
/// Its turn ended with helpers at work: keep when the first of them ends by the clock, if one does.
pub fn note(t: &mut Task, kind: &str, turn: Option<&Turn>) {
    if let Some(at) = ends_by_clock(kind, turn, t.i("startedAgentAt")) { t.put(KEY, at); } else { t.del(KEY); }
}
/// Each working task whose time came gets its turn looked at again.
pub fn due_tick(rows: &[Obj], now: i64) {
    for r in rows.iter().filter(|r| r.b(KEY) && r.i(KEY) <= now && r.s("stage") == "working" && !runner_alive(r)) {
        let mut go = false;
        let _ = update_wait(r.s("id"), 2000, |t| {
            if !t.b(KEY) || t.i(KEY) > now || runner_alive(t) { return Ok(Change::Keep); }
            t.del(KEY);
            go = t.s("stage") == "working" && !t.b("archivedAt");
            if !go { return Ok(Change::Write); }
            let seq = t.i("eventSeq") + 1;
            t.put("eventSeq", seq);
            let mut events = pending_events(t);
            events.push(json!({ "at": now, "role": "agent", "round": 0, "session": t.t("session"), "file": t.t("transcript"), "error": "", "side": false, "due": true, "n": seq }));
            t.put("events", events);
            Ok(Change::Write)
        });
        if go { spawn_runner("finish", r.s("id"), &[]); }
    }
}
