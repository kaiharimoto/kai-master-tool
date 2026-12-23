//! `core/present/play/PresentShow.kt`: a presentation made ready to play, so the presenter and the recorder draw the
//! same thing at the same moment, and the deck's glide between two frames ([`between`], Kotlin's `StageTween`).
//!
//! Parity lane: `present-show`.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

use crate::kotlin;
use crate::layout::compare;
use crate::present::play::builds::{self, ElementState, SlideBuilds};
use crate::present::present_model::{DeckFocus, Element, Presentation, Slide};
use crate::present::profile_plan::ProfileSource;
use crate::present::speaker_cues::SpeakerCues;
use crate::present::stage::deck_stage::{self, StageCard, StageFrame, Telling};
use crate::present::stage::slide_camera;
use crate::present::stage::webcam_layout::{self, Box};
use crate::present::{at, put, size, themes};

/// `Cursor`: which slide, and how many of its clicks have been taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    /// The slide.
    pub slide: i32,
    /// The clicks.
    pub step: i32,
}

impl Cursor {
    /// `Cursor(slide, step)`.
    #[must_use]
    pub fn new(slide: i32, step: i32) -> Self {
        Self { slide, step }
    }
}

/// `CompiledShow`: each slide's builds, its zone, its stage and its deck's frame.
#[derive(Debug)]
pub struct CompiledShow {
    /// The presentation.
    pub presentation: Presentation,
    /// Each slide's builds.
    pub builds: Vec<SlideBuilds>,
    dim: f32,
    /// Which slides are deck slides shown, and what each talks about.
    deck_indices: Vec<i32>,
    steps: Vec<DeckFocus>,
    frames: RefCell<HashMap<(i32, bool), Rc<StageFrame>>>,
}

/// The slides shown that begin a part of the talk.
pub(crate) fn section_starts(p: &Presentation) -> Vec<i32> {
    let starts = |s: &Slide| !s.hidden && s.section.as_deref().is_some_and(|name| !kotlin::is_blank(name));
    (0..).zip(&p.slides).filter(|(_, s)| starts(s)).map(|(i, _)| i).collect()
}

impl CompiledShow {
    /// `CompiledShow(presentation)`.
    #[must_use]
    pub fn new(presentation: Presentation) -> Self {
        let builds = presentation.slides.iter().map(builds::compile).collect();
        let decks = presentation.slides.iter().enumerate().filter(|(_, s)| !s.hidden);
        let (deck_indices, steps) = decks.filter_map(|(i, s)| Some((size(i), s.deck.clone()?))).unzip();
        let dim = themes::of_presentation(&presentation).dim;
        Self { presentation, builds, dim, deck_indices, steps, frames: RefCell::default() }
    }

    /// `cues[i]`: a slide's notes, a cue a frame.
    #[must_use]
    pub fn cues(&self, i: i32) -> SpeakerCues {
        let blank = Slide::new("");
        SpeakerCues::for_slide(self.slide(i).unwrap_or(&blank), self.builds.get(at(i)).map_or(1, SlideBuilds::count))
    }

    /// `sectionStarts`: the slides shown that begin a part of the talk.
    #[must_use]
    pub fn section_starts(&self) -> Vec<i32> {
        section_starts(&self.presentation)
    }

    fn slide(&self, i: i32) -> Option<&Slide> {
        self.presentation.slides.get(at(i))
    }

    /// `zone(i)`: the camera's, on a slide.
    #[must_use]
    pub fn zone(&self, i: i32) -> Option<Box> {
        slide_camera::zone(&self.presentation, self.slide(i)?)
    }

    /// `stage(i)`: the room a slide leaves its content.
    #[must_use]
    pub fn stage(&self, i: i32) -> Box {
        webcam_layout::stage(self.zone(i).as_ref(), None, &webcam_layout::safe())
    }

    /// `deckFrame(i, overview)`: the deck on a deck slide, or the whole deck for any slide. Every band round the camera
    /// is tried, and the one that draws the largest cards kept.
    #[must_use]
    pub fn deck_frame(&self, i: i32, overview: bool) -> Option<Rc<StageFrame>> {
        let deck = self.presentation.deck.as_ref()?;
        if self.slide(i)?.deck.is_none() && !overview {
            return None;
        }
        if let Some(kept) = self.frames.borrow().get(&(i, overview)) {
            return Some(Rc::clone(kept));
        }
        let made = webcam_layout::bands(self.zone(i).as_ref(), &webcam_layout::safe())
            .iter()
            .map(|band| {
                let telling = Telling {
                    steps: &self.steps,
                    style: &self.presentation.style,
                    step: self.deck_step_of(i),
                    stage: band,
                    overview,
                    dim: self.dim,
                };
                deck_stage::frame(deck, &telling)
            })
            .reduce(|best, f| if compare(best.widest(), f.widest()) == Ordering::Less { f } else { best })?;
        let made = Rc::new(made);
        self.frames.borrow_mut().insert((i, overview), Rc::clone(&made));
        Some(made)
    }

    /// `deckStepOf(i)`: which deck step a slide is, or the last before it for any other slide.
    #[must_use]
    pub fn deck_step_of(&self, i: i32) -> i32 {
        let exact = self.deck_indices.iter().position(|it| *it == i);
        exact.or_else(|| self.deck_indices.iter().rposition(|it| *it < i)).map_or(0, size)
    }

    /// `slideFor(key)`: a profile's slide about that card in that pile, else the slide of the first deck step about it.
    #[must_use]
    pub fn slide_for(&self, key: &str) -> Option<i32> {
        let deck = self.presentation.deck.as_ref()?;
        let copy = deck_stage::copies(deck).into_iter().find(|c| c.key == key)?;
        let explains = |s: &Slide| {
            let of = |r: &ProfileSource| r.focus == Some(copy.id) && r.zone == copy.section;
            !s.hidden && s.source.as_ref().is_some_and(of) && s.elements.iter().any(|e| e.cards.contains(&copy.id))
        };
        if let Some(i) = self.presentation.slides.iter().position(explains) {
            return Some(size(i));
        }
        let about = |f: &DeckFocus| !f.all && deck_stage::focused(deck, f).iter().any(|k| k == key);
        self.deck_indices.get(self.steps.iter().position(about)?).copied()
    }

    fn visible(&self, i: i32) -> bool {
        self.slide(i).is_some_and(|s| !s.hidden)
    }

    fn count(&self) -> i32 {
        size(self.presentation.slides.len())
    }

    /// Every build of a slide done.
    fn done(&self, i: i32) -> Cursor {
        Cursor::new(i, self.builds.get(at(i)).map_or(0, |b| b.count() - 1))
    }

    /// `first`: the first slide shown.
    #[must_use]
    pub fn first(&self) -> Option<Cursor> {
        (0..self.count()).find(|i| self.visible(*i)).map(|i| Cursor::new(i, 0))
    }

    /// `last`: the last slide shown, every build done.
    #[must_use]
    pub fn last(&self) -> Option<Cursor> {
        (0..self.count()).rev().find(|i| self.visible(*i)).map(|i| self.done(i))
    }

    /// `next(c)`: the slide's next build, else the next slide shown; none at the end.
    #[must_use]
    pub fn next(&self, c: Cursor) -> Option<Cursor> {
        if c.step < self.done(c.slide).step {
            return Some(Cursor { step: c.step + 1, ..c });
        }
        (c.slide.wrapping_add(1)..self.count()).find(|i| self.visible(*i)).map(|i| Cursor::new(i, 0))
    }

    /// `previous(c)`: the build before, else the slide shown before, every build done.
    #[must_use]
    pub fn previous(&self, c: Cursor) -> Option<Cursor> {
        if c.step > 0 {
            return Some(Cursor { step: c.step - 1, ..c });
        }
        // Nothing past the last slide is shown, so the search begins there.
        (0..c.slide.min(self.count())).rev().find(|i| self.visible(*i)).map(|i| self.done(i))
    }

    /// `at(i, done)`: a slide arrived, or with every build done.
    #[must_use]
    pub fn at(&self, i: i32, done: bool) -> Option<Cursor> {
        self.slide(i)?;
        Some(if done { self.done(i) } else { Cursor::new(i, 0) })
    }

    /// `clicks`: how many the whole show takes.
    #[must_use]
    pub fn clicks(&self) -> i32 {
        (0..self.count()).filter(|i| self.visible(*i)).map(|i| self.done(i).step + 1).sum()
    }

    /// `state(c, element, ms)`.
    #[must_use]
    pub fn state(&self, c: Cursor, element: &Element, ms: i64) -> ElementState {
        self.builds.get(at(c.slide)).map_or(ElementState::SHOWN, |b| builds::state(b, element, c.step, ms))
    }
}

/// `StageTween.between(a, b, t)`: the deck `t` of the way from one frame to the next. Copies in both move and change;
/// those only in the second come in, small and clear, growing into place; those only in the first fade where they stood.
#[must_use]
pub fn between(a: Option<&StageFrame>, b: Option<&StageFrame>, t: f32) -> StageFrame {
    let (a, b) = match (a, b) {
        (None, None) => return StageFrame::default(),
        (Some(a), None) => return fade(a, 1.0 - t),
        (None, Some(b)) => return fade(b, t),
        (Some(a), Some(b)) => (a, b),
    };
    if t >= 1.0 {
        return b.clone();
    }
    if t <= 0.0 {
        return a.clone();
    }
    let to = |from: f32, into: f32| from + (into - from) * t;
    let mut cards = Vec::with_capacity(b.cards.len() + a.cards.len());
    for c in &b.cards {
        cards.push(if let Some(o) = a.card(&c.key) {
            StageCard {
                place: o.place.lerp(&c.place, t),
                alpha: to(o.alpha, c.alpha),
                emphasis: to(o.emphasis, c.emphasis),
                outer: if t < 0.5 { o.outer } else { c.outer },
                ..c.clone()
            }
        } else {
            let s = 0.82 + 0.18 * t;
            let p = &c.place;
            let place = Box::new(p.cx() - p.w * s / 2.0, p.cy() - p.h * s / 2.0, p.w * s, p.h * s);
            StageCard { place, alpha: c.alpha * t, ..c.clone() }
        });
    }
    for o in a.cards.iter().filter(|o| b.card(&o.key).is_none()) {
        cards.push(StageCard { alpha: o.alpha * (1.0 - t), emphasis: 0.0, ..o.clone() });
    }
    let mut labels = Vec::new();
    for l in &b.labels {
        let mut l = l.clone();
        match a.labels.iter().rfind(|o| o.group == l.group) {
            Some(o) => (l.place, l.alpha) = (o.place.lerp(&l.place, t), to(o.alpha, l.alpha)),
            None => l.alpha *= t,
        }
        labels.push(l);
    }
    for o in a.labels.iter().filter(|o| b.labels.iter().all(|l| l.group != o.group)) {
        let mut o = o.clone();
        o.alpha *= 1.0 - t;
        labels.push(o);
    }
    let mut colors = a.colors.clone();
    for (group, color) in &b.colors.0 {
        put(&mut colors, group.clone(), *color);
    }
    StageFrame { cards, labels, note: if t < 0.5 { a.note.clone() } else { b.note.clone() }, colors }
}

fn fade(f: &StageFrame, t: f32) -> StageFrame {
    let mut f = f.clone();
    for c in &mut f.cards {
        c.alpha *= t;
    }
    for l in &mut f.labels {
        l.alpha *= t;
    }
    f
}
