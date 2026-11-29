//! Helpers an agent runs inside its own work (Codex's sub-agents, Claude Code's background agents and the commands it
//! runs in the background). A helper's turn ending is not the agent's: Codex reports it like any turn end, with the
//! helper's own thread, whose saved conversation names the thread that started it. And while a helper the agent started
//! is still at work, the agent's own turn ending is not the end of its work: the helper's answer starts the agent again.
use super::adapter::transcript;
use super::read_turn::{head_of, read_turn, tail_lines, when, Turn, TAIL};
use crate::json::*;
use std::io::BufRead;
use std::path::Path;

/// Is this conversation a helper's? Codex: its saved conversation names the thread that started it.
pub fn is_helper(kind: &str, session: &str) -> bool {
    if kind != "codex" || session.is_empty() { return false; }
    transcript("codex", session, Path::new("")).map(|f| codex_helper_file(&f)).unwrap_or(false)
}
/// A Codex conversation started by another thread: the first line (its `session_meta`) names a parent.
pub fn codex_helper_file(f: &Path) -> bool {
    let head = head_of(f, 400000);
    let first = head.split('\n').next().unwrap_or("");
    match serde_json::from_str::<Value>(first) {
        Ok(m) => { let p = m.at("payload"); p.b("parent_thread_id") || p.at("source").at("subagent").is_object() }
        Err(_) => first.contains("\"parent_thread_id\":\"") || first.contains("\"subagent\":{"),
    }
}
/// The agent's turn ended while helpers it started are still at work: not the end of its work. `since`: when the agent's
/// program was started.
pub fn still_at_work(kind: &str, turn: Option<&Turn>, since: i64) -> bool { turn.and_then(|t| t.file.as_deref()).map(|f| running(kind, f, since) > 0).unwrap_or(false) }
/// How many helpers this conversation started are still at work at its end. A helper lives in its agent's program, so
/// one set going before the program now running was started (`since`: a conversation resumed by a new program) is
/// gone. Nothing else ends one: a helper may wait on a long command, without a word, for as long as it takes.
pub fn running(kind: &str, file: &Path, since: i64) -> usize {
    match kind { "codex" => codex_running(file, since), "claude" => claude_live(file, since).len(), _ => 0 }
}
/// When the first of the helpers still at work ends by the clock alone: a Monitor that is not persistent, whose expiry
/// may never be written, so no turn would start to say it ended. None: none of them does. The board looks at the turn
/// again then (finish/helpers_due.rs).
pub fn ends_by_clock(kind: &str, turn: Option<&Turn>, since: i64) -> Option<i64> {
    let f = turn.and_then(|t| t.file.as_deref()).filter(|_| kind == "claude")?;
    claude_live(f, since).into_iter().filter_map(|(_, ends)| (ends > 0).then_some(ends)).min()
}
/// The whole file's lines that hold these words, as JSON: a helper may have been started long before the tail.
fn lines_with(file: &Path, words: &[&str]) -> Vec<(String, Value)> {
    let Ok(f) = std::fs::File::open(file) else { return vec![] };
    std::io::BufReader::new(f).lines().map_while(Result::ok).filter(|l| words.iter().any(|w| l.contains(w))).filter_map(|l| serde_json::from_str::<Value>(&l).ok().map(|v| (l, v))).collect()
}
/// Codex: each sub-agent this thread started has a conversation of its own, at work while its last turn is open.
fn codex_running(file: &Path, since: i64) -> usize {
    let mut ids: Vec<String> = vec![];
    for (_, e) in lines_with(file, &["SubAgentActivity"]) {
        let i = e.at("payload").at("item");
        if i.s("type") == "SubAgentActivity" && i.s("kind") == "started" && i.b("agent_thread_id") && when(e.at("timestamp")) >= since && !ids.contains(&i.t("agent_thread_id")) { ids.push(i.t("agent_thread_id")); }
    }
    ids.iter().filter(|id| transcript("codex", id, Path::new("")).and_then(|f| read_turn("codex", &f, TAIL)).map(|t| t.pending).unwrap_or(false)).count()
}
/// The word after `key` in a line, as far as it goes on with letters, digits, `-` and `_`.
fn word_after(line: &str, key: &str) -> Vec<String> {
    line.match_indices(key).map(|(i, _)| line[i + key.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>()).filter(|w| !w.is_empty()).collect()
}
/// Claude Code: an agent sent to the background is at work from its launch (or a message that resumes it) until its
/// `<task-notification>` comes back. One that comes back while the agent's turn is still going is no message of its own:
/// it is written as a queued command (`queue-operation`, then an `attachment` taken into the running turn), as seen on
/// HSW-218 (Claude Code 2.1.300, 2026-10-15), where the board waited for a helper back for half an hour.
/// A command it runs in the background (a Bash with `run_in_background`, or one moved there when its timeout ran out)
/// is at work the same way, from the result that names it (`backgroundTaskId`) until its `<task-notification>`
/// (completed, failed or killed), or until TaskStop's result: a stopped one gets no notification (Claude Code 2.1.308 to
/// 2.1.322). Before, a turn that ended while one ran was taken for the end, and the check and the review ran while it
/// still did (upstream Shepherdr SHEP-148).
/// A Monitor (a command whose output lines come back as events) is at work the same way, from its result
/// (`{taskId, timeoutMs, persistent}`) until a notification with a `<status>` (its command ended), its expiry notice,
/// TaskStop's result, or, when it is not persistent, the end of its `timeoutMs`: an expiry is not always written. Each
/// event it delivers is a `<task-notification>` too, without a `<status>`, and ends nothing (recorded from Claude
/// Code 2.1.3xx on 2026-10-27; upstream Shepherdr #694, #1389). Its end may be written before its result (a command
/// that ends at once), so a Monitor whose end is anywhere in the file is never at work.
/// Each one still at work: its id, and when it ends by the clock (0: never by the clock).
fn claude_live(file: &Path, since: i64) -> Vec<(String, i64)> {
    let mut live: Vec<(String, i64)> = vec![];
    let mut known: Vec<String> = vec![];
    let mut monitors: Vec<(String, i64)> = vec![]; // its id and when it expires (0: persistent, never by the clock)
    let lines = lines_with(file, &["Async agent launched", "<task-notification>", "\"SendMessage\"", "backgroundTaskId", "\"taskId\"", "Successfully stopped task"]);
    let ended: Vec<String> = lines.iter().filter(|(l, _)| l.contains("<task-notification>")).flat_map(|(l, _)| notices(l)).filter(|(_, over)| *over).map(|(id, _)| id).collect();
    for (l, e) in lines {
        let at = when(e.at("timestamp"));
        if e.s("type") == "user" && l.contains("Async agent launched") {
            for id in word_after(&l, "agentId: ") { live.retain(|(x, _)| *x != id); live.push((id.clone(), at)); known.push(id); }
        } else if ["user", "attachment", "queue-operation"].contains(&e.s("type")) && l.contains("<task-notification>") {
            for (id, over) in notices(&l) { if over || !monitors.iter().any(|(m, _)| *m == id) { live.retain(|(x, _)| *x != id); } }
        } else if e.s("type") == "user" && !e.b("isSidechain") {
            let r = e.at("toolUseResult");
            if let Some(id) = shell_started(&e) { live.retain(|(x, _)| *x != id); live.push((id, at)); }
            else if let Some((id, ms, persistent)) = monitor_started(&e).filter(|(id, _, _)| !ended.contains(id)) {
                live.retain(|(x, _)| *x != id); live.push((id.clone(), at));
                monitors.retain(|(x, _)| *x != id); monitors.push((id, if persistent { 0 } else { at + ms }));
            }
            else if r.b("task_id") && r.s("message").to_lowercase().contains("stopped") { let id = r.t("task_id"); live.retain(|(x, _)| *x != id); }
        } else if e.s("type") == "assistant" {
            for c in e.at("message").arr("content") {
                let to = c.at("input").t("to");
                if c.s("type") == "tool_use" && c.s("name") == "SendMessage" && known.contains(&to) { live.retain(|(x, _)| *x != to); live.push((to, at)); }
            }
        }
    }
    let now = crate::clock::now();
    let ends = |id: &str| monitors.iter().find(|(m, _)| m == id).map(|(_, e)| *e).unwrap_or(0);
    live.into_iter().filter(|(id, at)| *at >= since && !claude_back(file, id, *at)).map(|(id, _)| { let e = ends(&id); (id, e) }).filter(|(_, e)| *e == 0 || now < *e).collect()
}
/// A Monitor's result: its id, how long it may watch, and whether it is persistent (it watches until stopped).
fn monitor_started(e: &Value) -> Option<(String, i64, bool)> {
    let r = e.at("toolUseResult");
    let id = r.t("taskId");
    (!id.is_empty() && r.at("timeoutMs").is_number()).then(|| (id, r.i("timeoutMs"), r.at("persistent") == &Value::Bool(true)))
}
/// Each `<task-notification>` in a line: its task's id, and whether it is that task's end (a `<status>`, or a
/// Monitor's expiry). A Monitor's event is neither. The event's own text is the watched command's output, so it is
/// never read for a `<status>`, and an expiry is only Claude Code's own notice, which starts the event.
fn notices(line: &str) -> Vec<(String, bool)> {
    line.split("<task-notification>").skip(1).filter_map(|n| {
        let n = n.split("</task-notification>").next().unwrap_or(n);
        let id = word_after(n, "<task-id>").into_iter().next()?;
        let (head, event) = n.split_once("<event>").unwrap_or((n, ""));
        Some((id, head.contains("<status>") || event.starts_with("[Monitor expired")))
    }).collect()
}
/// The id of a command Claude Code moved to the background: its result's `backgroundTaskId` (in every one recorded,
/// 2.1.308 to 2.1.322). Never the words of the result: a foreground command's own output may begin with them, and no
/// notification would ever end a command it never started.
fn shell_started(e: &Value) -> Option<String> { Some(e.at("toolUseResult").t("backgroundTaskId")).filter(|id| !id.is_empty()) }
/// A Claude Code helper's own conversation (`<conversation>/subagents/agent-<id>.jsonl`) ends in its finished reply,
/// written since it was last started: it is back, whatever the agent's own file shows of its notification.
fn claude_back(file: &Path, id: &str, at: i64) -> bool {
    let own = file.with_extension("").join("subagents").join(format!("agent-{id}.jsonl"));
    let Ok(lines) = tail_lines(&own, 256 * 1024) else { return false };
    let Some(e) = lines.iter().rev().find(|e| ["user", "assistant"].contains(&e.s("type"))) else { return false };
    e.s("type") == "assistant" && e.at("message").s("stop_reason") == "end_turn" && when(e.at("timestamp")) >= at
}
