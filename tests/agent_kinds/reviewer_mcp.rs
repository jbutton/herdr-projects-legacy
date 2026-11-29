//! A reviewer only reads, so a Claude reviewer starts without your own MCP servers (`--strict-mcp-config`): their tool
//! lists could fill its context before it read a file (upstream Shepherdr #1269). The working agent keeps them.
use crate::common;
use common::*;
use serde_json::{json, Value};
use sw::json::*;

fn pass() -> Value { json!({ "verdict": { "meets": true, "findings": [], "text": "Looks right." } }) }
fn starts(w: &World, reviewer: bool) -> Vec<String> {
    let r = regex::Regex::new(r"^agent start \S+-r ").unwrap();
    calls(w).into_iter().filter(|c| c.starts_with("agent start") && r.is_match(c) == reviewer).collect()
}

#[test]
fn a_claude_reviewer_starts_without_your_mcp_servers_and_the_worker_keeps_them() {
    let w = world_with(Opts { repo: true, settings: json!({ "worker.agent": "claude", "reviewer.agent": "claude", "reviewer.fallback": "none", "review.rounds": 0 }), ..Default::default() });
    w.script(json!({ "worker": [step(1)], "reviewer": [pass()] }));
    let id = w.add("No MCP in review");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "approval", "{} {}", t.s("msg"), t.at("failure"));
    let (review, work) = (starts(&w, true), starts(&w, false));
    assert!(review.len() == 1 && review[0].contains(" --strict-mcp-config"), "{review:?}");
    assert!(!work.is_empty() && work.iter().all(|c| !c.contains("--strict-mcp-config")), "{work:?}");
}

#[test]
fn only_a_role_that_looks_is_started_without_mcp_servers() {
    let _w = world();
    let args = |k: &str, no_mcp: bool| sw::agents::start::start_args(k, &sw::agents::start::StartOpts { no_mcp, ..Default::default() }).unwrap();
    assert!(args("claude", true).iter().any(|a| a == "--strict-mcp-config"), "{:?}", args("claude", true));
    assert!(!args("claude", false).iter().any(|a| a.contains("mcp")), "{:?}", args("claude", false));
    // A program with no such switch starts as it is.
    assert_eq!(args("codex", true), args("codex", false));
}
