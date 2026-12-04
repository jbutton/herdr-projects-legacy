//! The `tailscale` program, for the links the board shares (its own, and the web UI's through the front door): whether
//! it runs for them at all (`board.links`, with `HERDR_PROJECTS_LINKS=local` winning), read for each link so that a
//! change counts for the next one in every process; and one call of it, stopped when it has not ended within 10
//! seconds and then counted as failed, with a line in `jobs.log` in the data folder. A Tailscale CLI older than the
//! Tailscale that runs can wait for ever: every caller falls back to a 127.0.0.1 link, or leaves things as they are,
//! when a call fails.
use crate::store::files::data_dir;
use crate::store::settings::lookup::setting_text;
use std::process::{Command, Stdio};

/// How long one call may take before it is stopped. `HERDR_PROJECTS_TAILSCALE_MS` sets another limit, for a test.
pub fn limit_ms() -> u64 { std::env::var("HERDR_PROJECTS_TAILSCALE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(10_000) }

/// Whether a `tailscale` program is on this process's PATH. Nothing is run to find out.
pub fn installed() -> bool {
    use std::os::unix::fs::PermissionsExt;
    let runs = |p: std::path::PathBuf| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| runs(d.join("tailscale"))))
}

/// Whether you keep links off Tailscale: `board.links` is `local`, or `HERDR_PROJECTS_LINKS=local`. Then no `tailscale`
/// command runs for any link: not for the board's own, nor for the web UI's link through the front door (webui/link.rs).
/// Asked each time and never kept: a change of the setting counts for the next link, in the keeper, the page server
/// and the runners alike, without a restart.
pub fn turned_off() -> bool { std::env::var("HERDR_PROJECTS_LINKS").as_deref() == Ok("local") || setting_text("board.links", None) == "local" }
/// Why a link was left alone while links are kept local, for a message.
pub const KEPT_LOCAL: &str = "`board.links` is `local`, so the board runs no `tailscale` command";
/// How the board's links are shared now: `tailscale` (privately on your tailnet) or `local` (127.0.0.1). Local when you
/// keep them so (`turned_off`), or when Tailscale is not installed here.
pub fn link_mode() -> &'static str { if turned_off() || !installed() { "local" } else { "tailscale" } }

/// A call that had not ended within the time: it was stopped.
#[derive(Debug, PartialEq, Eq)]
pub struct Late;
/// One call of `tailscale`: its output when it ended well, None when it failed or could not start, `Late` when it had
/// not ended within `limit_ms` (it is stopped, and `jobs.log` says so).
pub fn call(a: &[&str]) -> Result<Option<String>, Late> {
    let Ok(child) = Command::new("tailscale").args(a).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() else { return Ok(None) };
    let ms = limit_ms();
    match crate::herdr::cli::wait_with_timeout(child, ms) {
        Ok(r) => Ok((r.status == 0).then_some(r.stdout)),
        Err(e) if e.code == "timeout" => { note_late(a, ms); Err(Late) }
        Err(_) => Ok(None),
    }
}
/// One call's output: None for a failure of any kind, a late one too.
pub fn run(a: &[&str]) -> Option<String> { call(a).ok().flatten() }

/// The one line a stopped call leaves, in `jobs.log` with the board's other background work that belongs to no task.
fn note_late(a: &[&str], ms: u64) {
    use std::io::Write;
    let what = crate::store::repos::stopped(&format!("tailscale {}", a.join(" ")), ms);
    let line = format!("{} {} {what}: stopped, and counted as failed, so a link made now is a 127.0.0.1 one (`herdr-projects set board.links local` shares links there without calling tailscale)", crate::clock::iso(crate::clock::now()), std::process::id());
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("jobs.log")).and_then(|mut f| writeln!(f, "{line}"));
}
