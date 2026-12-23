//! `core/ai/meta/FieldWords.kt`: the field's profile, and a list against its strategy, in words for Ai.
//!
//! Parity lane: `field-words`.

use super::field_profile::{CardCopies, FieldProfile, Opens};
use super::field_shares::Presence;
use super::strategy_ratios::{self, CardRatio, StrategyRatios};
use crate::kotlin;
use crate::model::card::CardId;
use crate::model::deck::DeckSection;
use crate::prep::pct;

/// A card's name.
pub type Named<'a> = &'a dyn Fn(CardId) -> String;

/// A mean, or a ratio, to one decimal as Kotlin writes it.
fn tenth(x: f64) -> String {
    kotlin::double_to_string((x * 10.0).round_ties_even() / 10.0)
}

fn copies(c: &CardCopies, name: Named) -> String {
    format!("{} ({} of lists, {} copies)", name(c.card), pct(c.share), tenth(c.mean))
}

fn some<'a>(all: impl IntoIterator<Item = &'a CardCopies>, most: usize, name: Named) -> String {
    all.into_iter().take(most).map(|c| copies(c, name)).collect::<Vec<_>>().join("; ")
}

fn opens(o: &Opens) -> String {
    format!(
        "opens at least one {} going first (five cards), {} going second (six); at least two {} / {}",
        pct(o.one5),
        pct(o.one6),
        pct(o.two5),
        pct(o.two6)
    )
}

/// `FieldWords.profile(p, name, shownCards)`: 6 of them in Kotlin's default.
#[must_use]
pub fn profile(p: &FieldProfile, name: Named, shown: usize) -> String {
    let mut out = vec![
        "The field's interaction: hand traps and negates read from each card's text, per strategy, weighted by share. Counts only."
            .to_string(),
        format!("Over the field: {}.", opens(&p.field)),
    ];
    for (lead, all) in [("Most played", p.interaction()), ("Most sided", p.sided())] {
        let all = some(&all, shown + 2, name);
        if !all.is_empty() {
            out.push(format!("{lead}: {all}"));
        }
    }
    for s in &p.strategies {
        out.push(String::new());
        out.push(format!("{} \u{2014} {}% ({} lists): {}.", s.name, s.share, s.lists, opens(&s.opens)));
        for (lead, all) in [("Hand traps", &s.hand_traps), ("Negates", &s.negates), ("Side Deck", &s.side)] {
            if !all.is_empty() {
                out.push(format!("  {lead}: {}", some(all, shown, name)));
            }
        }
    }
    kotlin::trim_end(&out.join("\n")).to_string()
}

/// `FieldWords.compare(r, deckName, similarity, name)`.
#[must_use]
pub fn compare(r: &StrategyRatios, deck_name: &str, similarity: Option<f64>, name: Named) -> String {
    let alike = similarity.map(|s| format!(" (alike: {} by weighted card overlap)", pct(s))).unwrap_or_default();
    let mut out = vec![format!(
        "\u{201c}{deck_name}\u{201d} against {} {} lists{alike}. Counts only: a list that placed tells what it played, never that a card is why.",
        r.lists, r.name
    )];
    let line = |c: &CardRatio| {
        let place = match c.section {
            DeckSection::Main => String::new(),
            section => format!(" [{}]", kotlin::lowercase(section.name())),
        };
        let said = strategy_ratios::line(c, r.lists);
        format!("- {}{place}: {said} (mean {}), yours {}", name(c.card), tenth(c.mean), c.yours)
    };
    let mut part = |lead: &str, rows: Vec<&CardRatio>, none: &str| {
        out.push(lead.to_string());
        if rows.is_empty() {
            out.push(format!("- {none}"));
        }
        out.extend(rows.into_iter().map(line));
    };
    part("\nThe field plays it, you don't:", r.missing().collect(), "nothing");
    part("You run more or fewer than most lists:", r.counts().collect(), "nothing");
    part("Your techs (in a tenth of the lists or fewer):", r.techs().collect(), "none");
    let c = r.consensus();
    out.push(format!(
        "\nThe consensus list (each card most lists play, at its most common count): {} Main, {} Extra, {} Side.",
        c.main.len(),
        c.extra.len(),
        c.side.len()
    ));
    kotlin::trim_end(&out.join("\n")).to_string()
}

/// `FieldWords.presence(rows)`.
#[must_use]
pub fn presence(rows: &[Presence]) -> String {
    let row = |p: &Presence| {
        let converts =
            if p.presence > 0.0 { format!(", converts \u{d7}{}", tenth(p.conversion())) } else { String::new() };
        let (share, seen) = (pct(p.share), pct(p.presence));
        format!("{}: {share} of the weighted results, {seen} of the lists ({}){converts}", p.name, p.lists)
    };
    rows.iter().map(row).collect::<Vec<_>>().join("\n")
}
