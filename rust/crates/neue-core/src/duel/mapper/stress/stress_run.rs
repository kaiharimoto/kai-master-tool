//! `core/duel/mapper/stress/StressRun.kt`: one set of the suite against a deck's library and its starters, in a fixed
//! order; and the run in words (`StressWords`), what the page writes beside a starter and what Ai is told.
//!
//! Kotlin keeps one search a deal in a `HashMap` only looked up, so boards from one hand share the tables their lines
//! pass through; here the searches are kept by deal in the order first met.
//!
//! Parity lane: `mapper-stress`.

use std::rc::Rc;

use crate::duel::effects::fx_engine::FxMove;
use crate::duel::effects::goldfish::deck::GoldfishDeck;
use crate::duel::effects::goldfish::goldfish_search::LineStep;
use crate::duel::effects::goldfish::kit::GoldfishKit;

use super::super::board_library::BoardLibrary;
use super::super::map_deal::MapDeal;
use super::super::map_line::MapStep;
use super::super::mapper_words;
use super::super::starter_table::Row;
use super::stress_deal::StressDeal;
use super::stress_search::{self, StressResult, StressSearch, THEM, YOU};
use super::stress_suite::StressSet;

/// `StressRun.BOARD_BUDGET`: engine moves for one board's lines or one starter's test.
pub const BOARD_BUDGET: i32 = 50_000;
/// `StressRun.MOST_BOARDS`: the boards a run tests by default.
pub const MOST_BOARDS: usize = 60;

/// `StressRun.Hand`: a starter's stress test.
#[derive(Debug, Clone)]
pub struct Hand {
    /// `starter`.
    pub starter: Vec<i32>,
    /// `fodder`.
    pub fodder: Vec<i32>,
    /// `result`.
    pub result: StressResult,
}

/// `StressRun.Report`: a run's report.
#[derive(Debug, Clone)]
pub struct Report {
    /// `set`.
    pub set: String,
    /// `hands`.
    pub hands: Vec<Hand>,
    /// `boards`.
    pub boards: usize,
    /// `tested`.
    pub tested: i32,
    /// `settled`.
    pub settled: i32,
    /// `moves`.
    pub moves: i64,
    /// `stopped`.
    pub stopped: bool,
    /// `missing`: the set's cards with no trusted script.
    pub missing: Vec<i32>,
}

/// `missing(set, kit)`: the set's cards the engine cannot play.
#[must_use]
pub fn missing(set: &StressSet, kit: &GoldfishKit) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for c in &set.cards {
        if !kit.book.has(*c) && !out.contains(c) {
            out.push(*c);
        }
    }
    out
}

/// `run(library, starters, deck, set, kit, boards, budget, seed, stop)`: the set against the boards named, in order,
/// and the starters.
///
/// # Panics
///
/// A line's deal the deck cannot make, where Kotlin's `check` throws.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn run(
    library: &BoardLibrary,
    starters: &[Row],
    deck: &GoldfishDeck,
    set: &StressSet,
    kit: &GoldfishKit,
    boards: &[String],
    budget: i32,
    seed: i64,
    stop: &Rc<dyn Fn() -> bool>,
) -> (BoardLibrary, Report) {
    run_telling(library, starters, deck, set, kit, boards, budget, seed, stop, &mut |_, _| {})
}

/// [`run`], told after each board and each starter: how many are done, of how many.
///
/// # Panics
///
/// As [`run`].
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
#[must_use]
pub fn run_telling(
    library: &BoardLibrary,
    starters: &[Row],
    deck: &GoldfishDeck,
    set: &StressSet,
    kit: &GoldfishKit,
    boards: &[String],
    budget: i32,
    seed: i64,
    stop: &Rc<dyn Fn() -> bool>,
    progress: &mut dyn FnMut(usize, usize),
) -> (BoardLibrary, Report) {
    let gone = missing(set, kit);
    if !gone.is_empty() {
        let report = Report {
            set: set.key(),
            hands: Vec::new(),
            boards: boards.len(),
            tested: 0,
            settled: 0,
            moves: 0,
            stopped: false,
            missing: gone,
        };
        return (library.clone(), report);
    }
    let total = boards.len() + starters.len();
    let mut done = 0;
    let mut lib = library.clone();
    let (mut tested, mut settled, mut moves, mut stopped) = (0, 0, 0_i64, false);
    let settings = || stress_search::Settings { budget, cancelled: stop.clone(), ..stress_search::Settings::default() };
    let mut searches: Vec<(MapDeal, StressSearch)> = Vec::new();
    for key in boards {
        if stop() {
            stopped = true;
            break;
        }
        done += 1;
        let Some(entry) = library.by_key(key).filter(|e| !e.stale && !e.lines.is_empty()) else {
            progress(done, total);
            continue;
        };
        let mut outcomes = Vec::new();
        for line in &entry.lines {
            let at = if let Some(i) = searches.iter().position(|(d, _)| *d == line.deal) {
                i
            } else {
                searches.push((line.deal.clone(), StressSearch::new(kit, settings())));
                searches.len() - 1
            };
            let search = &mut searches[at].1;
            let before = search.spent_moves();
            let t = StressDeal { deal: line.deal.clone(), against: set.cards.clone() }
                .table(&deck.main, &deck.extra, kit)
                .expect("a deal the deck makes");
            let fodder =
                line.deal.fodder_uids(&line.deal.table(&deck.main, &deck.extra, kit).expect("a deal the deck makes"));
            let o = search.through(&t, line, &fodder);
            moves += i64::from(search.spent_moves() - before);
            outcomes.push(o);
        }
        let outcomes: Vec<_> = outcomes.into_iter().filter(|o| o.replayed).collect();
        if !outcomes.is_empty() {
            tested += 1;
            if outcomes.iter().all(|o| o.complete) {
                settled += 1;
                let best = outcomes.iter().map(|o| o.keeps).max().expect("an outcome");
                lib = lib.through(key, &set.key(), best);
            }
        }
        progress(done, total);
    }
    let mut hands: Vec<Hand> = Vec::new();
    for row in starters {
        if stopped || stop() {
            stopped = true;
            break;
        }
        let deal = MapDeal::new(row.cards.clone(), library.first, seed, row.fodder.clone());
        let ceiling = row.ends.iter().filter_map(|k| library.by_key(k).map(|e| e.traits.interruptions)).max();
        let mut search = StressSearch::new(kit, settings());
        let t = StressDeal { deal: deal.clone(), against: set.cards.clone() }
            .table(&deck.main, &deck.extra, kit)
            .expect("a deal the deck makes");
        let fodder = deal.fodder_uids(&deal.table(&deck.main, &deck.extra, kit).expect("a deal the deck makes"));
        let r = search.test(&t, &fodder, ceiling);
        moves += i64::from(r.moves);
        hands.push(Hand { starter: row.cards.clone(), fodder: row.fodder.clone(), result: r });
        done += 1;
        progress(done, total);
    }
    let report =
        Report { set: set.key(), hands, boards: boards.len(), tested, settled, moves, stopped, missing: Vec::new() };
    (lib, report)
}

/// `StressWords.guarantee(r, set)`: "Through Ward: 2 of 2 interruptions guaranteed".
#[must_use]
pub fn guarantee(r: &StressResult, set: &str) -> String {
    let head = kotlin_lower(&mapper_words::head(&r.trait_, None));
    let what = if r.guarantee == 1 { head.strip_suffix('s').unwrap_or(&head).to_string() } else { head.clone() };
    format!(
        "Through {set}: {}{}{} {what} guaranteed",
        if r.complete { "" } else { "at least " },
        r.guarantee,
        r.unopposed.map_or(String::new(), |u| format!(" of {u}")),
    )
}

fn kotlin_lower(s: &str) -> String {
    crate::kotlin::lowercase(s)
}

/// `StressWords.line(r, name)`: the line, its moves in order.
#[must_use]
pub fn line(r: &StressResult, name: &dyn Fn(i32) -> String) -> Vec<String> {
    r.line
        .iter()
        .filter_map(|s| {
            let card = s.card.map_or_else(|| "a card".to_string(), name);
            if s.choke() {
                Some(format!("They answer with {card}"))
            } else if s.seat == THEM || s.mv == FxMove::Pass || s.mv == FxMove::Resolve {
                None
            } else {
                let step = LineStep {
                    seat: s.seat,
                    mv: s.mv.clone(),
                    answers: s.answers.clone(),
                    card: s.card,
                    touched: Vec::new(),
                    effects: Vec::new(),
                };
                Some(mapper_words::step(&MapStep::of(&step), name))
            }
        })
        .collect()
}

/// `StressWords.chokes(r, name)`: where they answer, "Ward on Activate Pond Net".
#[must_use]
pub fn chokes(r: &StressResult, name: &dyn Fn(i32) -> String) -> Vec<String> {
    r.chokes()
        .into_iter()
        .map(|i| {
            let before =
                r.line[..i].iter().rev().find(|s| s.seat == YOU && s.mv != FxMove::Pass && s.mv != FxMove::Resolve);
            let what = r.line[i].card.map_or_else(|| "an answer".to_string(), name);
            match before {
                None => what,
                Some(b) => format!("{what} on {}", b.card.map_or_else(|| "your move".to_string(), name)),
            }
        })
        .collect()
}

/// `StressWords.report(r, library, setName, name, only)`: a run in words, as Ai is told it.
#[must_use]
pub fn report(
    r: &Report,
    library: &BoardLibrary,
    set_name: &str,
    name: &dyn Fn(i32) -> String,
    only: Option<i32>,
) -> String {
    let mut out = format!(
        "Through {set_name} (the other seat holds it in hand and answers at the worst moment, knowing your hand):"
    );
    if !r.missing.is_empty() {
        out.push_str(&format!(
            "\nNot written yet: {}. Nothing was tested.",
            r.missing.iter().map(|c| name(*c)).collect::<Vec<_>>().join(", ")
        ));
        return out;
    }
    out.push('\n');
    out.push_str(&kept(library, &r.set));
    if r.tested > r.settled {
        out.push_str(&format!(" {} boards were cut short and are not counted.", r.tested - r.settled));
    }
    let hands: Vec<&Hand> = r.hands.iter().filter(|h| only.is_none_or(|o| h.starter.contains(&o))).collect();
    if !hands.is_empty() {
        out.push_str("\nStarters:");
    }
    for (i, hand) in hands.iter().enumerate() {
        let res = &hand.result;
        out.push_str(&format!(
            "\n{}. {}: ",
            i + 1,
            hand.starter.iter().map(|c| name(*c)).collect::<Vec<_>>().join(" + ")
        ));
        out.push_str(if res.complete { "" } else { "at least " });
        out.push_str(&res.guarantee.to_string());
        if let Some(u) = res.unopposed {
            out.push_str(&format!(" of {u}"));
        }
        out.push_str(" guaranteed");
        let ch = chokes(res, name);
        if ch.is_empty() {
            out.push_str("; they never need to answer");
        } else {
            out.push_str(&format!("; they answer: {}", ch.join("; ")));
        }
        if let Some(c) = cost(res) {
            out.push_str(". ");
            out.push_str(&c);
        }
        if only.is_some() {
            out.push_str(&format!("\n   Line: {}", line(res, name).join(" \u{b7} ")));
        }
    }
    if r.stopped {
        out.push_str("\nStopped before the end: what was tested is kept.");
    }
    out.push_str(&format!("\n{} engine moves.", r.moves));
    out
}

/// `StressWords.kept(library, key)`: what the library's live boards keep through `key`.
#[must_use]
pub fn kept(library: &BoardLibrary, key: &str) -> String {
    let tested: Vec<_> = library.live().into_iter().filter(|b| b.traits.through.contains_key(key)).collect();
    if tested.is_empty() {
        return "No board of the library is tested through it yet.".to_string();
    }
    let mut by: Vec<(i32, i32)> = Vec::new();
    for b in &tested {
        let k = b.traits.through[key];
        match by.iter_mut().find(|(x, _)| *x == k) {
            Some(e) => e.1 += 1,
            None => by.push((k, 1)),
        }
    }
    by.sort_by_key(|e| std::cmp::Reverse(e.0));
    let lose = tested.iter().filter(|b| b.traits.through[key] < b.traits.interruptions).count();
    let parts: Vec<String> =
        by.iter().map(|(k, n)| format!("keep {k} \u{b7} {n} board{}", if *n == 1 { "" } else { "s" })).collect();
    format!(
        "{} boards tested: {}; {lose} lose interruptions to it when their line is answered at its worst point.",
        tested.len(),
        parts.join(", ")
    )
}

/// `StressWords.cost(r)`: what playing around costs, in a sentence; none when it is not known.
#[must_use]
pub fn cost(r: &StressResult) -> Option<String> {
    r.cost().map(|c| {
        if c == 0 {
            "Playing around it costs nothing when they do not have it.".to_string()
        } else {
            format!(
                "Playing around it costs {c} when they do not have it ({} against {}).",
                r.if_they_pass.map_or("null".to_string(), |x| x.to_string()),
                r.unopposed.map_or("null".to_string(), |x| x.to_string())
            )
        }
    })
}
