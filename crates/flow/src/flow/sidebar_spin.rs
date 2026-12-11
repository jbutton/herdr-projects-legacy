//! The turning mark in herdr's sidebar: who is at work on an entry, shown at the start of its second row. A yellow moon
//! (`◐◓◑◒`) while an agent or a reviewer works, a grey arc (`◜◝◞◟`) while the board runs its own step (it starts, sets
//! up, checks, pushes, merges), the board's still clock (`◷`, in the queue's magenta) while the task waits (for a slot,
//! other tasks, or its usage or run window: nobody works, so it never turns), nothing otherwise. herdr's own dot reads only the pane, so a task the board checks has
//! an idle dot: this mark says something still happens. herdr draws no animation, so the mark is the `activity` token,
//! written again with its next frame by whoever ticks; each write lives a few seconds (`--ttl-ms`, herdr's per token),
//! so a mark nobody writes any more goes by itself, whichever process wrote it. With `board.sidebarSpin` off it stands
//! still, the first frame, written again as often all the same: a herdr that restarted, a write that failed or another
//! process ticking now never leaves it gone or stuck. Its colour is the config block's (extras/config.rs), by the
//! frame's own text: herdr colours a value only by rules on it.
use crate::herdr::Herdr;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// Who works: an agent (the task's or its reviewer, or a coordinator), or the board itself; or nobody, as it waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Spin { Agent, Board, Wait }
pub const AGENT_FRAMES: [&str; 4] = ["◐", "◓", "◑", "◒"];
pub const BOARD_FRAMES: [&str; 4] = ["◜", "◝", "◞", "◟"];
/// The board's own mark for a waiting task (theme/marks.rs), the same in every frame: it stands still.
pub const WAIT_FRAMES: [&str; 4] = ["◷"; 4];
/// The token herdr's row reads (`$activity`).
pub const TOKEN: &str = "activity";
/// How long one written frame lives: past the slowest writer's tick (a coordinator's, every 2 s).
const TTL_MS: &str = "4000";
/// About a frame a second: a writer ticking every second is a little early now and then, so a bit under one.
const STEP_MS: i64 = 800;

pub fn frames(s: Spin) -> &'static [&'static str; 4] { match s { Spin::Agent => &AGENT_FRAMES, Spin::Board => &BOARD_FRAMES, Spin::Wait => &WAIT_FRAMES } }
fn turns() -> bool { crate::store::settings::lookup::setting("board.sidebarSpin", None).as_bool().unwrap_or(true) }

/// What this process last wrote to a pane: whose mark, which frame, when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown { pub spin: Spin, pub at: usize, pub when: i64 }
/// The next write, if any, from what was shown: at most one a second, each one moving the mark on a frame (or, standing
/// still, the same frame again before its last write runs out), so a writer that ticks every 2 s turns it as smoothly.
/// `Some(None)`: take the mark off.
pub fn next(had: Option<Shown>, want: Option<Spin>, now: i64, turning: bool) -> Option<Option<Shown>> {
    match (had, want) {
        (None, None) => None,
        (Some(_), None) => Some(None),
        (Some(h), Some(w)) if h.spin == w && now - h.when < STEP_MS => None,
        (h, Some(w)) => {
            let at = match h { Some(h) if h.spin == w && turning => (h.at + 1) % 4, _ => 0 };
            Some(Some(Shown { spin: w, at, when: now }))
        }
    }
}
/// The args of one write: the frame, living a few seconds, or the token taken off.
pub fn spin_args(shown: Option<Shown>) -> Vec<String> {
    match shown {
        Some(s) => vec!["--token".into(), format!("{TOKEN}={}", frames(s.spin)[s.at]), "--ttl-ms".into(), TTL_MS.into()],
        None => vec!["--clear-token".into(), TOKEN.into()],
    }
}
static LAST: LazyLock<Mutex<HashMap<String, Shown>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Turns the mark of one pane: its next frame where someone works, the mark taken off where nobody does any more.
/// Nothing is taken off a pane this process never marked. Never fails: a sidebar is a convenience.
pub fn turn(socket: &str, pane: &str, spin: Option<Spin>, now: i64) {
    if pane.is_empty() { return; }
    let turning = turns();
    let key = format!("{socket}|{pane}");
    let write = {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        let Some(w) = next(last.get(&key).copied(), spin, now, turning) else { return };
        match w { Some(s) => { last.insert(key, s); } None => { last.remove(&key); } }
        w
    };
    Herdr::new(Some(socket.to_string())).metadata(pane, &spin_args(write));
}
/// Forgets a pane: its mark was taken off with everything else the board wrote there.
pub fn forget(socket: &str, pane: &str) { LAST.lock().unwrap_or_else(|e| e.into_inner()).remove(&format!("{socket}|{pane}")); }
/// The mark as a value of herdr's row (`[ui.sidebar.agents]` in the config block): each frame coloured by a rule on its
/// own text, the agent's in the theme's yellow and bold, the board's in its light grey, the waiting clock in the queue's
/// magenta, as on the board. herdr takes
/// only `#rrggbb` there, so the colours are the theme's as the board resolves it; one it cannot name is left uncoloured,
/// and a frame with nothing to say gets no rule at all.
pub fn row_value() -> String {
    use crate::board::theme::{read_config, resolve, Seen, C};
    let want = crate::store::settings::lookup::setting("board.theme", None).as_str().unwrap_or("herdr").to_string();
    let pal = resolve(&read_config(), None, &want, Seen::default()).pal;
    let hex = |c: C| c.drawn().map(|x| format!(", fg = \"#{x:06x}\"")).unwrap_or_default();
    let rules = |s: Spin, ink: String, bold: bool| {
        if ink.is_empty() && !bold { return vec![]; }
        let mut fs: Vec<&str> = frames(s).to_vec(); fs.dedup(); // the clock's four frames are one
        fs.iter().map(|f| format!("{{ equals = \"{f}\"{ink}{} }}", if bold { ", bold = true" } else { "" })).collect::<Vec<_>>()
    };
    let all = [rules(Spin::Agent, hex(pal.yellow), true), rules(Spin::Board, hex(pal.check), false), rules(Spin::Wait, hex(pal.queue), false)].concat().join(", ");
    if all.is_empty() { return format!("\"${TOKEN}\""); }
    format!("{{ token = \"${TOKEN}\", rules = [{all}] }}")
}
