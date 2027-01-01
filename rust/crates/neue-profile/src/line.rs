//! The line to a data folder on a share (B1601, `docs/rust/handoff/r68a/opening-on-a-share.md`). A folder on a server is held by a lock that
//! goes with the connection: once that was cut, another computer may have the folder, and what was begun before may not be laid over its work.
//! So the line stands or is cut, and every door of [`DataRoot`] that writes asks it first. Cut, it refuses them all, until the folder is
//! held anew ([`DataRoot::hold`]), which is the one way back.
//!
//! A folder on the computer's own disk has no line, and nothing here is asked of it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Seek, SeekFrom, Write};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant, SystemTime};

use crate::{DataRoot, Refusal, settled};

/// The folder that says which computers have this one open, a file for each.
pub const OPEN: &str = "open";

/// So long an answer stands in a row of writes: no other Neue can have opened the folder within it.
const STANDS: Duration = Duration::from_secs(1);

/// After such a pause the files in [`OPEN`] are read again as well: the system may have made the connection anew by itself, lock and all,
/// and another computer been there in between.
const PAUSE: Duration = Duration::from_secs(10);

/// Each other computer's file in [`OPEN`], by its length and when the server says it was written.
type Others = BTreeMap<String, (u64, SystemTime)>;

#[derive(Debug, Default)]
struct State {
    /// Which holding of the folder this is.
    turn: u64,
    /// The turns that may write. What began before a cut has read what may no longer be so: it is shut out as the folder is held anew, and let
    /// in again once somebody has looked and found that nobody was here ([`Line::nobody_was_here`]).
    good: BTreeSet<u64>,
    /// Those that wait for that; none where another computer was here.
    wait: Option<BTreeSet<u64>>,
    /// The file the lock is on, for as long as somebody holds it.
    held: Weak<File>,
    /// When the line was last seen to stand; none while it is cut.
    stood: Option<Instant>,
    /// What [`OPEN`] said of the others as the folder was held; none before it ever was.
    others: Option<Others>,
    /// This computer's own file there.
    own: Option<String>,
    #[cfg(feature = "testing")]
    seam: Seam,
}

/// What a test has the server do.
#[cfg(feature = "testing")]
#[derive(Debug, Default, Clone, Copy)]
struct Seam {
    /// Nothing reaches it.
    away: bool,
    /// The file that was open is dead for good, as it is after a cut.
    dead: bool,
    /// Another computer has the lock.
    anothers: bool,
    /// How often the server was asked.
    asked: u32,
}

/// The line, as one [`DataRoot`] and its clones know it.
#[derive(Debug, Clone)]
pub(crate) struct Line {
    shared: Arc<Mutex<State>>,
    /// The turn it began in; none for what reads nothing and only adds, as the log does: that is good in any.
    turn: Option<u64>,
}

impl Line {
    /// Cut: nothing is written before the folder is held.
    pub(crate) fn new() -> Self {
        Line { shared: Arc::default(), turn: Some(0) }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The same line for whoever begins now.
    pub(crate) fn renewed(&self) -> Self {
        Line { shared: Arc::clone(&self.shared), turn: Some(self.state().turn) }
    }

    /// The same line for what only adds to a file of its own, whoever was here.
    pub(crate) fn of_any_turn(&self) -> Self {
        Line { turn: None, ..self.clone() }
    }

    /// Whoever asks is of a turn that may write.
    fn is_good(&self, state: &State) -> bool {
        self.turn.is_none_or(|turn| state.good.contains(&turn))
    }

    /// Somebody looked, with the folder held anew: nobody was here since it was held before, and who began before goes on.
    pub(crate) fn nobody_was_here(&self) {
        let mut state = self.state();
        if let Some(wait) = state.wait.take() {
            state.good.extend(wait);
        }
    }

    /// Somebody looked, and another was here: who waited is shut out for good.
    pub(crate) fn somebody_was_here(&self) {
        self.state().wait = None;
    }

    /// This computer's own file in [`OPEN`], which is no other's.
    pub(crate) fn own(&self, name: &str) {
        let mut state = self.state();
        state.own = Some(name.to_string());
        if let Some(others) = &mut state.others {
            others.remove(name);
        }
    }

    /// What [`OPEN`] says of the others now is what it is to say from now on: whoever has the folder changed it.
    pub(crate) fn others_stand_so(&self, root: &DataRoot) -> io::Result<()> {
        let mut state = self.state();
        state.others = Some(state.others(root)?);
        Ok(())
    }

    /// The folder at `root` is held by `file` from now on, as far as [`OPEN`] can be read. Held before, it is another turn, and whoever began in
    /// an earlier one waits, or is shut out for good where the others' files are not what they were.
    pub(crate) fn held(&self, root: &DataRoot, file: &Arc<File>) -> io::Result<()> {
        let mut state = self.state();
        let others = state.others(root)?;
        if let Some(were) = &state.others {
            let same = *were == others;
            // A way back that came to nothing leaves those that waited waiting.
            let good = std::mem::take(&mut state.good);
            let waits = state.wait.take().unwrap_or(good);
            state.wait = same.then_some(waits);
            state.turn += 1;
        }
        let turn = state.turn;
        state.good.insert(turn);
        #[cfg(feature = "testing")]
        {
            state.seam.dead = false;
        }
        (state.held, state.stood, state.others) = (Arc::downgrade(file), Some(Instant::now()), Some(others));
        Ok(())
    }

    /// Whether whoever asks may write: the line stands, and it is the one they began with.
    ///
    /// # Errors
    ///
    /// [`Refusal::Cut`].
    pub(crate) fn asked(&self, root: &DataRoot, when: When) -> Result<(), Refusal> {
        let mut state = self.state();
        if self.is_good(&state) && state.stands(root, when) { Ok(()) } else { Err(Refusal::Cut) }
    }

    /// Whether it is known to be cut.
    pub(crate) fn is_cut(&self) -> bool {
        let state = self.state();
        !self.is_good(&state) || state.stood.is_none()
    }

    /// Whether another computer was here since whoever asks began, or may have been.
    pub(crate) fn is_past(&self) -> bool {
        !self.is_good(&self.state())
    }
}

/// Where in a write the line is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum When {
    /// Before it: an answer stands for a moment.
    Begins,
    /// Before a file takes another's place. All the writing lies between the two, and a write that was held up goes through once the server
    /// is back.
    InPlace,
}

impl State {
    fn stands(&mut self, root: &DataRoot, when: When) -> bool {
        // Let go of, the folder may be another's in the next moment.
        let (Some(stood), 1..) = (self.stood, self.held.strong_count()) else { return false };
        let since = stood.elapsed();
        if when == When::Begins && since < STANDS {
            return true;
        }
        // The answer is as old as the question, which may have been held up on its way.
        let asked = Instant::now();
        let here = self.reaches() && (since < PAUSE || self.nobody_came(root));
        self.stood = here.then_some(asked);
        here
    }

    /// A byte written by the very file the lock is on, and waited for: it goes by the connection that the lock goes by.
    fn reaches(&mut self) -> bool {
        let Some(held) = self.held.upgrade() else { return false };
        #[cfg(feature = "testing")]
        {
            self.seam.asked += 1;
            self.seam.dead |= self.seam.away;
            if self.seam.dead {
                return false;
            }
        }
        let mut file: &File = &held;
        file.seek(SeekFrom::Start(0)).and_then(|_| file.write_all(b" ")).and_then(|()| settled(&held)).is_ok()
    }

    fn nobody_came(&self, root: &DataRoot) -> bool {
        self.others(root).is_ok_and(|now| self.others.as_ref() == Some(&now))
    }

    /// What [`OPEN`] says of the others now.
    fn others(&self, root: &DataRoot) -> io::Result<Others> {
        #[cfg(feature = "testing")]
        if self.seam.away {
            return Err(io::ErrorKind::HostUnreachable.into());
        }
        let entries = match fs::read_dir(root.path.join(OPEN)) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(Others::new()),
            entries => entries?,
        };
        let mut others = Others::new();
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            // One that is half written is its writer's yet, and the whole one comes after it.
            if Some(&name) != self.own.as_ref() && !name.contains(".writing-") {
                let about = entry.metadata()?;
                others.insert(name, (about.len(), about.modified()?));
            }
        }
        Ok(others)
    }
}

/// What a test has the server do to the line.
#[cfg(feature = "testing")]
impl Line {
    /// The server goes, or is back. What was open over a line that was asked meanwhile is dead from then on.
    pub(crate) fn away(&self, away: bool) {
        self.state().seam.away = away;
    }

    /// Whether a test says that it is gone.
    pub(crate) fn is_away(&self) -> bool {
        self.state().seam.away
    }

    /// Another computer has the lock, or has let it go.
    pub(crate) fn is_anothers(&self, anothers: bool) {
        self.state().seam.anothers = anothers;
    }

    /// Whether a test says so.
    pub(crate) fn has_another(&self) -> bool {
        self.state().seam.anothers
    }

    /// So much time goes by.
    pub(crate) fn passes(&self, time: Duration) {
        let mut state = self.state();
        state.stood = state.stood.and_then(|stood| stood.checked_sub(time));
    }

    /// How often the server was asked since the last time.
    pub(crate) fn asked_it(&self) -> u32 {
        std::mem::take(&mut self.state().seam.asked)
    }
}
