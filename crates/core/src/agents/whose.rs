//! Whose each message to a program was, from the end of its saved conversation, oldest first: a person's, or one the
//! program put there itself. Claude Code says so: a prompt sent from its box (`promptSource` typed or queued) and words
//! queued while it worked (a `queued_command` of origin `human`) are a person's; a helper's news, a reminder or a note
//! of its own is not. The other programs name no sender: every message to them is taken as a person's. Who typed a
//! person's message (you, or the board for you) is not said here: the words tell (autopilot/half_typed.rs).
use super::prompts::words;
use super::read_turn::{tail_lines, when, TAIL};
use super::talk::{file_of, talk_of};
use crate::json::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

/// One message to the program: its words, when it went in, and whether a person sent it.
#[derive(Clone, Debug, PartialEq)]
pub struct Told { pub text: String, pub at: i64, pub person: bool }

fn claude_told(rows: &[Value]) -> Vec<Told> {
    let mut out = vec![];
    for e in rows {
        if e.b("isMeta") || e.b("isSidechain") || e.b("isCompactSummary") { continue; }
        let (a, at) = (e.at("attachment"), when(e.at("timestamp")));
        let (text, person) = if e.s("type") == "attachment" && a.s("type") == "queued_command" {
            (words(a.at("prompt")), a.at("origin").s("kind") == "human" && ["", "prompt"].contains(&a.s("commandMode")))
        } else if e.s("type") == "user" && e.at("message").is_object() {
            (words(e.at("message").at("content")), ["typed", "queued"].contains(&e.s("promptSource")) && ["", "human"].contains(&e.at("origin").s("kind")))
        } else { continue };
        if !text.is_empty() { out.push(Told { text, at, person }); }
    }
    out
}

// Read again only when the file changed: autopilot asks on every beat while a wake's turn lasts.
static READ: LazyLock<Mutex<HashMap<PathBuf, (std::time::SystemTime, u64, Vec<Told>)>>> = LazyLock::new(Default::default);
/// The messages at the end of a conversation, oldest first, or None where nothing can be read. Never fails.
pub fn told_lately(kind: &str, file: Option<&Path>, session: &str, cwd: &Path) -> Option<Vec<Told>> {
    if kind != "claude" { return Some(talk_of(kind, file, session, cwd, 64)?.into_iter().filter(|s| s.you).map(|s| Told { text: s.text, at: s.at, person: true }).collect()); }
    let f = file_of(kind, file, session, cwd)?;
    let st = std::fs::metadata(&f).ok()?;
    let (mtime, size) = (st.modified().ok()?, st.len());
    if let Some((m, s, list)) = READ.lock().ok()?.get(&f) { if *m == mtime && *s == size { return Some(list.clone()); } }
    let list = claude_told(&tail_lines(&f, TAIL).ok()?);
    let mut cache = READ.lock().ok()?;
    if cache.len() > 50 { cache.clear(); }
    cache.insert(f, (mtime, size, list.clone()));
    Some(list)
}
