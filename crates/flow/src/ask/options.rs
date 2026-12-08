//! The options a question offers, read out of the one line its agent asked it in (`report --msg`): a run of marks in
//! order, `(a) … (b) …`, `(1) … (2) …`, `a) … b) …`, `1. … 2. …` or `Option A … Option B`, each starting its option.
//! Fewer than two in order is no choice: a question with no options gets no look.
use crate::json::*;

/// One style of mark: what may stand before it, the mark itself (its first group) and the letter or number in it.
const STYLES: [&str; 4] = [
    r"(?:^|[\s:;,—–-])(\(([a-zA-Z]|\d{1,2})\))\s*",
    r"(?:^|[\s:;,—–-])(([a-zA-Z]|\d{1,2})\))\s+",
    r"(?:^|[\s:;,—–-])((\d{1,2})\.)\s+",
    r"(?i)(?:^|[\s:;,(—–-])(option\s+([a-z]|\d{1,2})\b[:.)]?)\s*",
];
/// A mark: where it starts, where its option's words start, and its letter or number.
struct Mark { from: usize, to: usize, label: String }
fn marks(re: &regex::Regex, text: &str) -> Vec<Mark> {
    re.captures_iter(text).filter_map(|c| Some(Mark { from: c.get(1)?.start(), to: c.get(0)?.end(), label: c.get(2)?.as_str().to_lowercase() })).collect()
}
/// The label after `l` in its run: b after a, 2 after 1.
fn next(l: &str) -> String {
    if let Ok(n) = l.parse::<u32>() { return (n + 1).to_string(); }
    l.chars().next().and_then(|c| char::from_u32(c as u32 + 1)).map(String::from).unwrap_or_default()
}
/// The first run of marks in order from `a` or `1`, at least two long.
fn run(ms: Vec<Mark>) -> Vec<Mark> {
    let Some(start) = ms.iter().position(|m| m.label == "a" || m.label == "1") else { return vec![] };
    let mut out: Vec<Mark> = vec![];
    for m in ms.into_iter().skip(start) { let want = out.last().map(|l| next(&l.label)).unwrap_or_else(|| m.label.clone()); if m.label == want { out.push(m); } }
    if out.len() >= 2 { out } else { vec![] }
}
/// One option's words: between its mark and the next, the joining words and marks at its end taken off. The last ends
/// with its sentence.
fn words(s: &str, last: bool) -> String {
    let mut s = s.trim().to_string();
    if last { if let Some(m) = crate::re!(r"[.?!](\s|$)").find(&s) { s.truncate(m.start()); } }
    loop {
        let t = s.trim_end().trim_end_matches([',', ';', '.', '?', ':', '!']).trim_end().to_string();
        let t = ["or", "and", "Or", "OR"].iter().find_map(|w| t.strip_suffix(w).filter(|r| r.is_empty() || r.ends_with(' ') || r.ends_with(',')).map(String::from)).unwrap_or(t);
        if t == s { break; }
        s = t;
    }
    s.trim().chars().take(400).collect()
}
/// Each option as (its mark as written, its words); none when the question offers no choice.
pub fn options(msg: &str) -> Vec<(String, String)> {
    for style in STYLES {
        let ms = run(marks(&regex::Regex::new(style).unwrap(), msg));
        let n = ms.len();
        let out: Vec<(String, String)> = (0..n).map(|i| (msg[ms[i].from..ms[i].to].trim().to_string(), words(&msg[ms[i].to..if i + 1 < n { ms[i + 1].from } else { msg.len() }], i + 1 == n))).collect();
        if n > 0 && out.iter().all(|(_, w)| !w.is_empty()) { return out; }
    }
    vec![]
}
/// The same, as the task keeps it: `[{ "mark": "(a)", "text": "remove it now" }, …]`.
pub fn kept(msg: &str) -> Vec<Value> { options(msg).into_iter().map(|(m, t)| json!({ "mark": m, "text": t })).collect() }
