//! A question's options checked before they reach you (`ask.review`, docs/question-options.md): when the working agent
//! stops to ask (`report --state blocked --kind question`) and its message offers options, the reviewer first says which
//! rules each option keeps or breaks, and the question then waits for you with that verdict beside it. What a task keeps
//! of it, as `ask`: at (the question's `blocked.at`), msg, options (each its mark and words), said (the agent's last words then), looking (while the look
//! runs), then review (the verdict) and by, or failed (why it gave none). The steps are in ask/.
pub mod brief;
pub mod look;
pub mod options;
pub mod shown;
use crate::json::*;
use crate::store::settings::lookup::setting_text;

/// Does this task have its questions' options looked at? The setting, read now.
pub fn wanted(t: &Obj) -> bool { setting_text("ask.review", Some(t)) == "reviewer" }
/// The question the task waits on, as its own agent asked it (`report --state blocked --kind question` from its pane):
/// when it was asked, and its words. None for a permission, a sign-in, or a wait the agent did not say itself.
pub fn question(t: &Obj) -> Option<(i64, String)> {
    let b = t.at("blocked");
    (t.s("stage") == "asks" && t.s("kind") == "question" && b.s("kind") == "question" && b.b("at") && !t.b("archivedAt")).then(|| (b.i("at"), b.t("msg")))
}
/// The verdict and the rest, for the question the task waits on now: none for an older question's.
pub fn current(t: &Obj) -> Option<&Obj> { let a = t.o("ask")?; (a.i("at") == t.at("blocked").i("at") && a.b("at")).then_some(a) }
/// What the working agent is told where its questions' options are looked at: how to write them so they are found.
pub fn rule(t: &Obj) -> String {
    if crate::chat_only::is_chat(t) || !wanted(t) { return String::new(); }
    "When your question offers the human a choice, name each option in that one line, each with its mark: \"Keep the old settings file? (a) remove it now (b) keep it for one more version\". The reviewer then checks each option against the repo's rules before the human sees the question.".into()
}
