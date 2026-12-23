//! `core/duel/mapper/train/TrainWords.kt`: the training in words, for the page and for Ai's `train_status` and
//! `eval_heldout`: of the held-out hands only what they say together, never a hand or a board.
//!
//! Parity lane: `train-words`.

use super::gate_set::GateSet;
use super::hardware_plan::{self, HardwarePlan, HardwareProbe};
use super::train_gate::{self, BASE};
use super::train_ladder::{GateRecord, TrainLadder};
use super::trainer_link::{TrainCurves, boolean};
use crate::ai::{self, round_to_int};
use crate::duel::effects::goldfish::words;
use crate::json;
use crate::kotlin;
use crate::stored::generated::MapperTrainPrefs;

/// `TrainWords.INSTALL`: what installs what the trainer needs.
pub const INSTALL: &str = "pip install torch numpy onnx onnxruntime";
/// `TrainWords.MODULES`.
pub const MODULES: &[&str] = &["torch", "numpy", "onnx", "onnxruntime"];
/// `TrainWords.CHECK`: what asks the person's Python for each of them.
pub const CHECK: &str = "import importlib.util as u, json; print(json.dumps({m: u.find_spec(m) is not None for m in ['torch','numpy','onnx','onnxruntime']}))";

/// `MapperTrainPrefs.plan(cores)`: the plan in force: the person's, else the probe's, else the smallest on the CPU.
#[must_use]
pub fn plan_in_force(prefs: &MapperTrainPrefs, cores: i32) -> HardwarePlan {
    if let Some(plan) = &prefs.plan {
        return HardwarePlan { personal: true, ..plan.clone() };
    }
    if let Some(probe) = &prefs.probe {
        return hardware_plan::of(probe, probe.cpu_cores);
    }
    let bare = HardwareProbe { cpu_cores: cores, ..crate::kotlinx::constant("{}") };
    HardwarePlan { why: "Not probed yet: tier S, as on the CPU.".to_string(), ..hardware_plan::of(&bare, cores) }
}

/// `TrainWords.missingOf(text)`: the modules missing, by what [`CHECK`] printed; none when it printed something else.
#[must_use]
pub fn missing_of(text: &str) -> Option<Vec<&'static str>> {
    let line = kotlin::lines(kotlin::trim(text)).into_iter().rfind(|l| !kotlin::is_blank(l))?;
    let read = json::parse_strict(line).ok()?;
    let o = read.as_object()?;
    Some(MODULES.iter().copied().filter(|m| boolean(o.get(m)) != Some(true)).collect())
}

/// `TrainWords.missing(modules)`.
#[must_use]
pub fn missing(modules: &[&str]) -> String {
    if modules.is_empty() { String::new() } else { format!("{} not found — {INSTALL}", modules.join(", ")) }
}

/// `TrainWords.probe(p)`.
#[must_use]
pub fn probe(p: &HardwareProbe) -> String {
    let name = if kotlin::is_blank(&p.device_name) { String::new() } else { format!(": {}", p.device_name) };
    let of = if hardware_plan::gpu(p) && p.device != "mps" { "video memory" } else { "memory" };
    let gib = tenths(ai::long_to_double(p.memory_bytes) / 1_073_741_824.0);
    let torch = if kotlin::is_blank(&p.torch) { String::new() } else { format!(" (torch {})", p.torch) };
    format!(
        "{}{name}, {gib} GiB of {of}, {} cores, {} steps a second at tier S{torch}",
        kotlin::uppercase(&p.device),
        p.cpu_cores,
        tenths(p.steps_per_s)
    )
}

/// `TrainWords.plan(p)`.
#[must_use]
pub fn plan(p: &HardwarePlan) -> String {
    format!(
        "Tier {}, batch {}, {} engine worker{}, {} minutes a round{}{}",
        p.tier.serial_name(),
        p.batch,
        p.workers,
        if p.workers == 1 { "" } else { "s" },
        p.minutes,
        if p.mixed { ", mixed precision" } else { "" },
        if p.personal { " — yours." } else { " — the probe's." }
    )
}

/// `TrainWords.curves(c)`: the newest step, the newest evaluation, and what they say of the round.
#[must_use]
pub fn curves(c: &TrainCurves) -> String {
    let Some(s) = c.steps.last() else { return "No training step yet.".to_string() };
    let mut out = format!(
        "Step {}: loss {} (policy {}, value {}), {} steps a second.",
        s.step,
        thousandths(s.loss),
        thousandths(s.policy_loss),
        thousandths(s.value_loss),
        tenths(s.steps_per_second)
    );
    if let Some(e) = c.evals.last() {
        let (objective, top) = (thousandths(e.objective), percent(e.top1));
        out.push_str(&format!(" Held out: objective {objective}, the best move top-1 {top}."));
        let worse = |(h, v): &&(String, f64)| train_gate::of(&e.baseline, h).is_some_and(|mean| *v > mean);
        let worse: Vec<&str> = e.value_error.iter().filter(worse).map(|(h, _)| h.as_str()).collect();
        if !worse.is_empty() {
            out.push_str(&format!(" Worse than predicting the mean: {}.", worse.join(", ")));
        }
    }
    if c.diverged() {
        out.push_str(" A number went bad: the round diverged (lower the learning rate).");
    } else if c.overfitting(WINDOW) {
        out.push_str(" Overfitting: the training loss falls while the held-out objective rises.");
    } else if c.plateaued(WINDOW) {
        out.push_str(" The held-out objective has stopped falling.");
    }
    if let Some(why) = &c.failed {
        out.push_str(&format!(" Failed: {why}"));
    }
    out
}

/// The evaluations a trend is read over.
const WINDOW: usize = 3;

fn order_or_network(against: i32) -> String {
    if against == 0 { "the hand-written order".to_string() } else { format!("network {against}") }
}

/// `TrainWords.gate(r)`: a verdict with every number it read.
#[must_use]
pub fn gate(r: &GateRecord) -> String {
    let p = if r.p < 0.001 { "< 0.001".to_string() } else { thousandths(r.p) };
    let mut out = format!(
        "Network {}{} the gate against {}: more of the front on {} held-out hands, less on {}, as much on {} (p {p}, needed below {}: attempt {} since the last promotion, its share of a 5 % spread over every attempt, so trying again never buys a pass). ",
        r.candidate,
        if r.promote { " passed" } else { " did not pass" },
        order_or_network(r.against),
        r.wins,
        r.losses,
        r.ties,
        train_gate::percent(r.bar),
        r.attempts
    );
    out.push_str(&format!(
        "Front recall {} against {} at {} engine moves a hand; search rating {} ({} to {}). ",
        thousandths(r.recall),
        thousandths(r.against_recall),
        words::count(r.budget),
        signed(r.elo),
        signed(r.elo_low),
        signed(r.elo_high)
    ));
    if !r.value_error.0.is_empty() {
        let error = |(h, v): &(String, f64)| {
            let other = train_gate::of(&r.against_error.0, h).unwrap_or(f64::NAN);
            format!("{h} {} ({})", thousandths(*v), thousandths(other))
        };
        let errors: Vec<String> = r.value_error.0.iter().map(error).collect();
        out.push_str(&format!("Value error: {}. ", errors.join(", ")));
    }
    if r.regressed > 0 {
        out.push_str(&format!("{} confirmed boards lost. ", r.regressed));
    }
    out + &r.why
}

/// `TrainWords.ladder(l)`.
#[must_use]
pub fn ladder(l: &TrainLadder) -> String {
    let base = round_to_int(BASE);
    if l.versions.is_empty() {
        return format!("No network yet: the hand-written order (version 0, rating {base}) is in use.");
    }
    let mut out =
        format!("Version 0, the hand-written order: {base}{}", if l.in_use == 0 { " — in use." } else { "." });
    let mut versions: Vec<_> = l.versions.iter().collect();
    versions.sort_by_key(|v| v.version);
    for v in versions {
        let tier = if kotlin::is_blank(&v.tier) { "?" } else { &v.tier };
        let rated = v.rated.as_ref().map_or_else(
            || "not judged yet".to_string(),
            |r| format!("{} ({}–{})", round_to_int(r.elo), round_to_int(r.low), round_to_int(r.high)),
        );
        let end = if v.version == l.in_use {
            " — in use"
        } else if v.rated.is_some() && !v.promoted {
            " — failed the gate, kept as a file"
        } else {
            ""
        };
        out.push_str(&format!("\nNetwork {} (tier {tier}, round {}): {rated}{end}", v.version, v.round));
    }
    if l.attempts > 0 {
        let s = if l.attempts == 1 { "" } else { "s" };
        out.push_str(&format!("\n{} candidate{s} tried since the last promotion.", l.attempts));
    }
    out
}

fn average(of: &[(String, f64)]) -> Option<f64> {
    (!of.is_empty()).then(|| of.iter().fold(0.0, |sum, (_, x)| sum + x) / ai::count(of.len()))
}

/// `TrainWords.heldOut(l, set)`.
#[must_use]
pub fn held_out(l: &TrainLadder, set: Option<&GateSet>) -> String {
    let Some(set) = set else {
        return "The held-out hands are not mapped yet: the first round maps them.".to_string();
    };
    let first = set.hands.iter().filter(|g| g.deal.first).count();
    let bare = average(&set.bare()).filter(|x| x.is_finite()).unwrap_or(0.0);
    let mut out = format!(
        "{} held-out hands ({first} going first, {} second), dealt from a seed no round uses and never written as training records; each mapped at {} engine moves. The hand-written order's front recall: {}.",
        set.hands.len(),
        set.hands.len() - first,
        words::count(set.budget),
        thousandths(bare)
    );
    for g in &l.gates[l.gates.len().saturating_sub(6)..] {
        let against = if g.against == 0 { "hand-written".to_string() } else { format!("network {}", g.against) };
        out.push_str(&format!(
            "\nNetwork {}: recall {} against {} ({against}), {} better, {} worse, {} level",
            g.candidate,
            thousandths(g.recall),
            thousandths(g.against_recall),
            g.wins,
            g.losses,
            g.ties
        ));
        if let Some(mean) = average(&g.value_error.0) {
            let other = average(&g.against_error.0).map(|x| format!(" (against {})", thousandths(x)));
            out.push_str(&format!(
                "; value error {} a head on average{}",
                thousandths(mean),
                other.unwrap_or_default()
            ));
        }
        out.push_str(if g.promote { "; promoted." } else { "; not promoted." });
    }
    out
}

/// Rounded to a part of one, `—` for a number that is none.
fn rounded(x: f64, parts: f64) -> String {
    if x.is_finite() { kotlin::double_to_string(f64::from(round_to_int(x * parts)) / parts) } else { "—".to_string() }
}

fn tenths(x: f64) -> String {
    rounded(x, 10.0)
}

fn thousandths(x: f64) -> String {
    rounded(x, 1000.0)
}

fn percent(x: f64) -> String {
    if x.is_finite() { format!("{} %", round_to_int(x * 100.0)) } else { "—".to_string() }
}

fn signed(x: f64) -> String {
    if x.is_finite() {
        format!("{}{}", if x >= 0.0 { "+" } else { "−" }, round_to_int(x.abs()))
    } else {
        "—".to_string()
    }
}
