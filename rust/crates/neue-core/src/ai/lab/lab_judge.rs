//! `core/ai/lab/LabJudge.kt`: the outside readers of a trial: a blind judge on another connection, Claude at the desk, and
//! kai. The judge reads both books alike: what the app draws from the deck is named, never drawn.
//!
//! Parity lanes: `harness-lab`, `lab-book`.

use super::guide_measures::Deck;
use super::joined;
use super::lab_reading::ByPair;
use crate::ai::double_to_long;
use crate::ai::report::book::guide_book::{Block, BoardSide, Chart, Frame, GuideBook};
use crate::ai::report::reader_guide::{Line, RoleCard};
use crate::kotlin::{self, random::Random, regex::Regex};
use crate::kotlinx_class;

/// `LabJudge.WHY_MAX`: the longest reason a verdict keeps.
pub const WHY_MAX: usize = 600;

/// `LabJudge.INSTRUCTIONS`.
pub const INSTRUCTIONS: &str = r#"You judge two guides to the same Yu-Gi-Oh! deck, written for a player who wants to master it. You are shown the deck and the two guides, called First and Second. You do not know who or what wrote them, and the order means nothing.

Answer two questions apart.
1. Which teaches better: which would make a reader play the deck better?
- Correct: lines that are legal step by step and that this deck can make; card names as printed; rulings that hold; numbers that follow from the deck.
- Useful: why the deck is good and where it is weak, the theory of its card choices, the choices that decide games, how to play through interruption, the matchups and siding.
- Clear: easy to follow and to find your way in. Length is not a merit on its own.
2. Which reads better: whose prose is clearer, livelier and less monotonous to read, whatever it teaches?

Answer with one line of JSON and nothing else: {"teaches": "first" | "second" | "tie", "reads": "first" | "second" | "tie", "why": "one or two sentences"}"#;

/// `LabJudge.verdict(answer, key)`: "first", "second" or "tie"; none when it said none of them. "better", an older
/// answer's key, reads as "teaches".
#[must_use]
pub fn verdict(answer: &str, key: &str) -> Option<String> {
    let keys = if key == "teaches" { "teaches|better" } else { key };
    let said = Regex::new(&format!(r#""(?:{keys})"\s*:\s*"(first|second|tie)""#), true);
    said.find(answer).map(|m| kotlin::lowercase(m.group(1)))
}

/// `LabJudge.winner(verdict, first, second)`: the verdict as the arm that won, or "tie".
#[must_use]
pub fn winner(verdict: Option<&str>, first: &str, second: &str) -> Option<String> {
    match verdict? {
        "first" => Some(first.to_string()),
        "second" => Some(second.to_string()),
        "tie" => Some("tie".to_string()),
        _ => None,
    }
}

fn coin(seed: i64, step: i64, pair: i32) -> bool {
    Random::new(seed.wrapping_add(step.wrapping_mul(i64::from(pair)))).next_boolean()
}

/// `LabJudge.firstOf(seed, k, arms)`: which arm is shown first in pair `k`'s first reading, and Left to kai.
///
/// # Panics
///
/// With fewer than two arms, as Kotlin throws.
#[must_use]
pub fn first_of(seed: i64, k: i32, arms: &[String]) -> &str {
    if coin(seed, 7919, k) { &arms[0] } else { &arms[1] }
}

kotlinx_class! {
    /// `LabJudge.Pick`: kai's choice on a pair, kept in `picks.json`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Pick {
        /// The pair.
        "pair" => pub pair: i32,
        /// The run on the left.
        "left" => pub left: String,
        /// The run on the right.
        "right" => pub right: String,
        /// The run whose book teaches better; none for not now.
        "chosen" => pub chosen: Option<String> = None,
        /// A word why.
        "why" => pub why: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
        /// The run whose book reads better.
        "reads" => pub reads: Option<String> = None,
    }
}

kotlinx_class! {
    /// `LabJudge.Judged`: a judge's two readings of a pair, kept in `judge.json`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Judged {
        /// The pair.
        "pair" => pub pair: i32,
        /// The first order's winning arm.
        "first" => pub first: String,
        /// The second's.
        "second" => pub second: String,
        /// The first order's reason.
        "whyFirst" => pub why_first: String = String::new(),
        /// The second's.
        "whySecond" => pub why_second: String = String::new(),
        /// The judge's model.
        "model" => pub model: String = String::new(),
        /// Which reads better, the first order.
        "readsFirst" => pub reads_first: String = String::new(),
        /// The second.
        "readsSecond" => pub reads_second: String = String::new(),
        /// Who judged.
        "judge" => pub judge: String = API.to_string(),
        /// It is the writer's own connection.
        "weak" => pub weak: bool = false,
    }
}

/// `LabJudge.API`.
pub const API: &str = "api";
/// `LabJudge.OPERATOR`: Claude at the desk.
pub const OPERATOR: &str = "operator";

kotlinx_class! {
    /// `LabJudge.OperatorVerdict`: Claude at the desk's verdict on a pair handed over unlabelled.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OperatorVerdict {
        /// The pair.
        "pair" => pub pair: i32,
        /// 1, or 2 with the sides swapped.
        "ask" => pub ask: i32,
        /// The run on the left.
        "left" => pub left: String,
        /// The run on the right.
        "right" => pub right: String,
        /// "left", "right" or "tie".
        "teaches" => pub teaches: String,
        /// "left", "right" or "tie".
        "reads" => pub reads: String,
        /// Why.
        "why" => pub why: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
    }
}

/// `LabJudge.operatorSides(seed, pair, ask, a, b)`: the runs on the left and the right: the seed's order on the first ask,
/// the other on the second.
#[must_use]
pub fn operator_sides(seed: i64, pair: i32, ask: i32, a: &str, b: &str) -> (String, String) {
    let a_left = coin(seed, 104_729, pair) == (ask == 1);
    let (left, right) = if a_left { (a, b) } else { (b, a) };
    (left.to_string(), right.to_string())
}

/// `LabJudge.operatorRead(verdicts, arm, question)`: an operator's verdicts as the arms they chose, by pair, both asks
/// given.
#[must_use]
pub fn operator_read(
    verdicts: &[OperatorVerdict],
    arm: &dyn Fn(&str) -> String,
    question: &dyn Fn(&OperatorVerdict) -> String,
) -> ByPair {
    let won = |v: &OperatorVerdict| match question(v).as_str() {
        "left" => arm(&v.left),
        "right" => arm(&v.right),
        _ => "tie".to_string(),
    };
    let mut out: ByPair = Vec::new();
    for v in verdicts {
        let ask = |n: i32| verdicts.iter().find(|x| x.pair == v.pair && x.ask == n);
        if !out.iter().any(|(k, _)| *k == v.pair)
            && let (Some(one), Some(two)) = (ask(1), ask(2))
        {
            out.push((v.pair, (won(one), won(two))));
        }
    }
    out
}

/// `LabJudge.brief(deck, first, second)`: what the judge reads: the deck, then the two books in the given order.
#[must_use]
pub fn brief(deck: &Deck, first: &GuideBook, second: &GuideBook) -> String {
    let mut out = format!("The deck:\nMain ({}): {}\n", deck.main.len(), counted(&deck.main));
    for (zone, cards) in [("Extra", &deck.extra), ("Side", &deck.side)] {
        if !cards.is_empty() {
            out.push_str(&format!("{zone} ({}): {}\n", cards.len(), counted(cards)));
        }
    }
    out.push_str(&format!("\n=== First ===\n{}\n\n=== Second ===\n{}\n", text(first), text(second)));
    out
}

fn counted(names: &[String]) -> String {
    let mut counts: Vec<(&String, usize)> = Vec::new();
    for name in names {
        match counts.iter_mut().find(|(n, _)| *n == name) {
            Some((_, k)) => *k += 1,
            None => counts.push((name, 1)),
        }
    }
    joined(&counts.iter().map(|(name, k)| format!("{k} {name}")).collect::<Vec<_>>())
}

/// `words` between `before` and `after`, or nothing when there are none.
fn some(before: &str, words: &str, after: &str) -> String {
    if kotlin::is_blank(words) { String::new() } else { format!("{before}{words}{after}") }
}

/// The same for a list of names.
fn list(before: &str, names: &[String], after: &str) -> String {
    if names.is_empty() { String::new() } else { format!("{before}{}{after}", joined(names)) }
}

fn labelled(label: &str, words: &str) -> String {
    format!("{}{words}", some("", label, ": "))
}

/// `LabJudge.text(book)`: a book as a judge reads it, its written chapters alone.
#[must_use]
pub fn text(book: &GuideBook) -> String {
    let mut out = format!("# {}{}\n", book.title, some(" \u{2014} ", &book.subtitle, ""));
    out.push_str(&some("Big idea: ", &book.big_idea, "\n"));
    if !book.roles.is_empty() {
        let roles: Vec<String> = book
            .roles
            .iter()
            .map(|r| format!("{}: {}", r.name, joined(&r.cards.iter().map(card).collect::<Vec<_>>())))
            .collect();
        out.push_str(&format!("Roles: {}\n", roles.join("; ")));
    }
    for (i, c) in book.chapters.iter().filter(|c| c.written()).enumerate() {
        out.push_str(&format!("\n## {}. {}\n{}", i + 1, c.title, some("", &c.summary, "\n")));
        for s in &c.sections {
            out.push_str(&format!("### {}\n", s.title));
            for b in &s.blocks.0 {
                out.push_str(&block(b));
                out.push('\n');
            }
        }
    }
    kotlin::trim(&out).to_string()
}

fn times(copies: i32) -> String {
    if copies > 0 { format!(" \u{d7}{copies}") } else { String::new() }
}

fn card(c: &RoleCard) -> String {
    format!("{}{}{}", c.card, times(c.copies), some(" (", &c.note, ")"))
}

fn line(l: &Line) -> String {
    let mut out = format!("Line \u{201c}{}\u{201d}{}", l.name, some(": ", &l.note, ""));
    for (i, s) in l.steps.iter().enumerate() {
        out.push_str(&format!(
            "\n  {}. {} \u{2014} {}{}{}{}",
            i + 1,
            s.card,
            s.action,
            some(" [", &s.phase, "]"),
            list(" Stopped by: ", &s.stopped_by, "."),
            some(" If stopped: ", &s.if_stopped, "")
        ));
    }
    if !l.end_board.is_empty() || !l.end_set.is_empty() {
        out.push_str(&format!("\n  End board: {}{}", joined(&l.end_board), list("; set: ", &l.end_set, "")));
    }
    out
}

fn number(v: f64) -> String {
    if v.floor().total_cmp(&v).is_eq() && v.abs() < 1e9 {
        double_to_long(v).to_string()
    } else {
        kotlin::double_to_string(v)
    }
}

/// What the app draws of a role, or of the cards named.
fn drawn_of(role: &str, cards: &[String]) -> String {
    if kotlin::is_blank(role) { joined(cards) } else { role.to_string() }
}

fn chart(b: &Chart) -> String {
    if b.computed() {
        return format!("[A chart the app draws: {} of {} in {} cards]", b.kind, drawn_of(&b.role, &b.cards), b.hand);
    }
    let bars = b.bars.iter().map(|bar| {
        let range = match (bar.low, bar.high) {
            (Some(low), Some(high)) => format!(" ({}\u{2013}{})", number(low), number(high)),
            _ => String::new(),
        };
        format!("{} {}{}{range}", bar.label, number(bar.value), b.unit)
    });
    let series = b.series.iter().map(|s| {
        let point = |p: &Vec<f64>| p.iter().map(|n| number(*n)).collect::<Vec<_>>().join("\u{2192}");
        format!("{} {}", s.name, joined(&s.points.iter().map(point).collect::<Vec<_>>()))
    });
    format!(
        "Chart{}: {}{}",
        some(" \u{201c}", &b.title, "\u{201d}"),
        bars.chain(series).collect::<Vec<_>>().join("; "),
        some(" \u{2014} source: ", &b.source, "")
    )
}

fn frame(i: usize, f: &Frame) -> String {
    let side = |who: &str, side: &Option<BoardSide>| {
        side.as_ref().map_or_else(String::new, |s| {
            let cards: Vec<&String> = s.monsters.iter().chain(&s.spells).collect();
            let cards = joined(&cards);
            let cards = if cards.is_empty() { "nothing" } else { &cards };
            format!(" {who}: {cards}, {} in hand.", s.hand)
        })
    };
    format!("\n  {}. {}{}{}{}", i + 1, f.words, some(" [", &f.math, "]"), side("You", &f.you), side("Them", &f.them))
}

#[allow(clippy::too_many_lines)]
fn block(b: &Block) -> String {
    let title = |t: &str| some(" \u{201c}", t, "\u{201d}");
    let bullets = |items: &[String]| items.iter().map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n");
    let rows = |rows: Vec<Vec<String>>| rows.iter().map(|r| r.join(" | ")).collect::<Vec<_>>().join("\n");
    match b {
        Block::Text(b) => labelled(&b.label, &b.text),
        Block::Lesson(b) => {
            let number = some(" \u{2014} ", &b.number, &format!(" {}", b.label));
            format!("Lesson: {}{}{number}", b.maxim, some(" (", &b.card, ")"))
        }
        Block::Odds(b) => {
            let row = |r: &crate::ai::report::book::guide_book::OddsRow| {
                let cards = joined(&r.cards);
                format!("{}: {}", r.label, if cards.is_empty() { &r.role } else { &cards })
            };
            format!("Odds ({} cards): {}", b.hand, b.rows.iter().map(row).collect::<Vec<_>>().join("; "))
        }
        Block::Cells(_) => "[The deck drawn as cells by role]".to_string(),
        Block::Engine(b) => {
            let edges = b.edges.iter().map(|e| format!("{} \u{2192} {}{}", e.from, e.to, some(" (", &e.verb, ")")));
            format!("Engine: {}", edges.collect::<Vec<_>>().join("; "))
        }
        Block::Line(b) => line(&b.line),
        Block::Lanes(b) => format!("Your turn and theirs: {}", line(&b.line)),
        Block::Board(b) => {
            format!("Board: up {}; set {}{}", joined(&b.up), joined(&b.down), some(" \u{2014} ", &b.caption, ""))
        }
        Block::Ledger(b) => format!(
            "Siding against {}: in {}; out {}{}{}{}",
            b.side.matchup,
            joined(&b.side.side_in),
            joined(&b.side.side_out),
            some("; their key card ", &b.side.their_choke, ""),
            some("; plan: ", &b.side.plan, ""),
            some("; why: ", &b.side.why, "")
        ),
        Block::Hands(b) if b.hands.is_empty() => "[Sample hands dealt from the deck]".to_string(),
        Block::Hands(b) => b
            .hands
            .iter()
            .map(|h| format!("Hand: {} \u{2014} {}. {}", joined(&h.cards), h.verdict, h.answer))
            .collect::<Vec<_>>()
            .join("\n"),
        Block::Checklist(b) => format!("{}{}", some("", &b.title, ":\n"), bullets(&b.items)),
        Block::Table(b) => rows(std::iter::once(&b.header).chain(&b.rows).cloned().collect()),
        Block::CardNotes(b) => bullets(&b.cards.iter().map(card).collect::<Vec<_>>()),
        Block::Callout(b) => format!("{}{}", labelled(&b.kind_label(), &b.text), some(" (", &b.card, ")")),
        // What the app works out from the deck when it draws is named, so both books are read the same way.
        Block::Chart(b) => chart(b),
        Block::Formula(b) => {
            format!("Formula{}: {}{}", some(" (", &b.reference, ")"), b.math, some(" \u{2014} ", &b.words, ""))
        }
        Block::Worked(b) if !kotlin::is_blank(&b.compute) => format!(
            "[A worked example the app writes: {} for {} in {} cards]",
            b.compute,
            drawn_of(&b.role, &b.cards),
            b.hand
        ),
        Block::Worked(b) => {
            let steps = b.steps.iter().map(|s| format!("\n  {}{}", s.math, some(" \u{2014} ", &s.words, "")));
            let result =
                b.result.iter().map(|r| format!("\n  Result: {}{}", r.value, some(" \u{2014} ", &r.words, "")));
            format!("Worked{}:{}", title(&b.title), steps.chain(result).collect::<String>())
        }
        Block::Matrix(b) => {
            let heads = std::iter::once(String::new()).chain(b.cols.heads.iter().cloned()).collect();
            let cells = b.cells.iter().enumerate().map(|(i, row)| {
                std::iter::once(b.rows.heads.get(i).cloned().unwrap_or_default()).chain(row.iter().cloned()).collect()
            });
            format!(
                "{}({} \u{d7} {}):\n{}",
                some("", &b.title, " "),
                b.rows.label,
                b.cols.label,
                rows(std::iter::once(heads).chain(cells).collect())
            )
        }
        Block::Lookup(b) => {
            format!("[A table the app works out from the deck: {}{}]", b.of, list(" for ", &b.cards, ""))
        }
        Block::Visual(b) => {
            let targets: Vec<String> = b.targets.iter().map(ToString::to_string).collect();
            format!("[A visual the app draws from the deck: {}{}]", b.of, list(" for Levels or Ranks ", &targets, ""))
        }
        Block::Stepper(b) if b.frames.is_empty() => {
            let of = if kotlin::is_blank(&b.of) { "the method" } else { &b.of };
            format!("[A board the app walks through {of}{}]", some(" to ", &b.target, ""))
        }
        Block::Stepper(b) => {
            let frames: String = b.frames.iter().enumerate().map(|(i, f)| frame(i, f)).collect();
            format!("Step by step{}:{frames}", title(&b.title))
        }
        Block::Claim(b) => format!(
            "{}{}{}{}",
            labelled(&b.kind_label(), &b.claim),
            some(" How: ", &b.mechanism, ""),
            some(" Evidence: ", &b.evidence, ""),
            some(" So: ", &b.consequence, "")
        ),
        Block::Choice(b) => format!(
            "Card choice: {}{}{}{}{}",
            b.card,
            times(b.copies),
            some(" \u{2014} ", &b.why, ""),
            some(" Count: ", &b.count, ""),
            list(" Considered instead: ", &b.instead, "")
        ),
        Block::Abstract(b) => format!("Abstract: {}", b.text),
        Block::Objectives(b) => {
            let title = if kotlin::is_blank(&b.title) { "You should now be able to" } else { &b.title };
            format!("{title}:\n{}", bullets(&b.items))
        }
        Block::Term(b) => {
            format!("Term: {} \u{2014} {}{}", b.term, b.definition, list(" (also ", &b.also, ")"))
        }
        Block::Caption(b) => format!("Caption: {}", b.text),
        Block::Note(b) => format!("Note: {}{}", b.text, some(" (", &b.source, ")")),
        Block::Unknown(_) => String::new(),
    }
}
