//! A task's place in the queue for a free slot (`board.agents` all taken): `Q#1` gets the next slot, `Q#2` the one
//! after. The board starts waiting tasks in this order (actions/start.rs: start_queued), so the row, the task panel,
//! `list`, `details`, herdr's sidebar and the web Board all say the same place. A task delegated with `--after` is
//! queued too, after the tasks it waits for (after.rs): the same mark and colour, no place, and "queued after HSW-6". One
//! that waits for room on a disk (leftovers/room.rs) keeps its place, and says it waits for disk space, not a slot.
use crate::json::*;

/// Queued: started, no slot yet, queued after other tasks to be done, or stopped to wait by itself for its usage or run
/// window (`held`): it waits, nobody works on it, so it is never a moon.
pub fn queued(r: &Obj) -> bool { (r.s("stage") == "queued" || waits_after(r) || held(r)) && !r.b("archivedAt") }
/// Stopped to wait by itself, not for you: for its usage window's reset or for its run window to open (limits/run.rs).
pub fn held(r: &Obj) -> bool { crate::limits::run::waits_by_itself(r) }
/// Queued after other tasks to be done (after.rs), and nothing in the way: one whose wait went wrong waits for you.
pub fn waits_after(r: &Obj) -> bool { r.s("stage") == crate::after::STAGE && !r.b("afterBlocked") && !r.b("archivedAt") }
/// The waiting tasks of one herdr session, in the order they get a slot: the first to wait first.
pub fn order<'a>(all: impl IntoIterator<Item = &'a Obj>, socket: &str) -> Vec<&'a Obj> {
    let mut waiting: Vec<&Obj> = all.into_iter().filter(|t| t.s("stage") == "queued" && crate::herdr::cli::same_socket(t.at("link").s("socket"), socket)).collect();
    waiting.sort_by_key(|t| t.i("queuedAt"));
    waiting
}
/// Each waiting task's place, by its id: the tasks and their attempts (`tries`) together, as the slots count them.
pub fn places<'a>(all: impl IntoIterator<Item = &'a Obj>) -> Vec<(String, i64)> {
    let all: Vec<&Obj> = all.into_iter().collect();
    let mut sockets: Vec<&str> = vec![];
    for s in all.iter().filter(|t| t.s("stage") == "queued").map(|t| t.at("link").s("socket")) { if !sockets.iter().any(|x| crate::herdr::cli::same_socket(x, s)) { sockets.push(s); } }
    // A task held back (for its window, for extra usage) waits for no slot: it has no place.
    sockets.into_iter().flat_map(|s| order(all.iter().copied(), s).into_iter().filter(|t| !waits_usage(t) && !waits_window(t)).enumerate().map(|(n, t)| (t.t("id"), n as i64 + 1)).collect::<Vec<_>>()).collect()
}
/// Writes each waiting task's place as `queuePlace` on the board's rows (and their attempts), and takes it off the rest.
pub fn number(rows: &mut [Obj]) {
    let at = places(rows.iter().flat_map(|r| std::iter::once(r).chain(r.arr("tries").iter().filter_map(|c| c.as_object()))));
    let place = |o: &mut Obj| match at.iter().find(|(id, _)| id == o.s("id")) { Some((_, n)) => o.put("queuePlace", *n), None => o.del("queuePlace") };
    for r in rows.iter_mut() {
        place(r);
        if let Some(tries) = r.get_mut("tries").and_then(|x| x.as_array_mut()) { for c in tries.iter_mut() { if let Some(o) = c.as_object_mut() { place(o); } } }
    }
}
/// `Q#2`, or nothing where the task does not wait or its place is not known.
pub fn tag(r: &Obj) -> String { if queued(r) && r.i("queuePlace") > 0 { format!("Q#{}", r.i("queuePlace")) } else { String::new() } }
/// It waits for room on a disk (leftovers/room.rs), not for a free slot.
pub fn waits_disk(r: &Obj) -> bool { r.s("stage") == "queued" && r.b("diskWait") && !r.b("archivedAt") }
/// It is held back for extra usage (usage/gate.rs): its own line says what for.
pub fn waits_usage(r: &Obj) -> bool { r.s("stage") == "queued" && r.b("usageWait") && !r.b("archivedAt") }
/// It is held for its run window (run_window/gate.rs): its own line says until when.
pub fn waits_window(r: &Obj) -> bool { crate::run_window::gate::start_waits(r) }
/// What a task in the queue waits for, in words: "waiting for disk space", or "waiting for a free slot".
pub fn waits_for(r: &Obj) -> &'static str { if waits_disk(r) { DISK } else { WAITING } }
/// "waiting for a free slot, Q#2", "waiting for disk space, Q#1", or "queued after HSW-6": where a queued task stands, in words.
pub fn words(r: &Obj) -> String {
    if waits_after(r) { return crate::after::row_line(r); }
    if waits_usage(r) || waits_window(r) || held(r) { return r.t("msg"); }
    let (w, q) = (waits_for(r), tag(r)); if q.is_empty() { w.into() } else { format!("{w}, {q}") }
}
/// The same in a word or two, for herdr's sidebar (its place is beside it): "queued", or "waiting for disk space".
pub fn short(r: &Obj) -> &'static str {
    if waits_disk(r) { DISK } else if waits_usage(r) || crate::usage::words::waits_window(r) { USAGE } else if waits_window(r) || crate::run_window::words::paused(r) { crate::run_window::words::WAITS } else { crate::status_words::QUEUED }
}
pub const WAITING: &str = "waiting for a free slot";
pub const DISK: &str = "waiting for disk space";
pub const USAGE: &str = "waiting for the usage window";
