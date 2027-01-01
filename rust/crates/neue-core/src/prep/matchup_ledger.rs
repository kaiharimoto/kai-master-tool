//! `core/prep/MatchupLedger.kt`: one ledger of a deck's results. People's games by default; the games against Ai, with
//! both seats one person's, and Ai vs Ai stand beside them and are added only when asked.

use super::ledger_record::{AI_VS_AI, LOUNGE, Record};
use super::prep_model::{
    DRAW, FIRST, LOSS, SECOND, SOURCE_AI, SOURCE_AI_VS_AI, SOURCE_LOUNGE, SOURCE_PERSON, SOURCE_SELF, WIN,
};
use super::test_stats::{Rate, grouped};
use super::{hundred, pct};
use crate::ai::meta::field_shares;
use crate::duel::provenance::Provenance;
use crate::kotlin;
use crate::layout::double_to_int;
use crate::stored::generated::TestGame;

/// `people(g)`: a game against a person.
#[must_use]
pub fn people(g: &TestGame) -> bool {
    matches!(g.source.as_deref(), None | Some(SOURCE_PERSON | SOURCE_LOUNGE))
}

/// `OTHERS`: the sources that are not people, in the order they stand.
pub const OTHERS: [&str; 3] = [SOURCE_AI, SOURCE_SELF, SOURCE_AI_VS_AI];

/// `select(games, extra)`: the people's games, and those of the `extra` sources.
#[must_use]
pub fn select(games: &[TestGame], extra: &[&str]) -> Vec<TestGame> {
    games.iter().filter(|g| people(g) || g.source.as_deref().is_some_and(|s| extra.contains(&s))).cloned().collect()
}

/// `gather(prep, records, deckId, lineage)`: a deck's games from every source, with those of the decks it was
/// duplicated from at the print it was duplicated at.
#[must_use]
pub fn gather(prep: &[TestGame], records: &[Record], deck_id: &str, lineage: &[(&str, &str)]) -> Vec<TestGame> {
    let of = |deck: &str| {
        let mut games: Vec<TestGame> = prep.iter().filter(|g| g.deck_id.as_deref() == Some(deck)).cloned().collect();
        games.extend(from_records(records, deck));
        games
    };
    let mut all = of(deck_id);
    for (ancestor, print) in lineage {
        all.extend(
            of(ancestor)
                .into_iter()
                .filter(|g| g.deck_print.as_deref() == Some(*print))
                .map(|g| TestGame { deck_id: Some(deck_id.to_string()), ..g }),
        );
    }
    let mut out: Vec<TestGame> = Vec::new();
    for g in all {
        if !out.iter().any(|kept| kept.id == g.id) {
            out.push(g);
        }
    }
    out.sort_by_key(|g| g.at);
    out
}

/// `fromRecords(records, deckId)`: a deck's Lounge and Ai vs Ai games, read off their records as Prep would log them.
#[must_use]
pub fn from_records(records: &[Record], deck_id: &str) -> Vec<TestGame> {
    records.iter().zip(in_matches(records)).filter_map(|(r, of)| from_record(r, &of, deck_id)).collect()
}

/// Every deck's games, each once: Prep's, and the Lounge's and Ai vs Ai's, a person's deck before another's.
#[must_use]
pub fn every(prep: &[TestGame], records: &[Record]) -> Vec<TestGame> {
    let mut out = prep.to_vec();
    for (r, of) in records.iter().zip(in_matches(records)) {
        let person = r.seats.iter().find(|s| s.player == Provenance::PERSON && s.deck_id.is_some());
        let whose = person.or_else(|| r.seats.iter().find(|s| s.deck_id.is_some()));
        out.extend(whose.and_then(|s| from_record(r, &of, s.deck_id.as_deref()?)));
    }
    out.sort_by_key(|g| g.at);
    out
}

/// Which game of its match a record is, and the prints of the decks brought to it.
#[derive(Debug, Clone)]
struct InMatch {
    game: i32,
    brought: Vec<Option<String>>,
}

/// How long after a game of the Lounge's the next of its match may still be dealt.
const A_DAY: i64 = 86_400_000;

/// Each record in its match, as it says itself. One of the Lounge's that an older app kept says nothing, and is read by its order: the dice
/// are rolled for the first game alone, so one with no roll follows the last between the same two seats, while neither has won two.
fn in_matches(records: &[Record]) -> Vec<InMatch> {
    struct Last<'a> {
        seats: Vec<(&'a str, &'a str)>,
        of: InMatch,
        ended: i64,
        wins: [i32; 2],
    }
    let mut order: Vec<usize> = (0..records.len()).collect();
    order.sort_by_key(|at| records[*at].ended);
    let said = |r: &Record| InMatch {
        game: r.game.max(1),
        brought: r.seats.iter().map(|s| s.brought.clone().or_else(|| s.deck_print.clone())).collect(),
    };
    let mut out: Vec<InMatch> = records.iter().map(said).collect();
    let mut lasts: Vec<Last<'_>> = Vec::new();
    for at in order {
        let r = &records[at];
        if r.kind.as_deref() != Some(LOUNGE) {
            continue;
        }
        let seats: Vec<(&str, &str)> = r.seats.iter().map(|s| (s.name.as_str(), s.deck_name.as_str())).collect();
        let last = lasts.iter().position(|l| l.seats == seats).map(|i| lasts.swap_remove(i));
        let goes_on = last.filter(|l| {
            let soon = (0..=A_DAY).contains(&r.created.saturating_sub(l.ended));
            r.game == 0 && !r.rolled && soon && l.wins.iter().all(|n| *n < 2)
        });
        let mut wins = [0, 0];
        if let Some(l) = goes_on {
            (out[at], wins) = (InMatch { game: l.of.game.saturating_add(1), ..l.of }, l.wins);
        }
        if let Some(won) = r.winner.and_then(|w| usize::try_from(w).ok()).and_then(|w| wins.get_mut(w)) {
            *won += 1;
        }
        lasts.push(Last { seats, of: out[at].clone(), ended: r.ended, wins });
    }
    out
}

fn from_record(r: &Record, of: &InMatch, deck_id: &str) -> Option<TestGame> {
    let [north, east] = &r.seats[..] else { return None };
    if r.what_if {
        return None;
    }
    let at_lounge = match r.kind.as_deref() {
        Some(LOUNGE) => true,
        Some(AI_VS_AI) => false,
        _ => return None,
    };
    let held = [north, east].map(|s| s.deck_id.as_deref() == Some(deck_id));
    let by_person = |at: usize| held[at] && [north, east][at].player == Provenance::PERSON;
    // A person's seat before a guest's when both sat with the deck, else the first of them.
    let me = (0..2).find(|at| by_person(*at)).or_else(|| (0..2).find(|at| held[*at]))?;
    let (seat, own, theirs) = if me == 0 { (0, north, east) } else { (1, east, north) };
    let name = if kotlin::is_blank(&theirs.deck_name) { &theirs.name } else { &theirs.deck_name };
    let source = match (at_lounge, theirs.player == Provenance::AI) {
        (true, true) => SOURCE_AI,
        (true, false) => SOURCE_LOUNGE,
        (false, _) => SOURCE_AI_VS_AI,
    };
    let result = match r.winner {
        None => DRAW,
        Some(w) if w == seat => WIN,
        Some(_) => LOSS,
    };
    Some(TestGame {
        id: format!("record:{}:{seat}", r.id),
        at: r.ended,
        deck_id: Some(deck_id.to_string()),
        opponent: theirs.deck_id.clone().unwrap_or_else(|| name.clone()),
        opponent_name: name.clone(),
        turn: (if r.first == seat { FIRST } else { SECOND }).to_string(),
        game: of.game,
        result: result.to_string(),
        reason: None,
        key_cards: Vec::new(),
        minutes: None,
        note: if at_lounge {
            format!("In the Lounge against {}", theirs.name)
        } else {
            format!("Ai vs Ai: {} against {}", own.engine(), theirs.engine())
        },
        event_id: None,
        round: None,
        deck_print: usize::try_from(seat).ok().and_then(|at| of.brought.get(at)).cloned().flatten(),
        source: Some(source.to_string()),
        opponent_cards: None,
        opening: None,
        by: None,
    })
}

/// `PEOPLE`: [`by_source`]'s word for the people's games together.
pub const PEOPLE: &str = "people";

/// `bySource(games)`: the people's games first, then each other source with any.
#[must_use]
pub fn by_source(games: &[TestGame]) -> Vec<(&'static str, Rate)> {
    let mut out = vec![(PEOPLE, Rate::of(games, people))];
    for s in OTHERS {
        let from = |g: &TestGame| g.source.as_deref() == Some(s);
        if games.iter().any(from) {
            out.push((s, Rate::of(games, from)));
        }
    }
    out
}

/// `sourceName(source)`.
#[must_use]
pub fn source_name(source: &str) -> &str {
    match source {
        PEOPLE => "People",
        SOURCE_AI => "Against Ai",
        SOURCE_SELF => "Both seats yourself",
        SOURCE_AI_VS_AI => "Ai vs Ai",
        SOURCE_LOUNGE => "Lounge",
        other => other,
    }
}

/// `rateWords(r)`: "62% (48–74%) of 21 games", or "no games".
#[must_use]
pub fn rate_words(r: Rate) -> String {
    if r.games == 0 {
        return "no games".to_string();
    }
    let (low, high) = r.wilson(1.96);
    let games = if r.games == 1 { "game" } else { "games" };
    format!("{} ({}–{}) of {} {games}", pct(r.pct()), hundred(low), pct(high), r.games)
}

/// `Difference`: one rate less another in points, with its 95 % range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Difference {
    /// The points.
    pub points: f64,
    /// The range's foot.
    pub low: f64,
    /// Its top.
    pub high: f64,
}

impl Difference {
    /// `clear`: the range clears zero.
    #[must_use]
    pub fn clear(self) -> bool {
        self.low > 0.0 || self.high < 0.0
    }
}

/// `difference(a, b)`: `b` less `a`, none when either has no games.
#[must_use]
pub fn difference(a: Rate, b: Rate) -> Option<Difference> {
    if a.games == 0 || b.games == 0 {
        return None;
    }
    let (low, high) = field_shares::newcombe(a.wins, a.games, b.wins, b.games, 1.96);
    Some(Difference { points: 100.0 * (b.pct() - a.pct()), low: 100.0 * low, high: 100.0 * high })
}

/// `differenceWords(d)`: "+12 points (−4 to +27), within chance".
#[must_use]
pub fn difference_words(d: Difference) -> String {
    let signed = |x: f64| match double_to_int(x.round_ties_even()) {
        n if n > 0 => format!("+{n}"),
        n if n < 0 => format!("−{}", n.unsigned_abs()),
        _ => "0".to_string(),
    };
    let within = if d.clear() { "" } else { ", within chance" };
    format!("{} points ({} to {}){within}", signed(d.points), signed(d.low), signed(d.high))
}

/// `ByVersion`: one version's games.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByVersion {
    /// Its print, none for a version not known.
    pub print: Option<String>,
    /// Every decided game.
    pub all: Rate,
    /// Going first.
    pub first: Rate,
    /// Going second.
    pub second: Rate,
    /// When it was last played.
    pub last: i64,
}

/// `byVersion(games)`: by the print they were played at, the latest played first.
#[must_use]
pub fn by_version(games: &[TestGame]) -> Vec<ByVersion> {
    let mut out: Vec<ByVersion> = grouped(games, |g| g.deck_print.as_deref())
        .into_iter()
        .map(|(print, list)| ByVersion {
            print: print.map(ToString::to_string),
            all: Rate::of(list.iter().copied(), |_| true),
            first: Rate::of(list.iter().copied(), |g| g.turn == FIRST),
            second: Rate::of(list.iter().copied(), |g| g.turn == SECOND),
            last: list.iter().map(|g| g.at).max().unwrap_or(0),
        })
        .collect();
    out.sort_by_key(|v| std::cmp::Reverse(v.last));
    out
}
