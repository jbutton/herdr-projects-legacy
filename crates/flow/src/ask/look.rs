//! The reviewer's look at a question's options: run by the runner that has the task, the finish line that saw the turn
//! end in the question (finish/turn_ended.rs), or a job of its own (`run ask`) where that is not the finish line: an
//! agent with no turn-end report of its own (hook.rs), or a look carried on after a stop (actions/limits.rs). It is a
//! review like a plan's (finish/review.rs, in its own tab, `Question review`, in a read-only mount): held back for
//! extra usage as one, its tokens the task's. Meanwhile the row says the reviewer checks the options; then the task asks
//! again as it did, the verdict beside its question. It changes nothing else: you still answer, and your answer, from
//! the board or the agent's terminal, ends the look (flow/chat.rs).
use super::{brief, options, question, wanted};
use crate::clock::now;
use crate::err::Res;
use crate::finish::review::{close_reviewer, run_review_with};
use crate::finish::review_once::{Own, Plan};
use crate::flow;
use crate::json::*;
use crate::runner::{claim, is_aborted, release, Guard};
use crate::store::repos::cwd_of;
use crate::store::settings::lookup::work;
use crate::store::tasks::{get, one_line, Task};

pub const DOING: &str = "The reviewer checks the question's options";
pub const TAB: &str = "Question review";
/// How long a question whose look is due is kept from you (board.notify, autopilot's wake): a look that never comes
/// leaves it to you then.
pub const HOLD: i64 = 10 * 60_000;

/// Is a look due for the question the task waits on? `ask.review` says so, the question offers options, and this
/// question has had no look yet (one cut short has had none).
pub fn due(t: &Obj) -> bool {
    let Some((at, msg)) = question(t) else { return false };
    if t.at("ask").i("at") == at && (t.at("ask").b("review") || t.at("ask").b("failed")) { return false; }
    options::options(&msg).len() >= 2 && wanted(t) && !crate::chat_only::is_chat(t)
}
/// A question whose look is due does not reach you yet, for at most HOLD after it was asked.
pub fn holds(t: &Obj) -> bool { question(t).is_some_and(|(at, _)| now() - at < HOLD) && due(t) }
/// The look runs now: a reply then is an answer to the question, never a chat beside a review (flow/chat.rs).
pub fn looking(t: &Obj) -> bool { t.at("ask").b("looking") }
/// Stopped in the middle of its look (a limit, extra usage): carrying on looks again (actions/limits.rs).
pub fn held(t: &Obj) -> bool { t.s("stage") == "stopped" && t.at("limitStop").s("role") == "reviewer" && looking(t) && t.at("ask").i("at") == t.at("blocked").i("at") }
/// The task asks as it did: the stage, kind and words its agent gave.
pub fn asks_again(t: &mut Task) {
    let b = t.at("blocked").clone();
    t.put("stage", "asks"); t.put("kind", if b.b("kind") { b.t("kind") } else { "question".into() }); t.put("msg", if b.b("msg") { b.t("msg") } else { "Needs you".into() });
    t.put("turnOpen", false); t.put("watch", Value::Null); t.put("waiting", Value::Null);
}
/// The look's end: what it gave beside the question, and the task asks again.
fn ended(g: &mut Guard, gave: Obj) -> Res<()> {
    let t = g.set(|t| {
        let mut a = t.o("ask").cloned().unwrap_or_default();
        a.del("looking");
        for (k, v) in gave { a.put(&k, v); }
        t.put("ask", a);
        asks_again(t);
    })?;
    flow::sidebar::tell_sidebar(&t);
    Ok(())
}
fn failed(why: &str, auth: bool) -> Obj { obj(json!({ "failed": { "why": why, "auth": auth, "at": now() } })) }
/// The agent's last words in the turn it asked in: read now from its saved conversation where that can be (the finish
/// line may not have read that turn: hook.rs), else what the finish line kept.
fn last_words(t: &Task, at: i64) -> String {
    let turn = crate::agents::installed::read_turn_of(t.s("agent"), t.so("transcript").map(std::path::Path::new), t.s("session"), &cwd_of(t), false);
    turn.filter(|x| x.finished && x.pos >= at && !x.said.is_empty()).map(|x| x.said).unwrap_or_else(|| t.t("said"))
}
/// The look, by the runner whose guard stands on the task as it asks.
pub fn look(id: &str, g: &mut Guard) -> Res<()> {
    let t = g.check()?;
    let Some((at, msg)) = question(&t) else { return Ok(()) };
    let (kept, said) = (options::kept(&msg), last_words(&t, at));
    let t = g.set(|t| t.put("ask", json!({ "at": at, "msg": msg, "options": kept, "said": said, "looking": now() })))?;
    let ch = work(Some(&t));
    let how = Plan { brief: Box::new(brief::brief), own: Some(Own { parse: brief::parse, doing: DOING, tab: TAB }) };
    let r = match run_review_with(id, g, "", None, false, &ch, "", Some(&how)) {
        Ok(r) => r,
        Err(e) if is_aborted(&e) => return Err(e),
        Err(e) => return ended(g, failed(&one_line(&e.msg, 400), false)),
    };
    if r.aborted { return Ok(()); }
    match r.review {
        Some(rv) => ended(g, obj(json!({ "review": rv, "by": r.by }))),
        None => ended(g, failed(&if r.auth { "the reviewer needs a login".to_string() } else { one_line(&r.error, 400) }, r.auth)),
    }
}
/// After the finish line saw the turn end in the question (finish/turn_ended.rs): its look, where one is due.
pub fn after_stay(id: &str, g: &mut Guard) -> Res<()> {
    let Some(t) = get(id) else { return Ok(()) };
    if !due(&t) { return Ok(()); }
    g.expect(&t, &[]);
    look(id, g)
}
/// The job of its own (`run ask`).
pub fn ask_job(id: &str) {
    let Ok(Some(t)) = claim(id, "ask", |_| {}) else { return };
    if due(&t) {
        let mut g = Guard::new(id);
        g.expect(&t, &[]);
        if let Err(e) = look(id, &mut g) { if is_aborted(&e) { close_reviewer(id); } }
    }
    release(id, false);
}
