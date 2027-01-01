//! `core/duel/search/ladder/LadderRatings.kt`, `LadderWords` and `LadderJudge`: the ladder in words, for Ai
//! (`duel_ladder`), and the gate applied to the search's candidates, each judged once every deal of its pair is played.
//!
//! Parity lane: `ladder-book`.

use std::fmt::Write as _;

use super::super::super::matches::match_table;
use super::super::search_version::{self, GateRecord, SearchVersion, round_to_int};
use super::ladder::{self, COUNT, GREEDY, LadderBook, LadderRoster, fast};
use super::ladder_ratings::{self, LadderReading};

/// Said of a version that passed its gate by games played before the referee and the players were mended.
pub const EARLIER_RULES: &str = " It won under earlier rules, and is asked again when the ladder is next played.";

/// Said of a version that passed against one which has lost its own place since.
pub const WHAT_IT_BEAT_FELL: &str =
    " What it beat has lost its place since, so it is asked anew against the search in use.";

/// `LadderWords.of(r, puzzles, puzzleCount)`, `r` read for `roster`; `puzzles` is what Greedy and the search solve of
/// `count`.
#[must_use]
pub fn of(r: &LadderReading, roster: &LadderRoster, puzzles: Option<(i32, i32)>, count: i32) -> String {
    let mut out = format!(
        "The ladder: the app's own players on the bench (no connection, nothing spent), each of {COUNT} deals played \
         from both seats. {} games on this bench, {} still owed; {} % of the bench's cards are written.",
        r.games,
        r.owed,
        crate::ai::double_to_int(r.coverage * 100.0)
    );
    if r.older > 0 {
        let _ = write!(
            out,
            " {} more games are kept and not counted (earlier rules, an older bench, or past the \
             deals).",
            r.older
        );
    }
    out.push('\n');
    if r.ratings.is_empty() && r.older > 0 {
        out.push_str(
            "Nothing has been played yet by the rules and on the bench as they are now: the person plays the ladder again from \
             Test scores.\n",
        );
    } else if r.ratings.is_empty() {
        out.push_str("Nothing has been played yet: the person plays the ladder from Test scores.\n");
    } else {
        ratings(&mut out, r, roster);
    }
    if let Some((greedy, search)) = puzzles {
        let _ = write!(
            out,
            "A second number, never in the Elo: of {count} puzzles Greedy solves {greedy}, the search {search}."
        );
    }
    crate::kotlin::trim_end(&out).to_string()
}

fn ratings(out: &mut String, r: &LadderReading, roster: &LadderRoster) {
    out.push_str("Ratings (Elo, Bradley–Terry, Greedy anchored at 1000, 95 % ranges):\n");
    for x in &r.ratings {
        let name = roster.of(&x.player).map_or_else(|| x.player.clone(), |p| p.name);
        let _ = if x.player == GREEDY {
            writeln!(out, "- {name}: 1000, the anchor; {} games", x.games)
        } else {
            let [elo, low, high] = [x.elo, x.low, x.high].map(round_to_int);
            let share = round_to_int(x.score * 100.0);
            writeln!(out, "- {name}: {elo} ({low}–{high}), {} games, {share} % of the points", x.games)
        };
    }
    out.push_str("By the sign test on paired deals:\n");
    for (q, v) in &r.verdicts {
        let after = match (q.gate, v.pass) {
            (true, false) if roster.won_under_earlier_rules(&q.candidate) => EARLIER_RULES,
            (false, _) => "",
            (true, true) if roster.beat_one_that_fell(&q.candidate) => WHAT_IT_BEAT_FELL,
            (true, true) => " It replaces the version in use.",
            (true, false) => " The version in use stays.",
        };
        let _ = writeln!(out, "- {}: {} — {}.{after}", q.label, v.words(), v.why);
    }
    let used = roster.of(&roster.in_use()).map_or_else(|| "null".to_string(), |p| p.name);
    let _ = writeln!(out, "The search in use: {used}.");
    out.push_str("Two ratings whose ranges overlap cannot yet be told apart.\n");
}

/// `LadderJudge.judge(book, versions, at)`, on `bench`: the candidates kept in files whose gate deals are all played and
/// that have no verdict yet, each with its verdict.
#[must_use]
pub fn judge(book: &LadderBook, versions: &[SearchVersion], bench: &str, at: i64) -> Vec<SearchVersion> {
    let roster = LadderRoster::new(versions.to_vec());
    let pairs = roster.pairs();
    let judged = |v: SearchVersion| {
        // One judged by games of earlier rules is asked again.
        if v.source == search_version::BUILT_IN || v.verdict.as_ref().is_some_and(GateRecord::current) {
            return None;
        }
        let (own, parent) = (fast(v.n), fast(v.parent?));
        let pair = pairs.iter().find(|p| p.a == own && p.b == parent)?;
        if !ladder::owed_of(book, pair, &roster, bench).is_empty() {
            return None;
        }
        let attempts = search_version::attempts(&v, versions);
        let g = ladder_ratings::judge(&book.on(bench), &own, &parent, attempts);
        let verdict = GateRecord {
            wins: g.wins,
            losses: g.losses,
            ties: g.ties,
            p: g.p,
            bar: g.bar,
            pass: g.pass,
            bench: bench.to_string(),
            at,
            pairing: match_table::PAIRING,
        };
        Some(SearchVersion { verdict: Some(verdict), ..v })
    };
    roster.candidates().into_iter().filter_map(judged).collect()
}
