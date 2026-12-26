//! `core/present/record/Take.kt`: a take's events, the file they are kept in, and the presenter's state replayed from
//! them at any moment ([`state_at`]).
//!
//! Parity lane: `take-log`.

use crate::kotlinx::{self, Config, Failure};
use crate::present::play::present_show::Cursor;
use crate::present::{low_int, not_blank};
use crate::present_class;

present_class! {
    /// `TakeEvent`: one thing that happened, at a moment of the take's own clock. A kind a later build adds is kept and
    /// passed over.
    TakeEvent {
        needs {
            /// When, in ms.
            "at" => at: i64,
            /// What.
            "kind" => kind: String,
        }
        has {
            /// The slide moved to.
            "slide" => slide: i32 = 0,
            /// The build.
            "step" => step: i32 = 0,
            /// Where the laser or the pen is, across.
            "x" => x: f32 = 0.0,
            /// And down.
            "y" => y: f32 = 0.0,
            /// A mark's words, or which blank.
            "text" => text: String = String::new(),
        }
    }
}

impl TakeEvent {
    /// `GO`: a move to a slide and build.
    pub const GO: &str = "GO";
    /// `OVERVIEW`: the whole deck shown.
    pub const OVERVIEW: &str = "OVERVIEW";
    /// `OVERVIEW_OFF`: and put away.
    pub const OVERVIEW_OFF: &str = "OVERVIEW_OFF";
    /// `BLANK`: black (`B`), white (`W`), or back to the slide.
    pub const BLANK: &str = "BLANK";
    /// `LASER`.
    pub const LASER: &str = "LASER";
    /// `LASER_OFF`.
    pub const LASER_OFF: &str = "LASER_OFF";
    /// `INK_START`: a stroke begun.
    pub const INK_START: &str = "INK_START";
    /// `INK`: and carried on.
    pub const INK: &str = "INK";
    /// `INK_CLEAR`.
    pub const INK_CLEAR: &str = "INK_CLEAR";
    /// `MARK`: a moment the creator marked.
    pub const MARK: &str = "MARK";
    /// `MIC_OFF`: another app took the microphone, or the phone's own switch turned it off: the take has no sound from here on.
    pub const MIC_OFF: &str = "MIC_OFF";
    /// `MIC_ON`: it is this app's again.
    pub const MIC_ON: &str = "MIC_ON";
    /// `LEFT`: the take ended because the app went out of sight.
    pub const LEFT: &str = "LEFT";
}

present_class! {
    /// `Take`: what happened, and the names of the files recorded beside it.
    Take {
        needs {
            /// Its id.
            "id" => id: String,
            /// The presentation it is of.
            "presentationId" => presentation_id: String,
        }
        has {
            /// Its name.
            "name" => name: String = String::new(),
            /// When it began, epoch ms.
            "startedAt" => started_at: i64 = 0,
            /// How long it runs.
            "durationMs" => duration_ms: i64 = 0,
            /// What happened.
            "events" => events: Vec<TakeEvent> = Vec::new(),
            /// The camera's file, when there was one.
            "camera" => camera: Option<String> = None,
            /// The microphone's.
            "audio" => audio: Option<String> = None,
            /// How far the camera's first frame is behind the take's clock.
            "cameraOffsetMs" => camera_offset_ms: i64 = 0,
            /// Frames a second.
            "fps" => fps: i32 = 30,
            /// The video last rendered from it.
            "rendered" => rendered: Option<String> = None,
            /// The shape it was written in.
            "version" => version: i32 = 1,
            /// Whether recording ended as it should.
            "finished" => finished: bool = true,
            /// The encoder of the last render.
            "renderedCodec" => rendered_codec: Option<String> = None,
            /// When that was.
            "renderedAt" => rendered_at: i64 = 0,
            /// The camera's picture mirrored when it is drawn.
            "mirror" => mirror: bool = true,
        }
    }
}

impl Take {
    /// `FILE`: the take's own file, in its folder.
    pub const FILE: &str = "take.json";
    /// `PRESENTATION`: the presentation as it was.
    pub const PRESENTATION: &str = "presentation.json";
    /// `CAMERA`: the desk's camera file.
    pub const CAMERA: &str = "camera.mkv";
    /// `CAMERA_FRAMES`: a phone's or a tablet's.
    pub const CAMERA_FRAMES: &str = "camera.frames";
    /// `AUDIO`: the microphone's.
    pub const AUDIO: &str = "audio.wav";
}

/// `TakeCodec`'s configuration.
const JSON: Config = Config { ignore_unknown_keys: true, explicit_nulls: false, ..Config::DEFAULT };

/// `TakeCodec.encode(t)`.
///
/// # Errors
///
/// A float that is not finite.
pub fn encode(t: &Take) -> Result<String, Failure> {
    kotlinx::encode(t, &JSON)
}

/// `TakeCodec.decode(text)`: none when the file does not read.
#[must_use]
pub fn decode(text: Option<&str>) -> Option<Take> {
    let take: Take = kotlinx::decode(text?, &JSON).ok()?;
    Some(Take { fps: rate(take.fps), ..take })
}

/// `silences(events, durationMs)`: the parts with no sound because another app had the microphone or it was off, from and to.
#[must_use]
pub fn silences(events: &[TakeEvent], duration_ms: i64) -> Vec<(i64, i64)> {
    let (mut out, mut since) = (Vec::new(), None);
    for e in events {
        match e.kind.as_str() {
            TakeEvent::MIC_OFF => since = since.or(Some(e.at)),
            TakeEvent::MIC_ON => out.extend(since.take().filter(|from| e.at > *from).map(|from| (from, e.at))),
            _ => {}
        }
    }
    out.extend(since.filter(|from| duration_ms > *from).map(|from| (from, duration_ms)));
    out
}

/// A place on the canvas.
pub type Point = (f32, f32);

/// `TakeState`: what the stage shows at one moment of a take.
#[derive(Debug, Clone, PartialEq)]
pub struct TakeState {
    /// Where the show is.
    pub cursor: Cursor,
    /// Where it moved from, none at the start.
    pub from: Option<Cursor>,
    /// When it last moved.
    pub since: i64,
    /// Whether that was backwards.
    pub back: bool,
    /// The whole deck shown.
    pub overview: bool,
    /// When it was last shown or put away.
    pub overview_since: i64,
    /// Which blank screen.
    pub blank: Option<String>,
    /// Where the laser is.
    pub laser: Option<Point>,
    /// The pen's strokes.
    pub ink: Vec<Vec<Point>>,
}

impl TakeState {
    /// The state a take begins in.
    #[must_use]
    pub fn at_start(cursor: Cursor) -> Self {
        Self {
            cursor,
            from: None,
            since: 0,
            back: false,
            overview: false,
            overview_since: 0,
            blank: None,
            laser: None,
            ink: Vec::new(),
        }
    }

    /// One event replayed onto it.
    pub(crate) fn apply(&mut self, e: &TakeEvent) {
        let point = (e.x, e.y);
        match e.kind.as_str() {
            TakeEvent::GO => {
                let (now, next) = (self.cursor, Cursor::new(e.slide, e.step));
                if next == now {
                    return;
                }
                self.back = (next.slide, next.step) < (now.slide, now.step);
                if next.slide != now.slide {
                    self.ink.clear();
                }
                self.from = Some(now);
                self.cursor = next;
                self.since = e.at;
            }
            TakeEvent::OVERVIEW | TakeEvent::OVERVIEW_OFF => {
                let on = e.kind == TakeEvent::OVERVIEW;
                if self.overview != on {
                    self.overview = on;
                    self.overview_since = e.at;
                }
            }
            TakeEvent::BLANK => self.blank = not_blank(&e.text).map(String::from),
            TakeEvent::LASER => self.laser = Some(point),
            TakeEvent::LASER_OFF => self.laser = None,
            TakeEvent::INK_START => self.ink.push(vec![point]),
            TakeEvent::INK => match self.ink.last_mut() {
                Some(stroke) => stroke.push(point),
                None => self.ink.push(vec![point]),
            },
            TakeEvent::INK_CLEAR => self.ink.clear(),
            _ => {}
        }
    }
}

/// `TakeTimeline.stateAt(events, t, start)`: replayed from the start, so any frame is drawn alone.
#[must_use]
pub fn state_at(events: &[TakeEvent], t: i64, start: Cursor) -> TakeState {
    let mut state = TakeState::at_start(start);
    for e in events.iter().take_while(|e| e.at <= t) {
        state.apply(e);
    }
    state
}

/// `TakeTimeline.slides(events, start)`: the slide in view at each move, and when.
#[must_use]
pub fn slides(events: &[TakeEvent], start: i32) -> Vec<(i64, i32)> {
    let mut out = vec![(0, start)];
    for e in events.iter().filter(|e| e.kind == TakeEvent::GO) {
        if out.last().is_none_or(|(_, slide)| *slide != e.slide) {
            out.push((e.at, e.slide));
        }
    }
    out
}

/// `TakeTimeline.frames(durationMs, fps)`: at least one.
#[must_use]
pub fn frames(duration_ms: i64, fps: i32) -> i32 {
    low_int(duration_ms.wrapping_mul(i64::from(rate(fps))).wrapping_add(999) / 1000).max(1)
}

/// `TakeTimeline.msOf(n, fps)`: a frame's moment.
#[must_use]
pub fn ms_of(n: i32, fps: i32) -> i64 {
    i64::from(n) * 1000 / i64::from(rate(fps))
}

/// `TakeTimeline.rate(fps)`: frames a second as they are drawn, a take's own 30 where a damaged one says none (B55).
#[must_use]
pub(crate) fn rate(fps: i32) -> i32 {
    if fps > 0 { fps } else { 30 }
}
