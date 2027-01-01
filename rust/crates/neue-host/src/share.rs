//! A data folder on a share, while the app is open (B1601, `docs/rust/handoff/r68a/opening-on-a-share.md`). A thread of its own asks every
//! twenty seconds whether the line to it stands, and while it is cut looks every five for the way back: the folder held anew, and the library
//! opened anew. The window waits for none of it. What it brings back the window takes, and where another computer was there meanwhile what
//! is there stands: the open deck is kept beside it, and Neue opens again, so that nothing goes on with what it had read before.
//!
//! None of this is there for a folder on the computer's own disk.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use neue_core::files::open_there::OpenThere;
use neue_pages::shell::Waker;
use neue_profile::DataRoot;
use neue_profile::lock::Hold;
use neue_store::{Database, Print};

use crate::guard::{self, leave_word};
use crate::{Host, Leaves};

/// The thread's name.
pub const THREAD: &str = "the network folder";

/// Between two questions while the line stands, and between two looks for the way back while it is cut.
#[derive(Debug, Clone, Copy)]
pub struct Every {
    /// While it stands.
    pub beat: Duration,
    /// While it is cut.
    pub back: Duration,
}

/// As the app has them.
pub const EVERY: Every = Every { beat: Duration::from_secs(20), back: Duration::from_secs(5) };

/// What the thread tells the window.
enum Said {
    /// The folder is held again, and its library is open.
    Back { library: Box<Database>, another: bool },
    /// Another computer has the folder now.
    Anothers,
}

/// What the window tells the thread.
enum Asks {
    /// Look now.
    Now,
    /// What it brought was taken: `DataRoot` is the folder from now on.
    Taken(Box<DataRoot>),
    /// The app closes, all that could be kept is, and it is to be said there; then this is told.
    Closes(Sender<()>),
}

/// How long a close waits for the folder to say that it is closed there. Where it does not, another computer asks its person.
const CLOSES: Duration = Duration::from_secs(2);

/// The folder held for this app, and the thread that looks after it, which ends with this.
pub struct Seat {
    asks: Sender<Asks>,
    heard: Receiver<Said>,
    /// The hold, which the thread lets go to take it anew.
    _hold: Arc<Mutex<Option<Hold>>>,
    /// The library's file as the window last saw it.
    seen: Arc<Mutex<Option<Print>>>,
}

struct Beat {
    root: DataRoot,
    /// What the folder says of this computer.
    mine: OpenThere,
    version: String,
    hold: Arc<Mutex<Option<Hold>>>,
    seen: Arc<Mutex<Option<Print>>>,
    /// Whether it was said that another computer has the folder.
    anothers: bool,
}

impl Beat {
    fn goes(mut self, asks: &Receiver<Asks>, to: &Sender<Said>, waker: &Waker, every: Every) {
        let mut brought = false;
        loop {
            let wait = if self.root.line_is_cut() && !brought { every.back } else { every.beat };
            match asks.recv_timeout(wait) {
                Ok(Asks::Closes(told)) => {
                    self.mine.closed = true;
                    self.says();
                    let _ = told.send(());
                    return;
                }
                Ok(Asks::Taken(root)) => {
                    (self.root, brought) = (*root, false);
                    continue;
                }
                Ok(Asks::Now) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            // The window has it, and says when it took it.
            if brought {
                continue;
            }
            let known = self.root.line_is_cut();
            if self.root.line_stands().is_ok() {
                self.says();
                continue;
            }
            if !known {
                // What the window asked for last may be on the disk and not heard of yet, and would be taken for another's.
                waker.wake();
                continue;
            }
            let Some(said) = self.looks() else { continue };
            brought = matches!(said, Said::Back { .. });
            if to.send(said).is_err() {
                return;
            }
            waker.wake();
        }
    }

    /// The folder told that Neue is open here now. One it does not take stands for a closed one after three of them, and a line that is cut is
    /// found by the next beat.
    fn says(&mut self) {
        self.mine.renewed = crate::log::now();
        let _ = neue_store::share::renews(&self.root, &self.mine);
    }

    /// The way back, once: none where the share is away still.
    fn looks(&mut self) -> Option<Said> {
        let mut seat = self.hold.lock().unwrap_or_else(PoisonError::into_inner);
        // Before the lock's file, which would be made where a drive is to be again.
        if !neue_store::stands(&self.root) {
            return None;
        }
        // The dead one first: it may be in the way of the new one.
        *seat = None;
        let Some(anew) = self.root.hold(Duration::ZERO).ok()? else {
            return (!std::mem::replace(&mut self.anothers, true)).then_some(Said::Anothers);
        };
        self.anothers = false;
        // Whoever began before the cut waits until this has looked: the folder may be another's work by now.
        let now = self.root.renewed();
        // A write of this app's that was cut off is undone by the opening, so the file is looked at after it.
        drop(neue_store::again(&now)?);
        let print = neue_store::print(&now);
        let seen = *self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        // The Kotlin app leaves no sign but these: another library, or its version as the last that was here.
        let same = print.is_some() && print == seen && neue_store::start::last_here(&now, &self.version);
        neue_store::start::came_back(&now, &self.version).ok()?;
        let library = Box::new(neue_store::again(&now)?);
        *seat = Some(anew);
        // A new opening: nobody was shut out between the last beat and this.
        self.mine.opened = crate::log::now();
        self.mine.renewed = self.mine.opened;
        let _ = neue_store::share::renews(&now, &self.mine);
        if same {
            self.root.nobody_was_here();
        } else {
            self.root.somebody_was_here();
        }
        Some(Said::Back { library, another: self.root.another_was_here() })
    }
}

impl Seat {
    /// The line to `root`, which `hold` holds and which says `mine` of this computer, looked after from now on.
    ///
    /// # Errors
    ///
    /// The thread did not start.
    pub fn begin(
        root: &DataRoot,
        version: &str,
        (hold, mine): (Hold, OpenThere),
        waker: Waker,
        every: Every,
    ) -> Result<Self, String> {
        let (hold, seen) = (Arc::new(Mutex::new(Some(hold))), Arc::new(Mutex::new(None)));
        let ((asks, asked), (to, heard)) = (channel(), channel());
        let beat = Beat {
            root: root.clone(),
            mine,
            version: version.to_string(),
            hold: Arc::clone(&hold),
            seen: Arc::clone(&seen),
            anothers: false,
        };
        let goes = move || beat.goes(&asked, &to, &waker, every);
        std::thread::Builder::new().name(THREAD.into()).spawn(goes).map_err(|why| why.to_string())?;
        Ok(Seat { asks, heard, _hold: hold, seen })
    }

    /// The library's file is so, as the window saw it.
    pub(crate) fn saw(&self, print: Print) {
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(print);
    }

    /// The way back looked for now, and not at the next beat.
    pub(crate) fn looks(&self) {
        let _ = self.asks.send(Asks::Now);
    }
}

impl Host {
    /// The data folder, which lies on a share and says `mine` of this computer, held by `hold` for as long as this window is there.
    ///
    /// # Errors
    ///
    /// Nobody could be found to look after it: nothing may be written then.
    pub fn sits_on_a_share(&mut self, hold: Hold, mine: OpenThere, every: Every) -> Result<(), String> {
        let Some(root) = self.app.folder.clone().filter(DataRoot::on_a_share) else { return Ok(()) };
        let seat = Seat::begin(&root, &self.app.version, (hold, mine), self.app.waker.clone(), every)?;
        if let Some(seen) = &self.seen {
            seat.saw(seen.print);
        }
        self.seat = Some(seat);
        Ok(())
    }

    /// The folder told that Neue is closed here, once all there is to keep is kept. It is held all the same until this window has gone.
    pub fn leaves_the_share(&self) {
        let Some(seat) = &self.seat else { return };
        let (told, heard) = channel();
        if seat.asks.send(Asks::Closes(told)).is_ok() {
            let _ = heard.recv_timeout(CLOSES);
        }
    }

    /// What the thread found, taken.
    pub(crate) fn follow_share(&mut self) {
        while let Some(said) = self.seat.as_ref().and_then(|seat| seat.heard.try_recv().ok()) {
            match said {
                Said::Anothers => {
                    (self.say)("another computer has the folder on the network drive now: nothing is written there");
                    self.app.note(
                        "Neue is open on another computer with this folder on your network drive. Nothing is saved here until it is closed there.",
                    );
                    self.invalidate();
                }
                Said::Back { library, another } => self.takes_back(*library, another),
            }
        }
    }

    fn takes_back(&mut self, library: Database, another: bool) {
        let Some(root) = self.app.folder.clone() else { return };
        if another {
            // Whatever began before writes no more.
            self.app.folder = Some(root.renewed());
        }
        if let Some(shelf) = &mut self.app.library {
            shelf.replace(library);
        }
        self.seen = None;
        self.sees();
        let now = self.app.folder.clone().unwrap_or(root);
        if another {
            (self.say)(
                "another computer had the folder on the network drive meanwhile: what is there stands, and Neue opens again",
            );
            let words = self.stands_beside();
            self.copy_unsaved();
            let copied = guard::word_left(&now).map(|word| format!(" {word}")).unwrap_or_default();
            leave_word(&now, &format!("{words} Neue opened again to read it.{copied}"));
            // Held by this one until it has gone, and the new one waits for that.
            self.leaves = Some(Leaves::Again);
        } else {
            (self.say)("the network drive is back as it was, and the folder is held again");
            self.save_at = self.save_at.map(|_| Instant::now());
            self.keep_at = self.keep_at.map(|_| Instant::now());
        }
        if let Some(seat) = &self.seat {
            let _ = seat.asks.send(Asks::Taken(Box::new(now)));
        }
        self.invalidate();
    }
}
