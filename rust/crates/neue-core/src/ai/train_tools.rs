//! `core/ai/TrainTools.kt`: the Gameplay Mapper's training, Ai's tools, and what `train_tune` makes of the settings.
//!
//! Parity lane: `ai-catalogue`; [`tuned`] is held by the calls of `fixtures/tools/training.json`.

use super::ai_tools::names_of;
use super::tool_spec::{ToolGroup, ToolSpec, schema};
use crate::ai::double_to_int;
use crate::duel::mapper::train::trainer_link::{self as train_config, TrainConfig};
use crate::json::{Element, Object};
use crate::kotlin;

const DECK: &str = "A deck's id, or 'open' for the builder's deck (the default)";

fn status() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "train_status",
        &["Gameplay Mapper's training (10, the Training tab; the desk only), read-only: whether the person switched the helper on, ", "their Python and whether torch is found (and what to install), this machine's probe and the plan in force (tier, ", "batch, engine workers, minutes a round, and whether it is the person's own), the run's step and progress, the ", "round's curves (loss, held-out objective, top-1, plateaued, diverged, overfitting), the ladder (each network's search ", "rating with its 95 % range, which is in use), the last gate's verdict with its numbers, the settings you may tune, the ", "run's log and the library's size."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn start() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "train_start",
        &["Gameplay Mapper's training: starts a round on the builder's deck, or carries a paused one on — deals hands, maps them ", "with the network in use (a quarter with none), trains on the person's computer with their own Python, exports the ", "network and puts it through the gate. Refused unless the person switched the helper on in the Training tab, which ", "only they can do. Runs in the background on page 10; train_status follows it."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn pause() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "train_pause",
        &["Gameplay Mapper's training: pauses the run between steps — while training, the trainer saves its checkpoint and stops; ", "train_start carries it on exactly where it stopped."].concat(),
        schema(|_| {}),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn tune() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "train_tune",
        &["Gameplay Mapper's training: sets the next round's training settings, each held inside its bounds (", train_config::LIMITS, "). ", "The batch, the tier, the engine workers and the minutes are the machine's plan, which the person sets: never these. ", "Read train_status's curves first: lower the learning rate when a round diverged, add epochs when it was still falling, ", "raise weight decay when it overfit. Each change is written to the run's log as yours."].concat(),
        schema(|b| {
            b.number("lr", "The learning rate", false);
            b.integer("epochs", "Passes over the records a round", false, Some(1), Some(50));
            b.number("weight_decay", "AdamW's weight decay", false);
            b.integer("warmup_steps", "Steps of linear warmup", false, Some(0), Some(10_000));
            b.number("value_weight", "The value loss's weight against the policy's", false);
            b.number("policy_weight", "The policy loss's weight", false);
            b.number("val_fraction", "The share of hands held out to validate on", false);
            b.integer("seed", "The training's seed", false, None, None);
            b.string("why", "One line: what the curves showed", false);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn gate() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "train_gate",
        &["Gameplay Mapper's training: judges the newest candidate network waiting at the gate on the held-out hands — front ", "recall at the gate's one budget against the network in use, each value head against it, the person's confirmed ", "boards, a sign test with 5 % shared among every candidate since the last promotion. Promotes only on a pass; a ", "candidate that fails stays a file. A round ends at the gate by itself: this is for one paused before it."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn held_out() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "eval_heldout",
        &["Gameplay Mapper's training, read-only: what the held-out hands say, in aggregate only — how many there are and at what ", "budget, the hand-written order's front recall, and each judged network's mean recall, wins and losses and value ", "error beside what it was judged against. Never a hand or a board of them: held out is held out from you too."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

/// `TrainTools.tuned(base, input)`: `base` with what `input` gives, inside its bounds, and what was given that is no number. The
/// batch and the minutes stay `base`'s: they are the machine's plan.
#[must_use]
pub fn tuned(base: &TrainConfig, input: &Object) -> (TrainConfig, Vec<String>) {
    let mut problems = Vec::new();
    let mut number = |key: &str| {
        let words = match input.get(key)? {
            Element::Null => "null",
            value => value.content()?,
        };
        let number = kotlin::to_double_or_null(words);
        if number.is_none() {
            problems.push(format!("{key} is not a number."));
        }
        number
    };
    let next = TrainConfig {
        lr: number("lr").unwrap_or(base.lr),
        epochs: number("epochs").map_or(base.epochs, double_to_int),
        weight_decay: number("weight_decay").unwrap_or(base.weight_decay),
        warmup_steps: number("warmup_steps").map_or(base.warmup_steps, double_to_int),
        value_weight: number("value_weight").unwrap_or(base.value_weight),
        policy_weight: number("policy_weight").unwrap_or(base.policy_weight),
        val_fraction: number("val_fraction").unwrap_or(base.val_fraction),
        seed: input.get("seed").and_then(Element::content).and_then(kotlin::to_long_or_null).unwrap_or(base.seed),
        ..base.clone()
    };
    (next.bounded(), problems)
}

/// `TrainTools.all`.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![status(), start(), pause(), tune(), gate(), held_out()]
}

/// `TrainTools.reading`: the tools that only read.
#[must_use]
pub fn reading() -> Vec<String> {
    names_of(&[status(), held_out()])
}
