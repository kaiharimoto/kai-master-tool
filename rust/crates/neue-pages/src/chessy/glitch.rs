//! Her name with a glitch, where an empty conversation meets her (`ChessyGlitchName`): a pink and a violet copy split either
//! side of it, and every few seconds a short tear, a slice of it thrown sideways for a few frames. Between tears nothing is
//! drawn again, and with nobody there none begins.

use std::cell::Cell;
use std::rc::Rc;

use neue_core::ai::chessy::chessy_line::{NAME, SPOKEN};
use neue_core::kotlin::random::Random;
use neue_kit::fonts::MONO;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Modifier, Node, Painter, Rect as Box};
use neue_kit::text;
use neue_kit::tokens::TypeRole;
use skia_safe::canvas::SaveLayerRec;
use skia_safe::{BlendMode, Canvas, ClipOp, Paint, Rect, color_filters};

use super::ink::{PINK, VIOLET, hash};

/// How big she is written, in sp, and how high the line is.
const SIZE: f32 = 20.0;
const LINE: f32 = 28.0;
/// How long one frame of a tear stands, and how many a tear is.
const FRAME_MS: i64 = 55;
const FRAMES: i32 = 5;

/// Her name, and the tear it is in.
pub(crate) struct Name {
    random: Random,
    /// The tear drawn: 0 between two.
    tear: Rc<Cell<i32>>,
    /// The frames of a tear still to come, and when the next is due; none before her name is first seen.
    left: i32,
    due: Option<i64>,
}

impl Default for Name {
    fn default() -> Self {
        // `name.hashCode()`.
        let seed = NAME.bytes().fold(0i32, |hash, letter| hash.wrapping_mul(31).wrapping_add(i32::from(letter)));
        Name { random: Random::new(i64::from(seed)), tear: Rc::default(), left: 0, due: None }
    }
}

impl Name {
    /// `1800 + nextLong(3200)`.
    fn waits(&mut self) -> i64 {
        1_800 + (self.random.next_long().cast_unsigned() >> 1).cast_signed() % 3_200
    }

    /// When it next changes: a tear begins only while somebody is there, and one begun is seen out.
    pub fn due(&self, awake: bool) -> Option<i64> {
        let begun = self.left > 0 || self.tear.get() != 0;
        if awake || begun { Some(self.due.unwrap_or(i64::MIN)) } else { None }
    }

    /// Time passed. Whether it is to be drawn again.
    pub fn tick(&mut self, time: i64, awake: bool) -> bool {
        let Some(due) = self.due else {
            self.due = Some(time + self.waits());
            return false;
        };
        let begun = self.left > 0 || self.tear.get() != 0;
        if time < due || !(awake || begun) {
            return false;
        }
        if !begun {
            self.left = FRAMES;
        }
        if self.left > 0 {
            self.left -= 1;
            self.tear.set(self.random.next_int_range(1, 1_000));
            self.due = Some(time + FRAME_MS);
        } else {
            self.tear.set(0);
            self.due = Some(time + self.waits());
        }
        true
    }

    /// It, no wider than `most` pixels: smaller only where it would be cut.
    pub fn node(&self, kit: &Kit, most: i32) -> Node {
        let set = |size: f32| {
            let role = TypeRole {
                font: MONO.to_string(),
                weight: 400,
                size,
                line_height: size * LINE / SIZE,
                letter_spacing_thousandths_of_em: 0.0,
            };
            text::words(&kit.fonts, &role, kit.colors.ink, kit.sp(Role::Title), kit.raster, NAME)
        };
        let room = most as f32 * 0.96;
        let mut size = SIZE;
        let mut words = set(size);
        if words.max_width() > room && room > 0.0 {
            size *= room / words.max_width();
            words = set(size);
        }
        let (px, reach, tear) = (kit.density, size / 12.0, self.tear.clone());
        let (width, height) = (words.max_width().ceil() as i32, words.height().round() as i32);
        let paints = move |canvas: &Canvas, r: Box| {
            let saved = canvas.save();
            canvas.translate((r.x as f32, r.y as f32));
            let (w, h, t) = (r.width as f32, r.height as f32, tear.get());
            let split = px * reach * if t == 0 { 1.0 } else { 2.6 };
            let mut around = Rect::from_wh(w, h);
            around.outset((8.0 * px, 8.0 * px));
            for (tint, by) in [(PINK, split), (VIOLET, -split)] {
                let mut paint = Paint::default();
                paint.set_color_filter(color_filters::blend(tint, BlendMode::SrcIn)).set_alpha_f(0.85);
                canvas.save_layer(&SaveLayerRec::default().bounds(&around).paint(&paint));
                words.paint(canvas, (by, 0.0));
                canvas.restore();
            }
            words.paint(canvas, (0.0, 0.0));
            if t != 0 {
                let top = hash(t, 1) * h * 0.7;
                let tall = h * (0.18 + hash(t, 2) * 0.3);
                let by = (hash(t, 3) - 0.5) * 8.0 * px * reach;
                canvas.clip_rect(Rect::new(-8.0 * px, top, w + 8.0 * px, top + tall), ClipOp::Intersect, true);
                words.paint(canvas, (by, 0.0));
            }
            canvas.restore_to_count(saved);
        };
        Node::space().outside(vec![
            Modifier::Width(width),
            Modifier::Height(height),
            Modifier::Says(SPOKEN.to_string()),
            Modifier::Draw(Painter::unknown(Rc::new(paints))),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_tears_for_five_frames_every_few_seconds_and_begins_none_with_nobody_there() {
        let mut name = Name::default();
        assert!(!name.tick(0, true) && name.tear.get() == 0);
        for _ in 0..20 {
            let begins = name.due(true).expect("due");
            assert!(name.due(false).is_none(), "none begins");
            assert!(!name.tick(begins, false) && !name.tick(begins - 1, true));
            for frame in 0..5 {
                assert!(name.tick(begins + frame * FRAME_MS, frame == 0), "one begun is seen out");
                assert_ne!(name.tear.get(), 0);
                assert_eq!(name.due(false), Some(begins + (frame + 1) * FRAME_MS));
            }
            assert!(name.tick(begins + 5 * FRAME_MS, false) && name.tear.get() == 0);
            let waits = name.due(true).expect("due") - begins - 5 * FRAME_MS;
            assert!((1_800..5_000).contains(&waits), "{waits}");
        }
    }
}
