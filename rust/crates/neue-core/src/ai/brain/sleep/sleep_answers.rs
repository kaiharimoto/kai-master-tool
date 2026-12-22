//! `core/ai/brain/sleep/SleepAnswers.kt`: a deep sleep's answer probes: questions with answers code can grade, drawn before
//! anything changes and asked of the brain as it was and as it would be; the verdict is paired non-inferiority, and too
//! few answered pairs is underpowered, never passed. The asking itself is the harness's.
//!
//! Parity lane: `ai-sleep`.

use crate::ai::brain::brain_items::{self, BrainItem, Of};
use crate::ai::chat::Usage;
use crate::ai::playbook::playbook::{Kind, Play};
use crate::ai::playbook::playbook_search;
use crate::ai::providers::prices::{self, Price};
use crate::ai::{count, take};
use crate::kotlin;
use crate::kotlinx_class;

use super::sleep::BrainView;
use super::sleep_find::item;
use super::sleep_ops::raw;

/// `SleepAnswers.MOST`.
pub const MOST: usize = 40;
/// `SleepAnswers.ASKS`.
pub const ASKS: i32 = 2;
/// `SleepAnswers.MARGIN`: in points.
pub const MARGIN: f64 = 5.0;
/// `SleepAnswers.ENOUGH`: fewer answered pairs than this cannot say "no worse".
pub const ENOUGH: usize = 20;
/// One-sided 90 %.
const Z90: f64 = 1.2816;
/// `SleepAnswers.TOKENS_IN`: what one ask reads, roughly.
pub const TOKENS_IN: i64 = 5_000;
/// `SleepAnswers.TOKENS_OUT`.
pub const TOKENS_OUT: i64 = 300;
/// `SleepAnswers.BEFORE`.
pub const BEFORE: &str = "before";
/// `SleepAnswers.AFTER`.
pub const AFTER: &str = "after";
/// `Verdict.PASSED`, by its name.
pub const PASSED: &str = "PASSED";
/// `Verdict.WORSE`.
pub const WORSE: &str = "WORSE";
/// `Verdict.UNDERPOWERED`.
pub const UNDERPOWERED: &str = "UNDERPOWERED";

/// `SleepAnswers.SYSTEM`.
pub const SYSTEM: &str = "You answer one question about a deck from what its brain holds: the core block and what \
    brain_search returned for the question, both below. Answer from them alone; if they do not say, answer \
    \"unknown\". End with one line: ANSWER: <answer>.";

kotlinx_class! {
    /// `SleepAnswers.Question`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Question {
        /// Its id.
        "id" => pub id: String,
        /// The item it is about.
        "item" => pub item: String,
        /// "needs", "choice", "against" or "source".
        "kind" => pub kind: String,
        /// The question.
        "text" => pub text: String,
        /// Every answer that will do.
        "answers" => pub answers: Vec<String>,
    }
}

kotlinx_class! {
    /// `SleepAnswers.Asked`: one ask's answer, by side.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Asked {
        /// The question's id.
        "question" => pub question: String,
        /// [`BEFORE`] or [`AFTER`].
        "side" => pub side: String,
        /// Which ask.
        "k" => pub k: i32,
        /// False when the request errored or expired: never wrong, never right.
        "answered" => pub answered: bool,
        /// Whether it passed.
        "pass" => pub pass: bool = false,
    }
}

kotlinx_class! {
    /// `SleepAnswers.Reading`: the two sides read as pairs.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Reading {
        /// Questions answered on both sides.
        "pairs" => pub pairs: i32,
        /// Asks not answered.
        "notAnswered" => pub not_answered: i32,
        /// The shares passed before, added up.
        "before" => pub before: f64,
        /// And after.
        "after" => pub after: f64,
        /// The drop's 90 % one-sided upper bound, in points; none with too few pairs.
        "upper" => pub upper: Option<f64>,
        /// [`PASSED`], [`WORSE`] or [`UNDERPOWERED`].
        "verdict" => pub verdict: String,
    }
}

/// `SleepAnswers.message(view, items, q)`: one ask's message, the same on both sides.
#[must_use]
pub fn message(view: &BrainView, items: &[BrainItem], q: &Question) -> String {
    format!(
        "{}\n\nbrain_search for the question returned:\n{}\n\nThe question: {}",
        core(view, 6_000),
        search(view, items, &q.text, 5),
        q.text
    )
}

/// `SleepAnswers.key(index, side, k)`: an ask's key, as a batch takes it.
#[must_use]
pub fn key(index: i32, side: &str, k: i32) -> String {
    format!("q{index}-{}-{k}", take(side, 1))
}

/// The one question an entry gives, when it gives one.
fn question(p: &Play) -> Option<Question> {
    let (kind, text, answers) = match p.kind {
        Kind::Line if !p.needs.is_empty() => (
            "needs",
            format!("Which cards must the hand hold to start the line “{}”? Name them all, separated by “;”.", p.title),
            p.needs.clone(),
        ),
        Kind::Decision if !kotlin::is_blank(&p.situation) => {
            let named = |c: &String| !kotlin::is_blank(c) && kotlin::contains_ignore_case(&p.choice, c);
            let card = p.all_cards().into_iter().find(named)?;
            ("choice", format!("When “{}”, which card does the playbook choose?", p.situation), vec![card])
        }
        Kind::Matchup if !kotlin::is_blank(&p.against) => {
            ("against", format!("Which deck is the matchup entry “{}” about?", p.title), vec![p.against.clone()])
        }
        Kind::Ruling if !p.sources.is_empty() => (
            "source",
            format!("Where was the ruling “{}” learned?", p.title),
            p.sources.iter().map(|s| s.ref_.clone()).collect(),
        ),
        _ => return None,
    };
    let of = item(p);
    Some(Question { id: format!("{of}/{kind}"), item: of, kind: kind.to_string(), text, answers })
}

/// `SleepAnswers.draw(view)`: at most [`MOST`], spread over the kinds, in the book's order within each.
#[must_use]
pub fn draw(view: &BrainView) -> Vec<Question> {
    let mut by_kind: Vec<(String, std::collections::VecDeque<Question>)> = Vec::new();
    for q in view.book.entries.iter().filter_map(question) {
        match by_kind.iter_mut().find(|(k, _)| *k == q.kind) {
            Some((_, of)) => of.push_back(q),
            None => by_kind.push((q.kind.clone(), [q].into())),
        }
    }
    let mut out = Vec::new();
    while out.len() < MOST && by_kind.iter().any(|(_, of)| !of.is_empty()) {
        for (_, of) in &mut by_kind {
            if out.len() < MOST
                && let Some(q) = of.pop_front()
            {
                out.push(q);
            }
        }
    }
    out
}

/// `SleepAnswers.grade(q, said)`: graded by code: the needs as a set, else any accepted answer named in the ANSWER line.
#[must_use]
pub fn grade(q: &Question, said: &str) -> bool {
    let answers = |l: &&str| kotlin::equals_ignore_case(&take(kotlin::trim(l), 7), "ANSWER:");
    let line = kotlin::lines(said).into_iter().rfind(answers).and_then(|l| l.split_once(':'));
    let line = line.map_or("", |(_, a)| kotlin::trim(a));
    if line.is_empty() {
        return false;
    }
    let norm = playbook_search::norm;
    if q.kind == "needs" {
        let named: Vec<String> = line.split([';', ',']).map(norm).filter(|n| !n.is_empty()).collect();
        let wanted: Vec<String> = q.answers.iter().map(|a| norm(a)).collect();
        named.iter().all(|n| wanted.contains(n)) && wanted.iter().all(|w| named.contains(w))
    } else {
        let line = norm(line);
        q.answers.iter().map(|a| norm(a)).any(|a| !a.is_empty() && line.contains(&a))
    }
}

/// `SleepAnswers.core(view, budget)`: what one side's model is shown besides the search: the guide and the warm entries'
/// titles, within a budget.
#[must_use]
pub fn core(view: &BrainView, budget: usize) -> String {
    let mut out = "The guide:\n".to_string();
    let mut size = kotlin::length(&out);
    let mut add = |out: &mut String, line: &str| {
        size += kotlin::length(line);
        out.push_str(line);
        size
    };
    let mut so_far = add(&mut out, "");
    for e in &view.guide {
        if so_far < budget / 2 {
            so_far = add(&mut out, &format!("- {e}\n"));
        }
    }
    so_far = add(&mut out, "\nThe playbook's entries in view:\n");
    for p in view.book.entries.iter().filter(|p| !view.marks.cold.0.contains(&item(p))) {
        if so_far < budget {
            so_far = add(&mut out, &format!("- {}\n", p.title));
        }
    }
    out
}

/// `SleepAnswers.search(view, items, query, limit)`: `brain_search` on one side, best first, each with its words.
#[must_use]
pub fn search(view: &BrainView, items: &[BrainItem], query: &str, limit: usize) -> String {
    let words = |i: &BrainItem| match view.book.entry(raw(&i.id)) {
        Some(p) => playbook_search::render(p, false),
        None => i.title.clone(),
    };
    let found: Vec<String> = brain_items::search(items, query, Of::default()).iter().take(limit).map(words).collect();
    let said = found.join("\n\n");
    if kotlin::is_blank(&said) { "Nothing found.".to_string() } else { said }
}

/// `SleepAnswers.read(asked)`: each question's share passed before and after, the drop's bound, and the verdict.
#[must_use]
pub fn read(asked: &[Asked]) -> Reading {
    let mut by_question: Vec<(&str, Vec<&Asked>)> = Vec::new();
    for a in asked {
        match by_question.iter_mut().find(|(q, _)| *q == a.question) {
            Some((_, of)) => of.push(a),
            None => by_question.push((&a.question, vec![a])),
        }
    }
    let (mut before, mut after, mut missed) = (0.0, 0.0, 0_usize);
    let mut drops: Vec<f64> = Vec::new();
    for (_, of) in &by_question {
        missed += of.iter().filter(|a| !a.answered).count();
        let share = |side: &str| {
            let there: Vec<&&Asked> = of.iter().filter(|a| a.side == side && a.answered).collect();
            let passed = there.iter().filter(|a| a.pass).count();
            (!there.is_empty()).then(|| count(passed) / count(there.len()))
        };
        if let (Some(was), Some(now)) = (share(BEFORE), share(AFTER)) {
            before += was;
            after += now;
            drops.push((was - now) * 100.0);
        }
    }
    let whole = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let reading = |upper: Option<f64>, verdict: &str| Reading {
        pairs: whole(drops.len()),
        not_answered: whole(missed),
        before,
        after,
        upper,
        verdict: verdict.to_string(),
    };
    if drops.len() < ENOUGH {
        return reading(None, UNDERPOWERED);
    }
    let n = count(drops.len());
    let mean = drops.iter().fold(0.0, |sum, d| sum + d) / n;
    let spread = drops.iter().fold(0.0, |sum, d| sum + (d - mean) * (d - mean));
    let error = (spread / (n - 1.0)).sqrt() / n.sqrt();
    let (upper, lower) = (mean + Z90 * error, mean - Z90 * error);
    let verdict = if upper < MARGIN {
        PASSED
    } else if lower > 0.0 {
        WORSE
    } else {
        UNDERPOWERED
    };
    reading(Some(upper), verdict)
}

/// `SleepAnswers.estimate(questions, price, batched)`: what the answers will cost before they start; none without a price.
#[must_use]
pub fn estimate(questions: usize, price: Option<&Price>, batched: bool) -> Option<f64> {
    let each = prices::cost(price?, &Usage { input: TOKENS_IN, output: TOKENS_OUT, ..Usage::default() });
    Some(f64::from(calls(questions)) * each * if batched { 0.5 } else { 1.0 })
}

/// `SleepAnswers.calls(questions)`.
#[must_use]
pub fn calls(questions: usize) -> i32 {
    i32::try_from(questions).unwrap_or(i32::MAX).wrapping_mul(ASKS).wrapping_mul(2)
}

/// `SleepAnswers.words(r)`.
///
/// # Panics
///
/// `Verdict.valueOf` throws at a verdict it does not know, and so does this.
#[must_use]
pub fn words(r: &Reading) -> String {
    let (after, before) = (one(r.after), one(r.before));
    let missed = r.not_answered;
    match r.verdict.as_str() {
        PASSED | WORSE => {
            let late = if missed > 0 {
                format!(" {missed} asks were not answered and count neither way.")
            } else {
                String::new()
            };
            if r.verdict == PASSED {
                format!(
                    "Answers no worse: {after} of {} after against {before} before; the drop's 90 % bound {} points, \
                     under 5.{late}",
                    r.pairs,
                    one(r.upper.unwrap_or(0.0))
                )
            } else {
                format!(
                    "Answers worse after: {after} of {} against {before} before. The merges and distils are offered as \
                     Undo.{late}",
                    r.pairs
                )
            }
        }
        UNDERPOWERED => {
            let late = if missed > 0 { format!(", {missed} asks not answered") } else { String::new() };
            format!(
                "Underpowered: {} questions answered on both sides{late} — too few to say \"no worse\". Ai's merges and \
                 distils wait for your review.",
                r.pairs
            )
        }
        verdict => panic!("no verdict {verdict}"),
    }
}

fn one(x: f64) -> String {
    kotlin::double_to_string((x * 10.0).round_ties_even() / 10.0)
}
