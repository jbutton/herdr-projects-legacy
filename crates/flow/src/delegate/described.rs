//! A task's description that changed since its agent last received it (`describedAt` after `descriptionSentAt`, or
//! after the agent's start where the task has none yet): the next message the board delivers to that agent (the
//! continue text, the resume prompt, a tell) starts with the new one. A fresh start's first prompt holds it anyway.
use crate::clock::now;
use crate::json::*;
use chrono::TimeZone;

/// How that message starts: start_agent knows by it that a resumed agent was given the new description.
pub const HEAD: &str = "Your task's description changed at ";

/// Has the description changed since the agent last received it?
pub fn changed(t: &Obj) -> bool {
    let since = if t.has("descriptionSentAt") { t.i("descriptionSentAt") } else { t.i("startedAgentAt") };
    t.i("describedAt") > since
}
/// The words that go first, with the whole description: "" when it has not changed.
pub fn news(t: &Obj) -> String {
    if !changed(t) { return String::new(); }
    let at = chrono::Local.timestamp_millis_opt(t.i("describedAt")).single().map(|d| d.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
    let d = t.s("description").trim();
    format!("{HEAD}{at}. It replaces the one you started with:\n\n{}", if d.is_empty() { "(It has no description now.)" } else { d })
}
/// `text` with the news before it, where there is any.
pub fn with_news(t: &Obj, text: &str) -> String { [news(t), text.to_string()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n") }
/// The agent has the description as it is now.
pub fn sent(t: &mut Obj) { t.put("descriptionSentAt", now()); }
