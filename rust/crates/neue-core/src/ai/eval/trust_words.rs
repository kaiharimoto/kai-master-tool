//! `core/ai/eval/TrustWords.kt`: Test scores' words: what a run got wrong, and each set's verdict against fixed bars.
//!
//! Parity lane: `ai-trust`.

use std::sync::LazyLock;

use super::{EvalItem, EvalRun, EvalSet, Grader, ItemOutcome, eval_sets, share as part};
use crate::ai::{double_to_int, text_of, units};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `TrustWords.Verdict`: what a set's score means for the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Relied on.
    Rely,
    /// Checked.
    Check,
    /// Done without it.
    Yourself,
}

impl Verdict {
    /// `words`.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Rely => "Rely on it",
            Self::Check => "Check it",
            Self::Yourself => "Do it yourself",
        }
    }
}

/// `TrustWords.Bars`: at or over `rely` it is relied on, at or over `check` checked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bars {
    /// To rely on it.
    pub rely: f64,
    /// To check it.
    pub check: f64,
}

/// `TrustWords.ANSWERS`.
pub const ANSWERS: Bars = Bars { rely: 0.95, check: 0.80 };
/// `TrustWords.CHECKER`: on mistakes caught of those planted.
pub const CHECKER: Bars = Bars { rely: 0.90, check: 0.70 };
/// `TrustWords.PUZZLES`.
pub const PUZZLES: Bars = Bars { rely: 0.90, check: 0.60 };
/// `TrustWords.REGRESSION`.
pub const REGRESSION: Bars = Bars { rely: 0.97, check: 0.90 };
/// `TrustWords.ALARMS_RELY`: more than one false alarm in this many clean answers is never relied on.
pub const ALARMS_RELY: usize = 10;
/// `TrustWords.ALARMS_CHECK`: and in this many, done yourself.
pub const ALARMS_CHECK: usize = 4;

/// `TrustWords.regressed(set, before, now)`: whether a regression set's run fell below the one before, in words.
#[must_use]
pub fn regressed(set: &EvalSet, before: Option<&EvalRun>, now: &EvalRun) -> Option<String> {
    let before = before.filter(|b| set.regression && !b.stopped_early && !now.stopped_early)?;
    let (was, is) = (before.first_passes(), now.first_passes());
    (is < was).then(|| {
        format!(
            "Fell from {was} to {is} right since the run before: on a regression set that is the harness, a skill or the \
             prompt, not the model."
        )
    })
}

/// `TrustWords.Checker`: mistakes caught of those planted, and false alarms of the clean answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checker {
    /// Caught.
    pub caught: usize,
    /// Planted, of those answered.
    pub planted: usize,
    /// False alarms.
    pub alarms: usize,
    /// Clean answers.
    pub clean: usize,
}

/// `TrustWords.checker(set, run)`.
#[must_use]
pub fn checker(set: &EvalSet, run: &EvalRun) -> Checker {
    let mistaken = |i: &&EvalItem| matches!(i.grader, Grader::Planted { has_error: true, .. });
    let planted: Vec<&str> = set.items.iter().filter(mistaken).map(|i| i.id.as_str()).collect();
    // An id answered twice is read as it was last.
    let answered = |id: &&str| run.items.iter().rfind(|i| i.id == **id);
    let clean: Vec<&ItemOutcome> = run.items.iter().filter(|i| !planted.contains(&i.id.as_str())).collect();
    let mut asked: Vec<&str> = Vec::new();
    for id in &planted {
        if !asked.contains(id) {
            asked.push(id);
        }
    }
    let found: Vec<&ItemOutcome> = asked.iter().filter_map(answered).collect();
    Checker {
        caught: found.iter().filter(|i| i.first_pass).count(),
        planted: found.len(),
        alarms: clean.iter().filter(|i| !i.first_pass).count(),
        clean: clean.len(),
    }
}

/// `TrustWords.bars(set)`: the bars a set is read against.
#[must_use]
pub fn bars(set: &EvalSet) -> Bars {
    if set.checker {
        CHECKER
    } else if set.regression {
        REGRESSION
    } else if set.id == eval_sets::PUZZLES {
        PUZZLES
    } else {
        ANSWERS
    }
}

/// `TrustWords.share(set, run)`: the share the verdict reads: for the checker, mistakes caught; for the rest, right first
/// time, and with several tries the lower of that and right every time.
#[must_use]
pub fn share(set: &EvalSet, run: &EvalRun) -> f64 {
    if set.checker {
        let c = checker(set, run);
        part(c.caught, c.planted)
    } else if run.tries > 1 {
        run.pass_at_1().min(run.pass_all())
    } else {
        run.pass_at_1()
    }
}

/// `TrustWords.verdict(set, run, greedy)`: a run's verdict, or none when it is not the whole set. `greedy` is how many puzzles
/// only attacking solves.
#[must_use]
pub fn verdict(set: &EvalSet, run: &EvalRun, greedy: Option<usize>) -> Option<Verdict> {
    if run.items.is_empty() || run.stopped_early {
        return None;
    }
    let (bars, share) = (bars(set), share(set, run));
    let mut v = if share >= bars.rely - 1e-9 {
        Verdict::Rely
    } else if share >= bars.check - 1e-9 {
        Verdict::Check
    } else {
        Verdict::Yourself
    };
    if set.checker {
        let c = checker(set, run);
        if v == Verdict::Rely && c.alarms * ALARMS_RELY > c.clean {
            v = Verdict::Check;
        }
        if c.alarms * ALARMS_CHECK > c.clean {
            v = Verdict::Yourself;
        }
    }
    if set.id == eval_sets::PUZZLES && greedy.is_some_and(|g| run.first_passes() <= g) {
        v = Verdict::Yourself;
    }
    Some(v)
}

/// `TrustWords.barsWords(set)`: the bars said in words.
#[must_use]
pub fn bars_words(set: &EvalSet) -> String {
    let b = bars(set);
    let of = if set.checker {
        format!(
            " \u{2014} mistakes caught, and no more than one false alarm in {ALARMS_RELY} clean answers to rely on it"
        )
    } else if set.id == eval_sets::PUZZLES {
        " \u{2014} puzzles solved, and never when only attacking would do as well".to_string()
    } else if set.id == eval_sets::OPTIMIZE {
        " \u{2014} the planted change found and proposed with numbers a tool computed".to_string()
    } else if set.regression {
        " \u{2014} right first time; a regression set, answered by the app's own tools, so it should hold near every answer"
            .to_string()
    } else {
        " \u{2014} right first time (with several tries, right every time too)".to_string()
    };
    let pct = |x: f64| double_to_int(x * 100.0);
    let (rely, check) = (pct(b.rely), pct(b.check));
    format!("Rely on it at {rely}% and over, check it from {check}%, under {check}% do it yourself{of}.")
}

/// `TrustWords.Miss`: one missed item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Miss {
    /// The question's gist.
    pub question: String,
    /// The verdict in words.
    pub verdict: String,
    /// The item's id.
    pub id: String,
}

/// `TrustWords.miss(item, outcome, max)`.
#[must_use]
pub fn miss(item: Option<&EvalItem>, outcome: &ItemOutcome, max: usize) -> Miss {
    Miss {
        question: item.map(|i| gist(&i.prompt, max)).unwrap_or_default(),
        verdict: answered(item.map(|i| &i.grader), &outcome.read),
        id: outcome.id.clone(),
    }
}

/// `TrustWords.GIST`: a gist's most characters, where nobody says another.
pub const GIST: usize = 90;

static EXPECTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+?) \(expected (.+?)\)$", false));

/// `TrustWords.verdict(grader, read)`: a grade in words, how close it had to be said; anything else as the grader wrote it.
fn answered(grader: Option<&Grader>, read: &str) -> String {
    let Some(m) = EXPECTED.match_entire(kotlin::trim(read)) else { return read.to_string() };
    let within = match grader {
        Some(Grader::Percent { decimals, .. }) => format!(" (to {}%)", precision(*decimals)),
        _ => String::new(),
    };
    format!("answered {}, right is {}{within}", m.group(1), m.group(2))
}

/// `TrustWords.precision(decimals)`: 1 is "0.1", 0 is "1".
#[must_use]
pub fn precision(decimals: u32) -> String {
    match decimals {
        0 => "1".to_string(),
        n => format!("0.{}1", "0".repeat(usize::try_from(n - 1).unwrap_or(0))),
    }
}

/// `TrustWords.gist(prompt, max)`: a question's first line, cut at a word, never inside a card's brackets.
#[must_use]
pub fn gist(prompt: &str, max: usize) -> String {
    let line = kotlin::lines(prompt).into_iter().find(|l| !kotlin::is_blank(l)).map(kotlin::trim).unwrap_or_default();
    let u = units(line);
    if u.len() <= max {
        return line.to_string();
    }
    let is = |at: usize, c: char| u.get(at).is_some_and(|x| *x == u16::try_from(c).unwrap_or(0));
    let space = |from: usize| (0..=from.min(u.len() - 1)).rev().find(|i| is(*i, ' '));
    let pair = |i: usize, c: char| is(i, c) && is(i + 1, c);
    let mut cut = space(max).filter(|i| *i > max / 2).unwrap_or(max);
    if let Some(open) = (0..=cut).rev().find(|i| pair(*i, '['))
        && (open..u.len()).find(|i| pair(*i, ']')).is_none_or(|end| end + 2 > cut)
    {
        cut = space(open).filter(|i| *i > 0).unwrap_or(open);
    }
    let kept = text_of(&u[..cut]);
    format!("{}\u{2026}", kept.trim_end_matches([' ', ',', ';', ':', '(', '\u{2014}']))
}
