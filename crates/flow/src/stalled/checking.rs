//! A task stuck in the board's check: its stage has been "checking" for `stall.after` and no reviewer has started (the
//! reviewer's start makes the stage "reviewing"). A step of the finish runner before the review that hangs (a fetch, the
//! setup, a call that never answers) leaves the task silent otherwise: `review.timeout` counts only once the reviewer
//! runs. One mark, `stalled:checking:<since>:<at>`: since when its stage is "checking" (the task's `at`, which every
//! change of stage sets), and from when it counts. It stands until the stage changes.
use super::Stall;
use crate::json::*;
use crate::store::settings::{lookup::setting_text, values::ms};
use crate::usage::words::hm;

/// Its stall in the check now, if it has one. Not of another machine's task (judged there), nor of one attempt of
/// several (none of their stalls is told).
pub fn stall(t: &Obj, now: i64) -> Option<Stall> {
    if t.b("archivedAt") || t.b("host") || t.b("attemptOf") || t.s("stage") != "checking" { return None; }
    let since = t.i("at");
    if since <= 0 { return None; }
    let after = ms(&setting_text("stall.after", Some(t)));
    if after <= 0 || now - since < after { return None; }
    Some(Stall { how: "checking", since, at: since + after })
}
/// A stall in the check stands while the task is in that same stretch of checking.
pub fn stands(t: &Obj, since: i64) -> bool { t.s("stage") == "checking" && t.i("at") == since }
/// Its words after the task's name: `has been checking since 14:05, no reviewer yet`.
pub fn say(since: i64, now: i64) -> String { format!("has been checking since {}, no reviewer yet", hm(since, now)) }
/// What its row says while it stalls there: `Checking since 14:05, no reviewer yet`.
pub fn row_line(t: &Obj, now: i64) -> Option<String> { stall(t, now).map(|s| format!("Checking since {}, no reviewer yet", hm(s.since, now))) }
