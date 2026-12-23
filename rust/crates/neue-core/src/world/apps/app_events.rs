//! `core/world/apps/AppEvents.kt`: an app's waiting events, one call at a time an app, and a live widget's changes held
//! to a few a second.
//!
//! Parity lane: `world-apps`.

use std::collections::VecDeque;

use crate::json::Element;

use super::app_limits::{LIVE_PER_SECOND, QUEUE};
use super::ui_node::{CHANGE, UiEvent};

/// `Offered`: what became of an event offered to an app's queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offered {
    /// Waiting its turn.
    Queued,
    /// A change of the same widget was waiting: this one took its place.
    Replaced,
    /// The queue was full.
    Dropped,
}

/// `AppEvents`.
#[derive(Debug, Clone, Default)]
pub struct AppEvents {
    seq: i64,
    waiting: VecDeque<UiEvent>,
    dropped: i32,
}

impl AppEvents {
    /// `AppEvents(seq)`.
    #[must_use]
    pub fn new(seq: i64) -> Self {
        Self { seq, ..Self::default() }
    }

    /// `dropped`: since the window last said so.
    #[must_use]
    pub fn dropped(&self) -> i32 {
        self.dropped
    }

    /// `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.waiting.len()
    }

    /// `lastSeq`: the last number given.
    #[must_use]
    pub fn last_seq(&self) -> i64 {
        self.seq
    }

    /// `offer(id, type, value)`: only a change still last in the queue is replaced, so one with a press after it reaches
    /// the app before that press.
    pub fn offer(&mut self, id: &str, kind: &str, value: Element) -> Offered {
        if kind == CHANGE
            && let Some(last) = self.waiting.back_mut().filter(|e| e.kind == CHANGE && e.id == id)
        {
            last.value = value;
            return Offered::Replaced;
        }
        if self.waiting.len() >= QUEUE {
            self.dropped = self.dropped.wrapping_add(1);
            return Offered::Dropped;
        }
        self.seq = self.seq.wrapping_add(1);
        self.waiting.push_back(UiEvent { id: id.to_string(), kind: kind.to_string(), value, seq: self.seq });
        Offered::Queued
    }

    /// `take()`: the next event to run.
    pub fn take(&mut self) -> Option<UiEvent> {
        self.waiting.pop_front()
    }

    /// `saidDropped()`: the window said how many were dropped.
    pub fn said_dropped(&mut self) {
        self.dropped = 0;
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.waiting.clear();
    }
}

/// `LiveThrottle`: a live widget's changes, at most [`LIVE_PER_SECOND`] a second.
#[derive(Debug, Clone, Default)]
pub struct LiveThrottle {
    last: Vec<(String, i64)>,
}

impl LiveThrottle {
    /// `admit(id, now)`: whether a change goes now.
    pub fn admit(&mut self, id: &str, now: i64) -> bool {
        let gap = 1_000 / LIVE_PER_SECOND;
        match self.last.iter_mut().find(|(k, _)| k == id) {
            Some((_, prev)) if now.wrapping_sub(*prev) < gap => return false,
            Some((_, prev)) => *prev = now,
            None => self.last.push((id.to_string(), now)),
        }
        true
    }

    /// `release(id)`: the widget was let go: its next change goes at once.
    pub fn release(&mut self, id: &str) {
        self.last.retain(|(k, _)| k != id);
    }
}
