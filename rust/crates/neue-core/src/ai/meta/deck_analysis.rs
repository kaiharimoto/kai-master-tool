//! `core/ai/meta/DeckAnalysis.kt`: a deck's shape in numbers, for Ai to reason from rather than guess.
//!
//! Parity lane: `field-words`.

use crate::ai::meta::field_builder::Cards;
use crate::ai::meta::strategy_ratios::counted_words;
use crate::deck::deck_groups::DeckGroups;
use crate::deck::deck_rules::DeckRules;
use crate::deck::deck_validator::{self, DeckIssue, IssueSeverity};
use crate::kotlin;
use crate::model::card::{Card, CardCategory, Format};
use crate::model::card_identity;
use crate::model::deck::Deck;
use crate::prep::pct;
use crate::search::effect_kinds::{self, EffectKind};

/// `DeckAnalysis.atLeastOne(copies, deckSize, hand)`: the chance of at least one of `copies` in a hand of `hand`.
#[must_use]
pub fn at_least_one(copies: i32, deck_size: i32, hand: i32) -> f64 {
    if copies <= 0 || deck_size <= 0 {
        return 0.0;
    }
    if copies >= deck_size {
        return 1.0;
    }
    let mut none = 1.0;
    for i in 0..hand.min(deck_size) {
        none *= f64::from(deck_size - copies - i) / f64::from(deck_size - i);
        if none <= 0.0 {
            return 1.0;
        }
    }
    1.0 - none
}

/// `DeckAnalysis.describe`: the deck in words, checked against `rules` when given, else against `format` alone.
#[must_use]
pub fn describe(
    deck: &Deck,
    card: Cards,
    format: Format,
    groups: &DeckGroups,
    rules: Option<&DeckRules>,
    today: &str,
) -> String {
    let held = [&deck.main[..], &deck.extra, &deck.side].concat();
    let groups = groups.projected_onto(&held, |id| card_identity::canonical(id, card));
    let main: Vec<&Card> = deck.main.iter().filter_map(|id| card(*id)).collect();
    let n = size(deck.main.len());
    let of = |c: CardCategory| main.iter().filter(|m| m.category() == c).count();
    let mut out = vec![
        format!("Main {n}, extra {}, side {}.", deck.extra.len(), deck.side.len()),
        format!(
            "Monsters {}, spells {}, traps {}.",
            of(CardCategory::Monster),
            of(CardCategory::Spell),
            of(CardCategory::Trap)
        ),
    ];
    let does: Vec<(&Card, Vec<EffectKind>)> = main.iter().map(|c| (*c, effect_kinds::of(c))).collect();
    let doing = |k: EffectKind| does.iter().filter(|(_, kinds)| kinds.contains(&k)).count();
    let mut kinds: Vec<(&str, usize)> = EffectKind::ENTRIES.iter().map(|k| (k.label(), doing(*k))).collect();
    kinds.retain(|(_, copies)| *copies > 0);
    kinds.sort_by_key(|(_, copies)| std::cmp::Reverse(*copies));
    if !kinds.is_empty() {
        let each: Vec<String> = kinds.iter().map(|(k, c)| format!("{} {c}", kotlin::lowercase(k))).collect();
        out.push(format!("What the main deck's cards do (copies): {}.", each.join(", ")));
    }
    let traps = does.iter().filter(|(_, kinds)| kinds.contains(&EffectKind::HandTrap)).map(|(c, _)| c.name.as_str());
    let traps: Vec<&str> = traps.collect();
    if !traps.is_empty() {
        let each: Vec<String> = counted_words(&traps).iter().map(|(name, c)| format!("{c} {name}")).collect();
        let seen = pct(at_least_one(size(traps.len()), n, 5));
        out.push(format!(
            "Hand traps: {} ({}); a hand of 5 sees one {seen} of the time.",
            traps.len(),
            each.join(", ")
        ));
    }
    let named: Vec<&str> = main.iter().filter_map(|c| c.archetype.as_deref()).collect();
    let mut archetypes = counted_words(&named);
    archetypes.sort_by_key(|(_, c)| std::cmp::Reverse(*c));
    if !archetypes.is_empty() {
        let each: Vec<String> = archetypes.iter().take(5).map(|(name, c)| format!("{name} {c}")).collect();
        out.push(format!("Archetypes: {}.", each.join(", ")));
    }
    let v = match rules {
        Some(rules) => rules.validate(deck, card, today),
        None => deck_validator::validate(deck, card, format, None, None),
    };
    let place = rules.map_or_else(|| format.name().to_string(), DeckRules::words);
    let said = |severity: IssueSeverity| {
        let all = v.issues.iter().filter(|i: &&DeckIssue| i.severity == severity).map(|i| i.message.as_str());
        all.collect::<Vec<_>>().join("; ")
    };
    out.push(if v.is_legal() {
        format!("Legal {}.", rules.map_or_else(|| format!("in {place}"), DeckRules::legal))
    } else {
        format!("Not legal in {place}: {}.", said(IssueSeverity::Error))
    });
    if v.issues.iter().any(|i| i.severity == IssueSeverity::Warning) {
        out.push(format!("Warnings: {}.", said(IssueSeverity::Warning)));
    }
    let mut opening = Vec::new();
    for g in groups.ordered() {
        let copies = size(deck.main.iter().filter(|id| groups.group_of(**id) == Some(&g.id)).count());
        if copies > 0 {
            let chance = |hand| pct(at_least_one(copies, n, hand));
            opening.push(format!("- {} ({copies}): {} / {}", g.name, chance(5), chance(6)));
        }
    }
    if !opening.is_empty() {
        out.push("Opening each group (at least one, going first / second):".to_string());
        out.append(&mut opening);
    }
    let plain = |(c, kinds): &&(&Card, Vec<EffectKind>)| {
        c.category() == CardCategory::Monster && kinds.is_empty() && c.frame_type == "normal"
    };
    let bricks = crate::ai::distinct(does.iter().filter(plain).map(|(c, _)| c.name.as_str()));
    if !bricks.is_empty() {
        out.push(format!("Vanilla monsters (often bricks unless the engine uses them): {}.", bricks.join(", ")));
    }
    kotlin::trim(&out.join("\n")).to_string()
}

fn size(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}
