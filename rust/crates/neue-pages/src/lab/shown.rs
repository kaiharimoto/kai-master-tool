//! What the person is shown of the lab: the trials whose books wait for their pick and the chapters they may take, read from its
//! folder away from the window, and a pair's two books opened side by side.

use neue_core::ai::lab::lab_budget::Day;
use neue_core::ai::lab::lab_judge::Pick;
use neue_core::ai::lab::lab_log::{self, LabKept};
use neue_core::ai::lab::lab_pick_page;
use neue_core::ai::lab::lab_trial::TrialPlan;
use neue_profile::DataRoot;

use super::files::Files;
use super::run::own_of;
use super::{Labs, guide, judged};
use crate::reader::contents::Decks;
use crate::reader::exports;
use crate::shell::App;

/// A chapter of a book the person chose, which their guide may take.
pub struct Offer {
    /// The run that wrote it, by its folder.
    pub run: String,
    /// The chapter.
    pub id: String,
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

/// The chapters the runs the person chose wrote that their starting book had not.
fn offers(files: &Files, trial: &str, kept: &[LabKept]) -> Vec<Offer> {
    let mut chosen: Vec<String> = Vec::new();
    for run in files.picks(trial).into_iter().filter_map(|p| p.chosen) {
        if !chosen.contains(&run) {
            chosen.push(run);
        }
    }
    let of = |run: String| {
        let one = |c: neue_core::ai::report::book::guide_book::Chapter| Offer {
            kept: lab_log::standing(kept, trial, &run, &c.title).is_some(),
            run: run.clone(),
            id: c.id,
            title: c.title,
        };
        guide::adoptable(files, trial, &run).into_iter().map(one).collect::<Vec<_>>()
    };
    chosen.into_iter().flat_map(of).collect()
}

/// What was spent on `today` and in all, and every trial.
pub fn waiting(root: &DataRoot, today: &str) -> (Day, Vec<Trial>) {
    let files = Files::new(root.clone());
    let kept = files.kept();
    let one = |plan: TrialPlan| Trial {
        open: judged::to_pick(&files, &plan),
        offers: offers(&files, &plan.id, &kept),
        id: plan.id,
        arms: plan.arms,
        why: plan.why,
    };
    (files.day(today), files.trials().into_iter().map(one).collect())
}

impl Labs {
    /// `openPair(trial, p)`: the two books of a pick side by side in the browser, as the app's own page of a guide draws them,
    /// with no notes and no names: which way wrote which is in the pick alone. They are made away from the window.
    ///
    /// # Errors
    ///
    /// Why not.
    pub fn open_pair(&self, app: &mut App, trial: &str, p: &Pick) -> Result<(), String> {
        let files = self.bench()?.files.clone();
        let snap = files.snapshot(trial).ok_or_else(|| format!("No snapshot for {trial}."))?;
        // What each run wrote, and not the chapters both were handed.
        let own = |run: &str| files.book(trial, run).map(|book| own_of(&snap, &book));
        let left = own(&p.left).ok_or("The left book is missing.")?;
        let right = own(&p.right).ok_or("The right book is missing.")?;
        let decks = Decks { main: Some(snap.main), extra: Some(snap.extra), side: Some(snap.side) };
        let (folder, pair) = (format!("pick/{trial}-{}", p.pair), p.pair);
        exports::beside(app, (&folder.clone(), [left, right]), &decks, move |[left, right]| {
            files.write(&format!("{folder}/left.html"), &left)?;
            files.write(&format!("{folder}/right.html"), &right)?;
            let page = format!("{folder}/index.html");
            files.write(&page, &lab_pick_page::html(pair))?;
            files.place(&page)
        })
    }
}
