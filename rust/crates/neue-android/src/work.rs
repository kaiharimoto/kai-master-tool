//! Ai at work while the app is out of sight (`Platform.working` and `Platform.answered`): while it answers, the app is held alive
//! under a notification that says what it is doing; an answer that ended with nobody looking is told by another, gone once the
//! app is looked at again. What the notifications say is [`neue_pages::ai::notice`]'s.

use neue_pages::ai::notice;
use neue_pages::shell::App;

/// The system's side of it.
#[derive(Clone, Copy)]
pub struct System {
    /// Held alive with these words, or no longer.
    pub holds: fn(Option<(&str, &str)>),
    /// Told that Ai answered, by a title and a line.
    pub answered: fn(&str, &str),
    /// Whether notifications are off, as Android has it now.
    pub off: fn() -> bool,
    /// Whether they were on when they were last asked about, and it was not said since that they are off: said by this once.
    pub newly_off: fn() -> bool,
    /// That notification taken away.
    pub seen: fn(),
    /// Whatever else that worked in the window held the app alive for, let go of.
    pub over: fn(),
}

/// What the system was last told.
pub struct Work {
    system: System,
    held: Option<(String, String)>,
    in_sight: bool,
    /// An answer ended with nobody looking, and the app was not come back to since.
    missed: bool,
}

impl Work {
    /// Nothing at work, the app in sight.
    pub fn over(system: System) -> Self {
        Self { system, held: None, in_sight: true, missed: false }
    }

    /// The app is looked at, or no longer.
    pub fn sight(&mut self, app: &mut App, seen: bool) {
        self.in_sight = seen;
        if seen {
            (self.system.seen)();
            app.unnoticed = (self.system.off)();
            if std::mem::take(&mut self.missed) && app.unnoticed && (self.system.newly_off)() {
                notice::untold(app);
            }
        }
    }

    /// The system told what is another since it was last asked.
    pub fn follow(&mut self, app: &mut App) {
        // The answer is told before the hold is let go of: after that the app may stop at any moment.
        if let Some((title, line)) = notice::answered(app).filter(|_| !self.in_sight) {
            (self.system.answered)(&title, &line);
            self.missed = true;
        }
        let now = notice::at_work(app);
        if now != self.held {
            (self.system.holds)(now.as_ref().map(|(title, line)| (title.as_str(), line.as_str())));
            self.held = now;
        }
    }

    /// The window is gone, and what worked in it.
    pub fn ends(&mut self) {
        if self.held.take().is_some() {
            (self.system.holds)(None);
        }
        (self.system.over)();
    }
}
