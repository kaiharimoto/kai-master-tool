//! The harness lab on screen (`ai/lab`, `docs/harness/LAB.md`): what it has spent and the trials whose books wait for the
//! person's pick, read from its own folder away from the window. The lab's budget, a pick and a chapter kept are the person's
//! alone: only Settings and [`pick`] ask the lab for them, and no tool or action of Ai's reaches them.

pub mod pick;

use neue_core::ai::lab::lab_budget::Day;
use neue_core::ai::lab::lab_judge::Pick;
use neue_core::ai::usage::dollars::{self as typed_dollars, Read};
use neue_core::prep::prep_plan;

use crate::lab::{Labs, waiting};
pub(crate) use crate::lab::{Offer, Trial};
use crate::shell::{App, Held, PageId};
use crate::work::{Came, Work};

/// The lab, as it was last read.
#[derive(Default)]
pub struct Lab {
    /// What it has spent, today and in all.
    pub day: Day,
    /// Every trial, by its name.
    pub(crate) trials: Vec<Trial>,
    /// What ran and what was said as it was last looked at.
    seen: (bool, String),
    reading: Option<Work<(Day, Vec<Trial>)>>,
}

impl Held for Lab {
    fn make(_: &App) -> Self {
        Lab::default()
    }
}

impl Lab {
    fn reread(&mut self, app: &App) {
        let Some(root) = app.folder.clone() else { return };
        let now = crate::library::now();
        let today = prep_plan::iso_of((now + (app.zone)(now)).div_euclid(86_400_000));
        self.reading = Work::begin("ai-lab", app.waker.clone(), move |_, tell| tell.say(waiting(&root, &today))).ok();
    }

    /// The trial called `id`.
    pub(crate) fn trial(&self, id: &str) -> Option<&Trial> {
        self.trials.iter().find(|trial| trial.id == id)
    }
}

/// The person's choice on a pair (`pick`), kept: a run for the better, none for not now.
fn picked(app: &mut App, trial: &str, pick: &Pick) -> Result<(), String> {
    app.with(|labs: &mut Labs, _| labs.pick(trial, pick))?;
    app.with(|lab: &mut Lab, app| {
        if pick.chosen.is_some()
            && let Some(trial) = lab.trials.iter_mut().find(|of| of.id == trial)
        {
            trial.open.retain(|p| p.pair != pick.pair);
        }
        lab.reread(app);
    });
    Ok(())
}

/// It is read again, where there is a lab at all: on a desk.
pub fn reread(app: &mut App) {
    if !app.android {
        app.with(|lab: &mut Lab, app| lab.reread(app));
    }
}

/// What was read since the last tick, and whether the lab does or says another thing: then it is read again, while Settings shows
/// it. Whether there is any of it.
pub fn hear(app: &mut App) -> bool {
    let now = app.held::<Labs>().map(|labs| (labs.runs(), labs.said())).unwrap_or_default();
    let other = app.held::<Lab>().is_some_and(|lab| lab.seen != now);
    if other {
        let shown = app.page() == PageId::Settings;
        app.with(|lab: &mut Lab, app| {
            lab.seen = now;
            if shown {
                lab.reread(app);
            }
        });
    }
    heard(app) || other
}

fn heard(app: &mut App) -> bool {
    if app.held::<Lab>().is_none_or(|lab| lab.reading.is_none()) {
        return false;
    }
    app.with(|lab: &mut Lab, _| match lab.reading.as_ref().and_then(Work::next) {
        Some(Came::Found(found)) => {
            (lab.day, lab.trials) = found;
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
    typed_dollars::typed(i64::from(cents))
}

/// What was typed as cents (`cents`); none where it is no plain sum (B1195).
pub fn cents(text: &str) -> Option<i32> {
    let Read::Sum(cents) = typed_dollars::read(text) else { return None };
    i32::try_from(cents).ok().filter(|_| cents <= typed_dollars::MOST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dollars_are_typed_and_read_as_kotlin_does() {
        assert_eq!([dollars(200), dollars(5), dollars(0), dollars(123_456)], ["2.00", "0.05", "0.00", "1234.56"]);
        assert_eq!(
            [cents("2"), cents("2."), cents(".5"), cents("2,50"), cents("1,250")],
            [200, 200, 50, 250, 125_000].map(Some)
        );
        assert_eq!([cents(""), cents("."), cents("1.2.3"), cents("2.500"), cents("10000000")], [None; 5]);
    }
}
