//! `core/duel/coach/Review.kt`'s `ReviewWords`: the reviews kept, and one of them, in words.
//!
//! Parity lane: `misplay-words`.

use crate::ai;
use crate::duel::provenance::Provenance;
use crate::duel::search::regret::jcompare;
use crate::kotlin;

use super::misplay_rate::{self, MarkCount, Month, judged};
use super::review::{Judged, Mark, ReviewBook};
use super::{ai_beside_you, prior_print, win_chance};

/// To one decimal, and none said where it is a whole number.
fn pct(x: f64) -> String {
    let x = f64::from(ai::round_to_int(x * 10.0)) / 10.0;
    let whole = ai::double_to_int(x);
    if x.total_cmp(&f64::from(whole)).is_eq() { whole.to_string() } else { kotlin::double_to_string(x) }
}

fn fit() -> String {
    format!("Win chance is {}.", win_chance::FIT)
}

/// `list(books, months, names)`.
#[must_use]
pub fn list(books: &[ReviewBook], months: &[Month], names: &dyn Fn(&str) -> String) -> String {
    if books.is_empty() {
        return "No replay has been reviewed yet. The person reviews one from the replay bar (Review).".to_string();
    }
    let mut out = vec![format!("Reviews kept ({}), newest first:", books.len())];
    let mut newest: Vec<&ReviewBook> = books.iter().collect();
    newest.sort_by_key(|b| std::cmp::Reverse(b.at));
    for b in newest {
        let c = MarkCount::of(b, None);
        let you = MarkCount::of(b, Some(Provenance::PERSON));
        let mut line = format!("- {} \"{}\": {}", b.replay, names(&b.replay), c.words());
        if you.judged > 0 && you.judged != c.judged {
            line.push_str(&format!("; the person's own: {}", you.words()));
        }
        if c.not_judged > 0 {
            line.push_str(&format!("; {} not judged", c.not_judged));
        }
        line.push_str(&format!(" (search {} at {}", b.version, b.strength));
        if let Some(from) = prior_print::words(b) {
            line.push_str(&format!(", guessing from {from}"));
        }
        line.push_str(if b.complete { ")" } else { ", stopped part way)" });
        out.push(line);
    }
    let shown: Vec<&Month> = months.iter().filter(|m| m.decisions > 0).collect();
    if !shown.is_empty() {
        out.push(String::new());
        out.push(
            "The person's misplays by month (mistakes and blunders per 100 of their decisions judged, 95 % range):"
                .to_string(),
        );
        for m in shown {
            let (low, high) = m.range();
            out.push(format!(
                "- {}: {} ({}\u{2013}{}), {} of {}; {} inaccuracies",
                m.month,
                pct(m.rate()),
                pct(low),
                pct(high),
                m.misplays,
                m.decisions,
                m.inaccuracies
            ));
        }
        let before = misplay_rate::from_before(books, &|_, j| j.by.as_deref() == Some(Provenance::PERSON));
        if !before.is_empty() {
            out.push(misplay_rate::before_words(before.len()));
            out.extend(before.iter().map(|b| format!("- {}", b.replay)));
        }
    }
    if let Some(r) = ai_beside_you::read(books) {
        out.push(String::new());
        out.push(ai_beside_you::words(&r, "Ai"));
    }
    out.push(fit());
    out.join("\n")
}

/// `replay(b, name, all)`.
#[must_use]
pub fn replay(b: &ReviewBook, name: &str, all: bool) -> String {
    let end = if b.complete { ":" } else { " (stopped part way):" };
    let mut out = vec![format!("Review of \"{name}\" by search {} at {}{end}", b.version, b.strength)];
    if let Some(from) = prior_print::words(b) {
        out.push(format!("The other seat's hidden cards were guessed from {from}."));
    }
    out.push(format!("{}.", MarkCount::of(b, None).words()));
    let mut marked: Vec<&Judged> = b.decisions.iter().filter(|j| j.mark.is_some()).collect();
    marked.sort_by(|a, b| jcompare(b.drop, a.drop));
    if marked.is_empty() && !all {
        out.push("No decision was marked.".to_string());
    }
    out.extend(marked.into_iter().map(line));
    if all {
        out.extend(b.decisions.iter().filter(|j| j.mark.is_none()).map(line));
    }
    let left = b.decisions.iter().filter(|j| !judged(j)).count();
    if !all && left > 0 {
        out.push(format!("{left} decisions were not judged (all: true lists them with why)."));
    }
    out.push(fit());
    out.join("\n")
}

fn line(j: &Judged) -> String {
    let by = j.by.as_ref().map(|by| format!(" ({by})")).unwrap_or_default();
    let who = format!("- step {}, seat {}{by}: ", j.at, j.seat.wrapping_add(1));
    if let Some(why) = &j.why {
        return format!("{who}not judged \u{2014} {why}");
    }
    let mark = j.mark.as_deref().and_then(Mark::named);
    let mark = mark.map(|m| format!("{} {}, ", m.sign(), m.words())).unwrap_or_default();
    let mut out = format!("{who}{mark}{} points of win chance given up; played {}", pct(j.drop), j.played);
    if j.best != j.played {
        out.push_str(&format!("; better {}", j.best));
    }
    if !j.line.is_empty() {
        out.push_str(&format!(" (line: {})", j.line.join("; ")));
    }
    out.push_str(&format!("; {} worlds", j.worlds));
    if !j.complete {
        out.push_str(", not every line searched");
    }
    out
}
