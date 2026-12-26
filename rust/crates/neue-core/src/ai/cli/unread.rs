//! `core/ai/cli/CliUnread.kt`: what a command-line app was sent and has not begun on yet.
//!
//! Its first message is read by whatever begins first. Words written to it while it works are read by the first message that
//! begins after a tool's answer or an answer's end (`ClaudeStream::turnings`), and never by the message under way.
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
}

/// `CliUnread`: the oldest first.
#[derive(Debug, Clone)]
pub struct CliUnread {
    unread: Vec<Written>,
    steps: usize,
    turnings: usize,
}

impl Default for CliUnread {
    fn default() -> Self {
        Self { unread: vec![Written::default()], steps: 0, turnings: 0 }
    }
}

impl CliUnread {
    /// `written(now)`: words written at `now`, in ms by a clock that only goes on.
    pub fn written(&mut self, now: i64) {
        self.unread.push(Written { after: self.turnings + 1, at: now, ..Written::default() });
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
