//! The app started on a data folder on a share (B1601, [`neue_host::share_opens`]): its windows, and what the folder says of this computer, from
//! the moment it is opened to the app's own ([`neue_host::share`]) or to a start that came to nothing.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use neue_core::files::open_there::{Here, OPENS, OpenThere, STAYS};
use neue_core::operator::operator_log::{self, OperatorAlive};
use neue_host::share_opens::{self, Desk, No, Opener};
use neue_host::waiting::NAMED_SIZE;
use neue_operator::center::ALIVE;
use neue_profile::DataRoot;
use neue_store::adopt::Stops;
use neue_store::share;
use neue_store::watch::Watch;
use winit::event_loop::EventLoop;

use crate::{AppEvent, VERSION, asks, system, waiting, zone};

/// How long a start waits for a folder on a share that another program has. Its server may take some time to see that a computer has gone.
pub const WAITS: Duration = Duration::from_secs(20);

/// The windows of a start, on the one loop a process has.
struct Windows<'a>(&'a mut Option<EventLoop<AppEvent>>);

impl Desk for Windows<'_> {
    fn waits<T: Send + 'static>(
        &mut self,
        says: [String; 3],
        does: impl FnOnce(&Watch) -> Result<T, Stops> + Clone + Send + 'static,
    ) -> Result<T, Stops> {
        waiting::stands("the network folder's start", does, (move |_| says.clone(), NAMED_SIZE), self.0)
    }

    fn asks(&mut self, title: &str, words: &str) -> bool {
        asks::asks(title, words, [STAYS, OPENS], self.0) == 1
    }

    fn word(&mut self) -> Result<String, String> {
        let word = getrandom::u64().map_err(|why| why.to_string())?;
        Ok(format!("{word:016x}"))
    }

    fn here(&self) -> Here {
        here()
    }
}

fn here() -> Here {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = since.map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX));
    Here { now, ahead: i32::try_from(zone::ahead(now) / 60_000).unwrap_or(0) }
}

/// What the folder says of this computer, until the app's own beat has it. A start that comes to nothing before that says that it closed.
pub struct Said {
    root: DataRoot,
    mine: Option<OpenThere>,
}

impl Said {
    /// It, for who renews it from now on.
    pub fn handed(mut self) -> Option<OpenThere> {
        self.mine.take()
    }
}

impl Drop for Said {
    fn drop(&mut self) {
        if let Some(mine) = self.mine.take() {
            let _ = share::renews(&self.root, &OpenThere { closed: true, ..mine });
        }
    }
}

/// `root`, which lies on a share and is held, opened; `by_itself` where no person began the start.
///
/// # Errors
///
/// It is not to be opened.
pub fn opens(root: &DataRoot, by_itself: bool, event_loop: &mut Option<EventLoop<AppEvent>>) -> Result<Said, No> {
    at_work(root);
    let device = system::device_name();
    let by = Opener { version: VERSION, device: &device, by_itself, every: share::every() };
    let mine = share_opens::opens(root, by, &mut Windows(event_loop))?;
    Ok(Said { root: root.clone(), mine: Some(mine) })
}

/// An update's script, which puts the version before this one back where this one does not say in time that it is alive, told so: the copy,
/// the minute and the question come before anything else of the app's.
fn at_work(root: &DataRoot) {
    let alive = OperatorAlive { version: VERSION.to_string(), at: here().now, port: 0, server_at: 0 };
    let _ = root.of_this_computer().and_then(|own| {
        own.create_dir(operator_log::FOLDER)?;
        own.write(&format!("{}/{ALIVE}", operator_log::FOLDER), alive.encode().as_bytes())
    });
}

/// What a start is told that finds the lock another's.
pub fn taken(root: &DataRoot) -> String {
    share_opens::taken(root, here())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_that_came_to_nothing_says_that_it_closed() {
        let dir = tempfile::tempdir().expect("a folder");
        let data = dir.path().join("data");
        std::fs::create_dir(&data).expect("made");
        let root = DataRoot::open_shared_at(&data).expect("a share");
        let _hold = root.hold(Duration::ZERO).expect("locked").expect("free");
        let (said, closed) = (|| opens(&root, true, &mut None).expect("it opens"), || share::who(&root)[0].closed);
        let handed = said().handed().expect("said there");
        assert!(!closed() && handed.id.len() == 16, "{handed:?}");
        drop(said());
        assert!(closed());
        let here = root.of_this_computer().expect("here");
        let alive = String::from_utf8(here.read("operator/alive.json").expect("said at once")).expect("text");
        assert!(alive.contains(&format!("\"{VERSION}\"")) && !data.join("operator").exists(), "{alive}");
    }
}
