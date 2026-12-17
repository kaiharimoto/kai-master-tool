//! The builder in a window, its clock kept by hand, touched by fingers as a touch screen hands them over.

use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Placed, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::{self, BuilderState, Form, Frame};
use neue_pages::desk::{Desk, Input, Outcome, View};
use neue_pages::faces::Faces;
use neue_pages::fingers::{Finger, FingerPhase};

/// The builder in a window, with a clock kept by hand and touched by fingers.
pub struct Hands {
    pub state: BuilderState,
    pub faces: Faces,
    pub desk: Desk,
    pub kit: Kit,
    pub size: (i32, i32),
    pub page: Placed,
    pub frame: Frame,
    pub clock: i64,
}

impl Hands {
    /// The scene at `width` × `height` pixels and `density`, as `form`.
    pub fn new(form: Form, width: i32, height: i32, density: f32) -> Self {
        let (mut state, faces) = super::scene();
        state.form = form;
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), density);
        let page = measure(&builder::page(&kit, &state, &faces, width, height), Constraints::fixed(width, height));
        let frame = Frame::of(&state, width, height, density);
        Hands { state, faces, desk: Desk::new(), kit, size: (width, height), page, frame, clock: 1_000 }.laid()
    }

    pub fn laid(mut self) -> Self {
        self.lay_out();
        self
    }

    pub fn lay_out(&mut self) {
        let (width, height) = self.size;
        self.page = measure(
            &builder::page(&self.kit, &self.state, &self.faces, width, height),
            Constraints::fixed(width, height),
        );
        self.frame = Frame::of(&self.state, width, height, self.kit.density);
    }

    pub fn dispatch(&mut self, input: Input<'_>) -> Outcome {
        let outcome =
            self.desk.dispatch(&mut self.state, &View { page: &self.page, frame: &self.frame }, input, self.clock);
        if outcome.redraw {
            self.lay_out();
        }
        outcome
    }

    pub fn finger(&mut self, id: i32, phase: FingerPhase, (x, y): (f32, f32)) -> Outcome {
        let time = self.clock;
        self.dispatch(Input::Finger(Finger { id, phase, x, y, time }))
    }

    /// Time passing, a tick at a time as a window keeps it.
    pub fn wait(&mut self, ms: i64) {
        let end = self.clock + ms;
        while self.clock < end {
            self.clock = (self.clock + 50).min(end);
            self.dispatch(Input::Tick);
        }
    }

    pub fn tap(&mut self, at: (f32, f32)) {
        self.finger(0, FingerPhase::Down, at);
        self.clock += 40;
        self.finger(0, FingerPhase::Up, at);
    }

    /// A double-tap: two taps, the second 120 ms after the first lifts.
    pub fn double_tap(&mut self, first: (f32, f32), second: (f32, f32)) {
        self.tap(first);
        self.clock += 120;
        self.tap(second);
    }

    /// A finger from `from` to `to` in `steps` moves 16 ms apart, then lifted.
    pub fn drag(&mut self, from: (f32, f32), to: (f32, f32), steps: i32) {
        self.finger(0, FingerPhase::Down, from);
        for i in 1..=steps {
            self.clock += 16;
            let t = i as f32 / steps as f32;
            self.finger(0, FingerPhase::Moved, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
        }
        self.clock += 16;
        self.finger(0, FingerPhase::Up, to);
    }

    /// The middle of the box named `name`.
    pub fn middle(&self, name: &str) -> (f32, f32) {
        let r = self.rect(name);
        (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
    }

    pub fn rect(&self, name: &str) -> [f32; 4] {
        self.page
            .targets(name)
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("{name} is not on the page"))
            .1
    }

    pub fn main(&self) -> usize {
        self.state.deck.main.len()
    }

    pub fn total(&self) -> usize {
        self.state.deck.total_cards()
    }
}
