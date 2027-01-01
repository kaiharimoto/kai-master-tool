//! `desk_lab` (`operator/OperatorLab.kt`): Claude at the desk's one door into the lab. What it never does is the lab's law and is
//! not here to do: the person's pick, the budget and their yes to trials are Settings' alone, and a verdict is blind: the arms of
//! a pair are named only once Claude's verdict on it is kept, and once Claude has read a trial's measures it judges that trial
//! no more.

use neue_core::ai::lab::lab_desk::{self, Command};
use neue_core::ai::lab::lab_log::VariantDecision;
use neue_core::ai::lab::lab_trial::TrialPlan;
use neue_core::ai::lab::{lab_budget, lab_judge};
use neue_core::ai::questions::reading;
use neue_core::ai::web::untrusted;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::operator::operator_files;

use super::Labs;
use crate::library::{day, fixed};
use crate::shell::App;

/// The most of what somebody wrote of a trial, in a line.
const SAID: usize = 400;

/// What `input` came to, and an error where it was refused, in words. Done on the window's thread.
///
/// # Errors
///
/// It is not one of the lab's, or the lab refuses it.
pub fn run(app: &mut App, input: &Object) -> Result<String, String> {
    if app.android {
        return Err("The harness lab is the desk's alone.".into());
    }
    let command = lab_desk::read(input)?;
    app.with(|labs: &mut Labs, app| match command {
        Command::Status => Ok(status(labs, app)),
        Command::Variants => Ok(variants(labs)),
        Command::WriteVariant(text) => {
            let kept = labs.save_variant(app, &text).map_err(|why| format!("Not kept: {why}"))?;
            Ok(format!("Kept variant {}.", kept.id))
        }
        Command::Trials => Ok(Some(trials(labs, app)).filter(|t| !t.is_empty()).unwrap_or("No trials yet.".into())),
        Command::Make(plan) => {
            let made = labs.make(app, &plan).map_err(|why| format!("Not made: {why}"))?;
            Ok(told(&made, app.settings().lab.allowed))
        }
        Command::Start(trial) => {
            labs.start(app, &trial)?;
            Ok(format!(
                "Started trial {trial}: its runs go one at a time, in the background. status says where it is."
            ))
        }
        Command::Stop if !labs.runs() => Ok("Nothing of the lab is running.".into()),
        Command::Stop => {
            labs.stop();
            let kept = "the run under way is kept as stopped, and the trial carries on from its next run when started again";
            Ok(format!("Stopped: {kept}."))
        }
        Command::Results { trial, unblind, offset } => results(labs, &trial, unblind, offset),
        Command::JudgeNext { trial, offset } => judge_next(labs, &trial, offset),
        Command::Judge { trial, pair, ask, teaches, reads, why } => {
            judge(labs, &trial, (pair, ask), (&teaches, &reads), &why)
        }
        Command::Decide { trial, variant, decision, evidence } => {
            let said = format!("{decision} {variant}, on trial {trial}");
            let by = lab_desk::BY.to_string();
            let decided = VariantDecision { at: 0, variant, decision, trial, evidence, by, kai_picked: false };
            labs.decide(&decided).map_err(|why| format!("Not written: {why}"))?;
            Ok(format!(
                "Written down for the owner: {said}. Shipping it is a change to the app's code, with its own tests and release, never a variant file loaded."
            ))
        }
    })
}

fn told(p: &TrialPlan, allowed: bool) -> String {
    let next = if allowed {
        "start runs it."
    } else {
        "It runs once the owner allows trials: Settings \u{203a} Assistant \u{203a} Runs & usage \u{203a} Allow trials."
    };
    format!(
        "Made trial {}: {}, {} pairs, {}, brief {}, on {} ({}); its snapshot of {} is taken. {next}",
        p.id,
        p.arms.join(" against "),
        p.repeats,
        p.intensity,
        p.brief,
        p.connection,
        p.model,
        reading::quote(&p.deck_name, SAID)
    )
}

fn status(labs: &Labs, app: &App) -> String {
    let yes = app.settings().lab.allowed;
    let allows = if yes { "The owner allows trials on this computer." } else { lab_budget::NOT_ALLOWED };
    format!("{}\n{allows}", labs.status(app))
}

fn variants(labs: &Labs) -> String {
    let one = |v: neue_core::ai::lab::harness_variant::HarnessVariant| {
        let gap =
            if kotlin::is_blank(&v.gap) { String::new() } else { format!(" \u{b7} {}", reading::quote(&v.gap, SAID)) };
        let shipped = if v.is_baseline() { " \u{b7} the shipped harness" } else { "" };
        let note =
            if kotlin::is_blank(&v.note) { String::new() } else { format!("\n  {}", reading::quote(&v.note, SAID)) };
        format!("{}{gap}{shipped}{note}", v.id)
    };
    labs.variants().into_iter().map(one).collect::<Vec<_>>().join("\n")
}

fn trials(labs: &Labs, app: &App) -> String {
    let one = |t: TrialPlan| {
        let made = if t.created > 0 { day(t.created + (app.zone)(t.created)) } else { "?".to_string() };
        let counted = labs.made(&t.id).iter().filter(|(run, _)| run.counts()).count();
        format!(
            "{} \u{b7} {} \u{b7} {} pairs \u{b7} {} \u{b7} brief {} \u{b7} made {made} \u{b7} {counted} of {} runs counted \u{b7} {} pairs for the owner \u{b7} {}",
            t.id,
            t.arms.join(" against "),
            t.repeats,
            t.intensity,
            t.brief,
            t.repeats * 2,
            labs.to_pick(&t.id).len(),
            reading::quote(&t.why, SAID)
        )
    };
    labs.trials().into_iter().map(one).collect::<Vec<_>>().join("\n")
}

fn known(labs: &Labs, trial: &str) -> Result<(), String> {
    let there = labs.trials().iter().any(|t| t.id == trial);
    there.then_some(()).ok_or_else(|| format!("No trial {trial}."))
}

/// A trial's reading and its runs. Read while Claude's blind readings are owed only when it gives them up.
fn results(labs: &Labs, trial: &str, unblind: bool, offset: i32) -> Result<String, String> {
    known(labs, trial)?;
    let owed = || lab_desk::blind_refusal(&labs.events(), trial).is_none() && labs.operator_next(trial).is_some();
    if !unblind && owed() {
        return Err(format!(
            "Your blind readings of trial {trial} are still owed: judge them first (judge_next), or pass unblind: true to read the measures now and give up judging this trial."
        ));
    }
    labs.seen(trial);
    let nothing = || vec!["No reading yet: no pair has both its runs.".to_string()];
    let mut lines = labs.reading(trial).map_or_else(nothing, |reading| reading.words());
    lines.extend([String::new(), "Runs:".into()]);
    for (r, m) in labs.made(trial) {
        let why = if kotlin::is_blank(&r.why) {
            String::new()
        } else {
            format!(" \u{2014} {}", reading::quote(&r.why, SAID))
        };
        let dollars = r.cents.map_or("?".to_string(), |cents| fixed(cents / 100.0, 2));
        let first = if r.first_chapter_round > 0 { r.first_chapter_round.to_string() } else { "\u{2014}".into() };
        lines.push(format!(
            "{:0>2} {} (pair {}): {}{why} \u{b7} {} rounds \u{b7} {} tokens \u{b7} {dollars} dollars \u{b7} first chapter in round {first} \u{b7} {} chapters",
            r.seq.to_string(),
            r.arm,
            r.pair,
            r.end,
            r.rounds,
            lab_budget::tokens(&r.usage),
            m.map_or(0, |m| m.chapters_written)
        ));
    }
    Ok(operator_files::page(kotlin::trim(&lines.join("\n")), offset, "offset"))
}

/// The next pair owed, as two books by side alone.
fn judge_next(labs: &Labs, trial: &str, offset: i32) -> Result<String, String> {
    known(labs, trial)?;
    if let Some(why) = lab_desk::blind_refusal(&labs.events(), trial) {
        return Err(why);
    }
    let Some(owed) = labs.operator_next(trial) else {
        return Ok(format!(
            "Nothing owed on trial {trial}: every counted pair has both your readings, or no pair has both its runs yet."
        ));
    };
    let (pair, ask) = (owed.pair, owed.ask);
    let asked = lab_judge::INSTRUCTIONS.split("Answer with one line").next().unwrap_or_default();
    let mut lines = vec![
        format!(
            "Trial {trial}, pair {pair}, reading {ask} of 2. Which book teaches better, and which reads better? Answer with judge (pair {pair}, ask {ask}, teaches and reads each left, right or tie, and why). Sides only: which arm wrote which is said once your verdict is kept."
        ),
        String::new(),
        asked.to_string(),
        format!("The deck \u{2014} Main: {}", owed.deck.main.join(", ")),
    ];
    for (called, cards) in [("Extra", &owed.deck.extra), ("Side", &owed.deck.side)] {
        if !cards.is_empty() {
            lines.push(format!("{called}: {}", cards.join(", ")));
        }
    }
    // Two books of Ai's writing, and never the app's word.
    let [left, right] = [("left", &owed.left), ("right", &owed.right)]
        .map(|(side, book)| untrusted::wrap(&format!("the {side} book"), book));
    let books = ["", "===== LEFT =====", &left, "", "===== RIGHT =====", &right];
    lines.extend(books.map(String::from));
    Ok(operator_files::page(&lines.join("\n"), offset, "offset"))
}

fn judge(
    labs: &Labs,
    trial: &str,
    (pair, ask): (i32, i32),
    (teaches, reads): (&str, &str),
    why: &str,
) -> Result<String, String> {
    if let Some(why) = lab_desk::blind_refusal(&labs.events(), trial) {
        return Err(why);
    }
    let owed = labs.operator_next(trial).map(|owed| (owed.pair, owed.ask));
    if owed != Some((pair, ask)) {
        let owed = owed.map_or("none".into(), |(pair, ask)| format!("pair {pair}, ask {ask}"));
        return Err(format!("The reading owed is {owed}: judge what judge_next handed over, in its order."));
    }
    let (left, right) = labs.operator_verdict(trial, (pair, ask), (teaches, reads), why)?;
    Ok(format!("Kept, never to change. Left was {left}, Right was {right}."))
}
