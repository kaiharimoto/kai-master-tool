//! `core/ai/cli/CliUnread.kt`: what a command-line app was sent and has not begun on yet.
//!
//! Its first message is read by whatever begins first. Words written to it while it works are read by the first message that
//! begins after a tool's answer or an answer's end (`ClaudeStream::turnings`), and never by the message under way.
//!
//! One that says its messages back, by the name each was written under, is believed (B1621): what it has said back is read by the message
//! that begins next, and nothing else is. The rest is for one that does not.
//!
//! Its lines come to us a moment after they are written: one that says such a turning, right after we wrote, may have been on its
//! way before, and the message after it begun without our words. Then they count as read once that message calls a tool, which may
//! be what they asked for, or comes to its own turning. Stopped before that, they are told again: rather twice, with nothing done
//! about them, than never.
//!
//! Parity lane: `ai-cli`.

/// `CliUnread.CROSSING_MS`: how long a line may have been on its way to us, on a busy computer.
pub const CROSSING_MS: i64 = 100;

/// Words written.
#[derive(Debug, Clone, Default)]
struct Written {
    /// The turning after which a message that begins has read them.
    after: usize,
    at: i64,
    /// A line may have crossed them.
    doubted: bool,
    /// A message has begun since that may have read them.
    begun: bool,
    /// What it was written under; blank for no name.
    name: String,
    /// The program has said it back.
    said_back: bool,
}

/// `CliUnread`: the oldest first.
#[derive(Debug, Clone)]
pub struct CliUnread {
    unread: Vec<Written>,
    steps: usize,
    turnings: usize,
    /// It says back what it takes in.
    says_back: bool,
}

impl Default for CliUnread {
    fn default() -> Self {
        Self::of("")
    }
}

impl CliUnread {
    /// Its first message, written under `name`; blank for none.
    #[must_use]
    pub fn of(name: &str) -> Self {
        let first = Written { name: name.to_string(), ..Written::default() };
        Self { unread: vec![first], steps: 0, turnings: 0, says_back: false }
    }

    /// How many are still unread.
    #[must_use]
    pub fn left(&self) -> usize {
        self.unread.len()
    }

    /// `written(now)`: words written at `now`, in ms by a clock that only goes on, under `name`; blank for none.
    pub fn written(&mut self, name: &str, now: i64) {
        self.unread.push(Written { after: self.turnings + 1, at: now, name: name.to_string(), ..Written::default() });
    }

    /// The names it has said back by now. The message that begins after that has read them.
    pub fn said_back(&mut self, names: &[String]) {
        for words in self.unread.iter_mut().filter(|w| !w.name.is_empty() && names.contains(&w.name)) {
            (words.said_back, self.says_back) = (true, true);
        }
    }

    /// `line(steps, turnings, calls, now)`: a line read at `now`, what has been begun and settled by then, and whether it calls a
    /// tool. How many are still unread, where some were taken.
    pub fn line(&mut self, steps: usize, turnings: usize, calls: bool, now: i64) -> Option<usize> {
        let (stepped, turned) = (steps > self.steps, turnings > self.turnings);
        for words in &mut self.unread {
            words.doubted |=
                words.after > self.turnings && words.after <= turnings && now.saturating_sub(words.at) < CROSSING_MS;
        }
        (self.steps, self.turnings) = (steps, turnings);
        let had = self.unread.len();
        self.unread.retain_mut(|words| {
            if self.says_back {
                return !(words.said_back && stepped);
            }
            if words.after > turnings {
                return true;
            }
            if !words.doubted {
                return !stepped;
            }
            if turned && words.begun {
                return false;
            }
            words.begun |= stepped;
            !(calls && words.begun)
        });
        Some(self.unread.len()).filter(|left| *left < had)
    }
}
