//! `core/duel/record/DuelResults.kt`: finished duels counted. How Ai has done against each person, at each setting
//! ([`ai_against`]), its matches against itself ([`ai_vs_ai`]), people's games in the Lounge ([`lounge`]), each in words;
//! and a duel handed to Prep's practice ([`practice`]).
//!
//! Parity lane: `duel-records`.

use crate::ai::providers::model_names;
use crate::duel::ai::brief;
use crate::duel::log::DuelGame;
use crate::duel::provenance::Provenance;
use crate::duel::seats::{KNOW_ALL, KNOW_SEAT};
use crate::duel::text::capital;
use crate::kotlin;
use crate::prep::prep_model;
use crate::stored::generated::TestGame;

use super::duel_results::{AI_VS_AI, DuelResult, LOUNGE, ROLL, ResultSeat, ending, first_seat};
use super::hand_count::HandCount;

fn count(n: usize) -> i32 {
    i32::try_from(n).expect("as many records as a device keeps")
}

/// `(kind, group)`: the items of each group, the groups in the order first met.
fn grouped<T, K: PartialEq>(items: impl Iterator<Item = (K, T)>) -> Vec<(K, Vec<T>)> {
    let mut out: Vec<(K, Vec<T>)> = Vec::new();
    for (key, item) in items {
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some((_, list)) => list.push(item),
            None => out.push((key, vec![item])),
        }
    }
    out
}

/// `MatchScore`: two Ai players' matches, each a model with its deck.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct MatchScore {
    pub a: String,
    pub b: String,
    pub a_won: i32,
    pub b_won: i32,
    pub drawn: i32,
    pub going_first_won: i32,
    pub a_deck: String,
    pub b_deck: String,
    /// What each made by hand past the rules' own, over the matches (B1068).
    pub by_hand: [HandCount; 2],
}

impl MatchScore {
    /// `played`.
    #[must_use]
    pub fn played(&self) -> i32 {
        self.a_won + self.b_won + self.drawn
    }
}

/// `Pairing`: two people's games in the Lounge.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Pairing {
    pub names: Vec<String>,
    pub wins: Vec<i32>,
    pub draws: i32,
}

impl Pairing {
    /// `games`.
    #[must_use]
    pub fn games(&self) -> i32 {
        self.wins.iter().sum::<i32>() + self.draws
    }
}

/// `lounge(results)`: who has played whom in the Lounge, the most games first.
#[must_use]
pub fn lounge(results: &[DuelResult]) -> Vec<Pairing> {
    let games = results.iter().filter(|r| r.kind.as_deref() == Some(LOUNGE) && !r.what_if && r.seats.len() == 2);
    let names = |r: &DuelResult| {
        let mut names: Vec<String> = r.seats.iter().map(|s| kotlin::trim(&s.name).to_string()).collect();
        names.sort_by(|a, b| kotlin::compare(&kotlin::lowercase(a), &kotlin::lowercase(b)));
        names
    };
    let key = |r: &DuelResult| names(r).iter().map(|n| kotlin::lowercase(n)).collect::<Vec<_>>();
    let mut out: Vec<Pairing> = grouped(games.map(|r| (key(r), r)))
        .into_iter()
        .map(|(_, rs)| {
            let names = names(rs[0]);
            let winner = |r: &DuelResult| {
                let seat = usize::try_from(r.winner?).ok()?;
                r.seats.get(seat).map(|s| kotlin::trim(&s.name).to_string())
            };
            let won = |n: &String| {
                count(rs.iter().filter(|r| winner(r).is_some_and(|w| kotlin::equals_ignore_case(&w, n))).count())
            };
            let wins = names.iter().map(won).collect();
            Pairing { names, wins, draws: count(rs.iter().filter(|r| r.winner.is_none()).count()) }
        })
        .collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.games()));
    out
}

/// `aiVsAi(results)`: Ai's matches against itself by the two players, the most played first.
#[must_use]
pub fn ai_vs_ai(results: &[DuelResult]) -> Vec<MatchScore> {
    let side = |s: &ResultSeat| (s.engine().to_string(), s.deck_name.clone());
    let pair = |r: &DuelResult| {
        let mut sides: Vec<(String, String)> = r.seats.iter().map(side).collect();
        sides.sort_by(|x, y| kotlin::compare(&x.0, &y.0).then_with(|| kotlin::compare(&x.1, &y.1)));
        sides
    };
    let games = results.iter().filter(|r| r.kind.as_deref() == Some(AI_VS_AI) && r.seats.len() == 2 && !r.what_if);
    let mut out: Vec<MatchScore> = grouped(games.map(|r| (pair(r), r)))
        .into_iter()
        .map(|(pair, rs)| {
            let mirror = pair[0] == pair[1];
            let by = |who: &(String, String)| {
                let won = |r: &&&DuelResult| {
                    let seat = r.winner.and_then(|w| r.seats.get(usize::try_from(w).ok()?));
                    seat.is_some_and(|s| side(s) == *who)
                };
                count(rs.iter().filter(won).count())
            };
            let drawn = count(rs.iter().filter(|r| r.winner.is_none()).count());
            let first = |r: &&&DuelResult| r.winner == Some(r.first) && (0..2).contains(&r.first);
            let by_hand = |who: &(String, String)| {
                let seats = rs.iter().flat_map(|r| &r.seats).filter(|s| side(s) == *who);
                seats.filter_map(|s| s.by_hand.as_ref()).fold(HandCount::default(), |all, c| all.and(c))
            };
            MatchScore {
                a: pair[0].0.clone(),
                b: pair[1].0.clone(),
                a_won: by(&pair[0]),
                b_won: if mirror { 0 } else { by(&pair[1]) },
                drawn,
                going_first_won: count(rs.iter().filter(first).count()),
                a_deck: pair[0].1.clone(),
                b_deck: pair[1].1.clone(),
                by_hand: [by_hand(&pair[0]), if mirror { HandCount::default() } else { by_hand(&pair[1]) }],
            }
        })
        .collect();
    out.sort_by_key(|m| std::cmp::Reverse(m.played()));
    out
}

/// `player(engine, deck)`: an engine as a person says it, with its deck.
#[must_use]
pub fn player(engine: &str, deck: &str) -> String {
    let short = model_names::short(engine);
    let name = if kotlin::is_blank(&short) { engine.to_string() } else { short };
    if kotlin::is_blank(deck) { name } else { format!("{name} ({deck})") }
}

fn drawn_words(drawn: i32) -> String {
    if drawn > 0 { format!(", {drawn} drawn") } else { String::new() }
}

/// `matchWords(score)`.
#[must_use]
pub fn match_words(m: &MatchScore) -> String {
    let a = player(&m.a, &m.a_deck);
    let b = player(&m.b, &m.b_deck);
    let drawn = drawn_words(m.drawn);
    let first = format!("going first won {}", m.going_first_won);
    let of = format!("{}{drawn}; {first}.", m.played());
    let said = if m.a == m.b && m.a_deck == m.b_deck {
        format!("{a} against itself, two sessions: {} played{drawn}; {first}.", m.played())
    } else if m.a_won == m.b_won {
        format!("{a} and {b} won {} each of {of}", m.a_won)
    } else if m.a_won > m.b_won {
        format!("{a} beat {b} {} of {of}", m.a_won)
    } else {
        format!("{b} beat {a} {} of {of}", m.b_won)
    };
    said + &HandCount::beside(&[(&a, &m.by_hand[0]), (&b, &m.by_hand[1])])
}

/// `practice(…)`'s own words about a duel handed over.
#[derive(Debug, Clone, Default)]
#[allow(missing_docs)]
pub struct Practised<'a> {
    pub id: &'a str,
    pub at: i64,
    pub opponent: &'a str,
    pub opponent_name: &'a str,
    pub deck_id: Option<&'a str>,
    pub note: &'a str,
    pub deck_print: Option<&'a str>,
    pub source: Option<&'a str>,
}

/// `practice(game, me, …)`: a finished duel as a practice game of Prep's; none while it is being played.
#[must_use]
pub fn practice(game: &DuelGame, me: i32, with: &Practised<'_>) -> Option<TestGame> {
    let (winner, _) = ending(&game.state)?;
    let owned = |v: Option<&str>| v.map(str::to_string);
    Some(TestGame {
        id: with.id.to_string(),
        at: with.at,
        deck_id: owned(with.deck_id),
        opponent: with.opponent.to_string(),
        opponent_name: with.opponent_name.to_string(),
        turn: if first_seat(&game.header, &game.state) == me { prep_model::FIRST } else { prep_model::SECOND }
            .to_string(),
        result: match winner {
            None => prep_model::DRAW,
            Some(w) if w == me => prep_model::WIN,
            Some(_) => prep_model::LOSS,
        }
        .to_string(),
        note: with.note.to_string(),
        deck_print: owned(with.deck_print),
        source: owned(with.source),
        game: 1,
        reason: None,
        key_cards: Vec::new(),
        minutes: None,
        event_id: None,
        round: None,
        opponent_cards: None,
        opening: None,
        by: None,
    })
}

/// `Settings`: how a duel against Ai was set, which keeps its games apart from others'.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs, clippy::struct_excessive_bools)]
pub struct Settings {
    pub knows: String,
    pub eyes: Option<String>,
    pub net: bool,
    pub peeked: bool,
    pub clean: bool,
    pub rolled: bool,
}

/// `Score`: one person against Ai at one setting.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Score {
    pub person: String,
    pub settings: Settings,
    pub won: i32,
    pub lost: i32,
    pub drawn: i32,
    pub peeks: i32,
    pub went_first: i32,
}

impl Score {
    /// `played`.
    #[must_use]
    pub fn played(&self) -> i32 {
        self.won + self.lost + self.drawn
    }
}

/// A game: its winner, who went first, Ai's seat and its peeks.
type Played = (Option<i32>, i32, i32, i32);

/// `aiAgainst(results, person, whatIfs)`: Ai's games against people, by person and by setting. What-ifs, matches of two
/// sessions and other records of a kind are not counted.
#[must_use]
pub fn ai_against(results: &[DuelResult], person: Option<&str>, what_ifs: bool) -> Vec<Score> {
    let read = |r: &DuelResult| {
        let ai = r.ai.clone().filter(|_| (!r.what_if || what_ifs) && r.kind.is_none())?;
        let other = 1_i32.wrapping_sub(ai.seat);
        let who = r.player(other);
        if who != Provenance::PERSON && who != Provenance::GUEST {
            return None;
        }
        let seat = usize::try_from(other).ok().and_then(|i| r.seats.get(i));
        let name = seat.map(|s| s.name.clone()).filter(|n| !kotlin::is_blank(n));
        let name = name.unwrap_or_else(|| format!("Player {}", other.wrapping_add(1)));
        if person.is_some_and(|p| !kotlin::equals_ignore_case(&name, kotlin::trim(p))) {
            return None;
        }
        let settings = Settings {
            knows: ai.knows.clone(),
            eyes: r.eyes.clone().filter(|_| !r.net),
            net: r.net,
            peeked: ai.peeks > 0,
            clean: ai.clean(),
            rolled: r.first_by == ROLL,
        };
        Some(((name, settings), (r.winner, r.first, ai.seat, ai.peeks)))
    };
    let mut out: Vec<Score> = grouped(results.iter().filter_map(read))
        .into_iter()
        .map(|((person, settings), games)| {
            let many = |f: &dyn Fn(&Played) -> bool| count(games.iter().filter(|g| f(g)).count());
            Score {
                person,
                settings,
                won: many(&|(winner, _, ai, _)| *winner == Some(*ai)),
                lost: many(&|(winner, _, ai, _)| winner.is_some_and(|w| w != *ai)),
                drawn: many(&|(winner, ..)| winner.is_none()),
                peeks: games.iter().fold(0_i32, |sum, (.., peeks)| sum.wrapping_add(*peeks)),
                went_first: many(&|(_, first, ai, _)| first == ai),
            }
        })
        .collect();
    out.sort_by(|a, b| {
        kotlin::compare(&kotlin::lowercase(&a.person), &kotlin::lowercase(&b.person))
            .then_with(|| b.played().cmp(&a.played()))
    });
    out
}

/// `Cells`: a score as a row of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Cells {
    pub against: String,
    pub result: String,
    pub ai_saw: String,
    pub they_saw: String,
    pub first: String,
    pub note: Option<String>,
}

/// What Ai saw across a duel, each setting it had in turn.
fn saw(knows: &str, say: &dyn Fn(&str) -> String) -> String {
    knows.split('+').map(say).collect::<Vec<_>>().join(", then ")
}

fn plural(n: i32) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// `cells(score, aiName)`.
#[must_use]
pub fn cells(score: &Score, ai_name: &str) -> Cells {
    let s = &score.settings;
    let ai_saw = saw(&s.knows, &|k| match k {
        brief::SELF => "its own hand".to_string(),
        brief::AUTO => format!("its own hand, {} peek{}", score.peeks, plural(score.peeks)),
        brief::FULL => "every card".to_string(),
        brief::OPPONENT => "the other hand".to_string(),
        _ => k.to_string(),
    });
    Cells {
        against: score.person.clone(),
        result: format!("Won {} of {}{}", score.won, score.played(), drawn_words(score.drawn)),
        ai_saw: capital(&ai_saw),
        they_saw: match s.eyes.as_deref() {
            _ if s.net => "Their own hand, online",
            Some(KNOW_ALL) => "Both hands",
            Some(KNOW_SEAT) => "Their own hand",
            _ => "\u{2014}",
        }
        .to_string(),
        first: format!(
            "{ai_name} in {} of {}{}",
            score.went_first,
            score.played(),
            if s.rolled { ", by the dice" } else { "" }
        ),
        note: (!s.clean).then(|| "A seat was moved by the other side at times.".to_string()),
    }
}

/// `words(score, aiName)`: a score in a sentence, with the settings it was made at.
#[must_use]
pub fn words(score: &Score, ai_name: &str) -> String {
    let s = &score.settings;
    let who = &score.person;
    let saw = saw(&s.knows, &|k| match k {
        brief::SELF => "only its own hand".to_string(),
        brief::AUTO => {
            format!("its own hand and peeked {} time{}, each peek in the log", score.peeks, plural(score.peeks))
        }
        brief::FULL => "every card".to_string(),
        brief::OPPONENT => "only the other seat's hand".to_string(),
        _ => k.to_string(),
    });
    let mut parts = vec![format!("{ai_name} saw {saw}")];
    match s.eyes.as_deref() {
        _ if s.net => parts.push(format!("over the network, {who} saw only theirs")),
        Some(KNOW_ALL) => parts.push(format!("{who} saw both hands")),
        Some(KNOW_SEAT) => parts.push(format!("{who} saw only theirs")),
        _ => {}
    }
    let first = score.went_first;
    parts.push(if s.rolled {
        format!("the dice chose who went first ({ai_name} first in {first})")
    } else {
        format!("{ai_name} went first in {first}")
    });
    if !s.clean {
        parts.push("a seat was moved by the other side at times".to_string());
    }
    let drawn = drawn_words(score.drawn);
    format!("{ai_name} won {} of {} against {who}{drawn}. {}.", score.won, score.played(), parts.join("; "))
}

/// `summary(results, person, aiName, whatIfs)`: every score in words, one a line.
#[must_use]
pub fn summary(results: &[DuelResult], person: Option<&str>, ai_name: &str, what_ifs: bool) -> String {
    let mut said: Vec<String> =
        ai_against(results, person, what_ifs).iter().map(|score| words(score, ai_name)).collect();
    if person.is_none() {
        said.extend(ai_vs_ai(results).iter().map(|m| format!("Ai vs Ai: {}", match_words(m))));
    }
    if !said.is_empty() {
        return said.join("\n");
    }
    match person {
        Some(person) => format!("No finished duels between {ai_name} and {person} yet."),
        None => format!("No finished duels against {ai_name} yet."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kotlinx::{self, Config};

    /// `WatchingWordsTest.aWinnerOfNoSeatIsNobodysWin`.
    #[test]
    fn a_winner_of_no_seat_is_nobodys_win() {
        for other in ["one", "two"] {
            let result = |winner: i32, first: i32| {
                let seat = |model: &str| format!(r#"{{"player":"ai","model":"{model}","deckName":"Fens"}}"#);
                let seats = format!("{},{}", seat("one"), seat(other));
                let text =
                    format!(r#"{{"id":"r","kind":"{AI_VS_AI}","seats":[{seats}],"first":{first},"winner":{winner}}}"#);
                kotlinx::decode::<DuelResult>(&text, &Config { ignore_unknown_keys: true, ..Config::DEFAULT })
                    .expect("a result")
            };
            let score = ai_vs_ai(&[result(0, 0), result(7, 7), result(-1, 0)]).pop().expect("one pairing");
            assert_eq!((score.a_won + score.b_won, score.going_first_won), (1, 1), "{other}");
        }
    }
}
