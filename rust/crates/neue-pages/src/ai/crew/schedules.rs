//! The schedules as Settings shows them (`SettingsPage.kt`'s own row): read away from the window, and again when any of what
//! runs says that it is another.

use crate::ai::crews::{self, Standing};
use crate::shell::{App, Held};
use crate::work::{Came, Work};

/// The schedules, as they were last read.
#[derive(Default)]
pub struct Schedules {
    /// None until they have been.
    pub all: Option<Vec<Standing>>,
    /// As of which of the engine's changes.
    at: Option<u64>,
    reading: Option<Work<Vec<Standing>>>,
}

impl Held for Schedules {
    fn make(_: &App) -> Self {
        Schedules::default()
    }
}

/// While they are on show: read when they are another than what was read. Whether what is drawn is.
pub fn settle(app: &mut App) -> bool {
    let Some(engine) = crews::engine(app) else { return false };
    let now = crews::told(app);
    app.with(|kept: &mut Schedules, app| {
        let came = kept.reading.as_ref().and_then(Work::next);
        if came.is_some() {
            kept.reading = None;
        }
        let any = came.is_some();
        match came {
            Some(Came::Found(all)) => kept.all = Some(all),
            Some(Came::Died(_)) => kept.all = Some(Vec::new()),
            _ => {}
        }
        if kept.reading.is_none() && kept.at != Some(now) {
            kept.at = Some(now);
            let read = move |_: &crate::work::Asked, tell: &crate::work::Tell<_>| tell.say(engine.schedules());
            kept.reading = Work::begin("ai-schedules", app.waker.clone(), read).ok();
        }
        any
    })
}
