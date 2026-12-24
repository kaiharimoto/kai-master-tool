//! `banlist` (`AiBanlist`): any Forbidden & Limited list by its day, a card's history through them, and what moved between two.
//! The names are Yugipedia's, so they go in the envelope, and the list and its source are cited in every answer.

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::rules::yugipedia::ATTRIBUTION;
use neue_core::ai::tool_spec;
use neue_core::ai::web::untrusted;
use neue_core::cards::banlist_store::page_url;
use neue_core::cards::banlist_words;
use neue_core::cards::banlists::{BanlistHistory, LimitationList, Reached};
use neue_core::deck::ban_source::BanSource;
use neue_core::deck::legality;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::search::card_index::CardIndex;

use super::decks::{before, lists_of, stale, unread};
use super::numbers::region;
use super::{Answer, Desk, Group, Reply};
use crate::banlists::Banlists;
use crate::library::{day, now};
use crate::shell::App;

/// The tool for banlists.
pub(super) struct Banlist;

impl Group for Banlist {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        (name == "banlist").then(|| banlist(desk, i))
    }
}

/// `wouldRead`: whether a call of `tool` would read the lists again first: one asked as of a day, when the ones kept are old.
pub(super) fn would_read(app: &mut App, tool: &str, i: &Object) -> bool {
    let day = tool_spec::string(i, "as_of").is_some_and(|day| !kotlin::is_blank(day));
    if !matches!(tool, "validate_deck" | "hand_odds") || !day {
        return false;
    }
    let region = region(app, tool_spec::string(i, "format")).unwrap_or(app.builder.format);
    app.with(|lists: &mut Banlists, _| lists.due(region))
}

/// `cite(list)`: its source, as Yugipedia's licence asks.
pub(super) fn cite(list: &LimitationList) -> String {
    format!("{ATTRIBUTION} {}", page_url(&list.title))
}

fn banlist(desk: &mut Desk<'_>, i: &Object) -> Reply {
    let app = &mut *desk.app;
    let string = |key: &str| tool_spec::string(i, key).map(|s| kotlin::trim(s).to_string());
    let Some(region) = region(app, string("region").as_deref()) else {
        return Answer::fail("region is tcg or ocg.").into();
    };
    let at = now();
    let date = string("date").unwrap_or_else(|| day(at.saturating_add((app.zone)(at))));
    let bad = |key: &str, day: &str| format!("{key} is a day, yyyy-MM-dd (it was \u{201c}{day}\u{201d}).");
    if !legality::is_date(&date) {
        return Answer::fail(bad("date", &date)).into();
    }
    let compare = string("compare_to");
    if let Some(compare) = compare.as_deref().filter(|day| !legality::is_date(day)) {
        return Answer::fail(bad("compare_to", compare)).into();
    }
    let asked = string("card");
    lists_of(app, region, move |app, lists| {
        let Some(history) = &lists.history else { return Answer::fail(unread(region, &lists)).into() };
        let note = lists.problem.as_deref().map(|why| format!("\n{}", stale(why))).unwrap_or_default();
        let cards = &app.builder.cards;
        let answer = match (&asked, &compare) {
            (Some(asked), _) => card(history, cards, asked, &date, &note),
            (None, Some(compare)) => changes(history, compare, &date, &note),
            (None, None) => list(history, cards, &date, &note),
        };
        answer.into()
    })
}

fn changes(history: &BanlistHistory, compare: &str, date: &str, note: &str) -> Answer {
    let (from, to) = if compare <= date { (compare, date) } else { (date, compare) };
    let Some(c) = history.changes(from, to) else { return Answer::fail(before(history, from)) };
    let (was, is) = (&c.from.title, &c.to.title);
    let moved = untrusted::wrap(&format!("Yugipedia: {was} and {is}"), &banlist_words::changes(&c));
    let content = format!(
        "{}, what changed between the list in force on {} and on {}:\n{moved}\n{ATTRIBUTION} {} and {}{note}",
        history.region.name(),
        legality::readable(from),
        legality::readable(to),
        page_url(was),
        page_url(is)
    );
    let summary = if was == is {
        format!("{is}: nothing moved")
    } else {
        format!("{was} \u{2192} {is}: {} cards moved", c.changes.len())
    };
    Answer::ok(content, summary)
}

fn list(history: &BanlistHistory, cards: &CardIndex, date: &str, note: &str) -> Answer {
    let Some(list) = history.as_of(date) else { return Answer::fail(before(history, date)) };
    let matched = (cards.size() > 0).then(|| list.matched(&|name: &str| cards.by_name(name)).unmatched);
    let body = banlist_words::body(list, &matched.unwrap_or_default());
    Answer::ok(
        format!(
            "On {}: {}\n{}\nA card not on the list is Unlimited. {}{note}",
            legality::readable(date),
            banlist_words::header(list),
            untrusted::wrap(&format!("Yugipedia: {}", list.title), &body),
            cite(list)
        ),
        format!("Read the {}", list.title),
    )
}

fn card(history: &BanlistHistory, cards: &CardIndex, asked: &str, date: &str, note: &str) -> Answer {
    let found = match card_words::resolve(asked, cards) {
        Resolved::Found { card, .. } => Some(card),
        Resolved::Unknown { .. } => None,
    };
    let name = found.map_or(asked, |c| &c.name);
    let lookup = |name: &str| cards.by_name(name);
    let on = history.as_of(date);
    let status = on.map(|list| match found {
        Some(card) => list.matched(&lookup).status_of(card),
        None => list.status_of(asked),
    });
    let spells = match found {
        Some(card) => history.history_of_card(card, Some((&lookup, &Reached::default()))),
        None => history.history_of(asked),
    };
    let mut head = String::new();
    if found.is_none() {
        head += &format!("(\u{201c}{asked}\u{201d} is not a card in the app's pool; read by the name as written.)\n");
    }
    let day = legality::readable(date);
    let status = status.map(banlist_words::status);
    head += &match (on, status) {
        (Some(list), Some(status)) => {
            format!("{name} on {day}: {status} on the {} ({}).\n", list.title, banlist_words::span(list))
        }
        _ => format!("{}\n", before(history, date)),
    };
    let source = on.or(history.latest()).map(cite).unwrap_or_default();
    let lists = format!("Yugipedia: {} lists", history.region.name());
    let content = format!("{head}{}\n{source}{note}", untrusted::wrap(&lists, &banlist_words::history(name, &spells)));
    Answer::ok(
        content,
        status.map_or_else(|| format!("{name} through the lists"), |status| format!("{name}: {status} on {day}")),
    )
}
