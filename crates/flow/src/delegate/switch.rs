//! A delegate that gave a task's agent, still open, another program (flow/live_agent.rs ended it as it queued the
//! task): the program `worker.agent` names takes the task over in the same pane with the hand-over prompt
//! (finish/hand_over.rs): the task, what was done so far and the last message of the one before it.
use crate::err::Res;
use crate::finish::hand_over::hand_over_to;
use crate::json::*;
use crate::research as r;
use crate::runner::Guard;
use crate::store::settings::values::agent_of;

/// The delegate's hand-over is still to make (`liveChange`, actions/start.rs).
pub fn due(t: &Obj) -> bool { t.at("liveChange").b("handOver") }
/// True when the new program is on the task. False when it could not be started: the start goes on as any start, on
/// the program the setting names, and fails there with the reason.
pub fn take_over(id: &str, g: &mut Guard) -> Res<bool> {
    let lc = g.check()?.at("liveChange").clone();
    let (from, to) = (lc.t("from"), lc.t("to"));
    // Research only or not is decided now, right before the program is started, as for any start.
    let mut refusal = None;
    g.set(|t| { t.obj_mut("liveChange").put("handOver", false); t.put("on", from.clone()); if let Err(e) = r::starts_as(t) { refusal = Some(e); } })?;
    if let Some(e) = refusal { return Err(e); }
    if hand_over_to(id, g, &format!("worker.agent now names {to}"), "", Some(&to))? { g.set(|t| { t.del("researchTurned"); t.del("chatTurned"); })?; return Ok(true); }
    let k = agent_of(&to).kind;
    g.set(|t| { t.put("on", Value::Null); t.put("agent", k.clone()); t.put("app", k.clone()); t.put("session", Value::Null); t.put("transcript", Value::Null); })?;
    Ok(false)
}
