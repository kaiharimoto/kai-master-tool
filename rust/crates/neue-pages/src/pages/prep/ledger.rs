//! Which games count on the practice tab (`LedgerViews.kt`): the people's always, the other sources beside them, earlier
//! lists of today's decks; of which version of the deck; and what decided them, card by card.

use neue_core::ai::evidence::ledger::fingerprint;
use neue_core::deck::deck_groups_codec;
use neue_core::deck::deck_versions::{self, DeckVersion};
use neue_core::hand::goal_count::{self, Over};
use neue_core::model::card::CardId;
use neue_core::prep::prep_model::{DRAW, WIN};
use neue_core::prep::test_stats::{self, Rate};
use neue_core::prep::{matchup_ledger, opponent_match};
use neue_core::stored::generated::TestGame;
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::Sheet;
use crate::inspector::percent;
use crate::prep::{ALL_VERSIONS, Ledger, Prep as Kept};
use crate::shell::App;

/// A source counted beside the people's games, by its name; a version, by its print; and the earlier lists.
const SOURCE: &str = "prep:source:";
const VERSION: &str = "prep:version:";
const EARLIER: &str = "prep:earlier";
/// How many cards are said to have decided games, on the desk and on a phone.
const CARDS: (usize, usize) = (10, 6);

pub(super) fn chose(app: &mut App, version: &mut String, name: &str) -> bool {
    if let Some(source) = name.strip_prefix(SOURCE) {
        if source != matchup_ledger::PEOPLE {
            app.with(|prep: &mut Kept, app| prep.count_source(app, source));
        }
    } else if let Some(print) = name.strip_prefix(VERSION) {
        *version = print.to_string();
    } else if name == EARLIER {
        app.with(|prep: &mut Kept, app| prep.count_earlier(app));
    } else {
        return false;
    }
    true
}

/// The print of the event's deck as it is saved.
fn current(sheet: &Sheet<'_>) -> Option<String> {
    let cards = &sheet.app.builder.cards;
    let find = |id: CardId| cards.by_id(id);
    let known: Option<deck_versions::Cards<'_, '_>> = if cards.cards().is_empty() { None } else { Some(&find) };
    sheet.mine.map(|d| fingerprint(&d.entry.deck, known))
}

/// The choices over the numbers (`LedgerStrip`).
pub(super) fn strip(sheet: &Sheet<'_>, read: &Ledger, version: &str) -> Node {
    let (kit, doc) = (sheet.kit, sheet.prep.doc());
    let small = sheet.px(4.0);
    let named = |words: &str| kit.label(words, true).with(Modifier::Padding(0, 0, small, 0));
    let mut counted = vec![named("Counted")];
    for (source, rate) in &read.sources {
        let people = *source == matchup_ledger::PEOPLE;
        let on = people || doc.sources.iter().any(|s| s == source);
        let caption = match (people, on) {
            (true, _) => "Always counted",
            (_, true) => "Leave out",
            _ => "Count beside",
        };
        let press = Press::new(format!("{SOURCE}{source}")).caption(caption);
        counted.push(sheet.pick((matchup_ledger::source_name(source), Some(&rate.games.to_string())), on, press));
    }
    let earlier = read.earlier.as_ref().map(|f| (f.earlier_total(), f.included));
    if let Some((total, _)) = earlier.filter(|(total, _)| *total > 0) {
        let caption = if doc.earlier { "Leave out" } else { "Count" };
        let press = Press::new(EARLIER).caption(caption);
        counted.push(sheet.pick(("Earlier lists", Some(&total.to_string())), doc.earlier, press));
    }
    let mut lines = vec![Node::flow(0, Along::Start, sheet.px(6.0), counted)];
    if let Some(words) = earlier.and_then(|(total, included)| opponent_match::words(total, included)) {
        let words = format!(
            "{words}: games against an older list of the same strategy, a re-import or another web, found by the cards \
             it plays."
        );
        lines.push(sheet.quiet(&words));
    }
    lines.extend(versions(sheet, read, version));
    sheet.column(8.0, lines)
}

/// Each version with games, the newest first, one from before versions were kept or at a list no version holds last; and
/// whether the newest change moved the rate.
fn versions(sheet: &Sheet<'_>, read: &Ledger, version: &str) -> Vec<Node> {
    let kit = sheet.kit;
    let practice: Vec<TestGame> = read.games.iter().filter(|g| g.round.is_none()).cloned().collect();
    let numbered = deck_versions::numbered(&read.versions);
    let number =
        |print: &Option<String>| numbered.iter().rev().find(|(_, v)| Some(&v.print) == print.as_ref()).map(|(n, _)| *n);
    let mut by = matchup_ledger::by_version(&practice);
    by.sort_by_key(|v| std::cmp::Reverse(number(&v.print).unwrap_or(0)));
    let now = current(sheet);
    if by.is_empty() || (by.len() == 1 && by[0].print == now) {
        return Vec::new();
    }
    let mut row = vec![kit.label("Version", true).with(Modifier::Padding(0, 0, sheet.px(4.0), 0))];
    let pick = |words: &str, print: &str, games: String, caption: &str| {
        let press = Press::new(format!("{VERSION}{print}")).caption(caption);
        sheet.pick((words, Some(&games)), version == print, press)
    };
    row.push(pick("All", ALL_VERSIONS, practice.len().to_string(), "Every version"));
    row.extend(by.iter().map(|v| {
        let name = match (number(&v.print), &v.print) {
            (Some(n), _) => format!("v{n}"),
            (None, None) => "Unknown".to_string(),
            (None, Some(_)) => "Earlier".to_string(),
        };
        let name = if v.print == now { format!("{name} \u{b7} now") } else { name };
        let print = v.print.as_deref().unwrap_or("");
        pick(&name, print, v.all.games.to_string(), "Only this version's games")
    }));
    let gap = sheet.px(6.0);
    let mut lines = vec![Node::flow(gap, Along::Start, gap, row)];
    // The newest two versions with games, the older first: did the change move the rate?
    let mut pair = by.iter().filter(|v| v.all.games > 0).filter_map(|v| Some((number(&v.print)?, v.all)));
    if let (Some((n, newer)), Some((m, older))) = (pair.next(), pair.next())
        && let Some(d) = matchup_ledger::difference(older, newer)
    {
        let rate = matchup_ledger::rate_words;
        let words = matchup_ledger::difference_words(d);
        lines.push(sheet.words(&format!("v{m} \u{2192} v{n}: {} \u{2192} {}; {words}.", rate(older), rate(newer))));
    }
    lines
}

/// What decided the games (`WhatDecided`): each card's when it opened and when it was logged as deciding, and the bricks
/// logged against the deck's first question.
pub(super) fn decided(sheet: &Sheet<'_>, read: &Ledger, games: &[TestGame], version: &str) -> Option<Node> {
    let (kit, app) = (sheet.kit, sheet.app);
    let decided = games.iter().filter(|g| g.result != DRAW).count();
    if decided == 0 {
        return None;
    }
    let mut lines = vec![kit.section("What decided games")];
    let now = current(sheet);
    let at = |print: Option<&str>| read.versions.iter().find(|v| Some(v.print.as_str()) == print);
    let played = at(Some(version)).or_else(|| at(now.as_deref()));
    let asked = no_starter(sheet, played);
    let bricks = asked.clone().and_then(Result::ok).and_then(|(f, s)| test_stats::bricks(games, f, s));
    lines.push(match bricks {
        // The question is there and cannot be counted: Kotlin asks for one as if there were none.
        None if let Some(Err(why)) = &asked => sheet.quiet(&format!("The deck's first question cannot be counted: {why}")),
        Some(b) => kit.words(&format!("{}.", test_stats::brick_words(b)), b.too_many(), false),
        None => sheet.quiet(
            "Ask the builder a question first (Opens: a starter in hand) and the bricks logged are read against its odds.",
        ),
    });
    let mut cards = test_stats::by_card(games);
    cards.truncate(if sheet.phone { CARDS.1 } else { CARDS.0 });
    if !cards.is_empty() {
        let wide = sheet.px(if sheet.phone { 72.0 } else { 120.0 });
        let gap = sheet.px(12.0);
        let head = |words: &str| kit.label(words, true).with(Modifier::Width(wide));
        let heads = vec![kit.label("Card", true).weighted(1.0, true), head("Opened"), head("Decided")];
        let mut rows = vec![Node::row(gap, Bias::CENTER, heads).with(Modifier::FillMaxWidth)];
        let cell = |r: Rate| {
            let words =
                if r.games == 0 { "--".to_string() } else { format!("{} \u{b7} {}", percent(r.pct()), r.games) };
            kit.words_line(&words, r.games < super::practice::FEW, TextAlign::Left).with(Modifier::Width(wide))
        };
        rows.extend(cards.iter().map(|r| {
            let card = app.builder.cards.by_id(CardId(r.card));
            let name = card.map_or_else(|| format!("#{}", r.card), |c| c.name.clone());
            let name = kit.words_line(&name, false, TextAlign::Left).weighted(1.0, true);
            Node::row(gap, Bias::CENTER, vec![name, cell(r.opened), cell(r.decided)]).with(Modifier::FillMaxWidth)
        }));
        lines.push(sheet.column(6.0, rows).with(Modifier::Padding(0, gap, 0, gap)));
    }
    let won = games.iter().filter(|g| g.result == WIN).count();
    let words = format!(
        "The deck won {} of {decided}. Opened: the games a card was in the opening hand (the Duel page's deal); decided: \
         the games it was logged as deciding. Quiet under five games, which say little yet.",
        percent(won as f64 / decided as f64)
    );
    lines.push(sheet.quiet(&words));
    Some(sheet.column(8.0, lines))
}

/// The chance, first and second, that a hand of the version played holds no starter, by the deck's first question, or why that
/// cannot be counted; none while nothing is asked.
fn no_starter(sheet: &Sheet<'_>, version: Option<&DeckVersion>) -> Option<Result<(f64, f64), String>> {
    let mine = sheet.mine?;
    let stored = deck_groups_codec::read(mine.extended.as_ref());
    let goal = stored.goals.first()?;
    let deck = version.map_or_else(|| mine.entry.deck.clone(), DeckVersion::deck);
    let name = |id: CardId| sheet.app.builder.cards.by_id(id).map(|c| c.name.clone());
    let over = Over { main: &deck.main, groups: &stored.groups, name: &name, searchers: None, known: None };
    Some(goal_count::odds(goal, over).map(|odds| (1.0 - odds.first, 1.0 - odds.second)))
}
