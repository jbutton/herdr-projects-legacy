//! A wake and the words you typed into the coordinator's box and did not send: the wake waits while they are there
//! (only what is drawn plain counts, never the program's own faint suggestion), and a wake glued to words typed at the
//! same instant is no wake: its turn is yours, and its reasons wait for the next one.
use crate::common;
use common::pilot::*;
use common::*;
use serde_json::json;
use sw::agents::input_box::typed;
use sw::coordinator::co::Co;
use sw::json::*;

const RULE: &str = "────────────────────────────────────────────────────────";
/// Claude Code's screen at rest, its box's line as given.
fn claude_screen(row: &str) -> String { format!("⏺ Proj has one task open.\n\n{RULE}\n{row}\n{RULE}\n  ⏵⏵ bypass permissions on (shift+tab to cycle)\n") }
/// What herdr reads off its pane from now on.
fn shows(w: &World, co: &Co, screen: &str) {
    let pane = pane_of(co);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["screen"] = json!(screen); } } });
}
/// On, its first wake typed in and answered: a quiet coordinator, a gap of a minute, no timer.
fn on_and_quiet(w: &World, co: &Co) {
    ok(&["autopilot", "on", "--project", "proj", "--goal", "Docs", "--autopilot.every", "none", "--autopilot.gap", "1m"]);
    tick(w); tick(w);
    assert_eq!(prompts_of(w, co).len(), 1, "{:?}", prompts_of(w, co));
}
fn queue(co: &Co) -> Vec<serde_json::Value> { sw::coordinator::state::get(co).unwrap().arr("queue").to_vec() }
/// The pump's next try: the keeper ticks again a few seconds on.
fn again(w: &World) { sw::clock::advance(4000); tick(w); }

#[test]
fn the_box_holds_only_what_is_drawn_plain_after_its_prompt_mark() {
    assert_eq!(typed(&claude_screen("❯\u{a0}observe")), "observe");
    assert_eq!(typed(&claude_screen("❯\u{a0}")), "");
    // Claude Code's suggestion of your next prompt, and Codex's placeholder: faint, nobody's words
    assert_eq!(typed(&claude_screen("❯\u{a0}\x1b[0m\x1b[2mis CI green yet?\x1b[0m\r")), "");
    assert_eq!(typed("› \x1b[2mAsk Codex to do anything\x1b[0m\n\n  100% context left"), "");
    // a colour's own numbers are no faint, and faint ends where its sequence says
    assert_eq!(typed(&claude_screen("\x1b[38;2;153;153;153m❯\x1b[0m\u{a0}\x1b[38;5;2mgreen\x1b[0m")), "green");
    assert_eq!(typed(&claude_screen("❯ \x1b[2mhint\x1b[22m mine")), "mine");
    // a draft of several lines, a box with edges, and no box at all
    assert_eq!(typed(&format!("{RULE}\n❯ first line\n  second line\n{RULE}\n  ⏵⏵ accept edits on")), "first line\nsecond line");
    assert_eq!(typed("╭──────────────────╮\n│ > half typed     │\n╰──────────────────╯\n"), "half typed");
    assert_eq!(typed("user@host:~$ "), "");
}

#[test]
fn a_wake_waits_while_its_box_holds_words_you_typed_and_goes_in_once_the_box_is_empty() {
    let w = pilot_world();
    let co = proj(&w);
    on_and_quiet(&w, &co);
    shows(&w, &co, &claude_screen("❯\u{a0}observe"));
    let id = w.add("One");
    minutes(2); tick(&w);
    assert_eq!(prompts_of(&w, &co).len(), 1, "not typed over your words: {:?}", prompts_of(&w, &co));
    assert_eq!(queue(&co).len(), 1); assert!(queue(&co)[0].b("autopilot"));
    again(&w); again(&w);
    assert_eq!(prompts_of(&w, &co).len(), 1, "still there: it still waits");
    assert_eq!(record(&co).i("woke"), 1, "a wake that waits is not counted");
    // you sent or cleared them: the box is empty, and the wake goes in at the pump's next try
    shows(&w, &co, &claude_screen("❯\u{a0}"));
    again(&w);
    assert_eq!(prompts_of(&w, &co).last().unwrap(), &format!("Autopilot: {} was added", short(&id)));
    assert!(queue(&co).is_empty());
    assert_eq!(record(&co).i("woke"), 2);
}

#[test]
fn a_box_that_shows_only_the_programs_own_suggestion_takes_the_wake_at_once() {
    let w = pilot_world();
    let co = proj(&w);
    on_and_quiet(&w, &co);
    shows(&w, &co, &claude_screen("❯\u{a0}\x1b[0m\x1b[2mis CI green yet?\x1b[0m"));
    let id = w.add("One");
    minutes(2); tick(&w);
    assert_eq!(prompts_of(&w, &co).last().unwrap(), &format!("Autopilot: {} was added", short(&id)));
    assert!(queue(&co).is_empty());
}

#[test]
fn a_wake_glued_to_words_typed_at_the_same_instant_is_no_wake_its_turn_is_yours() {
    let w = pilot_world();
    let co = proj(&w);
    on_and_quiet(&w, &co);
    let yours = w.add("Yours");
    // Its box looked empty to the pump, and you typed "observe" in that same instant: the two go in as one message.
    let pane = pane_of(&co);
    w.patch(|s| { for p in s["panes"].as_array_mut().unwrap() { if p.s("pane_id") == pane { p["agent"]["box"] = json!("observe"); } } });
    w.script(json!({ "coordinator": [{ "said": "Observing.", "status": "working" }] }));
    minutes(2); tick(&w);
    let wake = format!("Autopilot: {} was added", short(&yours));
    assert_eq!(prompts_of(&w, &co).last().unwrap(), &format!("observe\n{wake}"));
    // the turn is yours: a `tell` you asked for is not refused as an autopilot wake's
    in_pane(&w, &pane);
    assert!(!sw::autopilot::turn::autopilot_turn(&co));
    if let Err(e) = cli(&["tell", &yours, "hi"]) { assert!(!e.msg.contains("autopilot wake"), "{}", e.msg); }
    in_pane(&w, "");
    // no wake went in: not counted, and its reasons wait for the next one
    let ap = record(&co);
    assert!(ap.at("turn").is_null() && ap.at("wake").is_null(), "{ap:?}");
    assert_eq!(ap.i("woke"), 1);
    assert_eq!(ap.arr("wakes").len(), 1);
    assert!(ap.arr("pending").iter().any(|r| r.s("task") == yours), "{ap:?}");
    // your turn ends, the gap passes: the wake goes in on its own (with what your `tell` set going since)
    end_turn(&w, &co); tick(&w);
    minutes(2); tick(&w);
    assert!(prompts_of(&w, &co).last().unwrap().starts_with(&wake), "{:?}", prompts_of(&w, &co));
    assert_eq!(record(&co).i("woke"), 2);
}

#[test]
fn a_wake_that_went_in_alone_stays_a_wake_once_its_message_is_found() {
    let w = pilot_world();
    let co = proj(&w);
    on_and_quiet(&w, &co);
    let id = w.add("One");
    w.script(json!({ "coordinator": [{ "said": "On it.", "status": "working" }] }));
    minutes(2); tick(&w);
    assert_eq!(prompts_of(&w, &co).last().unwrap(), &format!("Autopilot: {} was added", short(&id)));
    assert!(record(&co).at("turn").b("checked"), "{:?}", record(&co));
    in_pane(&w, &pane_of(&co));
    assert!(sw::autopilot::turn::autopilot_turn(&co));
    assert!(refused(&["tell", &id, "hi"]).contains("Refused in an autopilot wake"));
    in_pane(&w, "");
    assert_eq!(record(&co).i("woke"), 2);
}
