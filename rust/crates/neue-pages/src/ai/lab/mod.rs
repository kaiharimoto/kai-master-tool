//! The harness lab on screen (`ai/lab`, `docs/harness/LAB.md`): what it has spent and the trials whose books wait for the
//! person's pick, read from its own folder away from the window. The lab's budget and a pick are the person's alone: only
//! Settings and [`pick`] write either, and no tool or action of Ai's reaches them. Running a trial is not here yet.

pub mod pick;

use neue_core::ai::lab::lab_budget::{self, Day};
use neue_core::ai::lab::lab_judge::{self, Pick};
use neue_core::ai::lab::lab_log::{self, LabEvent, LabKept, standing};
use neue_core::ai::lab::lab_snapshot::LabSnapshot;
use neue_core::ai::lab::lab_start;
use neue_core::ai::lab::lab_trial::{LabPaths, RunRecord, TrialPlan};
use neue_core::ai::report::book::guide_book;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Typed};
use neue_core::prep::prep_plan;
use neue_profile::DataRoot;

use crate::ai::stored;
use crate::shell::{App, Held};
use crate::work::{Came, Work};

/// A chapter of a book the person chose, which their guide may take.
pub struct Offer {
    /// The run that wrote it, by its folder.
    pub run: String,
    /// Its title.
    pub title: String,
    /// Whether it stands kept in the guide.
    pub kept: bool,
}

/// A trial, as far as the person is asked about it.
pub struct Trial {
    /// Its name.
    pub id: String,
    /// The two ways it tries.
    pub arms: Vec<String>,
    /// What it is for.
    pub why: String,
    /// The pairs still to pick, each with its two runs on the sides the trial's seed gives.
    pub open: Vec<Pick>,
    /// The chapters of the books chosen.
    pub offers: Vec<Offer>,
}

/// What was read of the lab's folder.
#[derive(Default)]
struct Found {
    day: Day,
    trials: Vec<Trial>,
}

/// The lab, as it was last read.
#[derive(Default)]
pub struct Lab {
    /// What it has spent, today and in all.
    pub day: Day,
    /// Every trial, by its name.
    pub trials: Vec<Trial>,
    /// The last line it said.
    pub said: String,
    reading: Option<Work<Found>>,
}

impl Held for Lab {
    fn make(_: &App) -> Self {
        Lab::default()
    }
}

fn at(path: &str) -> String {
    format!("{}/{path}", LabPaths::FOLDER)
}

fn words(root: &DataRoot, path: &str) -> Option<String> {
    String::from_utf8(root.read(&at(path)).ok()?).ok()
}

fn read<T: Typed>(root: &DataRoot, path: &str) -> Option<T> {
    kotlinx::decode(&words(root, path)?, &LabPaths::JSON).ok()
}

/// The folders in `path`, by their names.
fn folders(root: &DataRoot, path: &str) -> Vec<String> {
    let mut all = root.list(&at(path)).unwrap_or_default();
    all.sort_unstable();
    all
}

/// A run's folder.
fn named(run: &RunRecord) -> String {
    format!("{:02}-{}", run.seq, run.arm)
}

fn picks(root: &DataRoot, trial: &str) -> Vec<Pick> {
    read(root, &LabPaths::picks(trial)).unwrap_or_default()
}

/// The pairs of `plan` not yet picked (`toPick`), each once both its runs count.
fn to_pick(plan: &TrialPlan, runs: &[RunRecord], picks: &[Pick]) -> Vec<Pick> {
    let [one, two, ..] = &plan.arms[..] else { return Vec::new() };
    let picked = |pair: i32| picks.iter().any(|p| p.pair == pair && p.chosen.is_some());
    let mut pairs: Vec<i32> = runs.iter().map(|run| run.pair).collect();
    pairs.sort_unstable();
    pairs.dedup();
    let pick = |pair: i32| {
        let of = |arm: &String| runs.iter().find(|run| run.pair == pair && run.arm == *arm).map(named);
        let (a, b) = (of(one)?, of(two)?);
        let first = lab_judge::first_of(plan.seed.wrapping_add(1), pair, &plan.arms) == one;
        let (left, right) = if first { (a, b) } else { (b, a) };
        Some(Pick { pair, left, right, chosen: None, why: String::new(), at: 0, reads: None })
    };
    pairs.into_iter().filter(|pair| !picked(*pair)).filter_map(pick).collect()
}

/// The chapters the runs the person chose wrote that their starting book had not.
fn offers(root: &DataRoot, trial: &str, picks: &[Pick]) -> Vec<Offer> {
    let mut chosen: Vec<&String> = Vec::new();
    for run in picks.iter().filter_map(|p| p.chosen.as_ref()) {
        if !chosen.contains(&run) {
            chosen.push(run);
        }
    }
    if chosen.is_empty() {
        return Vec::new();
    }
    let Some(snapshot) = read::<LabSnapshot>(root, &format!("{}.json", LabPaths::snapshot(trial))) else {
        return Vec::new();
    };
    let start = guide_book::read(snapshot.book.as_deref());
    let kept: Vec<LabKept> = lab_log::read(words(root, LabPaths::KEPT).as_deref());
    let of = |run: &String| {
        let book = words(root, &format!("{}/runs/{run}/book.json", LabPaths::trial(trial)));
        let added = guide_book::read(book.as_deref()).map(|book| lab_start::added(start.as_ref(), &book));
        let offer =
            |title: String| Offer { kept: standing(&kept, trial, run, &title).is_some(), run: run.clone(), title };
        added.unwrap_or_default().into_iter().map(|chapter| offer(chapter.title)).collect::<Vec<_>>()
    };
    chosen.into_iter().flat_map(of).collect()
}

fn found(root: &DataRoot, today: &str) -> Found {
    let trial = |id: String| {
        let plan: TrialPlan = read(root, &LabPaths::plan(&id))?;
        let runs = format!("{}/runs", LabPaths::trial(&plan.id));
        let record = |run: String| read::<RunRecord>(root, &format!("{runs}/{run}/run.json"));
        let runs: Vec<RunRecord> =
            folders(root, &runs).into_iter().filter_map(record).filter(RunRecord::counts).collect();
        let picks = picks(root, &plan.id);
        Some(Trial {
            open: to_pick(&plan, &runs, &picks),
            offers: offers(root, &plan.id, &picks),
            id: plan.id,
            arms: plan.arms,
            why: plan.why,
        })
    };
    Found {
        day: lab_budget::on(&read::<Day>(root, LabPaths::SPEND).unwrap_or_default(), today),
        trials: folders(root, "trials").into_iter().filter_map(trial).collect(),
    }
}

impl Lab {
    fn reread(&mut self, app: &App) {
        let Some(root) = app.folder.clone() else { return };
        let now = crate::library::now();
        let today = prep_plan::iso_of((now + (app.zone)(now)).div_euclid(86_400_000));
        self.reading = Work::begin("ai-lab", app.waker.clone(), move |_, tell| tell.say(found(&root, &today))).ok();
    }

    /// The trial called `id`.
    pub fn trial(&self, id: &str) -> Option<&Trial> {
        self.trials.iter().find(|trial| trial.id == id)
    }

    /// The person's choice on a pair (`pick`), kept: a run for the better, none for not now. Whether it could be: picks that are
    /// there and do not read are never written over.
    fn picks(&mut self, app: &App, trial: &str, pick: Pick) -> bool {
        let Some(root) = &app.folder else { return false };
        let (pair, chosen) = (pick.pair, pick.chosen.is_some());
        let read = |text: &str| kotlinx::decode::<Vec<Pick>>(text, &LabPaths::JSON).unwrap_or_default();
        let Some(mut all) = stored::to_change(root, &at(&LabPaths::picks(trial)), read) else { return false };
        all.retain(|p| p.pair != pair);
        all.push(Pick { at: crate::library::now(), ..pick });
        all.sort_by_key(|p| p.pair);
        let path = at(&LabPaths::picks(trial));
        let Ok(text) = kotlinx::encode(&all, &LabPaths::JSON) else { return false };
        if root.write(&path, text.as_bytes()).is_err() {
            return false;
        }
        let words = if chosen { "a book chosen" } else { "not now" };
        let event = LabEvent {
            at: crate::library::now(),
            kind: "picked".to_string(),
            trial: trial.to_string(),
            run: format!("pair {pair}"),
            words: words.to_string(),
        };
        if let Ok(line) = lab_log::line(&event) {
            // The pick is kept already; its line in the log is told of, not depended on.
            let _ = root.append(&at(LabPaths::LOG), format!("{line}\n").as_bytes());
        }
        self.said = [&event.kind, &event.trial, &event.run, &event.words].map(String::as_str).join(" \u{b7} ");
        if chosen && let Some(trial) = self.trials.iter_mut().find(|of| of.id == trial) {
            trial.open.retain(|p| p.pair != pair);
        }
        self.reread(app);
        true
    }
}

/// It is read again, where there is a lab at all: on a desk.
pub fn reread(app: &mut App) {
    if !app.android {
        app.with(|lab: &mut Lab, app| lab.reread(app));
    }
}

/// What was read since the last tick. Whether there is any.
pub fn hear(app: &mut App) -> bool {
    if app.held::<Lab>().is_none_or(|lab| lab.reading.is_none()) {
        return false;
    }
    app.with(|lab: &mut Lab, _| match lab.reading.as_ref().and_then(Work::next) {
        Some(Came::Found(found)) => {
            (lab.day, lab.trials) = (found.day, found.trials);
            true
        }
        Some(_) => {
            lab.reading = None;
            false
        }
        None => false,
    })
}

/// Cents as dollars are typed (`dollars`).
pub fn dollars(cents: i32) -> String {
    format!("{}.{:0>2}", cents / 100, (cents % 100).to_string())
}

/// What was typed as cents (`cents`); none where it is no number.
pub fn cents(text: &str) -> Option<i32> {
    let cents = (kotlin::to_double_or_null(text)? * 100.0).round_ties_even();
    Some(cents.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dollars_are_typed_and_read_as_kotlin_does() {
        assert_eq!([dollars(200), dollars(5), dollars(0), dollars(123_456)], ["2.00", "0.05", "0.00", "1234.56"]);
        assert_eq!(
            [cents("2"), cents("2."), cents(".5"), cents("0.125"), cents("0.135")],
            [200, 200, 50, 12, 14].map(Some)
        );
        assert_eq!([cents(""), cents("."), cents("1.2.3")], [None; 3]);
        assert_eq!(cents("9999999999"), Some(i32::MAX));
    }
}
