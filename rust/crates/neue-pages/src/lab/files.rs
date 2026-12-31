//! The lab's own folder (`<data>/lab/`): the only place it writes, but for a chapter the person keeps. Never synced, never backed
//! up, never restored.

use neue_core::ai::chat::ChatTurn;
use neue_core::ai::lab::guide_measures::GuideMeasures;
use neue_core::ai::lab::harness_variant::{self, HarnessVariant};
use neue_core::ai::lab::lab_budget::{self, Day};
use neue_core::ai::lab::lab_judge::{Judged, OperatorVerdict, Pick};
use neue_core::ai::lab::lab_log::{self, LabEvent, LabKept, VariantDecision};
use neue_core::ai::lab::lab_snapshot::LabSnapshot;
use neue_core::ai::lab::lab_trial::{LabPaths, RunRecord, TrialPlan};
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::kotlinx::{self, Typed};
use neue_profile::DataRoot;

use crate::ai::stored::to_change;

/// The lab's files.
#[derive(Clone)]
pub(super) struct Files {
    root: DataRoot,
}

/// One read of what there may be nothing of, or nothing that reads.
fn decoded<T: Typed>(text: Option<String>) -> Option<T> {
    kotlinx::decode(&text?, &LabPaths::JSON).ok()
}

impl Files {
    pub fn new(root: DataRoot) -> Self {
        Files { root }
    }

    fn at(path: &str) -> String {
        format!("{}/{path}", LabPaths::FOLDER)
    }

    pub fn read(&self, path: &str) -> Option<String> {
        String::from_utf8(self.root.read(&Self::at(path)).ok()?).ok()
    }

    pub fn there(&self, path: &str) -> bool {
        self.read(path).is_some()
    }

    /// Whether there is surely no such file: one that is there and could not be read is not none.
    pub fn is_none(&self, path: &str) -> bool {
        self.root.is_none(&Self::at(path))
    }

    /// Written whole: a run cut short never leaves half a record.
    pub fn write(&self, path: &str, text: &str) -> Result<(), String> {
        let path = self.made(path)?;
        self.root.write(&path, text.as_bytes()).map_err(|why| why.to_string())
    }

    /// [`Files::keep`] for what cost hours or money, tried again for half a minute where another program holds the file (B1085).
    pub fn insist<T: Typed>(&self, path: &str, value: &T) -> Result<(), String> {
        self.insist_text(path, &kotlinx::encode(value, &LabPaths::JSON).map_err(|why| why.what)?)
    }

    /// [`Files::write`], as [`Files::insist`] does it.
    pub fn insist_text(&self, path: &str, text: &str) -> Result<(), String> {
        let path = self.made(path)?;
        neue_profile::insist(|| self.root.write(&path, text.as_bytes())).map_err(|why| why.to_string())
    }

    pub fn append(&self, path: &str, line: &str) -> Result<(), String> {
        let path = self.made(path)?;
        self.root.append_entry(&path, format!("{line}\n").as_bytes()).map_err(|why| why.to_string())
    }

    /// What was kept of the guide, and undone, gaining `line`, whole or not at all: half a line would spoil the next. How long
    /// it was before, for [`Files::unkept`]; none where that could not be read.
    pub fn adds_kept(&self, line: &str) -> Result<Option<u64>, String> {
        let path = self.made(LabPaths::KEPT)?;
        let before = self.root.size(&path).ok();
        self.root.append_line(&path, format!("{line}\n").as_bytes()).map_err(|why| {
            self.unkept(before);
            why.to_string()
        })?;
        Ok(before)
    }

    /// The same cut back to how long it was, only where that is known: it holds the words of the person's own chapters. What
    /// cannot be is left, and the next line is begun anew.
    pub fn unkept(&self, before: Option<u64>) {
        if let Some(before) = before {
            let _ = self.root.cut(&Self::at(LabPaths::KEPT), before);
        }
    }

    fn made(&self, path: &str) -> Result<String, String> {
        let path = Self::at(path);
        let folder = path.rsplit_once('/').map_or(LabPaths::FOLDER, |(folder, _)| folder);
        self.root.create_dir(folder).map_err(|why| why.to_string())?;
        Ok(path)
    }

    /// `value` written as the lab writes its documents.
    pub fn keep<T: Typed>(&self, path: &str, value: &T) -> Result<(), String> {
        self.write(path, &kotlinx::encode(value, &LabPaths::JSON).map_err(|why| why.what)?)
    }

    fn names(&self, folder: &str) -> Vec<String> {
        let mut all = self.root.list(&Self::at(folder)).unwrap_or_default();
        all.sort();
        all
    }

    // ---- what is kept --------------------------------------------------------------------------------------------------

    pub fn events(&self) -> Vec<LabEvent> {
        lab_log::read(self.read(LabPaths::LOG).as_deref())
    }

    pub fn decisions(&self) -> Vec<VariantDecision> {
        lab_log::read(self.read(LabPaths::DECISIONS).as_deref())
    }

    pub fn kept(&self) -> Vec<LabKept> {
        lab_log::read(self.read(LabPaths::KEPT).as_deref())
    }

    /// `variants()`: the shipped harness, then each one written.
    pub fn variants(&self) -> Vec<HarnessVariant> {
        let mut out = vec![HarnessVariant::default()];
        for name in self.names("variants").iter().filter(|n| n.rsplit_once('.').is_some_and(|(_, ext)| ext == "json")) {
            let read = self.read(&format!("variants/{name}")).and_then(|text| harness_variant::read(&text).ok());
            out.extend(read.filter(|v| v.id != harness_variant::BASELINE));
        }
        out
    }

    pub fn variant(&self, id: &str) -> Option<HarnessVariant> {
        self.variants().into_iter().find(|v| v.id == id)
    }

    pub fn trials(&self) -> Vec<TrialPlan> {
        self.names("trials").iter().filter_map(|id| decoded(self.read(&LabPaths::plan(id)))).collect()
    }

    pub fn trial(&self, id: &str) -> Option<TrialPlan> {
        self.trials().into_iter().find(|t| t.id == id)
    }

    pub fn snapshot(&self, id: &str) -> Option<LabSnapshot> {
        decoded(self.read(&format!("{}.json", LabPaths::snapshot(id))))
    }

    /// `runs(trial)`: every run kept, with its measures, in the trial's order.
    pub fn runs(&self, trial: &str) -> Vec<(RunRecord, Option<GuideMeasures>)> {
        let folder = format!("{}/runs", LabPaths::trial(trial));
        let one = |name: &String| {
            let read = |file: &str| self.read(&format!("{folder}/{name}/{file}"));
            Some((decoded(read("run.json"))?, decoded(read("measures.json"))))
        };
        self.names(&folder).iter().filter_map(one).collect()
    }

    /// The run in `dir`, when there is one.
    pub fn run(&self, dir: &str) -> Option<RunRecord> {
        decoded(self.read(&format!("{dir}/run.json")))
    }

    /// The book run `run` ("03-arm") left.
    pub fn book(&self, trial: &str, run: &str) -> Option<GuideBook> {
        guide_book::read(self.read(&format!("{}/runs/{run}/book.json", LabPaths::trial(trial))).as_deref())
    }

    /// The run's own conversation.
    pub fn turns(&self, dir: &str) -> Vec<ChatTurn> {
        decoded(self.read(&format!("{dir}/transcript.json"))).unwrap_or_default()
    }

    pub fn picks(&self, trial: &str) -> Vec<Pick> {
        decoded(self.read(&LabPaths::picks(trial))).unwrap_or_default()
    }

    /// The same to be written back; none where they are there and do not read, which are then never written over.
    pub fn picks_to_change(&self, trial: &str) -> Option<Vec<Pick>> {
        let read = |text: &str| decoded(Some(text.to_string())).unwrap_or_default();
        to_change(&self.root, &Self::at(&LabPaths::picks(trial)), read)
    }

    /// Where the file at `path` is, for the system to open.
    pub fn place(&self, path: &str) -> Result<std::path::PathBuf, String> {
        self.root.file_path(&Self::at(path)).map_err(|why| why.to_string())
    }

    pub fn judged(&self, trial: &str) -> Vec<Judged> {
        decoded(self.read(&LabPaths::judged(trial))).unwrap_or_default()
    }

    pub fn verdicts(&self, trial: &str) -> Vec<OperatorVerdict> {
        decoded(self.read(&verdicts_path(trial))).unwrap_or_default()
    }

    /// `day()`: what was spent on `today`, and in all.
    pub fn day(&self, today: &str) -> Day {
        match decoded::<Day>(self.read(LabPaths::SPEND)) {
            Some(day) => lab_budget::on(&day, today),
            None => Day { date: today.to_string(), ..Day::default() },
        }
    }
}

/// Claude at the desk's verdicts on a trial.
pub(super) fn verdicts_path(trial: &str) -> String {
    format!("{}/judge-operator.json", LabPaths::trial(trial))
}

/// `runName(r)`: the run's folder, "03-arm".
pub(super) fn run_name(r: &RunRecord) -> String {
    format!("{:0>2}-{}", r.seq.to_string(), r.arm)
}
