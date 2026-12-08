//! What happens on the board that an automation can be fired by, and telling that it happened: a task was added,
//! finished and waits for approval, failed its review, went wrong, needs you, stalled (stalled.rs), was merged. Each is
//! read off the task as it stands, and counted once: what was seen already is kept in the automations' folder (a stall
//! for as long as it stands: stalled.rs). A task that stalls both ways in one look fires once.
use crate::json::*;
use crate::notify::event_of;
use crate::stalled::is_new;
use crate::store::reviews::review_history;

/// id: its name on the command line. words: after "when a task …". what: what the new task is told happened.
pub struct Event { pub id: &'static str, pub words: &'static str, pub what: &'static str }
pub const EVENTS: [Event; 7] = [
    Event { id: "added", words: "is added", what: "was added" },
    Event { id: "approval", words: "waits for approval", what: "finished and waits for approval" },
    Event { id: "review-failed", words: "failed its review", what: "failed its review" },
    Event { id: "failed", words: "went wrong", what: "went wrong" },
    Event { id: "needs-you", words: "needs you", what: "needs you" },
    Event { id: "stalled", words: "stalls", what: "stalled: its agent showed nothing new for a while or ran well past its estimate, or its finish stayed in the board's check with no reviewer started" },
    Event { id: "merged", words: "is merged", what: "was merged" },
];
fn flat(s: &str) -> String {
    let mut s = s.trim().to_lowercase();
    for p in ["when ", "a ", "task "] { if let Some(r) = s.strip_prefix(p) { s = r.to_string(); } }
    s.split(|c: char| c.is_whitespace() || c == '_').filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-")
}
pub fn event_named(typed: &str) -> Option<&'static Event> { let f = flat(typed); EVENTS.iter().find(|e| e.id == f || flat(e.words) == f || flat(e.what) == f) }
/// What is so of a task right now, one mark per thing that happened: "added", "merged:<when>", "approval:<since>",
/// "stalled:quiet:<since>:<at>", "stalled:checking:<since>:<at>".
pub fn marks_of(t: &Obj) -> Vec<String> {
    let mut out = vec!["added".to_string()];
    match event_of(t) {
        "ready to approve" => out.push(format!("approval:{}", t.t("at"))),
        "needs you" => out.push(format!("needs-you:{}:{}", t.s("stage"), t.t("at"))),
        "failed" => out.push(format!("failed:{}", t.t("at"))),
        _ => {}
    }
    if let Some(rv) = review_history(t).last() { if rv.b("error") || rv.at("pass") == &json!(false) || (rv.at("pass").is_null() && rv.at("recommend") == &json!(false)) { out.push(format!("review-failed:{}:{}", rv.t("round"), rv.t("at"))); } }
    out.extend(crate::stalled::marks(t, crate::clock::now()));
    if t.b("mergedAt") { out.push(format!("merged:{}", t.t("mergedAt"))); }
    out
}
/// When the thing a mark stands for happened.
pub fn mark_at(t: &Obj, mark: &str) -> i64 { if mark == "added" { t.i("created") } else { mark.rsplit(':').next().and_then(|x| x.parse().ok()).unwrap_or(0) } }
pub struct Happened { pub event: String, pub task: Obj, pub at: i64 }
/// What happened since the last look, and what is seen now. A task that is gone is forgotten; an archived one is noted
/// and fires nothing.
pub fn new_events(tasks: &[Obj], seen: Option<&Obj>) -> (Vec<Happened>, Obj, bool) {
    let mut next = Obj::new();
    let mut events = vec![];
    for t in tasks {
        let had = seen.and_then(|s| s.get(t.s("id"))).map(strings);
        let marks = crate::stalled::with_kept(t, marks_of(t), had.as_deref().unwrap_or(&[]));
        next.put(t.s("id"), marks.clone());
        if t.b("archivedAt") { continue; }
        let mut new: Vec<&String> = marks.iter().filter(|m| had.as_ref().map(|h| is_new(m, h)).unwrap_or(true)).collect();
        new.dedup_by(|a, b| a.starts_with("stalled:") && b.starts_with("stalled:")); // its stalls, side by side: one event
        for m in new { events.push(Happened { event: m.split(':').next().unwrap_or("").into(), task: t.clone(), at: mark_at(t, m) }); }
    }
    let changed = Value::Object(next.clone()) != seen.cloned().map(Value::Object).unwrap_or(Value::Null);
    (events, next, changed)
}
