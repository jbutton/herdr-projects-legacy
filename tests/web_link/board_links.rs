//! How the board's links are shared (`board.links`, tailscale.rs): through Tailscale by default where it is installed,
//! on 127.0.0.1 with `local` (and with `HERDR_PROJECTS_LINKS=local`) with no `tailscale` call at all, a change of the
//! setting counting for the next link in the same process; and a `tailscale` that never answers, stopped at its time
//! so the link is a local one, `jobs.log` says so, and the job goes on. With `local` the web UI's link through the
//! front door is left as it is, with no call either. Tailscale is a stand-in program here.
use crate::common;
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use sw::json::*;
use sw::review_page::artifact_base;
use sw::store::settings::change::{set_value, unset_value};
use sw::store::settings::lookup::Scope;
use sw::tailscale::link_mode;

const HOST: &str = "box.tail1.ts.net";
/// The port the page server says it has: never asked, only written into links.
const PORT: u16 = 45917;
/// Answers as Tailscale does, writing down every call; with `hang` there, it never answers (`exec`: the process that
/// is stopped is the one that waits, and its pid is written down).
const SCRIPT: &str = r#"#!/bin/sh
D='@DIR@'
echo "$*" >> "$D/ran"
if [ -e "$D/hang" ]; then echo $$ >> "$D/pids"; exec sleep 600; fi
case "$*" in
  "serve status --json") if [ -e "$D/served" ]; then printf '{"TCP":{"%s":{"HTTPS":true}}}' "$(cat "$D/served")"; else echo '{}'; fi ;;
  "status --json") echo '{"Self":{"DNSName":"@HOST@."}}' ;;
  "serve --bg --https="*) printf %s "${3#--https=}" > "$D/served" ;;
  *) echo "unexpected: tailscale $*" >&2; exit 1 ;;
esac
"#;

/// The stand-in first on the PATH, links made for real (no `HERDR_PROJECTS_LINKS`, a page server that runs: this very
/// process, as `serve.json` names it), and everything as it was once the test is over.
struct Tailnet { dir: PathBuf, path: String, kept: Vec<(&'static str, Option<String>)> }
fn tailnet(base: &Path) -> Tailnet {
    let dir = base.join("tailscale");
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    let script = dir.join("bin/tailscale");
    std::fs::write(&script, SCRIPT.replace("@DIR@", &dir.display().to_string()).replace("@HOST@", HOST)).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Run once before the test: macOS looks a new program over at its first start, which can take longer than a limit.
    let _ = std::process::Command::new(&script).arg("version").stderr(std::process::Stdio::null()).status();
    let _ = std::fs::remove_file(dir.join("ran"));
    let path = std::env::var("PATH").unwrap_or_default();
    let kept = ["HERDR_PROJECTS_LINKS", "HERDR_PROJECTS_NO_SERVER", "HERDR_PROJECTS_TAILSCALE_MS", "HERDR_PROJECTS_WEBUI"].map(|k| (k, std::env::var(k).ok())).to_vec();
    unsafe {
        std::env::set_var("PATH", format!("{}:{path}", dir.join("bin").display()));
        std::env::remove_var("HERDR_PROJECTS_LINKS"); std::env::remove_var("HERDR_PROJECTS_NO_SERVER");
    }
    sw::store::files::write_json(&sw::store::files::data_dir().join("serve.json"), &json!({ "pid": std::process::id(), "port": PORT })).unwrap();
    Tailnet { dir, path, kept }
}
impl Drop for Tailnet {
    fn drop(&mut self) {
        unsafe {
            std::env::set_var("PATH", &self.path);
            for (k, v) in &self.kept { match v { Some(v) => std::env::set_var(k, v), None => std::env::remove_var(k) } }
        }
    }
}
impl Tailnet {
    fn ran(&self) -> Vec<String> { read(&self.dir.join("ran")).lines().map(String::from).collect() }
    fn hang(&self) { std::fs::write(self.dir.join("hang"), "").unwrap(); }
    fn pids(&self) -> Vec<i64> { read(&self.dir.join("pids")).lines().filter_map(|l| l.trim().parse().ok()).collect() }
}
fn local() -> String { format!("http://127.0.0.1:{PORT}/proj/1") }
fn shared() -> String { format!("https://{HOST}:8750/proj/1") }
/// The lines of `jobs.log` about a stopped call.
fn stopped() -> Vec<String> { read(&sw::store::files::data_dir().join("jobs.log")).lines().filter(|l| l.contains("did not end within")).map(String::from).collect() }
fn you(name: &str, v: Option<&str>) { match v { Some(v) => { set_value(name, &json!(v), &Scope::you()).unwrap(); } None => { unset_value(name, &Scope::you()).unwrap(); } } }

#[test]
fn real_programs_by_default_links_go_through_tailscale_where_it_is_installed_and_stay_local_where_it_is_not() {
    let w = world();
    let ts = tailnet(&w.base);
    assert_eq!(link_mode(), "tailscale");
    assert_eq!(artifact_base("proj/1"), shared());
    assert_eq!(ts.ran(), vec!["serve status --json".to_string(), "status --json".into(), format!("serve --bg --https=8750 http://127.0.0.1:{PORT}")]);
    assert_eq!(artifact_base("proj/1"), shared(), "the share it made is used again");
    assert_eq!(ts.ran().iter().filter(|c| c.starts_with("serve --bg")).count(), 1);
    // The reviewer is told to share what it starts the same way.
    let brief = |t: &Obj| sw::finish::review_brief::review_brief(t, &sw::finish::review_brief::Brief { text: "Done.", change: None, to_land: false, ch: &obj(json!({ "review.evidence": true })), earlier: None, check: "" });
    let t = task(&w.add("Look"));
    assert!(brief(&t).contains("share it privately on their tailnet"), "{}", brief(&t));
    // No tailscale on the PATH: local, and nothing is run to find that out.
    let none: Vec<String> = ts.path.split(':').filter(|d| !Path::new(d).join("tailscale").exists()).map(String::from).collect();
    unsafe { std::env::set_var("PATH", none.join(":")) };
    let before = ts.ran().len();
    assert_eq!((link_mode(), artifact_base("proj/1")), ("local", local()));
    assert!(brief(&t).contains("give its http://127.0.0.1:<port>/ link") && !brief(&t).contains("tailscale"), "{}", brief(&t));
    assert_eq!(ts.ran().len(), before);
}

#[test]
fn real_programs_links_local_calls_no_tailscale_and_a_change_counts_for_the_next_link() {
    let w = world();
    let ts = tailnet(&w.base);
    you("board.links", Some("local"));
    assert_eq!((link_mode(), artifact_base("proj/1")), ("local", local()));
    // A whole job: a research task's report and its review's evidence page, both links local, and not one call.
    let dir = sw::store::files::reports_dir().join("proj").join("1");
    std::fs::create_dir_all(&dir).unwrap(); std::fs::write(dir.join("index.html"), "<h1>Found</h1>").unwrap();
    w.script(json!({ "worker": [{ "note": "Found it." }], "reviewer": [{ "verdict": { "meets": true, "text": "It answers it.", "findings": [], "artifacts": [{ "file": "out.txt", "caption": "What ran", "detail": "The command and its output" }] }, "evidence": { "out.txt": "ran it\n" } }] }));
    let id = sw::actions::filing::add(&w.root, "Why is it slow", sw::actions::filing::AddOpts { research: Some(true), ..Default::default() }).unwrap().t("id");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(t.at("report").s("link"), format!("{}/report/index.html", local()));
    let review = t.at("review");
    assert_eq!(review.arr("artifacts").iter().map(|a| a.t("link")).collect::<Vec<_>>(), vec![format!("{}/review.html", local())], "{review:?}");
    assert!(ts.ran().is_empty(), "no tailscale call at all: {:?}", ts.ran());
    // Back to the default: the very next link, in this same process, goes through Tailscale.
    you("board.links", None);
    assert_eq!((link_mode(), artifact_base("proj/1")), ("tailscale", shared()));
    assert!(!ts.ran().is_empty());
    // HERDR_PROJECTS_LINKS=local wins over the setting, whatever it says.
    you("board.links", Some("tailscale"));
    unsafe { std::env::set_var("HERDR_PROJECTS_LINKS", "local") };
    let before = ts.ran().len();
    assert_eq!((link_mode(), artifact_base("proj/1")), ("local", local()));
    assert_eq!(ts.ran().len(), before);
    // Only the two words, and yours only.
    let e = set_value("board.links", &json!("funnel"), &Scope::you()).unwrap_err().msg;
    assert!(e.contains("tailscale") && e.contains("local"), "{e}");
    assert!(set_value("board.links", &json!("local"), &Scope::repo("proj")).is_err());
}

#[test]
fn real_programs_a_tailscale_that_never_answers_is_stopped_the_link_is_local_and_the_job_goes_on() {
    let w = world();
    let ts = tailnet(&w.base);
    ts.hang();
    unsafe { std::env::set_var("HERDR_PROJECTS_TAILSCALE_MS", "1000") };
    let started = Instant::now();
    assert_eq!(artifact_base("proj/1"), local());
    assert!(started.elapsed() < Duration::from_secs(8), "a link within the time, not after tailscale: {:?}", started.elapsed());
    // One call that does not answer is enough: the others are not waited for too. (On a very busy machine the stand-in
    // may be stopped before it wrote the call down.)
    assert!(ts.ran().iter().all(|c| c == "serve status --json") && ts.ran().len() <= 1, "{:?}", ts.ran());
    let log = stopped();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].contains("tailscale serve status --json did not end within") && log[0].contains("stopped, and counted as failed") && log[0].contains("board.links local"), "{log:?}");
    // The job goes on: a research task's report gets its local link and the task is done.
    let dir = sw::store::files::reports_dir().join("proj").join("1");
    std::fs::create_dir_all(&dir).unwrap(); std::fs::write(dir.join("index.html"), "<h1>Found</h1>").unwrap();
    w.script(json!({ "worker": [{ "note": "Found it." }], "reviewer": [{ "verdict": { "meets": true, "text": "It answers it.", "findings": [] } }] }));
    let id = sw::actions::filing::add(&w.root, "Why is it slow", sw::actions::filing::AddOpts { research: Some(true), ..Default::default() }).unwrap().t("id");
    delegate(&id);
    let t = settle(&id);
    assert_eq!(t.s("stage"), "done", "{}", t.at("failure"));
    assert_eq!(t.at("report").s("link"), format!("{}/report/index.html", local()));
    // Every call that hung was stopped, with a line for each: none of them still runs.
    let pids = ts.pids();
    assert!(pids.iter().all(|p| !sw::store::files::pid_alive(*p)), "{pids:?}");
    assert!(stopped().len() >= 2 && stopped().len() >= pids.len(), "{:?} {pids:?}", stopped());
    // In the web UI's link step too: Tailscale did not say, so nothing is changed.
    assert!(sw::webui::link::read().is_none());
}

#[test]
fn real_programs_links_local_leaves_the_web_uis_link_as_it_is_with_no_tailscale_call_for_it_either() {
    use sw::extras::{extras, note};
    use sw::webui::{command as cmd, link};
    let w = world();
    let ts = tailnet(&w.base);
    // The web UI (named by hand), its front door up, and a link through that door, written down by an earlier yes.
    unsafe { std::env::set_var("HERDR_PROJECTS_WEBUI", "7317") };
    let mut m = sw::store::files::marker(); m.put("port", 7327);
    sw::store::files::write_json(&sw::webui::keep::door_file(), &serde_json::Value::Object(m)).unwrap();
    let mine = vec![json!({ "https": 443, "host": HOST, "was": 7317, "now": "http://127.0.0.1:7327" })];
    note(json!({ "webUi": "yes", "webUiLinks": mine }));
    you("board.links", Some("local"));
    // Every step of the link, by the front door's loop and by hand: nothing asked of Tailscale, nothing changed.
    assert!(link::read().is_none());
    let seen = link::look(7317, Some(7327));
    assert!(seen.ours.is_empty() && seen.direct.is_empty() && seen.open.is_empty());
    assert!(link::link(7317, 7327).is_empty());
    link::follow(7328, Some(7327), Some(7317));
    let e = link::unlink(Some(7327), Some(7317)).unwrap_err();
    assert!(e.contains("`board.links` is `local`") && e.contains("left as it is"), "{e}");
    let said = cmd::link_now();
    assert!(!said.b("ok") && said.s("msg").contains("`board.links` is `local`") && said.s("msg").contains("http://127.0.0.1:7327/"), "{said:?}");
    let status = cmd::main(&[]).s("msg").to_string();
    assert!(status.contains("Link: not looked at: `board.links` is `local`") && !status.contains("no private link yet"), "{status}");
    assert!(cmd::unlink_now("no").s("msg").contains("`board.links` is `local`"));
    assert!(ts.ran().is_empty(), "no tailscale call at all: {:?}", ts.ran());
    assert_eq!(extras().arr("webUiLinks").to_vec(), mine, "what was written down stays, to put the link back once Tailscale may run");
    // Back to the default: the very next look asks Tailscale again.
    you("board.links", None);
    assert!(link::read().is_some());
    assert_eq!(ts.ran(), vec!["serve status --json".to_string()]);
    note(json!({ "webUi": "", "webUiLinks": [] }));
}
