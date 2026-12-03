//! Words you typed into a coordinator's box and have not sent. A wake typed in then would go in as one message with
//! them (`observe Autopilot: GFY-242 has a question`), which starts with your words. So a wake waits in the queue while
//! the box holds words of yours (agents/input_box.rs reads them off its screen), and the pump tries again later. A wake
//! that went in glued to words you typed at the same instant is no wake: once its message is in the saved conversation
//! and does not start with `Autopilot:`, its turn is yours (no command of it is refused as an autopilot wake's), and the
//! wake is taken back: its reasons wait again, and it counts toward no limit.
use super::record::{change, day_of};
use super::wake::{merged, WORDS};
use crate::agents::input_box::typed;
use crate::agents::talk::talk_of;
use crate::coordinator::co::Co;
use crate::coordinator::state::{get, home};
use crate::herdr::Herdr;
use crate::json::*;
use std::path::Path;

/// Its box holds words you typed: the wake waits. A screen herdr cannot read holds nothing back.
pub fn in_box(api: &Herdr, pane: &str) -> bool { api.pane_shown(pane).map(|s| !typed(&s).is_empty()).unwrap_or(false) }
/// The newest message of yours in its saved conversation. None: there is nothing to read.
fn newest_yours(co: &Co, c: &Obj) -> Option<String> {
    let talk = talk_of(c.at("run").s("kind"), c.so("transcript").map(Path::new), c.s("session"), &home(co), 6)?;
    talk.into_iter().rev().find(|s| s.you).map(|s| s.text)
}
/// The last wake typed in, while its turn lasts: once the message it went in as stands in the saved conversation, a
/// message that does not start with `Autopilot:` makes the turn yours. Read until that message is found, never after.
pub fn check(co: &Co) {
    let Some(c) = get(co) else { return };
    let t = c.at("autopilot").at("turn").clone();
    if !t.b("id") || !t.b("text") || t.b("ended") || t.b("checked") { return; }
    let Some(said) = newest_yours(co, &c) else { return };
    if !said.contains(t.s("text")) { return; } // not saved yet
    let glued = !said.trim_start().starts_with(WORDS);
    let _ = change(co, |ap, _| {
        if ap.at("turn").at("id") != t.at("id") { return false; }
        if glued { yours(ap); } else { ap.obj_mut("turn").put("checked", true); }
        true
    });
}
/// The wake's turn made yours: no wake went in. Its reasons wait for the next one, and it is not counted.
fn yours(ap: &mut Obj) {
    let t = ap.at("turn").clone();
    ap.put("turn", Value::Null);
    if ap.at("wake").s("id") == t.s("id") {
        let back = merged(ap.arr("pending"), ap.at("wake").arr("reasons"));
        ap.put("pending", back);
        ap.put("wake", Value::Null);
    }
    let mut wakes = ap.arr("wakes").to_vec();
    if let Some(i) = wakes.iter().rposition(|w| w.at("at") == t.at("typedAt")) { wakes.remove(i); }
    ap.put("wakes", wakes);
    if day_of(t.i("typedAt")) == ap.s("day") { let n = (ap.i("woke") - 1).max(0); ap.put("woke", n); }
}
