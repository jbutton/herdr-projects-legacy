//! The question a task waits on, and the reviewer's look at its options (`ask.review`): under the question itself,
//! where the look stands, then each option with the rules it breaks (red) and keeps (green), each quoted, its proof
//! beside it. While the task asks you it gives up lines only after every setting has gone, as the question does.
use super::kit::{Kit, Part};
use super::Ctx;
use crate::json::*;
use crate::shown::ink::{Ink, Inked};

pub fn question(k: &mut Kit, _c: &Ctx, r: &Obj) -> bool {
    if !crate::ask::shown::shows(r) { return false; }
    let Some(a) = crate::ask::current(r) else { return false };
    let standing = crate::ask::shown::standing(r, a);
    let ink = if a.at("failed").is_object() { Ink::Yellow } else if a.b("looking") { Ink::Review } else { Ink::Soft };
    let mut lines = vec![k.head("Options", None)];
    lines.extend(k.fact("Reviewer", Kit::wrap_at(&standing, k.room).into_iter().map(|l| l.recolor(ink)).collect()));
    for (head, rules) in crate::ask::shown::options(a) {
        let (mark, words) = head.split_once(' ').map(|(m, w)| (m.to_string(), w.to_string())).unwrap_or((head.clone(), String::new()));
        let mut value: Vec<Inked> = Kit::wrap_at(&words, k.room);
        for l in &rules { let c = if l.starts_with("breaks") { Ink::Red } else { Ink::Green }; value.extend(Kit::wrap_at(&format!("{} {l}", if c == Ink::Red { "✗" } else { "✓" }), k.room).into_iter().map(|x| x.recolor(c))); }
        lines.extend(k.fact(&mark, value));
    }
    let all = lines.clone();
    let w = k.w;
    let mut p = Part::of(lines);
    if crate::ask::question(r).is_some() { p.alert = Some(Box::new(move |n| Kit::first(&all, n, w))); } else { p.pri = 3; p.min = 2; p.at = Some(Box::new(move |n| if n < 2 { vec![] } else { Kit::first(&all, n, w) })); }
    k.parts.push(p);
    false
}
