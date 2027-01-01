//! A data folder on a share as the app is started on it (B1601, `docs/rust/handoff/r68a/opening-on-a-share.md`), once its lock is this
//! computer's: a backup here, another computer that left it open watched and asked about, and this computer's own word last. Until that
//! nothing of the folder is written. What needs a window or the system is asked of the [`Desk`].

use std::time::Duration;

use neue_core::files::open_there::{self, Here, OpenThere};
use neue_profile::DataRoot;
use neue_store::adopt::Stops;
use neue_store::backup::Made;
use neue_store::share::{self, Watched};
use neue_store::watch::Watch;

use crate::guard;

/// What the app's window and its computer do for an opening.
pub trait Desk {
    /// What `does` gives, off the window's thread, with `says` in a window where that takes longer than a moment.
    ///
    /// # Errors
    ///
    /// As `does`'s; [`Stops::Asked`] where the person closed the window.
    fn waits<T: Send + 'static>(
        &mut self,
        says: [String; 3],
        does: impl FnOnce(&Watch) -> Result<T, Stops> + Clone + Send + 'static,
    ) -> Result<T, Stops>;

    /// Whether the person says [`open_there::OPENS`] to `words`, with `title` over them. [`open_there::STAYS`] stands ready, and is the answer
    /// of one who gives none.
    fn asks(&mut self, title: &str, words: &str) -> bool;

    /// A made-up word.
    ///
    /// # Errors
    ///
    /// The system has none to give.
    fn word(&mut self) -> Result<String, String>;

    /// This moment.
    fn here(&self) -> Here;
}

/// Who opens the folder.
#[derive(Debug, Clone, Copy)]
pub struct Opener<'a> {
    /// The app's version.
    pub version: &'a str,
    /// What this computer is called.
    pub device: &'a str,
    /// Whether no person began this start, as where Neue is kept running: nobody is there to answer.
    pub by_itself: bool,
    /// Between two looks at another computer's file ([`share::every`]).
    pub every: Duration,
}

/// Why the folder is not opened.
#[derive(Debug, PartialEq, Eq)]
pub enum No {
    /// The person knows: they closed a window, or said so. Or nobody is there.
    Known,
    /// They are told this.
    Said(String),
    /// The library could not be read for its backup, as any start that keeps one is told.
    Library(Stops),
}

/// `root`, whose lock is held, opened on this computer: what it says there of itself from now on.
///
/// # Errors
///
/// It is not to be opened, and but for the last step of all nothing was written there.
pub fn opens(root: &DataRoot, by: Opener<'_>, desk: &mut impl Desk) -> Result<OpenThere, No> {
    let no_copy = |why: String| No::Said(open_there::no_copy(&why));
    let kept = root.on_this_computer().map_err(|why| no_copy(why.to_string()))?;
    let id = share::computer(&kept, || desk.word()).map_err(no_copy)?;
    copied(root, &kept, by, desk)?;
    let all = share::who(root);
    let last = all.iter().find(|one| one.id == id);
    let left: Vec<OpenThere> = all.iter().filter(|one| !one.closed && one.id != id).cloned().collect();
    if by.by_itself && !left.is_empty() {
        return Err(No::Known);
    }
    let mut asks = Vec::new();
    for theirs in &left {
        let (own, watched, every) = (root.clone(), theirs.clone(), by.every);
        let still =
            desk.waits(open_there::watches(theirs), move |watch| share::stands_still(&own, &watched, every, watch));
        match still.map_err(|why| stopped(&why, no_copy))? {
            Watched::Moves => return Err(No::Said(open_there::moves(theirs))),
            Watched::Still => asks.push(theirs),
            Watched::Closed => {}
        }
    }
    for theirs in asks {
        if !desk.asks(&open_there::is_still_open(theirs), &open_there::stands_still(theirs, desk.here())) {
            return Err(No::Known);
        }
    }
    let now = desk.here();
    let said = last.and_then(|last| share::were_both_open(&kept, last, &all, now));
    let run = desk.word().map_err(no_copy)?;
    let mine = OpenThere { id, name: by.device.to_string(), run, opened: now.now, renewed: now.now, closed: false };
    share::opens(root, &mine, &left).map_err(|why| No::Said(open_there::no_file(&why.to_string())))?;
    if let Some(said) = said {
        guard::add_word(root, &said);
    }
    Ok(mine)
}

/// The backup on this computer.
fn copied(root: &DataRoot, kept: &DataRoot, by: Opener<'_>, desk: &mut impl Desk) -> Result<(), No> {
    let now = desk.here();
    let (from, to, stamp) = (root.clone(), kept.clone(), open_there::stamp(now.now, now.ahead));
    let (version, device) = (by.version.to_string(), by.device.to_string());
    let keeps = move |watch: &Watch| {
        let made =
            Made { version: &version, reason: "Before opening on a network drive", device: &device, at: now.now };
        share::keep(&from, &to, &made, &stamp, watch)
    };
    match desk.waits(open_there::copies(), keeps) {
        Ok(_) => Ok(()),
        Err(why @ (Stops::Damaged(_) | Stops::Newer(_))) => Err(No::Library(why)),
        Err(why) => Err(stopped(&why, |why| No::Said(open_there::no_copy(&why)))),
    }
}

fn stopped(why: &Stops, said: impl Fn(String) -> No) -> No {
    if *why == Stops::Asked { No::Known } else { said(why.to_string()) }
}

/// What a start is told that finds the lock another's: whose, where the folder says so.
#[must_use]
pub fn taken(root: &DataRoot, here: Here) -> String {
    // This computer's own may be left from a crash.
    let mine = root.on_this_computer().ok().and_then(|kept| share::computer(&kept, || Err(String::new())).ok());
    let all = share::who(root);
    open_there::taken(all.iter().find(|one| !one.closed && mine.as_ref() != Some(&one.id)), here)
}
