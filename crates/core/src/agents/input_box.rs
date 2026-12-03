//! What is typed in an agent program's input box and not sent yet, read off its screen with its colours (`pane read
//! --format ansi`): the words after the box's prompt mark (screen_text.rs: `input_row`), down to the box's bottom rule.
//! What a program shows in its own empty box is drawn faint and is nobody's words: Claude Code's suggestion of your next
//! prompt (seen with claude 2.1 under herdr 0.9.3 as `❯ ESC[2mis CI green yet?`), Codex's placeholder. Only what is
//! drawn plain counts.
use super::screen_text::{edge_trim, input_row, rule};

/// A line of the screen as it shows (`all`), and only what is drawn plain (`kept`): the escape sequences taken out,
/// and the faint text out of `kept` too.
fn shown(line: &str) -> (String, String) {
    let (mut all, mut kept, mut faint) = (String::new(), String::new(), false);
    let mut it = line.chars();
    while let Some(c) = it.next() {
        match c {
            '\x1b' => match it.next() {
                Some('[') => {
                    let mut params = String::new();
                    for n in it.by_ref() {
                        if ('@'..='~').contains(&n) { if n == 'm' { faint = faint_after(&params, faint); } break; }
                        params.push(n);
                    }
                }
                // a title or a link, to its end (BEL, or ESC \)
                Some(']') => while let Some(n) = it.next() { match n { '\x07' => break, '\x1b' => { it.next(); break; } _ => {} } },
                _ => {}
            },
            '\r' => {}
            c => { all.push(c); if !faint { kept.push(c); } }
        }
    }
    (all, kept)
}
/// Whether the text after a colour sequence (SGR) is faint. A colour's own numbers (`38;5;2`, `38;2;153;153;153`) are
/// skipped, so that none of them is taken for faint's `2`.
fn faint_after(params: &str, mut faint: bool) -> bool {
    let p: Vec<&str> = params.split(';').collect();
    let mut i = 0;
    while i < p.len() {
        match p[i] {
            "" | "0" | "22" => faint = false,
            "2" => faint = true,
            "38" | "48" | "58" => i += match p.get(i + 1) { Some(&"5") => 2, Some(&"2") => 4, _ => 0 },
            _ => {}
        }
        i += 1;
    }
    faint
}
/// The words typed in the program's box and not sent, its lines joined; "" when the box is empty or there is none.
pub fn typed(screen: &str) -> String {
    let rows: Vec<(String, String)> = screen.split('\n').map(shown).collect();
    let all: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    let Some(row) = input_row(&all) else { return String::new() };
    // A draft of several lines goes on under the prompt's line, down to the box's bottom rule.
    let end = (row + 1..all.len()).find(|i| rule(all[*i])).unwrap_or(row + 1);
    let words = rows[row..end].iter().enumerate().map(|(n, (_, kept))| {
        let s = edge_trim(kept);
        (if n == 0 { s.strip_prefix(['❯', '›', '>']).unwrap_or(s) } else { s }).trim().to_string()
    });
    words.filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}
