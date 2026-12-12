//! The guard on an agent's shell commands: a command that would take down what every agent runs in is refused before
//! it runs (upstream Shepherdr #1302, where a task's agent stopped the live server and every agent with it). Stopping
//! herdr's server or session, updating herdr or this program in place, and `pkill`/`killall` of herdr, Claude Code or
//! Codex. Claude Code asks it before each Bash command (its `PreToolUse` hook, in the settings file the board gives it:
//! adapter.rs, coordinator/pump.rs); exit 2 refuses, with the reason on stderr for the agent to read. Words are read as
//! the shell reads them, so a command that only names one (`grep "herdr server stop"`, a commit message) runs.
use crate::json::*;

/// The settings entry that asks the guard before each Bash command: `shim` is the program the board's hooks run.
pub fn hook(shim: &str) -> Value {
    json!([{ "matcher": "Bash", "hooks": [{ "type": "command", "command": format!("{} guard", crate::util::shq(shim)), "timeout": 10 }] }])
}

/// Run as Claude Code's `PreToolUse` hook: its call on stdin. 2 with the reason on stderr refuses the command; 0 lets
/// it run, also when the input cannot be read (the guard never stops work it cannot judge).
pub fn entry() -> i32 {
    let mut input = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut input);
    let v: Value = serde_json::from_str(&input).unwrap_or(Value::Null);
    match refused(v.at("tool_input").s("command")) {
        Some(why) => { eprintln!("{why}"); 2 }
        None => 0,
    }
}

/// Why this command may not run, or None.
pub fn refused(command: &str) -> Option<String> {
    for words in commands(command) {
        if let Some(what) = harm(&words, 0) {
            return Some(format!("Refused by the board's guard: `{}` would {what}, and with it every agent, this one too. If it really must run, ask the person to run it themselves.", words.join(" ")));
        }
    }
    None
}

/// What one simple command would take down. `depth`: how many `sh -c`/`eval` it is inside.
fn harm(words: &[String], depth: usize) -> Option<&'static str> {
    let w = unwrapped(words);
    let prog = w.first()?.rsplit('/').next().unwrap_or("");
    let rest = &w[1..];
    let plain: Vec<&str> = rest.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect();
    let low = |s: &str| s.to_lowercase();
    match prog {
        "herdr" => {
            if plain.windows(2).any(|p| p == ["server", "stop"]) { return Some("stop herdr's server"); }
            if plain.windows(2).any(|p| p[0] == "session" && (p[1] == "stop" || p[1] == "delete")) { return Some("stop a herdr session"); }
            if plain.first() == Some(&"update") { return Some("replace herdr while it runs"); }
            None
        }
        "herdr-projects" if plain.first() == Some(&"update") => Some("replace the board while it runs"),
        "pkill" | "killall" if rest.iter().any(|a| ["herdr", "claude", "codex"].iter().any(|n| low(a).contains(n))) => Some("end the processes every agent runs in"),
        "launchctl" | "systemctl" if rest.iter().any(|a| low(a).contains("herdr")) && plain.iter().any(|a| ["stop", "kill", "bootout", "unload", "remove", "disable", "restart"].contains(a)) => Some("stop herdr's service"),
        // A command given to a shell, or to eval, as one word: its own commands are judged the same way.
        "sh" | "bash" | "zsh" | "dash" if depth < 3 => {
            let i = rest.iter().position(|a| a.starts_with('-') && !a.starts_with("--") && a.contains('c'))?;
            commands(rest.get(i + 1)?).into_iter().find_map(|c| harm(&c, depth + 1))
        }
        "eval" if depth < 3 => commands(&rest.join(" ")).into_iter().find_map(|c| harm(&c, depth + 1)),
        _ => None,
    }
}

/// The command without what only runs it: variables set before it, and `sudo`, `env`, `command`, `exec`, `nohup`,
/// `time`, `nice` and `timeout` with their own options.
fn unwrapped(words: &[String]) -> &[String] {
    let mut i = 0;
    while i < words.len() {
        let w = words[i].as_str();
        let assignment = w.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit()));
        if assignment || ["sudo", "env", "command", "exec", "nohup", "time", "nice"].contains(&w) { i += 1; continue; }
        if w == "timeout" { i += 1; if i < words.len() && !words[i].starts_with('-') { i += 1; } continue; }
        // An option of one of those wrappers (`env -u X`, `sudo -E`, `nice -n 5`): skipped with the word after it when
        // the option takes one.
        if i > 0 && w.starts_with('-') { i += 1; if ["-u", "-n", "-g", "-s", "-k"].contains(&w) { i += 1; } continue; }
        // `timeout`'s duration, after its options (`timeout -s KILL 5 …`).
        if i > 0 && words[i - 1..].len() > 1 && w.trim_end_matches(['s', 'm', 'h', 'd']).parse::<f64>().is_ok() { i += 1; continue; }
        break;
    }
    &words[i.min(words.len())..]
}

/// The simple commands in a command line, each as its words, read as the shell reads them: quotes and backslashes
/// kept to their word, `;`, `&`, `|`, newlines, parentheses, backquotes and `$(` between commands.
pub fn commands(line: &str) -> Vec<Vec<String>> {
    let (mut out, mut cur, mut word) = (vec![], vec![], String::new());
    let mut in_word = false;
    let mut chars = line.chars().peekable();
    let end_word = |cur: &mut Vec<String>, word: &mut String, in_word: &mut bool| { if *in_word { cur.push(std::mem::take(word)); *in_word = false; } };
    while let Some(c) = chars.next() {
        match c {
            '\'' => { in_word = true; for d in chars.by_ref() { if d == '\'' { break; } word.push(d); } }
            '"' => {
                in_word = true;
                while let Some(d) = chars.next() {
                    match d { '"' => break, '\\' => { if let Some(e) = chars.next() { word.push(e); } } _ => word.push(d) }
                }
            }
            '\\' => { in_word = true; if let Some(d) = chars.next() { if d != '\n' { word.push(d); } } }
            ';' | '&' | '|' | '\n' | '(' | ')' | '`' => { end_word(&mut cur, &mut word, &mut in_word); if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } }
            '$' if chars.peek() == Some(&'(') => { chars.next(); end_word(&mut cur, &mut word, &mut in_word); if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } }
            c if c.is_whitespace() => end_word(&mut cur, &mut word, &mut in_word),
            c => { in_word = true; word.push(c); }
        }
    }
    end_word(&mut cur, &mut word, &mut in_word);
    if !cur.is_empty() { out.push(cur); }
    out
}

#[cfg(test)]
mod tests {
    use super::refused;
    fn no(c: &str) { assert!(refused(c).is_some(), "should be refused: {c}"); }
    fn ok(c: &str) { assert_eq!(refused(c), None, "should run: {c}"); }

    #[test]
    fn what_takes_down_every_agent_is_refused() {
        for c in ["herdr server stop", "/Users/x/.local/bin/herdr server stop", "HERDR_SESSION=test herdr server stop", "herdr --session live server stop",
            "cd /tmp && herdr server stop", "true; herdr server stop", "echo $(herdr server stop)", "herdr update", "herdr session stop default",
            "herdr session delete live", "herdr-projects update", "pkill herdr", "pkill -f herdr-projects", "killall claude", "pkill -9 -f 'codex'",
            "sudo killall herdr", "env -u X herdr server stop", "timeout 5 herdr server stop", "timeout -s KILL 5 herdr server stop", "nohup herdr update &", "sh -c 'herdr server stop'",
            "bash -lc \"sleep 1; pkill herdr\"", "eval herdr server stop", "launchctl bootout gui/501/dev.herdr.server", "systemctl --user stop herdr"] { no(c); }
        let why = refused("herdr server stop").unwrap();
        assert!(why.contains("`herdr server stop` would stop herdr's server") && why.contains("ask the person"), "{why}");
    }

    #[test]
    fn a_command_that_only_names_one_runs() {
        for c in ["grep -rn \"herdr server stop\" docs", "git commit -m 'never run herdr server stop'", "echo herdr update", "herdr server reload-config",
            "herdr agent prompt w1 'please update the docs'", "herdr session list", "herdr-projects list", "herdr-projects show 12", "pkill -f my-dev-server",
            "kill 1234", "cargo test herdr_server_stop", "rg 'pkill herdr' crates", "herdr status server", "ls herdr update", ""] { ok(c); }
    }

    #[test]
    fn words_are_read_as_the_shell_reads_them() {
        assert_eq!(super::commands("a 'b c' \"d\\\"e\" f\\ g; h | i && j"), vec![vec!["a", "b c", "d\"e", "f g"], vec!["h"], vec!["i"], vec!["j"]]);
    }
}
