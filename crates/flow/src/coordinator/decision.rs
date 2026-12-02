//! The mark a coordinator's message starts with when it needs a decision from the human: a red circle, the word
//! decision as inline code, then the question in bold (``🔴 `decision` **Post the 5 replies?**``). The rules ask for it
//! (rules.rs); the board reads it with or without the circle, so a message from before the circle reads the same.

/// The red circle before the word: it shows red in any terminal, whatever the theme of the agent's own pane.
pub const CIRCLE: &str = "🔴";
/// The word that marks it, as inline code.
pub const WORD: &str = "decision";
/// A first line as the rules show it.
pub const EXAMPLE: &str = "🔴 `decision` **Post the 5 replies?**";

/// Where the word stands (its bytes, without its backticks) in a line that starts with the mark, with the circle or
/// without; None for any other line.
pub fn word_at(line: &str) -> Option<std::ops::Range<usize>> {
    let lead = line.len() - line.trim_start().len();
    let mut at = lead;
    if let Some(rest) = line[at..].strip_prefix(CIRCLE) {
        let rest = rest.strip_prefix('\u{fe0f}').unwrap_or(rest);
        let gap = rest.len() - rest.trim_start().len();
        if gap == 0 { return None; }
        at = line.len() - rest.len() + gap;
    }
    let code = format!("`{WORD}`");
    let after = line[at..].strip_prefix(code.as_str())?;
    if !(after.is_empty() || after.starts_with(char::is_whitespace)) { return None; }
    Some(at + 1..at + 1 + WORD.len())
}
/// The question of a message that starts with the mark (its first line with words): the rest of that line, its bold
/// marks left out, or the next line with words where it has none. None for a message that does not start with it.
pub fn question(text: &str) -> Option<String> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next()?;
    let w = word_at(first)?;
    let rest = first[w.end + 1..].trim().replace("**", "");
    let rest = rest.trim();
    Some(if rest.is_empty() { lines.next().unwrap_or(WORD).replace("**", "") } else { rest.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_forms_count_and_nothing_else_does() {
        for t in ["🔴 `decision` **Post the 5 replies?**", "`decision` **Post the 5 replies?**", "  🔴  `decision` Post the 5 replies?\nDrafts below.", "🔴\u{fe0f} `decision` **Post the 5 replies?**"] {
            assert_eq!(question(t).as_deref(), Some("Post the 5 replies?"), "{t}");
        }
        let l = "🔴 `decision` **Post?**";
        assert_eq!(&l[word_at(l).unwrap()], "decision");
        assert_eq!(question("`decision`\n**Which one?**").as_deref(), Some("Which one?"));
        for t in ["decision: post?", "Post? `decision`", "`decisions` x", "🔴`decision` x", "Done.\n`decision` **Post?**", ""] { assert_eq!(question(t), None, "{t}"); }
    }
}
