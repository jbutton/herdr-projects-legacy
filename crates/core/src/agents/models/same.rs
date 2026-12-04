//! Is the model a program runs the one a setting names? The setting may name it short (claude's `opus`), with what
//! follows the name (`[1m]`, cursor's `[effort=high]`, pi's `:high`), or after a provider (`anthropic/…`); the program
//! says its full name (`claude-opus-5-5`, maybe with a date after it). Used where a live agent is held against
//! `worker.agent` (flow/live_agent.rs).
use super::cut;
use crate::agents::kinds::kind;

/// The name as it is compared: lower-case, without what follows it and without a provider before it.
fn bare(k: &str, m: &str) -> String {
    let m = m.trim().to_lowercase();
    let m = match kind(k).and_then(|a| cut(a, &m)) { Some((base, _)) => base.to_string(), None => m };
    m.rsplit('/').next().unwrap_or("").to_string()
}
/// `wanted` (what a setting names, "" for none) and `runs` (the model the program said it runs, "" when not known):
/// the same model, by `k`'s own names. A setting that names no model, or the program's `default`, asks for none; a
/// model not known yet cannot be told apart, and counts as the same.
pub fn same_model(k: &str, wanted: &str, runs: &str) -> bool {
    let (w, r) = (bare(k, wanted), bare(k, runs));
    if w.is_empty() || w == "default" || r.is_empty() || w == r { return true; }
    // A full name with its date after it (claude-haiku-4-5 runs as claude-haiku-4-5-20251001); gpt-6.1-sol is another.
    if r.strip_prefix(&w).and_then(|rest| rest.strip_prefix('-')).is_some_and(|d| d.len() >= 6 && d.chars().all(|c| c.is_ascii_digit())) { return true; }
    // A short name is the newest of its kind: `opus` is any claude-opus-…, `opusplan` runs as opus.
    let short = kind(k).is_some_and(|a| a.models.aliases.contains(&w.as_str()));
    short && r.split('-').any(|p| p.len() >= 3 && p.chars().all(|c| c.is_ascii_alphabetic()) && w.starts_with(p))
}
