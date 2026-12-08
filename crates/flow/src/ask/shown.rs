//! A question's look as you read it: `details <id>` (its `question` entry) and the task panel's lines (the board's
//! view/panel/question.rs), each option with the rules the reviewer found it keeps or breaks, the rule quoted, and the
//! proof beside it.
use super::current;
use crate::json::*;

/// One rule as the panel and `details` say it: `breaks "<rule>" (<proof>)`.
pub fn rule_line(how: &str, r: &Value) -> String { format!("{how} \"{}\"{}", r.s("rule"), if r.b("proof") { format!(" ({})", r.s("proof")) } else { String::new() }) }
/// Each option of the question, with what the reviewer said of it: the option's mark and words, then a line for each rule
/// it breaks, then for each it keeps. An option the verdict leaves out has no lines.
pub fn options(a: &Obj) -> Vec<(String, Vec<String>)> {
    let said = a.at("review").arr("options");
    let asked = a.arr("options");
    let n = asked.len().max(said.len());
    (0..n).map(|i| {
        let o = asked.get(i);
        let v = said.get(i);
        let head = match (o, v) { (Some(o), _) => format!("{} {}", o.s("mark"), o.s("text")), (None, Some(v)) => v.t("option"), _ => String::new() };
        let lines = v.map(|v| v.arr("breaks").iter().map(|r| rule_line("breaks", r)).chain(v.arr("keeps").iter().map(|r| rule_line("keeps", r))).collect()).unwrap_or_default();
        (head, lines)
    }).collect()
}
/// Where the look stands, in words: under way (or held, its task stopped), what it found (its text), or why it gave
/// nothing.
pub fn standing(t: &Obj, a: &Obj) -> String {
    if a.b("looking") { return if t.s("stage") == "stopped" { "checks its options once the task carries on".into() } else { "is checking its options against your rules".into() }; }
    if a.at("failed").is_object() { return format!("could not check its options: {}", a.at("failed").s("why")); }
    let breaks = a.at("review").arr("options").iter().filter(|o| !o.arr("breaks").is_empty()).count();
    let tally = match breaks { 0 => "no option breaks a rule".to_string(), 1 => "1 option breaks a rule".into(), n => format!("{n} options break a rule") };
    format!("{tally}{}{}", if a.at("review").b("text") { format!(". {}", a.at("review").s("text")) } else { String::new() }, if a.b("by") { format!(" ({})", a.s("by")) } else { String::new() })
}
/// Does the task stand on that question now: it asks it, or the look at its options runs or is held? A task that went
/// on since (your answer, a stop of yours) shows none.
pub fn shows(t: &Obj) -> bool { current(t).is_some_and(|a| super::question(t).is_some() || (a.b("looking") && (["reviewing", "reviewneeds"].contains(&t.s("stage")) || super::look::held(t)))) }
/// The `question` entry of `details <id>`: the question the task waits on and its look; null when it waits on none.
pub fn detail(t: &Obj) -> Value {
    let Some(a) = current(t).filter(|_| shows(t)) else { return Value::Null };
    json!({ "question": a.at("msg"), "options": a.at("options"), "looking": a.b("looking"), "review": a.at("review"), "by": a.at("by"), "failed": a.at("failed"), "words": standing(t, a),
        "verdict": options(a).into_iter().map(|(o, l)| json!({ "option": o, "rules": l })).collect::<Vec<_>>() })
}
