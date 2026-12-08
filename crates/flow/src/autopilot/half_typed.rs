//! Your words in a wake's turn: typed into a coordinator's box and not sent, glued to the wake, or sent after it. A
//! wake typed in while the box holds words of yours would go in as one message with them (`observe Autopilot: GFY-242
//! has a question`), which starts with your words. So a wake waits in the queue while the box holds words of yours
//! (agents/input_box.rs reads them off its screen), and the pump tries again later. A wake that went in glued to words
//! you typed at the same instant is no wake: once its message is in the saved conversation and does not start with
//! `Autopilot:`, its turn is yours (no command of it is refused as an autopilot wake's), and the wake is taken back:
//! its reasons wait again, and it counts toward no limit. A message of yours after the wake's own, while its turn lasts
//! (typed into its terminal while it works, or at its prompt), makes the rest of that turn yours: the wake still counts,
//! and what runs after your words is checked as yours. Words that start with `Autopilot:` are never yours: a wake
//! queued while the coordinator worked comes as a person's too (agents/whose.rs).
use super::record::{change, day_of};
use super::wake::{merged, WORDS};
use crate::agents::input_box::typed;
use crate::agents::whose::{told_lately, Told};
use crate::coordinator::co::Co;
use crate::coordinator::state::{get, home};
use crate::herdr::Herdr;
use crate::json::*;
use std::path::Path;

/// Its box holds words you typed: the wake waits. A screen herdr cannot read holds nothing back.
pub fn in_box(api: &Herdr, pane: &str) -> bool { api.pane_shown(pane).map(|s| !typed(&s).is_empty()).unwrap_or(false) }
fn a_wakes(text: &str) -> bool { text.trim_start().starts_with(WORDS) }
/// A message of yours: a person's, and no wake's.
fn yours_said(m: &Told) -> bool { m.person && !a_wakes(&m.text) }
/// The last wake typed in, while its turn lasts. Its own message is the last one that holds its words, saved no
/// earlier than it was queued: once that stands in the saved conversation, one that does not start with `Autopilot:`
/// makes the turn yours, and a message of yours after it makes the rest of the turn yours.
pub fn check(co: &Co) {
    let Some(c) = get(co) else { return };
    let t = c.at("autopilot").at("turn").clone();
    if !t.b("id") || !t.b("text") || t.b("ended") || t.b("yours") { return; }
    if t.b("checked") && t.s("id") != c.s("typedId") { return; } // another message went in since: its turn is over (turn.rs)
    let Some(told) = told_lately(c.at("run").s("kind"), c.so("transcript").map(Path::new), c.s("session"), &home(co)) else { return };
    let since = t.i("queuedAt");
    let own = told.iter().rposition(|m| m.text.contains(t.s("text")) && m.at >= since);
    let after: Vec<&Told> = match own {
        Some(i) => told[i + 1..].iter().collect(),
        // Found before, and further up now than the end that is read: all of that end came after it.
        None if t.b("checked") => told.iter().filter(|m| m.at >= since).collect(),
        None => return, // not saved yet
    };
    let glued = own.is_some_and(|i| !t.b("checked") && !a_wakes(&told[i].text));
    let human = after.iter().any(|m| yours_said(m));
    if t.b("checked") && !human { return; }
    let _ = change(co, |ap, _| {
        if ap.at("turn").at("id") != t.at("id") { return false; }
        if glued { taken_back(ap); return true; }
        let turn = ap.obj_mut("turn");
        turn.put("checked", true);
        if human { turn.put("yours", crate::clock::now()); }
        true
    });
}
/// The wake's turn made yours: no wake went in. Its reasons wait for the next one, and it is not counted.
fn taken_back(ap: &mut Obj) {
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
