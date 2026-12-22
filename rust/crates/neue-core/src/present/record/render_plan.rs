//! `core/present/record/RenderPlan.kt`: how a take becomes a video, frame by frame: what the stage shows, which of the
//! camera's frames stands in the zone, and how much sound goes with it.
//!
//! Parity lane: `take-log`.

use crate::present::Thrown;
use crate::present::play::present_show::Cursor;
use crate::present::record::take::{self, Take, TakeEvent, TakeState};

/// `Frame`: one frame of the video.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// Its number.
    pub n: i32,
    /// Its moment, in take ms.
    pub at_ms: i64,
    /// What the presenter showed.
    pub state: TakeState,
}

impl Frame {
    /// `sinceMove`: how far the transition and the step's builds have run.
    #[must_use]
    pub fn since_move(&self) -> i64 {
        self.at_ms - self.state.since
    }

    /// `sinceOverview`: how long since the whole deck was shown or put away.
    #[must_use]
    pub fn since_overview(&self) -> i64 {
        self.at_ms - self.state.overview_since
    }
}

/// `frames(take, fps)`: how many the video has.
#[must_use]
pub fn frames(take: &Take, fps: i32) -> i32 {
    take::frames(take.duration_ms, fps)
}

fn in_order(take: &Take) -> Vec<TakeEvent> {
    let mut events = take.events.clone();
    events.sort_by_key(|e| e.at);
    events
}

/// `walk(take, fps, start)`: every frame in order, the events walked once.
#[derive(Debug, Clone)]
pub struct Walk {
    events: Vec<TakeEvent>,
    next: usize,
    n: i32,
    total: i32,
    fps: i32,
    state: TakeState,
}

/// `walk(take, fps, start)`.
///
/// # Errors
///
/// No frames a second.
pub fn walk(take: &Take, fps: i32, start: Cursor) -> Result<Walk, Thrown> {
    take::ms_of(0, fps)?;
    let state = TakeState::at_start(start);
    Ok(Walk { events: in_order(take), next: 0, n: 0, total: frames(take, fps), fps, state })
}

impl Iterator for Walk {
    type Item = Frame;

    fn next(&mut self) -> Option<Frame> {
        if self.n >= self.total {
            return None;
        }
        let (n, at_ms) = (self.n, take::ms_of(self.n, self.fps).ok()?);
        while let Some(e) = self.events.get(self.next).filter(|e| e.at <= at_ms) {
            self.state.apply(e);
            self.next += 1;
        }
        self.n += 1;
        Some(Frame { n, at_ms, state: self.state.clone() })
    }
}

/// `frame(take, n, fps)`: one frame alone, replayed from the start.
///
/// # Errors
///
/// No frames a second.
pub fn frame(take: &Take, n: i32, fps: i32) -> Result<Frame, Thrown> {
    let at_ms = take::ms_of(n, fps)?;
    Ok(Frame { n, at_ms, state: take::state_at(&in_order(take), at_ms, Cursor::new(0, 0)) })
}

/// `cameraFrame(stamps, atMs)`: the newest of the camera's frames at or before a moment; their moments rise.
#[must_use]
pub fn camera_frame(stamps: &[i64], at_ms: i64) -> Option<usize> {
    stamps.partition_point(|s| *s <= at_ms).checked_sub(1)
}

/// `advanceCamera(nextMs, atMs)`: whether a camera read in order moves on to its next frame.
#[must_use]
pub fn advance_camera(next_ms: Option<i64>, at_ms: i64) -> bool {
    next_ms.is_some_and(|next| next <= at_ms)
}

/// `samplesThrough(n, fps, rate)`: the sound's samples up to and including a frame's, a running total, so sound and
/// picture never drift apart.
///
/// # Errors
///
/// No frames a second.
pub fn samples_through(n: i32, fps: i32, rate: i32) -> Result<i64, Thrown> {
    (i64::from(n.wrapping_add(1)) * i64::from(rate)).checked_div(i64::from(fps)).ok_or(Thrown::Arithmetic)
}

/// `lengthMs(frames, fps)`: the video's length.
///
/// # Errors
///
/// No frames a second.
pub fn length_ms(frames: i32, fps: i32) -> Result<i64, Thrown> {
    take::ms_of(frames, fps)
}
