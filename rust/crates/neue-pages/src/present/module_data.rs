//! What the modules read from the rest of the app (`ModuleData.kt`): the deck's siding plans, the practice log and an event from
//! Prep, the deck's numbers. The module dialog and a module's Refresh gather the same.

use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::kotlin;
use neue_core::kotlin::random::Random;
use neue_core::kotlinx::Map;
use neue_core::model::card::{Card, CardId};
use neue_core::model::card_identity;
use neue_core::model::deck::Deck;
use neue_core::prep::event_odds;
use neue_core::prep::prep_model;
use neue_core::prep::test_stats::{self, Prior};
use neue_core::present::modules::{self, GroupOdds, MatchRow, ModuleInput, Refreshed, RoundRow, SideMatchup, SideTurn};
use neue_core::present::present_model::{DeckSnapshot, ModuleRef, Presentation, Slide};
use neue_core::siding::deck_siding::{self, DeckSiding, SidePlan};
use neue_core::stored::generated::{DeckWeb, PrepDoc, PrepEvent, TestGame};
use neue_core::ydk::deck_exports;

use crate::groups::{DEFAULT_HAND, at_least_one, count_in, roles};
use crate::library::now;
use crate::prep::Prep;
use crate::shell::App;
use crate::webs::Webs;

/// `deckOf(snapshot)`.
pub fn deck_of(s: &DeckSnapshot) -> Deck {
    let ids = |of: &[i32]| of.iter().map(|id| CardId(*id)).collect();
    Deck { main: ids(&s.main), extra: ids(&s.extra), side: ids(&s.side) }
}

/// `groupsOf(snapshot)`.
pub fn groups_of(s: &DeckSnapshot) -> DeckGroups {
    let group = |g: &neue_core::present::present_model::SnapGroup| DeckGroup {
        id: g.id.clone(),
        name: g.name.clone(),
        color: g.color,
        order: g.order,
    };
    DeckGroups {
        groups: s.groups.iter().map(group).collect(),
        assignments: s.assignments.0.iter().map(|(id, group)| (CardId(*id), group.clone())).collect(),
        fitted: Vec::new(),
    }
}

/// `matchups(…)`: every matchup sided, by the saved deck's plans.
pub fn matchups(siding: &DeckSiding) -> Vec<SideMatchup> {
    let ids = |of: &[CardId]| of.iter().map(|id| id.0).collect();
    let turn = |p: &SidePlan| SideTurn { out: ids(&p.out), into: ids(&p.into), note: p.note.clone() };
    let matchup = |m: &deck_siding::Matchup| SideMatchup {
        first: turn(&m.first),
        second: turn(&m.second),
        note: m.note.clone(),
        covers: ids(&m.covers),
        ..SideMatchup::new(m.name.clone())
    };
    siding.matchups.iter().map(matchup).collect()
}

/// The event a deck's practice is for: its own with a field, else the one prepared for.
fn event_of<'d>(doc: &'d PrepDoc, deck: Option<&str>) -> Option<&'d PrepEvent> {
    doc.events.iter().find(|e| e.deck_id.as_deref() == deck && e.web_id.is_some()).or(doc.active_event())
}

/// `practice(…)`: the deck's practice record of the games that Prep counts for it, and the match win to expect at `event` against the field of
/// its `web`, as Prep says it. `own` is what the deck is called.
pub fn practice(
    games: &[TestGame],
    event: Option<&PrepEvent>,
    deck: Option<&str>,
    own: Option<&str>,
    web: Option<&DeckWeb>,
) -> (Vec<MatchRow>, Option<f64>) {
    let names: Vec<&str> = own.into_iter().collect();
    let rows = test_stats::matrix(&test_stats::mirrored(games, deck, &names), deck);
    let entries = web.map_or(&[][..], |web| &web.entries);
    let room = event.map(event_odds::room).unwrap_or_default();
    let shares = test_stats::field(entries);
    let expected = (!rows.is_empty() && shares.iter().map(|(_, share)| share).sum::<i32>() > 0)
        .then(|| test_stats::expected(&rows, &shares, Prior::default(), room.other, room.timed));
    let row = |r: &test_stats::Row| MatchRow {
        first: r.first.pct(),
        first_games: r.first.games,
        second: r.second.pct(),
        second_games: r.second.games,
        game1: r.pre_side.pct(),
        game1_games: r.pre_side.games,
        post_side: r.post_side.pct(),
        post_side_games: r.post_side.games,
        all: r.all.pct(),
        games: r.all.games,
        share: shares.iter().find(|(opponent, _)| *opponent == r.opponent).map(|(_, share)| *share),
        ..MatchRow::new(r.name.clone())
    };
    (rows.iter().map(row).collect(), expected)
}

/// `tournament(…)`: an event's rounds and record; nothing for one that is gone.
pub fn tournament(doc: &PrepDoc, event: &str) -> ModuleInput {
    let Some(e) = doc.event(Some(event)) else { return ModuleInput::new() };
    let mut rounds: Vec<(i32, &TestGame)> = doc
        .games
        .iter()
        .filter(|g| g.event_id.as_deref() == Some(e.id.as_str()))
        .filter_map(|g| Some((g.round?, g)))
        .collect();
    rounds.sort_by_key(|(round, _)| *round);
    let ended = |how: &str| rounds.iter().filter(|(_, g)| g.result == how).count();
    let (won, lost, drew) = (ended(prep_model::WIN), ended(prep_model::LOSS), ended(prep_model::DRAW));
    let word = |g: &TestGame| match g.result.as_str() {
        prep_model::WIN => "Won",
        prep_model::LOSS => "Lost",
        _ => "Draw",
    };
    let said = |g: &TestGame| if kotlin::is_blank(&g.note) { word(g).to_string() } else { g.note.clone() };
    let players = (e.attendance > 0).then(|| format!("{} players", e.attendance));
    let subtitle: Vec<String> =
        [Some(e.date.clone()), players, Some(format!("Tier {}", e.tier))].into_iter().flatten().collect();
    let record = if drew > 0 { format!("{won}\u{2013}{lost}\u{2013}{drew}") } else { format!("{won}\u{2013}{lost}") };
    ModuleInput {
        title: e.name.clone(),
        subtitle: subtitle.join(" \u{b7} "),
        rounds: rounds.iter().map(|(n, g)| RoundRow::new(*n, g.opponent_name.clone(), said(g))).collect(),
        record,
        params: Map(vec![("event".to_string(), e.id.clone())]),
        ..ModuleInput::new()
    }
}

/// `odds(…)`: how often each group opens (`GroupStats`), read over every printing the deck holds.
pub fn odds<'c>(s: &DeckSnapshot, card: impl Fn(CardId) -> Option<&'c Card>) -> Vec<GroupOdds> {
    let deck = deck_of(s);
    let all: Vec<CardId> = [&deck.main, &deck.extra, &deck.side].into_iter().flatten().copied().collect();
    let groups = groups_of(s).projected_onto(&all, |id| card_identity::canonical(id, &card));
    let keying = roles(&deck.main, &groups);
    let size = i32::try_from(deck.main.len()).unwrap_or(i32::MAX);
    let (first, second) = (at_least_one(&keying, size, DEFAULT_HAND), at_least_one(&keying, size, DEFAULT_HAND + 1));
    let of = |odds: &[(String, f64)], id: &str| odds.iter().find(|(key, _)| key == id).map_or(0.0, |(_, p)| *p);
    let one = |g: &DeckGroup| GroupOdds {
        name: g.name.clone(),
        opening: of(&first, &g.id),
        opening_second: of(&second, &g.id),
        count: i32::try_from(count_in(&groups, &all, &g.id)).unwrap_or(i32::MAX),
        color: g.color,
    };
    groups.ordered().into_iter().map(one).collect()
}

/// `events(…)`: Prep's, the newest first, and two of one day as they stand.
pub fn events(doc: &PrepDoc) -> Vec<&PrepEvent> {
    let mut events: Vec<_> = doc.events.iter().collect();
    events.sort_by(|a, b| b.date.cmp(&a.date));
    events
}

/// `gather(…)`: what a module is made from now; one picked by hand keeps what it has.
pub fn gather(app: &mut App, p: &Presentation, kind: &str, base: ModuleInput) -> ModuleInput {
    let deck = p.deck.as_ref();
    match kind {
        modules::SIDING => {
            let stored = stored(app, deck);
            // Without a second plan against one of its opponents, which nobody sides by.
            let second = stored.as_ref().map(|d| app.with(|webs: &mut Webs, app| webs.in_use(app, d).1));
            let second = second.unwrap_or_default();
            let mut siding = stored.map(|d| deck_siding::read(d.extended.as_ref())).unwrap_or_default();
            siding.matchups.retain(|m| !second.iter().any(|(_, s)| s.id == m.id));
            let all = matchups(&siding);
            let key = "matchups".to_string();
            let asked =
                base.params.0.iter().find(|(k, _)| *k == key).map(|(_, names)| names.clone()).unwrap_or_default();
            let wanted: Vec<&str> = asked.split('\n').filter(|name| !kotlin::is_blank(name)).collect();
            let kept = |m: &SideMatchup| wanted.is_empty() || wanted.contains(&m.name.as_str());
            ModuleInput { matchups: all.into_iter().filter(kept).collect(), ..base }
        }
        modules::MATCHUPS => {
            let own = stored(app, deck).map(|d| d.entry.name);
            let doc = document(app);
            app.with(|webs: &mut Webs, app| webs.follow(app));
            let id = deck.and_then(|deck| deck.deck_id.as_deref());
            let event = event_of(&doc, id);
            let library = app.held::<Webs>().map(Webs::library);
            let web = event.and_then(|e| library?.by_id(Some(e.web_id.as_deref()?)));
            let games = app.held::<Prep>().map(|prep| prep.practised(app, id, web)).unwrap_or_default();
            let (rows, expected) = practice(&games, event, id, own.as_deref(), web);
            ModuleInput { rows, expected, ..base }
        }
        modules::TOURNAMENT => {
            let event = base.params.0.iter().find(|(key, _)| key == "event").map(|(_, id)| id.clone());
            let Some(event) = event else { return base };
            ModuleInput { placement: base.placement, ..tournament(&document(app), &event) }
        }
        modules::ODDS | modules::RATIOS => {
            let odds = deck.map(|deck| odds(deck, |id| app.builder.cards.by_id(id))).unwrap_or_default();
            ModuleInput { odds, ..base }
        }
        modules::GET_THE_DECK => {
            ModuleInput { code: deck.map(|deck| deck_exports::ydke_encode(&deck_of(deck))).unwrap_or_default(), ..base }
        }
        modules::DECKLIST if kotlin::is_blank(&base.title) => {
            ModuleInput { title: deck.map(|deck| deck.name.clone()).unwrap_or_default(), ..base }
        }
        _ => base,
    }
}

/// The library's deck a presentation was made from, while it is there.
fn stored(app: &App, deck: Option<&DeckSnapshot>) -> Option<neue_store::decks::StoredDeck> {
    neue_store::decks::by_id(app.library.as_deref()?, deck?.deck_id.as_deref()?).ok()?
}

/// Prep's document, what was typed a moment ago with it.
pub fn document(app: &mut App) -> PrepDoc {
    app.with(|prep: &mut Prep, _| prep.doc().clone())
}

/// `refreshed(…)`: a module's slide made again from what its data says now, or why it cannot be. A siding slide follows its own
/// matchup, never its title.
pub fn refreshed(app: &mut App, p: &Presentation, slide: &Slide, random: &mut Random) -> Refreshed {
    let Some(module) = &slide.module else {
        return Refreshed::Gone("This slide was not made by a module.".to_string());
    };
    let input = gather(app, p, &module.kind, modules::input_of(Some(module)));
    match modules::generate(&module.kind, &input, now(), random) {
        Ok(made) => modules::refreshed(slide, &made),
        Err(_) => Refreshed::Gone("Its data could not be read. This slide was left as it was.".to_string()),
    }
}

/// `refreshHelp(type)`: what Refresh does for a slide a module made.
pub fn refresh_help(module: &ModuleRef) -> &'static str {
    match module.kind.as_str() {
        modules::DECKLIST | modules::GET_THE_DECK | modules::ODDS | modules::RATIOS => {
            "Refresh makes it again from this presentation's copy of the deck; what you changed by hand stays. If the saved \
             deck changed, press Refresh from the saved deck on the Deck tab first."
        }
        modules::SIDING => {
            "Refresh makes it again from this matchup's newest siding plan; what you changed by hand stays."
        }
        _ => "Refresh makes it again from the newest data; what you changed by hand stays.",
    }
}

#[cfg(test)]
mod tests {
    use neue_core::present::present_model::SnapGroup;
    use neue_core::stored::generated::{PrepEvent, WebEntry};

    use super::*;

    fn snapshot() -> DeckSnapshot {
        let group =
            |id: &str, order: i32| SnapGroup { order, color: order + 3, ..SnapGroup::new(id, id.to_uppercase()) };
        DeckSnapshot {
            deck_id: Some("mine".into()),
            main: [vec![1; 3], vec![2; 5], vec![3; 32]].concat(),
            extra: vec![9, 9],
            side: vec![1, 8],
            groups: vec![group("b", 1), group("a", 0)],
            assignments: Map(vec![(1, "a".into()), (2, "b".into()), (9, "b".into()), (3, "gone".into())]),
            ..DeckSnapshot::new()
        }
    }

    #[test]
    fn each_group_s_odds_are_those_the_builder_shows() {
        let odds = odds(&snapshot(), |_| None);
        let said: Vec<(&str, i32, i32)> = odds.iter().map(|g| (g.name.as_str(), g.count, g.color)).collect();
        assert_eq!(said, [("A", 4, 3), ("B", 7, 4)]);
        // Three of forty in five: 1 - C(37,5)/C(40,5), and in six.
        assert!((odds[0].opening - 0.337_65).abs() < 1e-4, "{}", odds[0].opening);
        assert!((odds[0].opening_second - 0.394_3).abs() < 1e-3, "{}", odds[0].opening_second);
    }

    fn game(opponent: &str, result: &str, round: Option<i32>) -> TestGame {
        TestGame {
            id: format!("{opponent}{result}{round:?}"),
            at: 0,
            deck_id: Some("mine".into()),
            opponent: opponent.into(),
            opponent_name: opponent.to_uppercase(),
            turn: "FIRST".into(),
            game: 1,
            result: result.into(),
            reason: None,
            key_cards: Vec::new(),
            minutes: None,
            note: String::new(),
            event_id: Some("e".into()),
            round,
            deck_print: None,
            source: None,
            opponent_cards: None,
            opening: None,
            by: None,
        }
    }

    fn doc(games: Vec<TestGame>) -> PrepDoc {
        let event = PrepEvent {
            attendance: 64,
            web_id: Some("w".into()),
            deck_id: Some("mine".into()),
            ..neue_core::kotlinx::constant(r#"{"id":"e","name":"A made-up event","date":"2026-12-01","tier":2}"#)
        };
        PrepDoc { games, events: vec![event], ..neue_core::kotlinx::constant("{}") }
    }

    #[test]
    fn an_event_is_its_rounds_in_order_and_its_record() {
        let mut second = game("b", "W", Some(2));
        second.note = "2\u{2013}1".into();
        let games = vec![second, game("a", "L", Some(1)), game("a", "W", None), game("c", "D", Some(3))];
        let input = tournament(&doc(games), "e");
        assert_eq!((input.title.as_str(), input.record.as_str()), ("A made-up event", "1\u{2013}1\u{2013}1"));
        assert_eq!(input.subtitle, "2026-12-01 \u{b7} 64 players \u{b7} Tier 2");
        let rounds: Vec<(i32, &str, &str)> =
            input.rounds.iter().map(|r| (r.round, r.opponent.as_str(), r.result.as_str())).collect();
        assert_eq!(rounds, [(1, "A", "Lost"), (2, "B", "2\u{2013}1"), (3, "C", "Draw")]);
        assert_eq!(tournament(&doc(Vec::new()), "another"), ModuleInput::new());
        assert_eq!(tournament(&doc(Vec::new()), "e").record, "0\u{2013}0");
    }

    #[test]
    fn practice_is_weighed_by_the_field_of_the_deck_s_own_event() {
        let games = [game("a", "W", None), game("a", "L", None), game("b", "W", None)];
        let doc = doc(Vec::new());
        let event = event_of(&doc, Some("mine"));
        let web: DeckWeb = DeckWeb {
            entries: vec![
                WebEntry { share: Some(30), ..neue_core::kotlinx::constant(r#"{"deckId":"a"}"#) },
                neue_core::kotlinx::constant(r#"{"deckId":"b"}"#),
            ],
            ..neue_core::kotlinx::constant(r#"{"id":"w","name":"A field"}"#)
        };
        let (rows, expected) = practice(&games, event, Some("mine"), None, Some(&web));
        let said: Vec<(&str, i32, Option<i32>)> = rows.iter().map(|r| (r.name.as_str(), r.games, r.share)).collect();
        assert_eq!(said, [("A", 2, Some(30)), ("B", 1, None)]);
        assert!(expected.is_some_and(|win| (win - 0.5).abs() < 0.1));
        let (rows, expected) = practice(&games, event, Some("mine"), None, None);
        assert_eq!((rows.len(), expected), (2, None), "no field, nothing to expect");
        assert!(practice(&[], event, Some("mine"), None, Some(&web)).1.is_none());
    }
}
