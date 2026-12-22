//! `core/present/play/Builds.kt`: a slide's builds in click steps, and how an element stands at a moment of one. Step 0
//! holds what runs by itself as the slide arrives; each "On click" begins the next.
//!
//! Parity lane: `present-show`.

use crate::kotlin;
use crate::layout::{at_most, coerce, float, narrow};
use crate::present::long_to_float;
use crate::present::present_model::{Anim, Element, Slide};
use crate::present::slide_layouts::ease;

/// `Track`: one build placed in time.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// The element.
    pub element: String,
    /// What it does.
    pub anim: Anim,
    /// When it starts, in its click step.
    pub start_ms: i32,
}

impl Track {
    /// `endMs`.
    #[must_use]
    pub fn end_ms(&self) -> i32 {
        self.start_ms.wrapping_add(self.anim.duration_ms.max(0))
    }
}

/// `SlideBuilds`: a slide's arrival and one step a click.
#[derive(Debug, Clone, PartialEq)]
pub struct SlideBuilds {
    /// Each step's builds.
    pub steps: Vec<Vec<Track>>,
}

impl SlideBuilds {
    /// `count`: how many states the slide has.
    #[must_use]
    pub fn count(&self) -> i32 {
        crate::present::size(self.steps.len())
    }

    /// `length(step)`: how long a step runs, in ms.
    #[must_use]
    pub fn length(&self, step: i32) -> i32 {
        self.steps.get(crate::present::at(step)).and_then(|s| s.iter().map(Track::end_ms).max()).unwrap_or(0)
    }
}

/// `ElementState`: how an element stands at a moment of a build.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementState {
    /// How visible.
    pub alpha: f32,
    /// How far right of home.
    pub dx: f32,
    /// How far below it.
    pub dy: f32,
    /// How large.
    pub scale: f32,
    /// How far turned.
    pub rotation: f32,
    /// The share a wipe has shown.
    pub clip: f32,
    /// The share of its words typed.
    pub reveal: f32,
    /// A glow round it.
    pub glow: f32,
}

impl ElementState {
    /// `SHOWN`: at rest.
    pub const SHOWN: Self =
        Self { alpha: 1.0, dx: 0.0, dy: 0.0, scale: 1.0, rotation: 0.0, clip: 1.0, reveal: 1.0, glow: 0.0 };
    /// `HIDDEN`.
    pub const HIDDEN: Self = Self { alpha: 0.0, ..Self::SHOWN };

    /// `visible`.
    #[must_use]
    pub fn visible(&self) -> bool {
        self.alpha > 0.001
    }
}

/// `RISE`: how far a rise or a drop travels.
pub const RISE: f32 = 60.0;
/// `FLY`: and a fly.
pub const FLY: f32 = 1100.0;

/// `compile(slide)`: its builds in steps, in their order and then by id.
#[must_use]
pub fn compile(slide: &Slide) -> SlideBuilds {
    let mut all: Vec<(&String, &Anim)> =
        slide.elements.iter().flat_map(|e| e.animations.iter().map(move |a| (&e.id, a))).collect();
    all.sort_by(|(_, a), (_, b)| a.order.cmp(&b.order).then_with(|| kotlin::compare(&a.id, &b.id)));
    let mut steps: Vec<Vec<Track>> = vec![Vec::new()];
    let (mut prev_start, mut prev_end) = (0_i32, 0_i32);
    for (element, anim) in all {
        if anim.trigger == Anim::ON_CLICK {
            steps.push(Vec::new());
            (prev_start, prev_end) = (0, 0);
        }
        let from = match anim.trigger.as_str() {
            Anim::ON_CLICK => 0,
            Anim::AFTER_PREVIOUS => prev_end,
            _ => prev_start,
        };
        let start_ms = from.wrapping_add(anim.delay_ms).max(0);
        let track = Track { element: element.clone(), anim: anim.clone(), start_ms };
        prev_start = track.start_ms;
        prev_end = prev_end.max(track.end_ms());
        if let Some(step) = steps.last_mut() {
            step.push(track);
        }
    }
    SlideBuilds { steps }
}

/// `state(builds, element, step, ms)`: an element `ms` into a step. The builds of earlier steps are done; an element
/// whose first build is an entrance is hidden until it runs.
#[must_use]
pub fn state(builds: &SlideBuilds, element: &Element, step: i32, ms: i64) -> ElementState {
    let mine: Vec<(i32, &Track)> = builds
        .steps
        .iter()
        .enumerate()
        .flat_map(|(i, tracks)| tracks.iter().map(move |t| (crate::present::size(i), t)))
        .filter(|(_, t)| t.element == element.id)
        .collect();
    let Some((_, first)) = mine.first() else { return ElementState::SHOWN };
    let mut state = if first.anim.kind == Anim::ENTRANCE { ElementState::HIDDEN } else { ElementState::SHOWN };
    let mut grown = 1.0;
    for (i, track) in mine {
        if i > step {
            break;
        }
        let p = if i < step { 1.0 } else { progress(track, ms) };
        if p <= 0.0 && i == step {
            // Not begun: an entrance waiting keeps it hidden, anything else leaves it be.
            break;
        }
        let a = &track.anim;
        let eased = ease::apply(if a.kind == Anim::EXIT { ease::IN } else { ease::OUT }, p);
        let scaled = |s: ElementState| ElementState { scale: s.scale * grown, ..s };
        state = match a.kind.as_str() {
            Anim::ENTRANCE => scaled(enter(&a.effect, eased)),
            Anim::EXIT if p >= 1.0 => ElementState::HIDDEN,
            Anim::EXIT => scaled(enter(&a.effect, 1.0 - eased)),
            _ => {
                let e = emphasis(&a.effect, p);
                let grow = a.effect == Anim::GROW;
                if grow {
                    grown = 1.0 + 0.12 * (if p >= 1.0 { 1.0 } else { eased });
                }
                let scale = if grow { grown } else { grown * e.scale };
                ElementState { scale, rotation: e.rotation, glow: e.glow, ..state }
            }
        };
    }
    state
}

fn progress(track: &Track, ms: i64) -> f32 {
    let d = track.anim.duration_ms;
    let t = ms.wrapping_sub(i64::from(track.start_ms));
    if t <= 0 {
        return 0.0;
    }
    if d <= 0 {
        return 1.0;
    }
    coerce(long_to_float(t) / float(d), 0.0, 1.0)
}

/// `enter(effect, p)`: an entrance at eased progress `p`, 0 not yet there and 1 arrived.
#[must_use]
pub fn enter(effect: &str, p: f32) -> ElementState {
    let shown = ElementState::SHOWN;
    let there = if p > 0.0 { 1.0 } else { 0.0 };
    let soon = at_most(p * 2.0, 1.0);
    match effect {
        Anim::RISE => ElementState { alpha: p, dy: (1.0 - p) * RISE, ..shown },
        Anim::DROP => ElementState { alpha: p, dy: -(1.0 - p) * RISE, ..shown },
        Anim::ZOOM => ElementState { alpha: p, scale: 0.6 + 0.4 * p, ..shown },
        Anim::WIPE => ElementState { alpha: there, clip: p, ..shown },
        Anim::FLY_LEFT => ElementState { alpha: soon, dx: -(1.0 - p) * FLY, ..shown },
        Anim::FLY_RIGHT => ElementState { alpha: soon, dx: (1.0 - p) * FLY, ..shown },
        Anim::TYPE => ElementState { alpha: there, reveal: p, ..shown },
        _ => ElementState { alpha: p, ..shown },
    }
}

/// `emphasis(effect, p)`: an emphasis at linear progress `p`, ending where it began but for a grow.
#[must_use]
pub fn emphasis(effect: &str, p: f32) -> ElementState {
    let wave = narrow((std::f64::consts::PI * f64::from(p)).sin());
    let shown = ElementState::SHOWN;
    match effect {
        Anim::PULSE => ElementState { scale: 1.0 + 0.08 * wave, ..shown },
        Anim::SPIN => {
            let rotation = if p >= 1.0 { 0.0 } else { 360.0 * ease::apply(ease::IN_OUT, p) };
            ElementState { rotation, ..shown }
        }
        Anim::GLOW => ElementState { glow: wave, ..shown },
        _ => shown,
    }
}
