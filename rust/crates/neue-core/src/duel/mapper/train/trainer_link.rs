//! `core/duel/mapper/train/TrainerLink.kt`: the app's side of the trainer's process: the settings it is begun with, held
//! inside bounds nobody can ask past, and the lines it prints, read into the curves the page draws.
//!
//! Parity lane: `train-words`.
#![allow(clippy::many_single_char_names)]

use super::train_gate::within;
use crate::ai;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx_class;

/// `TrainConfig.LIMITS`: the bounds in words.
pub const LIMITS: &str = "lr 1e-6–1e-2, batch 8–1024, epochs 1–50, weight decay 0–0.3, warmup 0–10,000 steps, value and policy weights 0–10, at most 24 hours a round, validation 5–50 %.";

kotlinx_class! {
    /// `TrainConfig`: a round's settings.
    #[derive(Debug, Clone, PartialEq)]
    pub struct TrainConfig {
        /// The learning rate.
        "lr" => pub lr: f64 = 3e-4,
        /// The batch.
        "batch" => pub batch: i32 = 128,
        /// Times through the records.
        "epochs" => pub epochs: i32 = 4,
        /// The weight decay.
        "weightDecay" => pub weight_decay: f64 = 0.01,
        /// Steps before the rate is whole.
        "warmupSteps" => pub warmup_steps: i32 = 200,
        /// What the value's loss counts.
        "valueWeight" => pub value_weight: f64 = 1.0,
        /// What the policy's loss counts.
        "policyWeight" => pub policy_weight: f64 = 1.0,
        /// The seed.
        "seed" => pub seed: i64 = 1,
        /// The minutes a round may take.
        "maxMinutes" => pub max_minutes: i32 = 30,
        /// The share of hands held out to validate on.
        "valFraction" => pub val_fraction: f64 = 0.1,
    }
}

impl Default for TrainConfig {
    fn default() -> Self {
        crate::kotlinx::constant("{}")
    }
}

impl TrainConfig {
    /// `bounded()`: every field inside [`LIMITS`]; a number that is none is the default.
    #[must_use]
    pub fn bounded(&self) -> Self {
        let d = Self::default();
        let inside = |x: f64, lo: f64, hi: f64, default: f64| if x.is_finite() { within(x, lo, hi) } else { default };
        Self {
            lr: inside(self.lr, 1e-6, 1e-2, d.lr),
            batch: self.batch.clamp(8, 1024),
            epochs: self.epochs.clamp(1, 50),
            weight_decay: inside(self.weight_decay, 0.0, 0.3, d.weight_decay),
            warmup_steps: self.warmup_steps.clamp(0, 10_000),
            value_weight: inside(self.value_weight, 0.0, 10.0, d.value_weight),
            policy_weight: inside(self.policy_weight, 0.0, 10.0, d.policy_weight),
            seed: self.seed,
            max_minutes: self.max_minutes.clamp(1, 24 * 60),
            val_fraction: inside(self.val_fraction, 0.05, 0.5, d.val_fraction),
        }
    }

    /// `json()`: the trainer's `--config`.
    #[must_use]
    pub fn json(&self) -> String {
        let c = self.bounded();
        let double = |x: f64| Element::literal(kotlin::double_to_string(x));
        let whole = |x: i64| Element::literal(x.to_string());
        let mut out = Object::default();
        for (key, value) in [
            ("lr", double(c.lr)),
            ("batch", whole(c.batch.into())),
            ("epochs", whole(c.epochs.into())),
            ("weight_decay", double(c.weight_decay)),
            ("warmup_steps", whole(c.warmup_steps.into())),
            ("value_weight", double(c.value_weight)),
            ("policy_weight", double(c.policy_weight)),
            ("seed", whole(c.seed)),
            ("max_minutes", whole(c.max_minutes.into())),
            ("val_fraction", double(c.val_fraction)),
        ] {
            out.put(key, value);
        }
        json::to_text(&Element::Object(out))
    }
}

/// `TrainEvent.Step`.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The step.
    pub step: i32,
    /// The loss.
    pub loss: f64,
    /// The policy's.
    pub policy_loss: f64,
    /// The value's.
    pub value_loss: f64,
    /// The learning rate.
    pub lr: f64,
    /// Steps a second.
    pub steps_per_second: f64,
}

/// `TrainEvent.Eval`: an evaluation on the hands held out of the training.
#[derive(Debug, Clone, PartialEq)]
pub struct Eval {
    /// The step.
    pub step: i32,
    /// The loss by the round's own weights.
    pub val_loss: f64,
    /// How often its first move is the best.
    pub top1: f64,
    /// Each head's error, in its own units.
    pub value_error: Vec<(String, f64)>,
    /// What rounds are compared on: its weights fixed when training began.
    pub objective: f64,
    /// Each head's error from predicting its mean.
    pub baseline: Vec<(String, f64)>,
    /// False when nothing was held out, and these are the training's own numbers.
    pub held_out: bool,
}

/// `TrainEvent.Done`: the round ended and saved its checkpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// The checkpoint.
    pub checkpoint: String,
    /// It ran its epochs.
    pub finished: bool,
    /// It was paused, or ran out of minutes.
    pub stopped: bool,
}

/// `TrainEvent`: a line the trainer printed.
#[derive(Debug, Clone, PartialEq)]
pub enum TrainEvent {
    /// `Start`: a round began on this many records, of this tier, with these refused.
    Start {
        /// The tier.
        tier: String,
        /// The records read.
        records: i32,
        /// Those refused.
        skipped: i32,
    },
    /// `Step`.
    Step(Step),
    /// `Eval`.
    Eval(Eval),
    /// `Done`.
    Done(Done),
    /// `Failed`, and why.
    Failed(String),
    /// `Other`: no event this side reads, kept for the log and never acted on.
    Other(String),
}

/// `(e as? JsonPrimitive)?.doubleOrNull`.
fn double(e: Option<&Element>) -> Option<f64> {
    e.and_then(Element::content).and_then(kotlin::to_double_or_null)
}

/// `(e as? JsonPrimitive)?.booleanOrNull`.
pub(super) fn boolean(e: Option<&Element>) -> Option<bool> {
    let text = e?.content()?;
    [true, false].into_iter().find(|b| text.eq_ignore_ascii_case(if *b { "true" } else { "false" }))
}

/// A quoted text's, empty for anything else.
pub(super) fn string<'a>(o: &'a Object, key: &str) -> &'a str {
    match o.get(key) {
        Some(Element::Primitive { content, is_string: true }) => content,
        _ => "",
    }
}

impl TrainEvent {
    /// `TrainEvent.parse(line)`.
    #[must_use]
    pub fn parse(line: &str) -> Self {
        let other = || Self::Other(line.to_string());
        let Ok(Element::Object(o)) = json::parse_strict(kotlin::trim(line)) else { return other() };
        // A member of a population speaks for itself alone.
        if o.get("member").is_some() {
            return other();
        }
        let d = |key: &str| double(o.get(key)).unwrap_or(0.0);
        let i = |key: &str| o.get(key).and_then(Element::int_or_null).unwrap_or(0);
        let s = |key: &str| string(&o, key).to_string();
        let b = |key: &str, default: bool| boolean(o.get(key)).unwrap_or(default);
        let m = |key: &str| -> Vec<(String, f64)> {
            let of = o.get(key).and_then(Element::as_object);
            let entries = of.iter().flat_map(|of| of.entries());
            entries.filter_map(|(k, v)| Some((k.to_string(), double(Some(v))?))).collect()
        };
        match string(&o, "event") {
            "start" => Self::Start {
                tier: s("tier"),
                records: i("records_train").wrapping_add(i("records_val")),
                skipped: i("skipped"),
            },
            "step" => Self::Step(Step {
                step: i("step"),
                loss: d("loss"),
                policy_loss: d("policy_loss"),
                value_loss: d("value_loss"),
                lr: d("lr"),
                steps_per_second: d("steps_per_s"),
            }),
            "eval" => Self::Eval(Eval {
                step: i("step"),
                val_loss: d("val_loss"),
                top1: d("val_policy_top1"),
                value_error: m("val_value_mae"),
                objective: double(o.get("val_objective")).unwrap_or_else(|| d("val_loss")),
                baseline: m("val_value_baseline_mae"),
                held_out: string(&o, "split") != "train",
            }),
            "done" => Self::Done(Done {
                checkpoint: s("checkpoint"),
                finished: b("finished", true),
                stopped: b("stopped", false),
            }),
            "error" => Self::Failed(if kotlin::is_blank(string(&o, "error")) { s("message") } else { s("error") }),
            _ => other(),
        }
    }
}

/// `TrainCurves`: a round's curves as its lines come.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrainCurves {
    /// Every step.
    pub steps: Vec<Step>,
    /// Every evaluation on held-out hands.
    pub evals: Vec<Eval>,
    /// How it ended.
    pub done: Option<Done>,
    /// Why it failed.
    pub failed: Option<String>,
}

impl TrainCurves {
    /// `add(e)`.
    pub fn add(&mut self, e: TrainEvent) {
        match e {
            TrainEvent::Step(step) => self.steps.push(step),
            TrainEvent::Eval(eval) if eval.held_out => self.evals.push(eval),
            TrainEvent::Done(done) => self.done = Some(done),
            TrainEvent::Failed(why) => self.failed = Some(why),
            _ => {}
        }
    }

    fn finite(&self) -> Vec<&Eval> {
        self.evals.iter().filter(|e| e.objective.is_finite()).collect()
    }

    /// `plateaued(window)`: the last evaluations are no better than the best before them.
    #[must_use]
    pub fn plateaued(&self, window: usize) -> bool {
        let e = self.finite();
        if e.len() <= window {
            return false;
        }
        let least = |of: &[&Eval]| of.iter().map(|e| e.objective).fold(f64::INFINITY, f64::min);
        let (before, recent) = e.split_at(e.len() - window);
        least(recent) >= least(before) - 1e-6
    }

    /// `diverged()`: a number went bad.
    #[must_use]
    pub fn diverged(&self) -> bool {
        self.evals.iter().any(|e| !e.objective.is_finite()) || self.steps.iter().any(|s| !s.loss.is_finite())
    }

    /// `overfitting(window)`: the training's loss falls while the held-out objective rises.
    #[must_use]
    pub fn overfitting(&self, window: usize) -> bool {
        let all = self.finite();
        if all.len() < window + 1 {
            return false;
        }
        let e = &all[all.len() - window - 1..];
        let rising = e.windows(2).all(|p| p[1].objective > p[0].objective);
        let (first, last) = (e[0].step, e[window].step);
        let within: Vec<&Step> = self.steps.iter().filter(|s| s.step >= first && s.step <= last).collect();
        let falling = matches!(within.as_slice(), [one, .., end] if end.loss < one.loss);
        rising && falling
    }
}

/// `text.take(n)` of what a process printed.
pub(super) fn cut(text: &str) -> String {
    ai::take(kotlin::trim(text), 300)
}
