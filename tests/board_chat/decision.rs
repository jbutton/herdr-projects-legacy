//! A coordinator's question for a decision in the chat: the word `decision` that starts its first line is red and bold,
//! with the red circle before it or without (the form from before the circle), in a dark theme and a light one, for
//! this machine's coordinator, a project's and another machine's; the rest of the line, and a message with no mark,
//! keep their look. Its row reads both forms as asking you, even when the message goes on after the question.
use crate::common;
use common::board::{open, Board};
use common::*;
use serde_json::json;
use sw::board::theme::{resolve, Seen, Theme};
use sw::board::update::heads::machine_id;
use sw::board::update::{update, Event};
use sw::board::view::textbox::box_ink;
use sw::coordinator::decision::EXAMPLE;
use sw::shown::ink::{Ink, Inked};

fn coord_world() -> World {
    let w = world_with(Opts { repo: true, settings: json!({ "coordinator.agent": "claude", "review.when": "never", "board.machines": "otherbox" }), ..Default::default() });
    let home = w.base.join("home-coord"); std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("HERDR_PROJECTS_COORDINATOR_DIR", &home) };
    w
}
fn drain() { flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); }); }
fn theme(name: &str) -> Theme { let r = resolve(&Default::default(), None, name, Seen::default()); Theme { pal: r.pal, ground: r.ground, symbols: true, plain: false, name: r.name, web: false } }
/// The inks (and boldness) of the pieces under `needle` on the first line inside the box that has it.
fn inks(lines: &[Inked], needle: &str) -> Vec<(Ink, bool)> {
    let l = lines.iter().find(|l| l.text().contains(needle) && !l.text().contains('❯')).unwrap_or_else(|| panic!("no line has {needle:?}: {:#?}", lines.iter().map(|l| l.text()).collect::<Vec<_>>()));
    let from = l.text().find(needle).unwrap();
    let (to, mut at, mut out) = (from + needle.len(), 0, vec![]);
    for p in &l.0 { let end = at + p.t.len(); if end > from && at < to && !p.t.trim().is_empty() { out.push((p.c, p.bold)); } at = end; }
    out
}
/// The message in the box: the word is red and bold, the rest of its line is in the ink of a message with no mark.
fn marked(s: &mut Board, rest: &str, plain: &[(Ink, bool)]) {
    let lines = s.inked(100);
    assert_eq!(inks(&lines, "decision"), vec![(Ink::Red, true)], "{:#?}", lines.iter().map(|l| l.text()).collect::<Vec<_>>());
    assert_eq!(inks(&lines, rest), plain[..1].to_vec(), "{rest}");
    assert_eq!(inks(&lines, "`").first(), plain.first(), "its backticks keep their look");
}

#[test]
fn the_word_decision_is_red_and_bold_with_the_circle_or_without_in_a_dark_theme_and_a_light_one() {
    let w = coord_world();
    let said = [format!("{EXAMPLE}\n\nDraft 1: Thanks, merged."), "`decision` **Archive PRJ-3?**".to_string(), "Six tasks are in progress.".to_string()];
    w.script(json!({ "coordinator": said.iter().map(|t| json!({ "said": t })).collect::<Vec<_>>() }));
    let mut s = open(&w.root, 34); s.s.side = false;
    let send = |s: &mut Board, text: &str| { s.typed(text); s.press(&["enter"]); drain(); s.load(); };
    // a message with no mark: its words in one ink, nothing in red
    let quiet = |s: &mut Board| inks(&s.inked(100), "Six tasks are in progress.");
    send(&mut s, "what should I decide?");
    for name in ["catppuccin", "catppuccin-latte"] { // dark and light
        s.theme = theme(name);
        assert_ne!(s.theme.ink(Ink::Red), s.theme.ink(Ink::Soft), "{name}: red is its own colour");
        let lines = s.inked(100);
        assert!(lines.iter().any(|l| l.text().contains("🔴 `decision` Post the 5 replies?")), "{:#?}", lines.iter().map(|l| l.text()).collect::<Vec<_>>());
        // its row asks you (`?`), though the message ends on a draft: the box's edge is red
        assert_eq!(box_ink(&s.s, None), Ink::Red, "{name}");
        assert!(regex::Regex::new(r"\n[ ▌]\? [▾▸] ").unwrap().is_match(&s.text()), "{}", s.text());
    }
    send(&mut s, "and the old one?");
    send(&mut s, "anything else?");
    let plain = quiet(&mut s);
    assert!(!plain.is_empty() && plain.iter().all(|x| x.0 != Ink::Red && !x.1), "{plain:?}");
    assert_ne!(box_ink(&s.s, None), Ink::Red, "a message with no question does not ask you");
    // the whole conversation: each message as it came
    s.press(&[&sw::board::keys::key_name("chatScrollUp")]);
    for name in ["catppuccin", "catppuccin-latte"] {
        s.theme = theme(name);
        marked(&mut s, " Post the 5 replies?", &plain);
        marked(&mut s, " Archive PRJ-3?", &plain);
        assert_eq!(inks(&s.inked(100), "Draft 1: Thanks, merged."), plain[..1].to_vec(), "only the first line");
        assert_eq!(quiet(&mut s), plain);
    }
}

#[test]
fn a_projects_and_another_machines_coordinator_ask_the_same_way_and_their_rows_ask_you() {
    let w = coord_world();
    w.add("Fix the login");
    let mut s = open(&w.root, 40); s.s.side = false;
    update(&mut s.s, Event::Machines(sw::remote::machines()));
    let talk = |t: &str| json!([{ "you": false, "text": t }]);
    let machine = json!({ "state": "idle", "readable": true, "talk": talk("`decision` **Restart the runner?**\nIt hung twice.") });
    let answer = json!({ "host": "otherbox", "version": "9.0.0", "coordinator": machine, "tasks": [], "autopilot": {},
        "coordinators": { "machine": machine, "project:gtm": { "state": "idle", "readable": true, "talk": talk(&format!("{EXAMPLE}\n\n1. Thanks!")) }, "project:quiet": { "state": "idle", "readable": true, "talk": talk("Nothing to do: `decision` later.") } } });
    update(&mut s.s, Event::Remote { label: "otherbox".into(), answer: Ok(answer) });
    while s.s.scope != "*" { s.press(&["alt+m"]); }
    s.press(&["tab"]); assert_eq!(s.s.show, 1); // Coordinators: the project rows show
    for (id, line, asks) in [(machine_id("otherbox"), "`decision` Restart the runner?", true), ("head:repo\totherbox\tgtm".to_string(), "🔴 `decision` Post the 5 replies?", true), ("head:repo\totherbox\tquiet".to_string(), "Nothing to do: `decision` later.", false)] {
        s.s.sel = id.clone(); s.load(); s.press(&["space"]);
        assert!(s.s.reply && s.s.reply_id == id, "{id}");
        if !s.text().contains(line) { s.press(&[&sw::board::keys::key_name("chatMessage")]); } // the latest message shows
        for name in ["catppuccin", "catppuccin-latte"] {
            s.theme = theme(name);
            let lines = s.inked(100);
            assert!(lines.iter().any(|l| l.text().contains(line)), "{id}: {:#?}", lines.iter().map(|l| l.text()).collect::<Vec<_>>());
            let word = inks(&lines, "decision");
            if asks { assert_eq!(word, vec![(Ink::Red, true)], "{id} {name}"); } else { assert!(word.iter().all(|x| x.0 != Ink::Red && !x.1), "{id}: only a first line that starts with it: {word:?}"); }
            assert_eq!(box_ink(&s.s, None) == Ink::Red, asks, "{id}");
        }
        s.press(&["space"]);
    }
}

#[test]
fn both_forms_ask_you_on_the_row_and_a_question_it_ended_on_still_does() {
    let _w = common::world();
    let asks = |t: &str| sw::coordinator::far::read(&json!({ "state": "idle", "talk": [{ "you": false, "text": t }] })).unwrap().asks;
    assert_eq!(asks(&format!("{EXAMPLE}\n\nDraft 1: Thanks.")), "Post the 5 replies?");
    assert_eq!(asks("`decision` **Post the 5 replies?**\n\nDraft 1: Thanks."), "Post the 5 replies?");
    assert_eq!(asks("Done. Anything else?"), "Done. Anything else?", "a question it ended on, as before");
    assert_eq!(asks("Done.\n\n`decision` comes later."), "");
    // working, or your own words last: it does not wait for you
    assert_eq!(sw::coordinator::far::read(&json!({ "state": "working", "talk": [{ "you": false, "text": EXAMPLE }] })).unwrap().asks, "");
    assert_eq!(sw::coordinator::far::read(&json!({ "state": "idle", "talk": [{ "you": true, "text": EXAMPLE }] })).unwrap().asks, "");
}
