//! The wakes of a board review's end that autopilot cannot settle by itself (`autopilot.when stuck`): a review that
//! ended with an error instead of a verdict (`AFS-4 review timed out`, or `AFS-4 review failed: <its error, shortened>`)
//! and one that passed while autopilot may not give the yes (`autopilot.approve no`, work that lands through code
//! review on GitHub (`merge.by none`), a change to the repo's own settings file held for you): `AFS-4 passed review,
//! waits for your word`. For a task it may look after, and for one it added in a turn of yours (asks.rs), there news
//! for you as its question is: it gives no new rights. Each is one mark of its review's round, `review:<round>:error`
//! or `review:<round>:passed`, kept while the task is still on that round, so one review wakes once and only a new
//! round wakes again. Like such a question, it goes out also with no room: the task it is about may hold the slot.
use super::care::{added_in_your_turn, held_for_you, over};
use crate::coordinator::co::Co;
use crate::json::*;
use crate::store::reviews::{passed_review, review_history};
use crate::store::titles::short_title;

const MARK: &str = "review:";
/// The round of the last review it had, with that review as its history keeps it.
fn last(t: &Obj) -> Option<(i64, Value)> { review_history(t).last().map(|e| (e.i("round"), e.clone())) }
fn round_of(mark: &str) -> Option<i64> { mark.strip_prefix(MARK)?.split(':').next()?.parse().ok() }
/// May autopilot give this task the yes itself: its own (`own`), under `autopilot.approve yes`, landed by the board and
/// not held for your own yes. Then a review that passed is `is ready to approve` (care.rs), not this.
fn may_say_yes(t: &Obj, own: bool, approve: bool) -> bool { own && approve && !crate::finish::code_review::is(t) && !held_for_you(t) }
/// Its review's mark now, when its last review ended so: with an error, or passed while it waits for a yes autopilot
/// may not give. `own`: a task it may look after; `approve`: `autopilot.approve yes`.
pub fn mark(t: &Obj, own: bool, approve: bool) -> Option<String> {
    if over(t) { return None; }
    let (round, e) = last(t)?;
    if e.b("error") { return Some(format!("{MARK}{round}:error")); }
    let passed = t.s("stage") == "approval" && passed_review(t).is_some_and(|(_, _, r)| r == round);
    (passed && !may_say_yes(t, own, approve)).then(|| format!("{MARK}{round}:passed"))
}
/// The marks of a look, with its review's mark seen before kept while the task is still on that round: one that passed
/// and went back to work on the same review (you sent its agent a word), or that autopilot may now give the yes, is
/// not heard of again when it waits once more.
pub fn with_kept(t: &Obj, mut marks: Vec<String>, had: &[String]) -> Vec<String> {
    if t.b("archivedAt") || marks.iter().any(|m| m.starts_with(MARK)) { return marks; }
    let round = last(t).map(|(r, _)| r);
    if let Some(h) = had.iter().find(|h| h.starts_with(MARK) && round_of(h) == round) { marks.push(h.clone()); }
    marks
}
/// What the wake says of it, after the task's name: `review timed out`, `review failed: <its error, shortened>`,
/// `passed review, waits for your word`.
pub fn say(t: &Obj, mark: &str) -> String {
    if mark.ends_with(":passed") { return "passed review, waits for your word".into(); }
    let error = last(t).map(|(_, e)| e.t("error")).unwrap_or_default();
    let first = error.split(". ").next().unwrap_or("").trim();
    if first.is_empty() || first.starts_with("review timed out") { "review timed out".into() } else { format!("review failed: {}", short_title(first, 60)) }
}
/// A reason it holds that is a review's end of a task not over yet: it goes out also with no room.
pub fn held(board: &[Obj], pending: &[Value]) -> bool {
    pending.iter().any(|r| r.s("why") == "review" && board.iter().any(|t| t.s("id") == r.s("task") && !over(t)))
}
/// The tasks it added in a turn of yours whose review's end still stands (it failed, or it waits for a word), with what
/// the wake said of each: what `autopilot show` lists for it to tell you.
pub fn of_your_turn(co: &Co, ap: &Obj, board: &[Obj]) -> Vec<(String, String)> {
    board.iter().filter(|t| added_in_your_turn(co, ap, t)).filter_map(|t| {
        let m = mark(t, false, false)?;
        (m.ends_with(":passed") || t.s("stage") == "failed").then(|| (t.t("id"), say(t, &m)))
    }).collect()
}
