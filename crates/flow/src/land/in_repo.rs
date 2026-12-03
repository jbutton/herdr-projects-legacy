//! What the board writes into a repo itself, where that repo's own people read it: a commit's message and a pull
//! request's title are the task's title, and the pull request's body is the agent's closing note with the `Closes #N`
//! lines of `merge.closes`. Nothing there names the board or the task: its id means nothing to the repo's reviewers.
//! Nothing reads a task back from these words either: a task keeps its pull request's link (`pr`) and the commit it
//! landed as (`mergeCommit`), and finds the pull request the agent opened by its branch.
use crate::json::*;
use crate::store::tasks::{one_line, Task};

/// A commit's message, and a pull request's title: the task's title, or the first line of its description when it has
/// none.
pub fn subject(t: &Task) -> String {
    if t.b("title") { return t.t("title"); }
    let first = t.s("description").lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    if first.is_empty() { "Changes".into() } else { one_line(first, 200) }
}
/// The body of the pull request the board opens: the closing note (the task's title when there is none), with a
/// `Closes #N` line for each issue of `merge.closes` it does not close yet, and the issues it wrote a line for.
pub fn pr_body(t: &Task, note: &str) -> (String, Vec<u64>) {
    let text = if note.trim().is_empty() { subject(t) } else { note.to_string() };
    super::closes::with_lines(&text, &super::closes::issues(t))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subjects() {
        let t = |v: Value| obj(v);
        assert_eq!(subject(&t(json!({ "id": "proj/3", "title": "Fix the footer" }))), "Fix the footer");
        assert_eq!(subject(&t(json!({ "id": "proj/3", "title": "", "description": "\n  Make it red.\nMore." }))), "Make it red.");
        assert_eq!(subject(&t(json!({ "id": "proj/3" }))), "Changes");
    }
}
