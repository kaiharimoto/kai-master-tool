//! The worlds read for the first look at them, away from the window (LATER 45): each is a file, and the page stands and says so for as long
//! as a slow disk takes. Whoever asks for them before that (a tool of Ai's) reads them where it stands, as ever.

use std::cell::RefCell;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use neue_core::world::world::World;

use super::Worlds;
use super::files::{Kept, WorldFiles};
use crate::shell::{App, Held};
use crate::work::{Came, Work};

/// How long the window is held for them before the page says that it waits: no longer than a hand notices, so that on an ordinary disk they
/// are there at once.
const AT_ONCE: Duration = Duration::from_millis(100);

/// Each folder that may hold a world, and what its file was.
pub(super) type Read = Vec<(String, Kept<World>)>;

/// All of them, by `disk`.
pub(super) fn read(disk: &WorldFiles) -> Read {
    disk.worlds().into_iter().map(|id| (id.clone(), disk.world(&id))).collect()
}

struct Reading {
    work: Option<Work<Read>>,
    came: RefCell<Option<Read>>,
    at_once: Duration,
    slow: Option<Arc<Mutex<()>>>,
}

impl Reading {
    /// Nothing read, nor being read.
    fn afresh(&mut self) {
        (self.work, self.came) = (None, RefCell::default());
    }
}

impl Held for Reading {
    fn make(_: &App) -> Self {
        Reading { work: None, came: RefCell::default(), at_once: AT_ONCE, slow: None }
    }
}

/// Holds the window for up to `at_once`, instead of what a hand does not notice: a test's, which looks at the page as it opens.
pub fn held_for(app: &mut App, at_once: Duration) {
    app.with(|reading: &mut Reading, _| reading.at_once = at_once);
}

/// A disk that reads nothing while `slow` is held, and a window that is not held for it: a test's.
pub fn slow(app: &mut App, slow: &Arc<Mutex<()>>) {
    app.with(|reading: &mut Reading, _| {
        (reading.at_once, reading.slow) = (Duration::ZERO, Some(slow.clone()));
    });
}

/// Whether the worlds are there to be shown: read by now, or begun to be, and waited for a moment.
pub(crate) fn ready(app: &mut App) -> bool {
    let there = app.held::<Worlds>().is_some();
    app.with(|reading: &mut Reading, app| {
        if there || app.folder.is_none() {
            reading.afresh();
            return true;
        }
        if reading.came.get_mut().is_some() {
            return true;
        }
        let came = if let Some(work) = &reading.work {
            work.next()
        } else {
            let disk = WorldFiles::new(app.folder.clone());
            let slow = reading.slow.clone();
            let begun = Work::begin("worlds", app.waker.clone(), move |_, tell| {
                let _held = slow.as_ref().map(|slow| slow.lock().unwrap_or_else(PoisonError::into_inner));
                tell.say(read(&disk));
            });
            // With no thread to be had they are read here.
            let Ok(work) = begun else { return true };
            let came = work.within(reading.at_once);
            reading.work = Some(work);
            came
        };
        match came {
            None => false,
            Some(came) => {
                reading.work = None;
                // One that broke down is tried again here, where what is wrong is said.
                *reading.came.get_mut() = if let Came::Found(read) = came { Some(read) } else { None };
                true
            }
        }
    })
}

/// What was read, once.
pub(super) fn taken(app: &App) -> Option<Read> {
    app.held::<Reading>()?.came.take()
}

/// Other files were put in their place: what was read of those before is nothing now.
pub(crate) fn again(app: &mut App) {
    if app.held::<Reading>().is_some() {
        app.with(|reading: &mut Reading, _| reading.afresh());
    }
}

#[cfg(test)]
mod tests {
    use neue_profile::DataRoot;

    use super::*;
    use crate::kept_pages::{self, From};

    /// Read, and then a restore puts others in their place before the page has them: what is shown is what is there.
    #[test]
    fn what_was_read_before_a_restore_is_let_go_of() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut app = crate::sync::app_in(&root);
        let world = |title: &str| format!(r#"{{"id":"w1","title":"{title}"}}"#);
        root.create_dir("world/w1").expect("made");
        root.write("world/w1/world.json", world("Before").as_bytes()).expect("written");
        held_for(&mut app, Duration::from_mins(3));
        assert!(ready(&mut app));
        root.write("world/w1/world.json", world("Put back").as_bytes()).expect("written");
        kept_pages::read_again(&mut app, |folder| folder == "world", From::Backup);
        assert!(ready(&mut app));
        let titles = app.with(|w: &mut Worlds, _| w.list.iter().map(|w| w.title.clone()).collect::<Vec<_>>());
        assert_eq!(titles, ["Put back"]);
    }
}
