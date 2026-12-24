//! A presentation being shown (`Playing`, and the presenting half of `Presentations.kt`): where it is, what the last move was
//! and when, and what stands over the slide. Every time is the window's own clock, in milliseconds, handed in.
//!
//! Kotlin times a move from the last frame drawn (`since = now`), and nothing draws while a slide stands still: a move made
//! after a rest is over before its first frame. Here a move begins when it is made.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use neue_core::present::play::builds::ElementState;
use neue_core::present::play::present_show::{CompiledShow, Cursor};
use neue_core::present::present_model::{Element, Presentation, Slide, Transition};
use neue_core::present::record::take::TakeState;

use super::holder::Presentations;

/// How long the whole deck takes to come and go (`OVERVIEW_MS`).
pub const OVERVIEW_MS: i64 = 650;
/// How long a slide of the deck takes to become another's at least.
const GLIDE_MS: i64 = 700;
/// How long the pointer rests before a show hides it (`IDLE_MS`).
pub const IDLE_MS: i64 = 2_000;
/// Far past the end of any build.
const DONE: i64 = i64::MAX / 4;

/// What the whole screen is instead of the slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blank {
    /// Black (B).
    Black,
    /// White (W).
    White,
}

/// `Playing`.
#[allow(clippy::struct_excessive_bools)] // Each a switch of the show's own, read alone.
pub struct Playing {
    /// What is shown.
    pub of: Arc<Presentation>,
    /// The same, compiled.
    pub show: Rc<CompiledShow>,
    /// Whether the window was full before it began, and stays so after it.
    pub was_full: bool,
    /// Whether this one alone has its slides in a window of their own.
    pub recorder: bool,
    /// Where it is.
    pub cursor: Cursor,
    /// Where it was before the last move.
    pub from: Option<Cursor>,
    /// When that move was.
    since: i64,
    /// The last move went back: what arrives has its builds done.
    pub backward: bool,
    /// The whole deck over the slide (D).
    pub overview: bool,
    /// When it last came or went; none before it has.
    overview_since: Option<i64>,
    /// Black or white over everything.
    pub blank: Option<Blank>,
    /// The pointer is a laser.
    pub laser: bool,
    /// Where it points, on the slide.
    pub laser_at: Option<(f32, f32)>,
    /// The pointer draws.
    pub pen: bool,
    /// What it drew on this slide, a stroke at a time.
    pub ink: Vec<Vec<(f32, f32)>>,
    /// The speaker's notes over the slide.
    pub notes: bool,
    /// When the show began, and the slide it is on.
    pub started: i64,
    /// The slide it is on.
    pub slide_started: i64,
    /// Whether each slide's time is written on it at the end.
    pub rehearse: bool,
    timings: HashMap<String, i64>,
    /// When the pointer last moved over the slide, and whether it is hidden since.
    pub pointed: i64,
    /// Hidden since.
    pub idle: bool,
}

impl Playing {
    /// `p` shown from `start`, at `time`.
    pub fn new(of: Arc<Presentation>, show: Rc<CompiledShow>, start: Cursor, time: i64) -> Self {
        Playing {
            of,
            show,
            was_full: false,
            recorder: false,
            cursor: start,
            from: None,
            since: time,
            backward: false,
            overview: false,
            overview_since: None,
            blank: None,
            laser: false,
            laser_at: None,
            pen: false,
            ink: Vec::new(),
            notes: false,
            started: time,
            slide_started: time,
            rehearse: false,
            timings: HashMap::new(),
            pointed: time,
            idle: false,
        }
    }

    /// The slide numbered `i`.
    pub fn slide_at(&self, i: i32) -> Option<&Slide> {
        self.of.slides.get(usize::try_from(i).ok()?)
    }

    /// The slide it is on.
    pub fn slide(&self) -> Option<&Slide> {
        self.slide_at(self.cursor.slide)
    }

    /// The slide it is leaving, or left last; none when the last move stayed on this one.
    pub fn left(&self) -> Option<(i32, &Slide)> {
        let from = self.from?.slide;
        (from != self.cursor.slide).then(|| Some((from, self.slide_at(from)?))).flatten()
    }

    /// The time spent on the slide it is on, written down.
    fn clock_out(&mut self, time: i64) {
        if let Some(id) = self.slide().map(|slide| slide.id.clone()) {
            *self.timings.entry(id).or_default() += time - self.slide_started;
        }
        self.slide_started = time;
    }

    /// `moveTo`.
    pub fn move_to(&mut self, next: Cursor, back: bool, time: i64) {
        if next == self.cursor {
            return;
        }
        if next.slide != self.cursor.slide {
            self.clock_out(time);
            self.ink.clear();
        }
        self.from = Some(self.cursor);
        (self.backward, self.cursor, self.since) = (back, next, time);
    }

    /// Whether both slides of the last move are the deck's, so it glides from one to the other.
    pub fn glides(&self) -> bool {
        self.left().is_some_and(|(_, left)| left.deck.is_some()) && self.slide().is_some_and(|s| s.deck.is_some())
    }

    /// The fraction of the way into the slide, eased; 1 once arrived (`arrived`).
    pub fn arrived(&self, time: i64) -> f32 {
        let (Some(_), Some(slide)) = (self.left(), self.slide()) else { return 1.0 };
        let (glides, takes) = (self.glides(), i64::from(slide.transition.duration_ms));
        if slide.transition.kind == Transition::NONE && !glides {
            return 1.0;
        }
        let takes = if glides { takes.max(GLIDE_MS) } else { takes };
        eased((time - self.since).max(0) as f32 / takes.max(1) as f32)
    }

    /// How much of the whole deck is over the slide (`overviewAmount`).
    pub fn overview_amount(&self, time: i64) -> f32 {
        let gone = self.overview_since.map_or(1.0, |since| (time - since).max(0) as f32 / OVERVIEW_MS as f32);
        let e = eased(gone);
        if self.overview { e } else { 1.0 - e }
    }

    /// As the presenter stood at a moment of a take.
    pub fn replay(&mut self, state: &TakeState) {
        /// So long ago that everything it began is done, and no sum of it runs over.
        const LONG_AGO: i64 = i64::MIN / 8;
        (self.cursor, self.from, self.backward) = (state.cursor, state.from, state.back);
        // The slide the take began on is already in: its builds were run before, or in the count-in.
        self.since = if state.from.is_none() && state.since == 0 { LONG_AGO } else { state.since };
        self.overview = state.overview;
        self.overview_since = (state.overview || state.overview_since != 0).then_some(state.overview_since);
        self.blank = state.blank.as_deref().map(|blank| if blank == "W" { Blank::White } else { Blank::Black });
        (self.laser, self.laser_at) = (state.laser.is_some(), state.laser);
        self.ink.clone_from(&state.ink);
    }

    /// How long the builds wait for the slide: they begin once most of it is in (`transitionLead`).
    fn lead(&self) -> i64 {
        match (self.left(), self.slide()) {
            (Some(_), Some(slide)) if slide.transition.kind != Transition::NONE => {
                (slide.transition.duration_ms as f32 * 0.6) as i64
            }
            _ => 0,
        }
    }

    /// An element's build state now.
    pub fn state(&self, e: &Element, time: i64) -> ElementState {
        let ms = if self.backward { DONE } else { (time - self.since - self.lead()).max(0) };
        self.show.state(self.cursor, e, ms)
    }

    /// How long after a move nothing moves any more (`settleMs`).
    fn settles(&self) -> i64 {
        let transition = self.slide().map_or(0, |slide| i64::from(slide.transition.duration_ms));
        let builds = usize::try_from(self.cursor.slide).ok().and_then(|i| self.show.builds.get(i));
        let builds = builds.map_or(0, |builds| i64::from(builds.length(self.cursor.step)));
        transition.max(GLIDE_MS) + builds + self.lead() + 80
    }

    /// Whether anything moves by itself: a slide arriving, a build, the whole deck coming or going.
    pub fn moving(&self, time: i64) -> bool {
        time - self.since <= self.settles() || self.overview_since.is_some_and(|at| time - at <= OVERVIEW_MS + 50)
    }

    /// The whole deck brought out, or put back; nothing without a deck.
    pub fn toggle_overview(&mut self, time: i64) {
        if self.of.deck.is_some() {
            (self.overview, self.overview_since) = (!self.overview, Some(time));
        }
    }

    /// What is over the slide put away by a move, which it is then spent on (`next`, `previous`).
    fn uncovers(&mut self, time: i64) -> bool {
        if self.blank.take().is_some() {
            return true;
        }
        if self.overview {
            self.toggle_overview(time);
            return true;
        }
        false
    }

    /// The next click.
    pub fn next(&mut self, time: i64) {
        if !self.uncovers(time)
            && let Some(next) = self.show.next(self.cursor)
        {
            self.move_to(next, false, time);
        }
    }

    /// The one before.
    pub fn previous(&mut self, time: i64) {
        if !self.uncovers(time)
            && let Some(previous) = self.show.previous(self.cursor)
        {
            self.move_to(previous, true, time);
        }
    }

    /// The first slide shown, or the last.
    pub fn to_end(&mut self, last: bool, time: i64) {
        if let Some(to) = if last { self.show.last() } else { self.show.first() } {
            self.move_to(to, !last, time);
        }
    }

    /// `goToSlide`.
    pub fn go_to(&mut self, index: i32, time: i64) {
        let Some(next) = self.show.at(index, false) else { return };
        if self.overview {
            self.toggle_overview(time);
        }
        self.move_to(next, index < self.cursor.slide, time);
    }

    /// Black or white, or the slide back.
    pub fn blank(&mut self, kind: Blank) {
        self.blank = (self.blank != Some(kind)).then_some(kind);
    }

    /// The laser, which puts the pen away.
    pub fn toggle_laser(&mut self) {
        self.laser = !self.laser;
        self.pen &= !self.laser;
    }

    /// The pen, which puts the laser away.
    pub fn toggle_pen(&mut self) {
        self.pen = !self.pen;
        self.laser &= !self.pen;
    }

    /// The pen comes down at `at`, or goes on to it.
    pub fn draw(&mut self, at: (f32, f32), begins: bool) {
        match self.ink.last_mut() {
            Some(stroke) if !begins => stroke.push(at),
            _ if begins => self.ink.push(vec![at]),
            _ => {}
        }
    }

    /// The slide a press on the whole deck at `at` asks for: the one that talks about the card there.
    pub fn talks_of(&self, at: (f32, f32)) -> Option<i32> {
        let frame = self.show.deck_frame(self.cursor.slide, true)?;
        let card = frame.cards.iter().find(|card| card.place.contains(at.0, at.1))?;
        self.show.slide_for(&card.key)
    }
}

/// `Ease.apply(IN_OUT, …)` of a fraction.
fn eased(t: f32) -> f32 {
    neue_core::present::slide_layouts::ease::apply(neue_core::present::slide_layouts::ease::IN_OUT, t.clamp(0.0, 1.0))
}

impl Presentations {
    /// Whether the slides of the show, or of the next, are in a window of their own (`inSlidesWindow`).
    pub fn in_slides_window(&self) -> bool {
        self.slides_window || self.playing.as_ref().is_some_and(|playing| playing.recorder)
    }

    /// `present(from)`: the one open shown from slide `from`, or from the first when that one is hidden. Whether it is.
    pub fn play(&mut self, from: usize, time: i64) -> bool {
        self.flush();
        let Some(of) = self.open().cloned() else { return false };
        let show = self.stands.show(&of);
        let seen = of.slides.get(from).is_some_and(|slide| !slide.hidden);
        let from = i32::try_from(from).ok().filter(|_| seen).and_then(|from| show.at(from, false));
        let Some(start) = from.or_else(|| show.first()) else { return false };
        self.stands.begin();
        self.playing = Some(Playing::new(of, show, start, time));
        true
    }

    /// `stop`: the show over, the slide it ended on in view, and a rehearsal's times on its slides.
    pub fn stop(&mut self, time: i64) {
        let Some(mut playing) = self.playing.take() else { return };
        let Some(open) = self.open().cloned() else { return };
        let on = usize::try_from(playing.cursor.slide).ok().and_then(|at| open.slides.get(at));
        if let Some(id) = on.map(|slide| slide.id.clone()) {
            self.turn_to(Some(&id));
        }
        if playing.rehearse {
            playing.clock_out(time);
            let timed = |slide: &Slide| Slide {
                duration_ms: playing.timings.get(&slide.id).copied().or(slide.duration_ms),
                ..slide.clone()
            };
            let slides = open.slides.iter().map(timed).collect();
            self.commit(Presentation { slides, ..(*open).clone() }, "Rehearsed timings", None);
        }
    }
}
