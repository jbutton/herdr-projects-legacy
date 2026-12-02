//! A coordinator's message that asks you for a decision, drawn: on its first line the word decision in red and bold, in
//! every theme, with the red circle before it or without (coordinator/decision.rs). The rest of that line, and every
//! other message, keep their look.
use crate::coordinator::decision::word_at;
use crate::shown::ink::{Ink, Inked, Piece};

/// The first line of a coordinator's message, its mark's word in red and bold where the line starts with the mark.
pub fn inked(l: Inked) -> Inked {
    let Some(w) = word_at(&l.text()) else { return l };
    let mut out = Inked::new();
    let mut at = 0;
    for p in &l.0 {
        let (from, to) = (at, at + p.t.len());
        at = to;
        let cuts = [from, w.start.clamp(from, to), w.end.clamp(from, to), to];
        for c in cuts.windows(2).filter(|c| c[0] < c[1]) {
            let word = c[0] >= w.start && c[1] <= w.end;
            out.0.push(Piece { t: p.t[c[0] - from..c[1] - from].into(), c: if word { Ink::Red } else { p.c }, bold: p.bold || word, role: None, ..p.clone() });
        }
    }
    match l.role_of() { Some(r) => out.role(r), None => out }
}
