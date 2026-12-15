//! `core/cards/BanlistWords.kt`: the banlist in words, for Ai's `banlist` tool, a world's scripts and the inspector:
//! which list, when it was in force, and the cards on it, by the list's own names as Yugipedia wrote them.

use std::fmt::Write as _;

use super::banlists::{BanSpell, LimitationList, ListChanges};
use crate::deck::legality::readable;
use crate::kotlin;
use crate::model::card::BanStatus;

/// `status`: a status as a word.
#[must_use]
pub fn status(s: BanStatus) -> &'static str {
    match s {
        BanStatus::Forbidden => "Forbidden",
        BanStatus::Limited => "Limited",
        BanStatus::SemiLimited => "Semi-Limited",
        BanStatus::Unlimited => "Unlimited",
    }
}

/// `span`: "in force 7 Apr 2025 \u{2013} 14 Sep 2025", or "in force since 21 Sep 2026" for a list still in force.
#[must_use]
pub fn span(list: &LimitationList) -> String {
    match &list.end {
        None => format!("in force since {}", readable(&list.start)),
        Some(end) => format!("in force {} \u{2013} {}", readable(&list.start), readable(end)),
    }
}

/// `header`: one line naming the list, its region and when it held.
#[must_use]
pub fn header(list: &LimitationList) -> String {
    format!("{} \u{2014} the {} Forbidden & Limited list, {}", list.title, list.region.name(), span(list))
}

/// `body`: the list's cards by status, the cards that came off it last, the inferred ones, and `unmatched` (names
/// the pool did not match) at the end, thirty at most by name.
#[must_use]
pub fn body(list: &LimitationList, unmatched: &[String]) -> String {
    let mut out = String::new();
    for s in [BanStatus::Forbidden, BanStatus::Limited, BanStatus::SemiLimited] {
        let names = list.at(s);
        let shown = if names.is_empty() { "none".to_string() } else { names.join(", ") };
        let _ = writeln!(out, "{} ({}): {shown}", status(s), names.len());
    }
    let off = list.at(BanStatus::Unlimited);
    if !off.is_empty() {
        let _ = writeln!(out, "Unlimited now (came off the list) ({}): {}", off.len(), off.join(", "));
    }
    if !list.inferred.is_empty() {
        let mut inferred: Vec<&str> = list.inferred.iter().map(String::as_str).collect();
        inferred.sort_by(|a, b| kotlin::compare(a, b));
        let _ = writeln!(
            out,
            "Not on Yugipedia's page, but restricted alike on the lists before and after, so read as such (inferred): {}",
            inferred.join(", ")
        );
    }
    if !unmatched.is_empty() {
        let shown: Vec<&str> = unmatched.iter().take(30).map(String::as_str).collect();
        let _ = write!(out, "Not matched to a card in the app's pool ({}): {}", unmatched.len(), shown.join(", "));
        if unmatched.len() > 30 {
            let _ = write!(out, ", and {} more", unmatched.len() - 30);
        }
        out.push('\n');
    }
    kotlin::trim_end(&out).to_string()
}

/// `changes`: what moved between two lists, in words.
#[must_use]
pub fn changes(c: &ListChanges) -> String {
    let head =
        format!("From {} ({}) to {} ({}): ", c.from.title, readable(&c.from.start), c.to.title, readable(&c.to.start));
    if c.from.title == c.to.title {
        return head + "the same list, nothing moved.";
    }
    if c.changes.is_empty() {
        return head + "nothing moved.";
    }
    let lines: Vec<String> = c
        .changes
        .iter()
        .map(|change| format!("- {}: {} \u{2192} {}", change.name, status(change.before), status(change.after)))
        .collect();
    format!("{head}{} cards moved.\n{}", c.changes.len(), lines.join("\n"))
}

/// The first `n` UTF-16 units of `text`, as `String.take`; a character that would be cut in half is left out.
fn take(text: &str, n: usize) -> &str {
    let mut units = 0;
    let end = text
        .char_indices()
        .find(|(_, c)| {
            units += c.len_utf16();
            units > n
        })
        .map_or(text.len(), |(at, _)| at);
    &text[..end]
}

/// `line`: a card's history in one line for the inspector, each stretch it was restricted, by year: "Limited
/// 2019\u{2013}21 \u{b7} Semi-Limited 2023\u{2013}now". None for a card never restricted on a list kept here.
#[must_use]
pub fn line(spells: &[BanSpell]) -> Option<String> {
    let restricted: Vec<String> = spells
        .iter()
        .filter(|s| s.status != BanStatus::Unlimited)
        .map(|s| {
            let from = take(&s.from, 4);
            let years = match s.until.as_deref().map(|until| take(until, 4)) {
                None => format!("{from}\u{2013}now"),
                Some(until) if until == from => from.to_string(),
                Some(until) if take(until, 2) == take(from, 2) => {
                    format!("{from}\u{2013}{}", &until[take(until, 2).len()..])
                }
                Some(until) => format!("{from}\u{2013}{until}"),
            };
            format!("{} {years}", status(s.status))
        })
        .collect();
    (!restricted.is_empty()).then(|| restricted.join(" \u{b7} "))
}

/// `history`: a card's stretches at each status, oldest first.
#[must_use]
pub fn history(name: &str, spells: &[BanSpell]) -> String {
    if spells.is_empty() {
        return format!("{name} has never been on a list kept here: Unlimited throughout.");
    }
    let lines: Vec<String> = spells
        .iter()
        .map(|s| {
            let until = s.until.as_ref().map_or_else(
                || " to now (the newest list kept)".to_string(),
                |until| format!(" until {}", readable(until)),
            );
            let first = s.lists.first().map_or("", String::as_str);
            let more = match s.lists.last() {
                Some(last) if s.lists.len() > 1 => format!(" \u{2026} {last}, {} lists", s.lists.len()),
                _ => String::new(),
            };
            format!("- {} from {}{until} ({first}{more})", status(s.status), readable(&s.from))
        })
        .collect();
    format!("{name} through the lists:\n{}", lines.join("\n"))
}
