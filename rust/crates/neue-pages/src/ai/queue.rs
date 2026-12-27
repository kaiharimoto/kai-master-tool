//! The messages sent while Ai works (`AiQueue.kt`): each waits in order, is read by the run at its next step or sent when it
//! ends, and goes back to the box at a stop. The run takes them from its own thread, so they are kept behind a lock.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::queued::Queued;
use skia_safe::Image;

use super::run::Inbox;
use super::unsent::Waiting;

/// The most pictures one message takes (`PictureFit.MOST`).
pub const PICTURES: usize = neue_core::ai::vision::picture_fit::MOST;

/// A picture that goes with a message, as it will be sent (`Attachment`).
#[derive(Clone)]
pub struct Attached {
    /// Which, among those attached since the app opened.
    pub id: u64,
    /// Its file's bytes.
    pub bytes: Arc<Vec<u8>>,
    /// What kind of picture it is.
    pub mime: String,
    /// Its width and height, in pixels.
    pub size: (i32, i32),
    /// It as pixels, to be drawn beside the box.
    pub shown: Option<Image>,
}

/// By what it is, and never by what is in it: a picture may be of anything.
impl std::fmt::Debug for Attached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Attached")
            .field("id", &self.id)
            .field("mime", &self.mime)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Attached {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.bytes == other.bytes
    }
}

impl Eq for Attached {}

/// A message the person sent while Ai worked (`QueuedMessage`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Which.
    pub id: u64,
    /// Its words.
    pub text: String,
    /// Its pictures.
    pub pictures: Vec<Attached>,
    /// When it was queued.
    pub at: i64,
}

impl Message {
    /// Whether it is read while the run works, or only sent when the answer lands: one with pictures waits, for no wire
    /// takes them with a tool's results.
    pub fn mid_run(&self) -> bool {
        self.pictures.is_empty()
    }
}

#[derive(Debug, Default)]
struct Kept {
    waiting: Vec<Message>,
    /// What the run took and has not shown yet, a step's at a time.
    flying: Vec<Vec<Message>>,
    /// Whether a run is reading.
    read: bool,
    last: u64,
}

/// The queue, shared with the run.
#[derive(Debug, Clone, Default)]
pub struct Queue(Arc<Mutex<Kept>>);

impl Queue {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Those waiting, in order.
    pub fn waiting(&self) -> Vec<Message> {
        self.kept().waiting.clone()
    }

    /// Whether none waits.
    pub fn is_empty(&self) -> bool {
        self.kept().waiting.is_empty()
    }

    /// Everything not yet in the conversation, in order, left where it is: what the run took and has not shown first.
    pub(super) fn untold(&self) -> Vec<Waiting> {
        let kept = self.kept();
        let all = kept.flying.iter().flatten().chain(&kept.waiting);
        all.map(|m| Waiting { at: m.at, text: m.text.clone() }).collect()
    }

    /// A message put at the end.
    pub fn push(&self, text: &str, pictures: Vec<Attached>, at: i64) {
        let mut kept = self.kept();
        kept.last += 1;
        let id = kept.last;
        kept.waiting.push(Message { id, text: text.to_string(), pictures, at });
    }

    /// The message called `id` taken off it (`editQueued`, `removeQueued`); none when it has gone already.
    pub fn off(&self, id: u64) -> Option<Message> {
        let mut kept = self.kept();
        let at = kept.waiting.iter().position(|m| m.id == id)?;
        Some(kept.waiting.remove(at))
    }

    /// Whether a run may read it from now on.
    pub fn reads(&self, read: bool) {
        self.kept().read = read;
    }

    /// `steps` of what the run took are in the conversation now (`delivered`).
    pub fn delivered(&self, steps: usize) {
        let mut kept = self.kept();
        let steps = steps.min(kept.flying.len());
        kept.flying.drain(..steps);
    }

    /// Everything not yet in the conversation, in order, off the queue: what was taken and never shown first (`reclaim`).
    pub fn all_back(&self) -> Vec<Message> {
        let mut kept = self.kept();
        kept.read = false;
        let mut back: Vec<Message> = std::mem::take(&mut kept.flying).into_iter().flatten().collect();
        back.append(&mut kept.waiting);
        back
    }

    /// The next message once an answer has landed (`sendQueuedNext`): those from the front, as many as one message's pictures
    /// allow and at least one; the rest wait for the answer to it.
    pub fn next(&self) -> Vec<Message> {
        let mut going = self.all_back();
        let mut pictures = 0;
        let fits = |m: &&Message| {
            let fits = pictures == 0 || pictures + m.pictures.len() <= PICTURES;
            pictures += m.pictures.len();
            fits
        };
        let count = going.iter().take_while(fits).count();
        let rest = going.split_off(count);
        self.kept().waiting = rest;
        going
    }
}

impl Inbox for Queue {
    fn waits(&self) -> bool {
        !self.untold().is_empty()
    }

    fn take(&self) -> Vec<Queued> {
        let mut kept = self.kept();
        if !kept.read {
            return Vec::new();
        }
        let count = kept.waiting.iter().take_while(|m| m.mid_run()).count();
        if count == 0 {
            return Vec::new();
        }
        let taken: Vec<Message> = kept.waiting.drain(..count).collect();
        let words = taken.iter().map(|m| Queued { text: m.text.clone() }).collect();
        kept.flying.push(taken);
        words
    }
}
