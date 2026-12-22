//! `core/shootout/teach/JudgeBrief.kt`: what Ai is handed to judge one hand, never the person's answer to it, and the
//! record of what it was shown kept with its answer.

use super::example_bank::{Example, Situation};
use super::hand_kinds::HandKind;
use super::rubric;
use crate::ai::take;
use crate::kotlin;
use crate::shootout::bench::deck_bench::Bench;
use crate::shootout::bench::trial_draws::{self, Ordered};
use crate::shootout::bench::{shootout_reasons, shootout_words};
use crate::shootout::model::trial::Answer;
use crate::shootout::select::proposal::Proposal;
use crate::shootout::store::shootout_log::{AiVerdict, COMPARE, LEFT, RIGHT};
use crate::shootout::whole;

/// `Prediction`: the model's own for a hand.
#[derive(Debug, Clone, PartialEq)]
pub struct Prediction {
    /// Its win chance; for a comparison, the chance the left hand is preferred.
    pub win: f64,
    /// The fit's doubt, in log-odds.
    pub sd: f64,
    /// The likeliest answer.
    pub likeliest: Option<Answer>,
    /// The five answers' chances, worst to best.
    pub chances: Vec<f64>,
    /// Which hand a comparison prefers.
    pub prefers_left: Option<bool>,
}

/// `CARD_TEXT`: a card's text as handed with a hand.
pub const CARD_TEXT: usize = 600;
/// `WHY`: Ai's reason and question, one line each.
pub const WHY: usize = 240;

/// `JudgeBrief`.
#[derive(Debug, Clone, PartialEq)]
pub struct JudgeBrief {
    /// The message.
    pub text: String,
    /// The person's trials shown, by id.
    pub examples: Vec<String>,
    /// The rubric's hash.
    pub rubric: Option<String>,
    /// The model's win chance shown.
    pub predicted: Option<f64>,
    /// The kind of hand.
    pub kind: HandKind,
    /// The decks.
    pub print: String,
    /// When it was asked.
    pub asked: i64,
    /// The deck alone.
    pub alone: bool,
    /// A comparison.
    pub compare: bool,
    /// When the rubric handed last changed.
    pub rubric_at: Option<i64>,
}

/// What Ai answered: `verdict`'s arguments.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answered<'a> {
    /// A rating's answer.
    pub answer: Option<Answer>,
    /// A comparison's.
    pub prefers_left: Option<bool>,
    /// How sure it said it was.
    pub sure: Option<f64>,
    /// Its reason.
    pub why: Option<&'a str>,
    /// Its model.
    pub model: Option<&'a str>,
    /// Its question.
    pub question: Option<&'a str>,
}

impl JudgeBrief {
    /// `verdict(…)`: Ai's answer as it is kept.
    #[must_use]
    pub fn verdict(&self, said: &Answered<'_>) -> AiVerdict {
        let line = |t: Option<&str>| t.map(|t| take(kotlin::trim(t), WHY)).filter(|t| !t.is_empty());
        AiVerdict {
            answer: said.answer.map(|a| a.name().to_string()),
            prefer: said.prefers_left.map(|left| (if left { LEFT } else { RIGHT }).to_string()),
            sure: said.sure.map(|s| s.clamp(0.0, 1.0)),
            why: line(said.why),
            model: said.model.map(ToString::to_string),
            examples: self.examples.clone(),
            rubric: self.rubric.clone(),
            predicted: self.predicted,
            kind: Some(self.kind.key()),
            print: Some(self.print.clone()),
            asked: Some(self.asked),
            question: line(said.question),
            rubric_at: self.rubric_at.filter(|_| self.rubric.is_some()),
        }
    }
}

/// `JudgeBrief.of`'s arguments beside the bench and the hand.
pub struct Handed<'a> {
    /// The fit's prediction.
    pub prediction: Option<&'a Prediction>,
    /// The rubric as its file holds it.
    pub rubric: Option<&'a str>,
    /// From the bank, taken before the person answered.
    pub examples: &'a [Example],
    /// The deck's name.
    pub deck_name: &'a str,
    /// A card's name by its passcode.
    pub name: &'a dyn Fn(i32) -> String,
    /// When it is asked.
    pub asked: i64,
    /// Answers the fit read.
    pub fitted: usize,
    /// A card's printed text.
    pub card_text: &'a dyn Fn(i32) -> Option<String>,
    /// When the rubric last changed.
    pub rubric_at: Option<i64>,
}

/// `JudgeBrief.of(…)`.
#[must_use]
pub fn brief(bench: &Bench<'_>, p: &Proposal, h: &Handed<'_>) -> JudgeBrief {
    JudgeBrief {
        text: kotlin::trim(&text(bench, p, h).join("\n")).to_string(),
        examples: h.examples.iter().map(|e| e.trial.id.clone()).collect(),
        rubric: rubric::hash(h.rubric),
        predicted: h.prediction.map(|p| p.win),
        kind: bench.kind_of(p),
        print: bench.print.clone(),
        asked: h.asked,
        alone: bench.alone(),
        compare: matches!(p, Proposal::Compare(_)),
        rubric_at: h.rubric_at,
    }
}

fn text(bench: &Bench<'_>, p: &Proposal, h: &Handed<'_>) -> Vec<String> {
    let alone = bench.alone();
    // Their marked sixth is the one the person is shown for the same hand, so both judge one game.
    let theirs = p.opponent().map(|o| bench.their_shown(o, trial_draws::seed_for(p, trial_draws::THEIRS)));
    let drawn = |o: &Ordered, whose: &str| {
        let draw = o.draw.map_or_else(String::new, |d| format!("; drawn for {whose} turn: {}", (h.name)(d)));
        format!("{}{draw}", names(&o.opening, h.name))
    };
    let mine: Vec<&crate::shootout::model::hand::Hand> = match p {
        Proposal::Rate(r) => vec![&r.hand],
        Proposal::Compare(c) => vec![&c.left, &c.right],
    };
    let against = bench.opponent_name.as_ref().map_or_else(|| " on its own".to_string(), |o| format!(" against {o}"));
    let mut out = vec![
        "Judge this hand as the person would, then answer with shootout_judge (once).".to_string(),
        String::new(),
        "## The hand".to_string(),
        format!("{} · {}{against}.", shootout_words::situation(p.stratum()), h.deck_name),
        format!("Kind of hand: {}.", bench.kind_of(p).words()),
    ];
    if let Some(o) = &theirs {
        let n = o.opening.len() + usize::from(o.draw.is_some());
        out.push(format!("Their hand ({n}): {}", drawn(o, "their")));
    }
    match p {
        Proposal::Rate(r) => {
            out.push(format!("Your hand ({}): {}", r.hand.size(), drawn(&bench.shown(&r.hand), "your")));
        }
        Proposal::Compare(c) => {
            out.push(format!("Left hand: {}", drawn(&bench.shown(&c.left), "your")));
            out.push(format!("Right hand: {}", drawn(&bench.shown(&c.right), "your")));
        }
    }
    if theirs.as_ref().is_some_and(|o| o.draw.is_some()) || mine.iter().any(|m| m.draw().is_some()) {
        out.push(
            "A card drawn for a turn is not in hand before that turn: on the other player's first turn it cannot be \
             used."
                .to_string(),
        );
    }
    out.push(String::new());
    out.push(
        match (p, alone) {
            (Proposal::Compare(_), _) => "Answer prefer: left or right — the hand the person would rather open with.",
            (_, true) => {
                "Answer 1 to 5: 1 plays through (80–100 %), 2 likely does (60–80 %), 3 coin flip, 4 likely not (20–40 \
                 %), 5 bricks (0–20 %)."
            }
            (_, false) => {
                "Answer 1 to 5: 1 clear win (80–100 %), 2 lean win (60–80 %), 3 coin flip (40–60 %), 4 lean loss \
                 (20–40 %), 5 clear loss (0–20 %)."
            }
        }
        .to_string(),
    );
    let mut shown: Vec<i32> = Vec::new();
    let all =
        mine.iter().flat_map(|m| bench.ids(m)).chain(p.opponent().map(|o| bench.opponent_ids(o)).into_iter().flatten());
    for id in all {
        if !shown.contains(&id) {
            shown.push(id);
        }
    }
    let texts: Vec<String> = shown
        .into_iter()
        .filter_map(|id| (h.card_text)(id).filter(|t| !kotlin::is_blank(t)).map(|t| (id, t)))
        .map(|(id, t)| format!("- {}: {}", (h.name)(id), take(&t.replace('\n', " "), CARD_TEXT)))
        .collect();
    if !texts.is_empty() {
        out.extend([String::new(), "## The cards".to_string()]);
        out.extend(texts);
    }
    out.extend([String::new(), "## The model's prediction (one input among the others)".to_string()]);
    out.push(predicted(h, alone));
    out.extend([
        String::new(),
        "## How this person judges this matchup (the rubric)".to_string(),
        rubric::for_prompt(h.rubric),
        String::new(),
        "## The person's judged hands most like this one".to_string(),
    ]);
    if h.examples.is_empty() {
        out.push("(None yet.)".to_string());
    }
    out.extend(h.examples.iter().enumerate().map(|(i, e)| example(i, e, h.name, alone)));
    out.push(String::new());
    out.push(
        "Say how sure you are (0 to 1): how likely the person's own answer is within one step of yours. Reason in one \
         line."
            .to_string(),
    );
    out
}

fn predicted(h: &Handed<'_>, alone: bool) -> String {
    let Some(p) = h.prediction.filter(|_| h.fitted > 0) else {
        return "None yet: no hands judged.".to_string();
    };
    if let Some(left) = p.prefers_left {
        let (side, sure) = if left { ("left", p.win) } else { ("right", 1.0 - p.win) };
        return format!("From {} answers: the {side} hand, {} likely.", h.fitted, pct(sure));
    }
    let likeliest = p.likeliest.map_or_else(
        || "?".to_string(),
        |a| format!("{} ({})", shootout_words::key_of(a), shootout_words::label(a, alone)),
    );
    let end = if p.sd > 0.8 { "; the fit is unsure of this hand." } else { "." };
    format!("From {} answers: a {} win chance, likeliest answer {likeliest}{end}", h.fitted, pct(p.win))
}

fn example(i: usize, e: &Example, name: &dyn Fn(i32) -> String, alone: bool) -> String {
    let t = &e.trial;
    let situation =
        Situation::of(t).map_or_else(|| t.stratum.clone(), |s| shootout_words::stratum(s.stratum).to_string());
    let theirs = t.opponent.as_ref().map_or_else(String::new, |o| format!(" · theirs: {}", names(o, name)));
    // `"$x"` of a null is "null".
    let or_null = |s: &Option<String>| s.clone().unwrap_or_else(|| "null".to_string());
    let what = if t.kind == COMPARE {
        format!(
            "left: {} · right: {}{theirs} → preferred {}",
            names(&t.left, name),
            names(&t.right, name),
            or_null(&t.prefer)
        )
    } else {
        let answer = super::agreement::answer_named(t.answer.as_deref()).map_or_else(
            || or_null(&t.answer),
            |a| format!("{} {}", shootout_words::key_of(a), shootout_words::label(a, alone)),
        );
        format!("yours: {}{theirs} → {answer}", names(&t.hand, name))
    };
    let seen = if t.saw_ai { ", after seeing your answer" } else { "" };
    let mut line = format!("{}. [{situation}{seen}] {what}", i + 1);
    if !t.tags.is_empty() {
        let tags: Vec<String> = t.tags.iter().map(|tag| kotlin::lowercase(shootout_reasons::words(tag))).collect();
        line += &format!(" · why: {}", tags.join(", "));
    }
    if let Some(card) = t.decisive {
        line += &format!(" · decided by {}", name(card));
    }
    for n in &e.notes {
        line += &format!(" · their note: “{}”", take(&n.text, 200));
    }
    line
}

/// `names(ids, name)`: copies as players write them, "2 Made-up One, Made-up Two".
pub fn names(ids: &[i32], name: &dyn Fn(i32) -> String) -> String {
    let mut counted: Vec<(i32, i32)> = Vec::new();
    for id in ids {
        match counted.iter_mut().find(|(c, _)| c == id) {
            Some((_, n)) => *n += 1,
            None => counted.push((*id, 1)),
        }
    }
    let each: Vec<String> =
        counted.into_iter().map(|(id, n)| if n > 1 { format!("{n} {}", name(id)) } else { name(id) }).collect();
    each.join(", ")
}

/// `parseAnswer(raw)`: a key 1 to 5, or the scale's words in either reading.
#[must_use]
pub fn parse_answer(raw: Option<&str>) -> Option<Answer> {
    let s = kotlin::lowercase(kotlin::trim(raw?)).replace(['_', '-'], " ");
    if let Some(key) = kotlin::to_int_or_null(&s) {
        return shootout_words::by_key(key);
    }
    let said = |a: Answer| {
        [shootout_words::label(a, false), shootout_words::label(a, true)].iter().any(|l| l.to_lowercase() == s)
            || a.name().to_lowercase().replace('_', " ") == s
    };
    shootout_words::SCALE.into_iter().find(|a| said(*a))
}

fn pct(x: f64) -> String {
    format!("{} %", whole(x * 100.0))
}
