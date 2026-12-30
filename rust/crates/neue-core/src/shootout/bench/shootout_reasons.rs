//! `core/shootout/bench/ShootoutReasons.kt`: why a hand went the way it did, in the person's words; the surprise
//! question; fatigue, said and never weighed; and the reasons counted. A reason explains a rating and never moves one.

use super::shootout_results::opens;
use super::shootout_words;
use crate::kotlin::double_to_string;
use crate::shootout::model::trial::{Answer, Stratum};
use crate::shootout::store::shootout_log::{LEFT, PERSON, RATE, RIGHT, StoredTrial};
use crate::shootout::teach::judge_brief::Prediction;
use crate::shootout::{double, double_of, max_of};

/// `Reasons.BRICKED`.
pub const BRICKED: &str = "bricked";
/// `Reasons.INTERRUPTED`.
pub const INTERRUPTED: &str = "interrupted";
/// `Reasons.OUT_RESOURCED`.
pub const OUT_RESOURCED: &str = "out-resourced";
/// `Reasons.THEY_BRICKED`.
pub const THEY_BRICKED: &str = "opponent-bricked";
/// `Reasons.TAGS`, in the order they stand on screen.
pub const TAGS: [&str; 4] = [BRICKED, INTERRUPTED, OUT_RESOURCED, THEY_BRICKED];

/// `Reasons.tagsFor(alone)`: the deck on its own has no opponent to interrupt or brick.
#[must_use]
pub fn tags_for(alone: bool) -> &'static [&'static str] {
    if alone { &TAGS[..1] } else { &TAGS }
}

/// `Reasons.words(tag)`.
#[must_use]
pub fn words(tag: &str) -> &str {
    match tag {
        BRICKED => "Bricked",
        INTERRUPTED => "Interrupted",
        OUT_RESOURCED => "Out-resourced",
        THEY_BRICKED => "They bricked",
        other => other,
    }
}

/// `Reasons.clean(tags)`: the known ones, each once, in their order.
#[must_use]
pub fn clean(tags: &[String]) -> Vec<String> {
    TAGS.iter().filter(|t| tags.iter().any(|g| g == *t)).map(ToString::to_string).collect()
}

/// The reasons that still hold once an answer `was` given is made `to` (LATER 66): a loss made anything else is no
/// brick of the person's any more, nor a win made anything else one of theirs. The others may be so of either.
pub(crate) fn after_change(tags: &[String], was: Option<Answer>, to: Option<Answer>) -> Vec<String> {
    let lost = |a: Option<Answer>| matches!(a, Some(Answer::ClearLoss | Answer::LeanLoss));
    let won = |a: Option<Answer>| matches!(a, Some(Answer::ClearWin | Answer::LeanWin));
    let over = |tag: &str| {
        (tag == BRICKED && lost(was) && !lost(to)) || (tag == THEY_BRICKED && won(was) && !won(to))
    };
    tags.iter().filter(|tag| !over(tag)).cloned().collect()
}

/// `Reasons.toggled(tags, tag)`.
#[must_use]
pub fn toggled(tags: &[String], tag: &str) -> Vec<String> {
    let mut out: Vec<String> = tags.to_vec();
    match out.iter().position(|t| t == tag) {
        Some(at) => {
            out.remove(at);
        }
        None => out.push(tag.to_string()),
    }
    clean(&out)
}

/// `TrialMarks`: what the person marked on a hand before answering it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrialMarks {
    /// The reasons.
    pub tags: Vec<String>,
    /// The card that decided it.
    pub decisive: Option<i32>,
}

impl TrialMarks {
    /// `empty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty() && self.decisive.is_none()
    }
}

/// `Surprise.CHANCE`: under this the model did not expect the answer.
pub const SURPRISE_CHANCE: f64 = 0.08;
/// `Surprise.SURE`: a hand known no better than this surprises with nothing.
pub const SURPRISE_SURE: f64 = 1.5;
/// `Surprise.MIN_ANSWERS`.
pub const SURPRISE_MIN_ANSWERS: usize = 15;
/// `Surprise.EVERY`: at most one question in this many answers.
pub const SURPRISE_EVERY: i32 = 5;
/// `Surprise.NOTE_MAX`.
pub const NOTE_MAX: i32 = 300;

/// `Surprise.of(readings, given, answers)`: the chance the model gave the answer when it is under [`SURPRISE_CHANCE`]
/// however its doubt about the hand falls; none when it did not surprise.
#[must_use]
pub fn surprise(readings: &[Prediction], given: &str, answers: usize) -> Option<f64> {
    if answers < SURPRISE_MIN_ANSWERS || readings.is_empty() || readings.iter().any(|r| r.sd > SURPRISE_SURE) {
        return None;
    }
    let mut chance = f64::NEG_INFINITY;
    for p in readings {
        let one = match given {
            LEFT => p.win,
            RIGHT => 1.0 - p.win,
            name => {
                let answer = Answer::ENTRIES.iter().position(|a| a.name() == name)?;
                *p.chances.get(answer)?
            }
        };
        chance = max_of(chance, one);
    }
    Some(chance).filter(|c| *c < SURPRISE_CHANCE)
}

/// `Surprise.mayAsk(since)`.
#[must_use]
pub fn may_ask(since: Option<i32>) -> bool {
    since.is_none_or(|n| n >= SURPRISE_EVERY)
}

/// `Surprise.words(chance)`.
#[must_use]
pub fn surprise_words(chance: f64) -> String {
    format!("Your answer surprised the model: it gave it {}. Why?", shootout_words::chance(chance))
}

/// `Fatigue.Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FatigueKind {
    /// Answers slowing down.
    Slowed,
    /// Answers rushed.
    Rushed,
    /// Answers surprising the model more and more.
    Drifting,
}

impl FatigueKind {
    /// `name`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Slowed => "SLOWED",
            Self::Rushed => "RUSHED",
            Self::Drifting => "DRIFTING",
        }
    }
}

/// `Fatigue.MIN_ANSWERS`.
pub const FATIGUE_MIN_ANSWERS: usize = 20;
/// `Fatigue.WARM_UP`.
pub const WARM_UP: usize = 2;
/// `Fatigue.SPAN`.
pub const SPAN: usize = 10;
/// `Fatigue.PAUSE_MS`: longer is a pause, not a slow answer.
pub const PAUSE_MS: i64 = 120_000;
/// `Fatigue.SLOWER`.
pub const SLOWER: f64 = 1.6;
/// `Fatigue.FASTER`.
pub const FASTER: f64 = 0.5;
/// `Fatigue.RECENT`.
pub const RECENT: usize = 12;
/// `Fatigue.SURPRISES`.
pub const SURPRISES: usize = 3;

fn tail<T>(xs: &[T], n: usize) -> &[T] {
    &xs[xs.len().saturating_sub(n)..]
}

/// `Fatigue.read(ms, surprised)`: the session's answers in order, how long each took and whether it surprised the model;
/// none when nothing stands out or there are too few.
#[must_use]
pub fn fatigue(ms: &[Option<i64>], surprised: &[bool]) -> Option<(FatigueKind, String)> {
    if ms.len() < FATIGUE_MIN_ANSWERS {
        return None;
    }
    let times: Vec<Option<i64>> = ms[WARM_UP..].iter().map(|t| t.filter(|t| (1..=PAUSE_MS).contains(t))).collect();
    let base = median(&times[..SPAN.min(times.len())]);
    let now = median(tail(&times, SPAN));
    if let (Some(base), Some(now)) = (base, now)
        && base > 0.0
    {
        let ratio = now / base;
        if ratio >= SLOWER {
            let words = format!(
                "Your answers have slowed by {} % since the session began ({} each, now {}). A short break keeps them \
                 steady.",
                round_to_int((ratio - 1.0) * 100.0),
                secs(base),
                secs(now)
            );
            return Some((FatigueKind::Slowed, words));
        }
        if ratio <= FASTER {
            let words = format!(
                "Your answers come twice as fast as when the session began ({} each, now {}). Take each hand as it \
                 comes, or stop here.",
                secs(base),
                secs(now)
            );
            return Some((FatigueKind::Rushed, words));
        }
    }
    if surprised.len() >= FATIGUE_MIN_ANSWERS {
        let count = |xs: &[bool]| xs.iter().filter(|s| **s).count();
        let recent = count(tail(surprised, RECENT));
        let before = &surprised[..surprised.len() - RECENT];
        let rate_before = (double_of(count(before)) + 1.0) / (double_of(before.len()) + 2.0);
        if recent >= SURPRISES && double_of(recent) / double_of(RECENT) >= 2.0 * rate_before {
            let words = format!(
                "{recent} of your last {RECENT} answers surprised the model, more than earlier in the session. A short \
                 break keeps your answers steady."
            );
            return Some((FatigueKind::Drifting, words));
        }
    }
    None
}

fn round_to_int(x: f64) -> i32 {
    crate::duel::search::search_version::round_to_int(x)
}

/// The middle of the times that were kept.
fn median(times: &[Option<i64>]) -> Option<f64> {
    let mut s: Vec<i64> = times.iter().flatten().copied().collect();
    s.sort_unstable();
    let ms = |at: usize| double(i32::try_from(s[at]).expect("within a pause"));
    match s.len() {
        0 => None,
        n if n % 2 == 1 => Some(ms(n / 2)),
        n => Some(f64::midpoint(ms(n / 2 - 1), ms(n / 2))),
    }
}

fn secs(ms: f64) -> String {
    format!("{} s", double_to_string(double(round_to_int(ms / 100.0)) / 10.0))
}

/// `ReasonCounts.Bricks`: a card's bricked hands, holding it and not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bricks {
    /// Bricked, holding it.
    pub with: usize,
    /// Of.
    pub with_of: usize,
    /// Bricked, without it.
    pub without: usize,
    /// Of.
    pub without_of: usize,
}

impl Bricks {
    /// `withShare`.
    #[must_use]
    pub fn with_share(self) -> f64 {
        double_of(self.with) / double_of(self.with_of)
    }

    /// `withoutShare`.
    #[must_use]
    pub fn without_share(self) -> f64 {
        double_of(self.without) / double_of(self.without_of)
    }
}

/// `ReasonCounts.MIN_HANDS`: explained hands either side before a card's bricked share is shown.
pub const MIN_HANDS: usize = 5;

/// One stratum's reasons.
#[derive(Debug, Clone, PartialEq)]
pub struct Explained {
    /// The stratum.
    pub stratum: Stratum,
    /// The person's hands carrying any reason.
    pub hands: usize,
    /// Each tag's count, those with any.
    pub tags: Vec<(&'static str, usize)>,
    /// The cards named as deciding, the most named first.
    pub deciding: Vec<(i32, usize)>,
    rated: Vec<StoredTrial>,
}

/// `ReasonCounts`: the person's reasons, counted a stratum at a time in the order the trials came.
pub struct ReasonCounts<'c> {
    /// Each stratum with any of the person's trials.
    pub strata: Vec<Explained>,
    canon: &'c dyn Fn(i32) -> i32,
}

impl<'c> ReasonCounts<'c> {
    /// `of(trials, canon)`.
    #[must_use]
    pub fn of(trials: &[StoredTrial], canon: &'c dyn Fn(i32) -> i32) -> Self {
        let mut by: Vec<(Stratum, Vec<&StoredTrial>)> = Vec::new();
        for t in trials.iter().filter(|t| t.judge == PERSON) {
            let Some(stratum) = Stratum::ENTRIES.into_iter().find(|s| s.name() == t.stratum) else { continue };
            match by.iter_mut().find(|(s, _)| *s == stratum) {
                Some((_, list)) => list.push(t),
                None => by.push((stratum, vec![t])),
            }
        }
        let strata = by
            .into_iter()
            .map(|(stratum, list)| {
                let tagged = |tag: &str| list.iter().filter(|t| t.tags.iter().any(|g| g == tag)).count();
                let mut deciding: Vec<(i32, usize)> = Vec::new();
                for card in list.iter().filter_map(|t| t.decisive).map(canon) {
                    match deciding.iter_mut().find(|(c, _)| *c == card) {
                        Some((_, n)) => *n += 1,
                        None => deciding.push((card, 1)),
                    }
                }
                deciding.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                Explained {
                    stratum,
                    hands: list.iter().filter(|t| !t.tags.is_empty() || t.decisive.is_some()).count(),
                    tags: TAGS.iter().map(|tag| (*tag, tagged(tag))).filter(|(_, n)| *n > 0).collect(),
                    deciding,
                    rated: list.iter().filter(|t| t.kind == RATE && !t.tags.is_empty()).map(|t| (*t).clone()).collect(),
                }
            })
            .collect();
        Self { strata, canon }
    }

    fn at(&self, stratum: Stratum) -> Option<&Explained> {
        self.strata.iter().find(|e| e.stratum == stratum)
    }

    /// `bricks(card, stratum)`: none under [`MIN_HANDS`] explained hands either side.
    #[must_use]
    pub fn bricks(&self, card: i32, stratum: Stratum) -> Option<Bricks> {
        let (holding, not): (Vec<&StoredTrial>, Vec<&StoredTrial>) =
            self.at(stratum)?.rated.iter().partition(|t| opens(t, card, self.canon));
        if holding.len() < MIN_HANDS || not.len() < MIN_HANDS {
            return None;
        }
        let bricked = |ts: &[&StoredTrial]| ts.iter().filter(|t| t.tags.iter().any(|g| g == BRICKED)).count();
        Some(Bricks { with: bricked(&holding), with_of: holding.len(), without: bricked(&not), without_of: not.len() })
    }

    /// `named(card, stratum)`: how often it was named as deciding.
    #[must_use]
    pub fn named(&self, card: i32, stratum: Stratum) -> usize {
        self.at(stratum).and_then(|e| e.deciding.iter().find(|(c, _)| *c == card)).map_or(0, |(_, n)| *n)
    }

    /// `any`.
    #[must_use]
    pub fn any(&self) -> bool {
        self.strata.iter().any(|e| e.hands > 0)
    }

    /// `words(name)`: a line a stratum, for Ai.
    pub fn words(&self, name: impl Fn(i32) -> String) -> String {
        let mut said: Vec<&Explained> = self.strata.iter().filter(|e| e.hands > 0).collect();
        said.sort_by_key(|e| e.stratum.ordinal());
        let lines: Vec<String> = said
            .into_iter()
            .map(|e| {
                let mut line = format!("- {}: {} hands explained", shootout_words::stratum(e.stratum), e.hands);
                if !e.tags.is_empty() {
                    let each: Vec<String> =
                        e.tags.iter().map(|(tag, n)| format!("{} {n}", words(tag).to_lowercase())).collect();
                    line += &format!(" — {}", each.join(", "));
                }
                if !e.deciding.is_empty() {
                    let each: Vec<String> =
                        e.deciding.iter().take(3).map(|(c, n)| format!("{} ×{n}", name(*c))).collect();
                    line += &format!("; decided by {}", each.join(", "));
                }
                line
            })
            .collect();
        crate::kotlin::trim(&lines.join("\n")).to_string()
    }
}
