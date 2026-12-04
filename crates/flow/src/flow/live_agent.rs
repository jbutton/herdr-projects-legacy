//! The agent open in a task's pane, beside what its settings give now (docs/models.md): a delegate ends one that runs
//! another program or model than `worker.agent` and starts the one the setting names (actions/start.rs,
//! delegate/switch.rs); `show` and `details` say so until then; `stop` and `describe` name it.
use super::live::owns_pane;
use super::task::h;
use crate::agents::kinds::{all, kind_named};
use crate::agents::models::same::same_model;
use crate::clock::{iso, now};
use crate::delegate::resumable;
use crate::err::Res;
use crate::herdr::cli::{current_socket, fake, same_socket, socket_exists};
use crate::json::*;
use crate::plan;
use crate::store::files::dir_of;
use crate::store::settings::lookup::setting_text;
use crate::store::settings::values::agent_of;
use crate::store::tasks::Task;

/// The agent: its program as the board names it, the model it runs ("" when not known yet), and whether it is in a turn.
pub struct Live { pub kind: String, pub model: String, pub working: bool }
impl Live {
    /// `claude claude-opus-5-5`, or the program alone.
    pub fn named(&self) -> String { [self.kind.as_str(), self.model.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ") }
    /// As a setting writes it: `claude/claude-opus-5-5`.
    pub fn setting(&self) -> String { if self.model.is_empty() { self.kind.clone() } else { format!("{}/{}", self.kind, self.model) } }
}
/// herdr's name for the program, as the board's table has it (`antigravity-cli` is agy).
fn kind_of(name: &str) -> String {
    kind_named(name).or_else(|| all().find(|k| k.integration == name)).map(|k| k.name.to_string()).unwrap_or_else(|| name.to_string())
}
/// The agent open in the task's own pane now: None with no pane, no agent in it, or the task in another herdr session.
/// Its model is the one the task learned from its turns (not Claude Code's `<synthetic>` of an error), or the plan's
/// writer's while that one writes the plan.
pub fn live_agent(t: &Task) -> Option<Live> {
    let (pane, sock) = (t.at("link").s("pane"), t.at("link").s("socket"));
    if pane.is_empty() || (!sock.is_empty() && !same_socket(sock, &current_socket())) { return None; }
    if fake().is_none() && !socket_exists(&current_socket()) { return None; }
    let a = h(t).agent_get(pane).ok().flatten()?;
    if !owns_pane(t, &a) { return None; }
    let kind = kind_of(a.s("agent"));
    let model = if plan::planner(t) { t.at("plan").at("writer").t("model") } else if kind == t.s("agent") && !t.s("model").starts_with('<') { t.t("model") } else { String::new() };
    Some(Live { kind, model, working: ["working", "blocked"].contains(&a.s("agent_status")) })
}
/// What `worker.agent` (`setting`) asks of the live agent: nothing, another model of its program, or another program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Differs { No, Model, Program }
pub fn differs(live: &Live, setting: &str) -> Differs {
    let a = agent_of(setting);
    if a.kind.is_empty() { Differs::No } else if a.kind != live.kind { Differs::Program } else if same_model(&a.kind, &a.model, &live.model) { Differs::No } else { Differs::Model }
}
/// Beside `worker.agent` in `show` and `details` while the live agent runs another program or model than the setting
/// gives now, one the board did not start among them (a pane herdr restored with a bare `--resume`): "" else.
pub fn live_line(t: &Task) -> String {
    if plan::planner(t) { return String::new(); }
    let Some(l) = live_agent(t) else { return String::new() };
    if differs(&l, &setting_text("worker.agent", Some(t))) == Differs::No { return String::new(); }
    format!("its live agent runs {}; the setting applies when it next starts (a delegate restarts it)", l.named())
}
/// A delegate that applies a changed `worker.agent` to the agent that was still open: what it ran, what the setting
/// names, whether that is another program (handed over: delegate/switch.rs), and the words the task's log has.
pub struct Change { pub from: String, pub to: String, pub program: bool, pub words: String }
impl Change {
    /// As the task keeps it (`liveChange`), with `at`, the delegate's own `queuedAt`.
    pub fn json(&self, at: i64) -> Value { json!({ "at": at, "from": self.from, "to": self.to, "words": self.words, "handOver": self.program }) }
}
/// What the delegate that queued the task changed of the agent it found open, in words: "" when it changed nothing.
pub fn applied(t: &Task) -> String { let c = t.at("liveChange"); if c.b("words") && c.i("at") == t.i("queuedAt") { c.t("words") } else { String::new() } }
/// Before a delegate changes anything (`next`: the task with the settings it was given): its agent still open on
/// another program or model than `worker.agent` now gives is ended, as a hand-over ends one, so that the start that
/// follows is on the setting. Refused, with nothing changed, while that agent is in a turn or when it does not end.
/// `may`: the delegate's own refusals, asked first: nothing is ended for a delegate that is refused anyway.
pub fn end_for_delegate(next: &Task, may: impl FnOnce() -> Res<()>) -> Res<Option<Change>> {
    if plan::planner(next) { return Ok(None); }
    let Some(l) = live_agent(next) else { return Ok(None) };
    let to = setting_text("worker.agent", Some(next));
    let d = differs(&l, &to);
    if d == Differs::No { return Ok(None); }
    may()?;
    let id = next.t("id");
    if l.working { crate::fail!("{id}: its agent is working on {}; stop it, then delegate again", l.named()); }
    if !h(next).pane_quit(next.at("link").s("pane"), 6000) { crate::fail!("{id}: its agent ({}) did not end; nothing changed", l.named()); }
    let how = if d == Differs::Program { format!("handed over to {} with what was done", agent_of(&to).kind) }
        else if resumable(next) { "restarted with its conversation".into() } else { "restarted, its conversation could not be resumed".into() };
    let words = format!("worker.agent changed: {} → {to}: {how}", l.setting());
    log(&id, &words);
    Ok(Some(Change { from: l.setting(), to, program: d == Differs::Program, words }))
}
/// One line at the end of the task's own log (runner.log).
fn log(id: &str, words: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(dir_of(id));
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(dir_of(id).join("runner.log")).and_then(|mut f| writeln!(f, "{} {words}", iso(now())));
}
