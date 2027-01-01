//! `core/duel/match/series/SeriesCompare.kt`: two versions of a deck against the field, in simulated best of threes on the
//! same seeds. The run as it is kept ([`SeriesRun`]), its reading in pairs ([`SeriesReading`]), what plays what is still
//! owed ([`run`]), its words ([`words`]) and what it lets a proposal expect ([`expect`]).
//!
//! Parity lane: `match-series`.

use crate::ai;
use crate::ai::proposals::proposals::{self, Expect};
use crate::duel::Thrown;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::mapper::compare::paired::Paired;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::model::deck::Deck;
use crate::siding::deck_siding::SidePlan;

use super::super::match_table::PAIRING;
use super::match_series::{self, Players, Rig, SEED, SeriesDeck, SeriesMatch};

/// `SeriesOpponent`: a deck of the field, its share, and how each version sides against it.
#[derive(Debug, Clone, Default)]
pub struct SeriesOpponent {
    /// `deck`.
    pub deck: SeriesDeck,
    /// `share`.
    pub share: f64,
    /// `plans`: each version's, going first and second.
    pub plans: Vec<(SidePlan, SidePlan)>,
}

impl SeriesOpponent {
    /// `versus(v, version)`: the version as it sides against this deck.
    #[must_use]
    pub fn versus(&self, v: usize, version: &SeriesDeck) -> SeriesDeck {
        let mut out = version.clone();
        if let Some((first, second)) = self.plans.get(v) {
            out.first.clone_from(first);
            out.second.clone_from(second);
        }
        out
    }
}

kotlinx_class! {
    /// `SeriesCoverage`: how much of a deck the engine plays.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SeriesCoverage {
        /// `deck`.
        "deck" => pub deck: String,
        /// `name`.
        "name" => pub name: String,
        /// `written`: copies whose card is written.
        "written" => pub written: i32,
        /// `copies`.
        "copies" => pub copies: i32,
    }
}

/// `SeriesCoverage.FLOOR`: a deck under it is mostly blanks.
pub const FLOOR: f64 = 0.5;

impl SeriesCoverage {
    /// `of(id, name, deck, kit)`.
    #[must_use]
    pub fn of(id: &str, name: &str, deck: &Deck, kit: &GoldfishKit) -> Self {
        let written = deck.main.iter().filter(|c| kit.known(kit.canonical(c.0))).count();
        let count = |n: usize| i32::try_from(n).expect("a deck");
        Self { deck: id.to_string(), name: name.to_string(), written: count(written), copies: count(deck.main.len()) }
    }

    /// `share`.
    #[must_use]
    pub fn share(&self) -> f64 {
        if self.copies == 0 { 0.0 } else { f64::from(self.written) / f64::from(self.copies) }
    }
}

/// The decks of a field that are a name without cards, by their `names`, and that they are left out: "is not played" before a run,
/// "was not played" after one. Such a deck loses every game to either version, and the more of them, the less a difference shows.
#[must_use]
pub fn left_out(names: &[&str], played: bool) -> Option<String> {
    let (last, others) = names.split_last()?;
    Some(match (others, played) {
        ([], false) => format!("{last} is a name without cards, so it is not played."),
        ([], true) => format!("{last} is a name without cards, so it was not played."),
        (_, false) => format!("{} and {last} are names without cards, so they are not played.", others.join(", ")),
        (_, true) => format!("{} and {last} are names without cards, so they were not played.", others.join(", ")),
    })
}

kotlinx_class! {
    /// `OpponentRun`: each version's matches against one deck.
    #[derive(Debug, Clone, PartialEq)]
    pub struct OpponentRun {
        /// `id`.
        "id" => pub id: String,
        /// `name`.
        "name" => pub name: String,
        /// `share`.
        "share" => pub share: f64,
        /// `a`.
        "a" => pub a: Vec<SeriesMatch> = Vec::new(),
        /// `b`.
        "b" => pub b: Vec<SeriesMatch> = Vec::new(),
    }
}

kotlinx_class! {
    /// `SeriesRun`: a comparison as it is kept.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SeriesRun {
        /// `id`.
        "id" => pub id: String,
        /// `deck`.
        "deck" => pub deck: String = String::new(),
        /// `label`.
        "label" => pub label: String = String::new(),
        /// `nameA`.
        "nameA" => pub name_a: String = String::new(),
        /// `nameB`.
        "nameB" => pub name_b: String = String::new(),
        /// `printA`.
        "printA" => pub print_a: String = String::new(),
        /// `printB`.
        "printB" => pub print_b: String = String::new(),
        /// `pairs`: seeds an opponent.
        "pairs" => pub pairs: i32 = 0,
        /// `version`: the search that played it.
        "version" => pub version: String = String::new(),
        /// `strength`.
        "strength" => pub strength: String = String::new(),
        /// `opponents`.
        "opponents" => pub opponents: Vec<OpponentRun> = Vec::new(),
        /// `coverage`.
        "coverage" => pub coverage: Vec<SeriesCoverage> = Vec::new(),
        /// `at`.
        "at" => pub at: i64 = 0,
        /// `complete`.
        "complete" => pub complete: bool = false,
        /// `pairing`: how its seats were named; under 2, its versions were not dealt quite the same games.
        "pairing" => pub pairing: i32 = 1,
    }
}

impl SeriesRun {
    /// `played`: matches.
    #[must_use]
    pub fn played(&self) -> i32 {
        let of = |o: &OpponentRun| o.a.len() + o.b.len();
        i32::try_from(self.opponents.iter().map(of).sum::<usize>()).expect("as many matches as a run plays")
    }

    /// `total`.
    #[must_use]
    pub fn total(&self) -> i32 {
        let decks = i32::try_from(self.opponents.len()).expect("a field");
        decks.wrapping_mul(self.pairs).wrapping_mul(2).wrapping_mul(2)
    }

    /// The decks of its field that were a name without cards, which it did not play.
    fn names_alone(&self) -> impl Iterator<Item = &SeriesCoverage> {
        let played = |c: &SeriesCoverage| self.opponents.iter().any(|o| o.id == c.deck);
        self.coverage.iter().skip(2).filter(move |c| c.copies == 0 && !played(c))
    }

    /// What the engine plays of each deck it did play.
    pub fn covered(&self) -> impl Iterator<Item = &SeriesCoverage> {
        self.coverage.iter().filter(|c| !self.names_alone().any(|alone| alone.deck == c.deck))
    }

    /// What it says of them.
    #[must_use]
    pub fn left_out(&self) -> Option<String> {
        left_out(&self.names_alone().map(|c| c.name.as_str()).collect::<Vec<_>>(), true)
    }
}

/// `SeriesReading.Row`: one opponent's pairs.
#[derive(Debug, Clone)]
pub struct Row {
    /// `id`.
    pub id: String,
    /// `name`.
    pub name: String,
    /// `weight`.
    pub weight: f64,
    /// `paired`.
    pub paired: Paired,
}

/// `SeriesReading`: B's match win less A's over the field, with its range.
#[derive(Debug, Clone)]
pub struct SeriesReading {
    /// `opponents`.
    pub opponents: Vec<Row>,
    /// `difference`.
    pub difference: f64,
    /// `interval`.
    pub interval: (f64, f64),
    /// `pairs`.
    pub pairs: i32,
    /// `a`.
    pub a: f64,
    /// `b`.
    pub b: f64,
    /// `complete`.
    pub complete: bool,
}

/// `SeriesReading.of(run)`: every match of A's beside B's on the same seed and opener.
#[must_use]
pub fn read(run: &SeriesRun) -> SeriesReading {
    let row = |o: &OpponentRun| {
        let mut paired = Paired::default();
        for a in &o.a {
            // The last of B's on a seed stands, as in a map.
            let Some(b) = o.b.iter().rev().find(|b| b.seed == a.seed && b.opener == a.opener) else { continue };
            *match (a.winner == Some(0), b.winner == Some(0)) {
                (true, true) => &mut paired.both,
                (true, false) => &mut paired.only_a,
                (false, true) => &mut paired.only_b,
                (false, false) => &mut paired.neither,
            } += 1;
        }
        Row { id: o.id.clone(), name: o.name.clone(), weight: o.share, paired }
    };
    let rows: Vec<Row> = run.opponents.iter().map(row).collect();
    let counted: Vec<Row> = rows.iter().filter(|r| r.paired.hands() > 0 && r.weight > 0.0).cloned().collect();
    let total: f64 = counted.iter().map(|r| r.weight).sum();
    let mut out = SeriesReading {
        opponents: rows,
        difference: 0.0,
        interval: (0.0, 0.0),
        pairs: 0,
        a: 0.0,
        b: 0.0,
        complete: run.complete,
    };
    if counted.is_empty() || total <= 0.0 {
        return out;
    }
    out.pairs = counted.iter().map(|r| r.paired.hands()).sum();
    out.a = counted.iter().map(|r| r.weight / total * r.paired.a()).sum();
    out.b = counted.iter().map(|r| r.weight / total * r.paired.b()).sum();
    if let [only] = counted.as_slice() {
        out.difference = only.paired.difference();
        out.interval = only.paired.interval();
        return out;
    }
    let (mut difference, mut variance) = (0.0, 0.0);
    for r in &counted {
        let w = r.weight / total;
        let n = f64::from(r.paired.hands());
        let (b, c) = (f64::from(r.paired.only_a), f64::from(r.paired.only_b));
        difference += w * r.paired.difference();
        variance += w * w * ((b + c) / (n * n) - (c - b) * (c - b) / (n * n * n)).max(0.0);
    }
    let half = 1.96 * variance.sqrt();
    out.difference = difference;
    out.interval = ((difference - half).max(-1.0), (difference + half).min(1.0));
    out
}

impl SeriesReading {
    /// `verdict`: 1 where B is better, -1 where worse, 0 while neither is told; only a run played whole is called.
    #[must_use]
    pub fn verdict(&self) -> i32 {
        if self.pairs == 0 || !self.complete {
            0
        } else if self.interval.0 > 0.0 {
            1
        } else if self.interval.1 < 0.0 {
            -1
        } else {
            0
        }
    }
}

/// A match still to be played: which version, against which deck, on which deal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Job {
    /// The version: 0 is A.
    pub version: usize,
    /// The opponent's place in the field.
    pub opponent: usize,
    /// The seed.
    pub seed: i64,
    /// Who goes first in game one.
    pub opener: i32,
}

/// What a run still owes, seed by seed, so a run stopped anywhere is paired as far as it went.
#[must_use]
pub fn owed(run: &SeriesRun) -> Vec<Job> {
    let mut out = Vec::new();
    for (seed, opener) in match_series::seeds(run.pairs, SEED) {
        for (opponent, o) in run.opponents.iter().enumerate() {
            for (version, played) in [&o.a, &o.b].into_iter().enumerate() {
                if !played.iter().any(|m| m.seed == seed && m.opener == opener) {
                    out.push(Job { version, opponent, seed, opener });
                }
            }
        }
    }
    out
}

/// The run with a match of `job` added.
#[must_use]
pub fn with(run: &SeriesRun, job: &Job, m: SeriesMatch) -> SeriesRun {
    let mut out = run.clone();
    let o = &mut out.opponents[job.opponent];
    if job.version == 0 { &mut o.a } else { &mut o.b }.push(m);
    out.complete = out.played() >= out.total();
    out
}

/// `SeriesRunner.run(…)`: what a run still owes, played one match after another, each kept as it ends. Kotlin shares
/// [`owed`] between workers; here a caller with threads does, each with a kit of its own.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn run(
    run: &SeriesRun,
    versions: [&SeriesDeck; 2],
    opponents: &[SeriesOpponent],
    rig: &Rig<'_>,
    players: &mut Players<'_>,
    stop: &dyn Fn() -> bool,
    kept: &mut dyn FnMut(&SeriesRun),
) -> Result<SeriesRun, Thrown> {
    let mut current = run.clone();
    for job in owed(run) {
        if stop() {
            break;
        }
        let o = &opponents[job.opponent];
        let mine = o.versus(job.version, versions[job.version]);
        let m = match_series::play([&mine, &o.deck], (job.seed, job.opener), rig, players, None)?;
        if stop() {
            break;
        }
        current = with(&current, &job, m);
        kept(&current);
    }
    Ok(current)
}

/// `SeriesWords.pct(x)`.
#[must_use]
pub fn pct(x: f64) -> String {
    format!("{}%", ai::round_to_int(x * 100.0))
}

/// `SeriesWords.points(x)`: a difference in points, its sign said.
#[must_use]
pub fn points(x: f64) -> String {
    match ai::round_to_int(x * 100.0) {
        n if n > 0 => format!("+{n}"),
        n if n < 0 => format!("\u{2212}{}", n.wrapping_neg()),
        _ => "0".to_string(),
    }
}

/// `SeriesWords.headline(r, playing)`.
#[must_use]
pub fn headline(r: &SeriesReading, playing: bool) -> String {
    if r.pairs == 0 {
        return "No pair of matches played yet.".to_string();
    }
    let call = if !r.complete && playing {
        "still playing \u{2014} called once every match is played."
    } else if !r.complete {
        "stopped part way, so not called: only a run played whole is called."
    } else {
        match r.verdict() {
            1 => "the change is better.",
            -1 => "the change is worse.",
            _ => "not told apart yet.",
        }
    };
    format!(
        "{} points of match win ({} to {}), over {} {} of matches: {call}",
        points(r.difference),
        points(r.interval.0),
        points(r.interval.1),
        r.pairs,
        if r.pairs == 1 { "pair" } else { "pairs" }
    )
}

/// `SeriesWords.of(run, r, playing)`.
#[must_use]
pub fn words(run: &SeriesRun, r: &SeriesReading, playing: bool) -> String {
    let (a, b) = (&run.name_a, &run.name_b);
    let label = if kotlin::is_blank(&run.label) { format!("{a} against {b}") } else { run.label.clone() };
    let mut out = vec![
        format!("{label}: {a} (A) against {b} (B), best of three, each against the same opponents on the same seeds."),
        headline(r, playing),
    ];
    if run.pairing == 2 {
        out.push(
            "Begun before the referee and the app's own players were mended: read it apart from a run begun since."
                .to_string(),
        );
    } else if run.pairing < PAIRING {
        out.push("Played before seats were named by place: its two versions were not dealt quite the same games, so read it as unpaired.".to_string());
    }
    let many = r.opponents.len() > 1;
    if many && r.pairs > 0 {
        out.push("Weighted by the field's shares (a normal approximation over the opponents).".to_string());
    }
    let weights = r.opponents.iter().map(|o| o.weight).sum::<f64>().max(1e-9);
    for o in &r.opponents {
        let share = if many { format!(" ({} of the field)", pct(o.weight / weights)) } else { String::new() };
        let p = &o.paired;
        let said = if p.hands() == 0 {
            ": nothing paired yet".to_string()
        } else {
            let (low, high) = p.interval();
            format!(
                ": A wins {}, B {} of {} matches each; {} ({} to {})",
                pct(p.a()),
                pct(p.b()),
                p.hands(),
                points(p.difference()),
                points(low),
                points(high)
            )
        };
        out.push(format!("- {}{share}{said}", o.name));
    }
    let left = if run.complete { "" } else { ", not finished" };
    out.push(format!(
        "Played: {} of {} matches, search {} at {}{left}.",
        run.played(),
        run.total(),
        run.version,
        run.strength
    ));
    out.extend(run.left_out());
    let covered = |c: &SeriesCoverage| {
        format!("{} {}{}", c.name, pct(c.share()), if c.share() < FLOOR { " (mostly blanks)" } else { "" })
    };
    out.push(format!(
        "What the engine plays of each deck: {}. Unwritten cards are blanks, battle effects inert: the app's measurement under those limits, never a promise.",
        run.covered().map(covered).collect::<Vec<_>>().join("; ")
    ));
    out.join("\n")
}

/// `SeriesCodec.FOLDER`.
pub const FOLDER: &str = "series";

const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// `SeriesCodec.encode(r)`: nothing where a share is no number JSON can write.
///
/// # Errors
///
/// It holds a number that no document can hold.
pub fn encode(r: &SeriesRun) -> Result<String, Failure> {
    kotlinx::encode(r, &JSON)
}

/// `SeriesCodec.decode(text)`.
#[must_use]
pub fn decode(text: &str) -> Option<SeriesRun> {
    kotlinx::decode(text, &JSON).ok()
}

/// `SeriesCodec.safeId(id)`: whether an id read from a file may be put in a path.
#[must_use]
pub fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 120 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

/// `SeriesExpect.of(run, r)`: what a run played whole measured, as a proposal keeps it.
#[must_use]
pub fn expect(run: &SeriesRun) -> Option<Expect> {
    let r = read(run);
    let round = |x: f64| Some((x * 100.0 * 10.0).round_ties_even() / 10.0);
    run.complete.then(|| Expect {
        metric: "Match win against the field".to_string(),
        before: round(r.a),
        after: round(r.b),
        low: round(r.a + r.interval.0),
        high: round(r.a + r.interval.1),
        unit: "%".to_string(),
        kind: Some(proposals::SERIES.to_string()),
        run: Some(run.id.clone()),
        n: Some(r.pairs),
    })
}

/// `SeriesExpect.refusal(run, beforePrint, afterPrint)`: why a run does not measure a change of this deck.
#[must_use]
pub fn refusal(run: &SeriesRun, before_print: &str, after_print: &str) -> Option<String> {
    let id = &run.id;
    if !run.complete {
        Some(format!(
            "comparison {id} stopped part way ({} of {} matches), and only a comparison played whole measures a change",
            run.played(),
            run.total()
        ))
    } else if read(run).pairs == 0 {
        Some(format!("comparison {id} has no pair of matches to read"))
    } else if run.print_a != before_print {
        Some(format!("comparison {id} was played from another version of the deck than the one it is now"))
    } else if run.print_b != after_print {
        Some(format!("comparison {id} measured another change than this proposal's ops"))
    } else {
        None
    }
}

/// `SeriesExpect.forProposal(run, beforePrint, afterPrint)`.
#[must_use]
pub fn for_proposal(run: &SeriesRun, before_print: &str, after_print: &str) -> Option<Expect> {
    if refusal(run, before_print, after_print).is_some() { None } else { expect(run) }
}

#[cfg(test)]
mod tests {
    use super::{OpponentRun, SeriesCoverage, decode, left_out, read, words};

    /// A deck without cards is in no match and no share, and the run says so where it says what it played (B1773).
    #[test]
    fn a_run_says_which_decks_were_a_name_alone() {
        let covered =
            |deck: &str, copies| SeriesCoverage { deck: deck.into(), name: deck.into(), written: copies, copies };
        let fought = OpponentRun { id: "moths".into(), name: "moths".into(), share: 1.0, a: Vec::new(), b: Vec::new() };
        let mut run = decode(r#"{"id":"r"}"#).expect("a run");
        run.opponents = vec![fought];
        run.coverage = ["a", "b", "moths"].map(|deck| covered(deck, 40)).to_vec();
        assert_eq!(run.left_out(), None);
        run.coverage.extend([covered("herons", 0), covered("larks", 0)]);
        let said = words(&run, &read(&run), false);
        assert!(said.contains("\nherons and larks are names without cards, so they were not played.\n"), "{said}");
        assert!(said.contains("a 100%; b 100%; moths 100%.") && !said.contains("herons 0%"), "{said}");
        let three = left_out(&["a", "b", "c"], false);
        assert_eq!(three.as_deref(), Some("a, b and c are names without cards, so they are not played."));
    }
}
