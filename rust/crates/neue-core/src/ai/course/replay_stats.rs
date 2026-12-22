//! `core/ai/course/ReplayStats.kt`: what a course's replays show taken together, counted by the app.
//!
//! Parity lane: `course-replays`.

use super::db_replay::{DbReplay, Game, or};
use super::plural;
use crate::kotlin;

/// `ReplayStats.Entry`: a replay with its number in the course and the chapter that linked it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Its number.
    pub n: i32,
    /// The chapter.
    pub chapter: i32,
    /// The replay.
    pub replay: DbReplay,
}

/// `groupingBy { it }.eachCount()`, in the order first met.
pub(crate) fn tally<'a>(names: impl Iterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for name in names {
        match out.iter_mut().find(|(n, _)| n == name) {
            Some((_, k)) => *k += 1,
            None => out.push((name.to_string(), 1)),
        }
    }
    out
}

/// Each of `names` once, in order.
pub(crate) fn distinct<'a>(names: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for name in names {
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Every player of every replay, once a replay.
pub(crate) fn seats(entries: &[Entry]) -> Vec<(String, usize)> {
    tally(entries.iter().flat_map(|e| distinct(e.replay.players.iter().map(String::as_str))))
}

/// Most first, a tie by name.
fn ranked(mut counts: Vec<(String, usize)>) -> Vec<(String, usize)> {
    counts.sort_by(|(a, x), (b, y)| y.cmp(x).then_with(|| kotlin::compare(a, b)));
    counts
}

/// `ReplayStats.focus(entries)`: the player in the most of the replays; none with none.
#[must_use]
pub fn focus(entries: &[Entry]) -> Option<String> {
    ranked(seats(entries)).into_iter().next().map(|(name, _)| name)
}

/// `ReplayStats.Record`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    /// The games.
    pub games: usize,
    /// Those with a recorded result.
    pub known: usize,
    /// Those won.
    pub won: usize,
}

impl Record {
    /// `lost`.
    #[must_use]
    pub fn lost(&self) -> usize {
        self.known - self.won
    }

    /// `words()`.
    #[must_use]
    pub fn words(&self) -> String {
        if self.known == 0 {
            return format!("{} games, results not recorded", self.games);
        }
        let without = if self.known < self.games {
            format!(" ({} without a recorded result)", self.games - self.known)
        } else {
            String::new()
        };
        format!("{} games: won {}, lost {}{without}", self.games, self.won, self.lost())
    }
}

/// `ReplayStats.Summary`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// The player counted.
    pub focus: Option<String>,
    /// The replays.
    pub replays: usize,
    /// Their games.
    pub games: usize,
    /// The focus's record.
    pub all: Record,
    /// Going first.
    pub first: Record,
    /// Going second.
    pub second: Record,
    /// Cards in the focus's first turn when it went first, by games.
    pub openers: Vec<(String, usize)>,
    /// Cards the focus used, by games.
    pub used: Vec<(String, usize)>,
    /// Cards their opponents used, by games.
    pub faced: Vec<(String, usize)>,
    /// Lines the focus said.
    pub talk: usize,
}

/// `ReplayStats.of(entries, who, top)`: counted for `who` when it plays in one of them, else for [`focus`].
#[must_use]
pub fn of(entries: &[Entry], who: Option<&str>, top: usize) -> Summary {
    let plays = |w: &&str| entries.iter().any(|e| e.replay.players.iter().any(|p| p == w));
    let focus = who.filter(plays).map(str::to_string).or_else(|| focus(entries));
    let name = focus.as_deref();
    let mine: Vec<&Game> = entries
        .iter()
        .filter(|e| name.is_some_and(|f| e.replay.players.iter().any(|p| p == f)))
        .flat_map(|e| &e.replay.games)
        .collect();
    let is_mine = |player: &str| Some(player) == name;
    let record = |games: &[&Game]| {
        let known: Vec<&Game> = games.iter().copied().filter(|g| g.loser.is_some()).collect();
        let won = known.iter().filter(|g| g.loser.as_deref() != name).count();
        Record { games: games.len(), known: known.len(), won }
    };
    let went_first: Vec<&Game> = mine.iter().copied().filter(|g| g.first.as_deref() == name).collect();
    let went_second: Vec<&Game> =
        mine.iter().copied().filter(|g| g.first.is_some() && g.first.as_deref() != name).collect();
    let count = |games: &[&Game], pick: &dyn Fn(&Game) -> Vec<String>| {
        let cards: Vec<Vec<String>> = games.iter().map(|g| pick(g)).collect();
        let mut out = ranked(tally(cards.iter().flat_map(|c| distinct(c.iter().map(String::as_str)))));
        out.truncate(top);
        out
    };
    let openers = count(&went_first, &|g| {
        g.turns
            .iter()
            .find(|t| t.n == 1 && is_mine(&t.player))
            .map(|t| t.actions.iter().filter(|a| !a.chat && is_mine(&a.player)).flat_map(|a| a.cards.clone()).collect())
            .unwrap_or_default()
    });
    let used =
        count(&mine, &|g| g.all().filter(|a| !a.chat && is_mine(&a.player)).flat_map(|a| a.cards.clone()).collect());
    let faced = count(&mine, &|g| {
        g.all()
            .filter(|a| !a.chat && !kotlin::is_blank(&a.player) && !is_mine(&a.player))
            .flat_map(|a| a.cards.clone())
            .collect()
    });
    Summary {
        replays: entries.len(),
        games: entries.iter().map(|e| e.replay.games.len()).sum(),
        all: record(&mine),
        first: record(&went_first),
        second: record(&went_second),
        openers,
        used,
        faced,
        talk: mine.iter().flat_map(|g| g.all()).filter(|a| a.chat && is_mine(&a.player)).count(),
        focus,
    }
}

/// `ReplayStats.words(s, entries)`: the summary in words, with the replays' index.
#[must_use]
pub fn words(s: &Summary, entries: &[Entry]) -> String {
    let mut out = vec![format!(
        "{} replays read, {} games (counted by the app from the replays' own records).",
        s.replays, s.games
    )];
    if let Some(focus) = &s.focus {
        out.push(format!("Counted for {focus}, the player in the most replays:"));
        out.push(format!("- All: {}.", s.all.words()));
        out.push(format!("- Going first: {}.", s.first.words()));
        out.push(format!("- Going second: {}.", s.second.words()));
        out.push(format!("- Lines said in chat: {}.", s.talk));
        for (title, of, among) in [
            (format!("Cards in {focus}'s first turn going first"), &s.openers, s.first.games),
            (format!("Cards {focus} used"), &s.used, s.all.games),
            ("Cards their opponents used".to_string(), &s.faced, s.all.games),
        ] {
            if of.is_empty() {
                continue;
            }
            out.push(String::new());
            out.push(format!("{title} (in how many of {among} games):"));
            out.extend(of.iter().map(|(card, n)| format!("- {card}: {n}")));
        }
    } else {
        out.push("No player could be named in them.".to_string());
    }
    out.push(String::new());
    out.push("The replays:".to_string());
    let mut listed: Vec<&Entry> = entries.iter().collect();
    listed.sort_by_key(|e| e.n);
    for e in listed {
        let r = &e.replay;
        let winners: Vec<&str> =
            r.games.iter().filter_map(|g| g.loser.as_deref().and_then(|l| r.opponent_of(l))).collect();
        let won = if winners.is_empty() { String::new() } else { format!(", won by {}", winners.join(", ")) };
        out.push(format!(
            "- Replay {} (ch. {}): {}, {} game{}{won}",
            e.n,
            e.chapter,
            or(&r.players.join(" vs "), "players unknown"),
            r.games.len(),
            plural(r.games.len())
        ));
    }
    kotlin::trim_end(&out.join("\n")).to_string()
}
