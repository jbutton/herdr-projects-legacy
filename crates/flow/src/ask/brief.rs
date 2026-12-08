//! What the reviewer is told when it looks at a question's options (look.rs), and how its verdict is read. It gets the
//! rules the work keeps (your `reviewer.instructions`, the task's description, what the task was told since), the
//! question and the agent's last words, and says for each option which rules it keeps and which it breaks, each rule
//! quoted as written, with the proof it ran. It chooses nothing: the human does.
use crate::board_rule::{own_files, TOLD};
use crate::err::Res;
use crate::json::*;
use crate::store::settings::lookup::setting_text;
use std::path::Path;

/// Your words for the reviewer, as they add up for this task; "" for none.
pub fn instructions(t: &Obj) -> String { let s = setting_text("reviewer.instructions", Some(t)); if s == "none" { String::new() } else { s.trim().to_string() } }
/// The rules section a reviewer's brief carries, for a plan's review as for this look: your words, or nothing.
pub fn rules_section(t: &Obj, of: &str) -> String {
    let words = instructions(t);
    if words.is_empty() { return String::new(); }
    format!("The repo's rules for the reviewer (reviewer.instructions; where two disagree, the later one wins). Check {of} against them too, and quote the rule you mean exactly as it is written here:\n{words}")
}
pub fn brief(t: &Obj, dir: &Path) -> String {
    let desc: String = t.s("description").chars().take(3000).collect();
    let ask = t.at("ask");
    let listed = ask.arr("options").iter().map(|o| format!("- {} {}", o.s("mark"), o.s("text"))).collect::<Vec<_>>().join("\n");
    let said: String = ask.s("said").trim().chars().take(4000).collect();
    let report = t.at("report").t("file");
    let rules = rules_section(t, "every option");
    [
        "You are the reviewer of a question. The agent working on the task below stopped to ask the human, and its question offers options. Before the human sees it, you check each option against the rules the work must keep: your repo's rules for the reviewer, the task's description, and what the task was told since. You decide nothing and answer nothing: the human chooses. You say, for each option, which rules it keeps and which it breaks.".to_string(),
        "You are in the folder the work is done in, with all your tools, where nothing can be written: read the code and the files the rules speak of, and run what shows a rule kept or broken (a search, a test that writes nothing). Change, commit, push or merge nothing.".into(),
        format!("Do nothing to the work board unless a human explicitly told you to. {TOLD} {}", own_files()),
        if rules.is_empty() { "The repo gives you no rules of its own (reviewer.instructions is none): check the options against the task and what it was told since.".into() } else { rules },
        format!("Task: {}", t.s("title")), if desc.is_empty() { String::new() } else { format!("Details:\n{desc}") }, crate::finish::told_later::later(t),
        format!("The question, as the agent asked it:\n{}", ask.s("msg")),
        format!("Its options:\n{listed}"),
        if said.is_empty() { String::new() } else { format!("The agent's report (its last message before it stopped):\n{said}") },
        if report.is_empty() { String::new() } else { format!("Its report so far is in {report}.") },
        "For each option, in the order given: which of the rules it keeps and which it breaks. Name each rule by quoting it exactly as it is written above (a line of the repo's rules, of the task, or of a later instruction), and give the proof: what you read or ran that shows it (leave it empty if you did not show it). Name only rules the option bears on; an option that breaks none has an empty `breaks`. Invent no rule and no proof, and do not choose for the human.".into(),
        format!("Last of all, save your verdict as JSON in {}/verdict.json, then stop. The board waits for that file. Its shape: {{\"text\": \"<two or three plain sentences: what the options come to against the rules>\", \"options\": [{{\"option\": \"<the option, as the question gives it>\", \"keeps\": [{{\"rule\": \"<the rule, quoted>\", \"proof\": \"<what you read or ran; may be empty>\"}}, ...], \"breaks\": [{{\"rule\": \"<the rule, quoted>\", \"proof\": \"<what you read or ran; may be empty>\"}}, ...]}}, ...]}}  (one entry for each option, in order)", dir.display()),
    ].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
}
/// A list of rules as the verdict gives them: each with a rule quoted, its proof squashed to one line.
fn rules_of(v: &Value) -> Vec<Value> {
    v.as_array().map(|a| a.iter().map(|x| if x.is_string() { json!({ "rule": crate::text::squash(&text(x)), "proof": "" }) } else { json!({ "rule": crate::text::squash(x.s("rule")), "proof": crate::text::squash(x.s("proof")) }) }).filter(|x| !x.s("rule").is_empty()).take(12).collect()).unwrap_or_default()
}
/// The verdict file read: its text, and each option with the rules it keeps and breaks. A file of another shape is no
/// verdict.
pub fn parse(raw: &str) -> Res<Obj> {
    let j: Value = serde_json::from_str(raw)?;
    let options: Vec<Value> = j.arr("options").iter().filter(|o| o.b("option")).take(12).map(|o| json!({ "option": crate::text::squash(o.s("option")), "keeps": rules_of(o.at("keeps")), "breaks": rules_of(o.at("breaks")) })).collect();
    if j.s("text").trim().is_empty() || options.is_empty() { crate::fail!("no valid verdict: it needs a text and the options"); }
    Ok(obj(json!({ "text": crate::text::squash(j.s("text")), "options": options, "at": crate::clock::now() })))
}
