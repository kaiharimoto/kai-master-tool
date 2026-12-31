//! Chessy, drawn (`ai/chessy/`): the cat girl who takes Ai's place, live from the pictures kai approved. Every layer is a
//! mesh bent by `neue_core::ai::chessy`'s rig and warp: her head turns in depth toward the pointer, her hair, bows and bell
//! swing after it, she breathes, blinks, twitches an ear, and talks. What moves is the rig's; these files draw its frames.
//!
//! - [`pictures`]: her pack and her pictures, decoded off the window's thread.
//! - [`figure`]: one frame of her, in any mood and on her way to another.
//! - [`mesh`]: a picture as a grid of triangles.
//! - `glitch`: her name as an empty conversation meets her.
//! - `ink`: her marks, filled with the cards' foil.
//! - [`crew`]: her copies beside what Ai's tools work on.
//! - [`petting`]: her out large in a room of her own, with a hand on her, toys and gifts.
//! - [`takeover`]: the cinematic she breaks in with, over the live app, and Ai's question at its end.
//! - [`stage`]: what of her stands over the whole window, and when it wants a tick.
//! - [`LiveChessy`]: her alive, asking for its next step and no more, as [`LiveFace`](crate::ai_face::LiveFace) does.

mod copies;
pub mod crew;
mod drawer;
pub mod figure;
mod gifts;
pub(crate) mod glitch;
mod ink;
mod mesh;
mod pen;
pub mod petting;
pub mod pictures;
mod prints;
mod room;
mod say;
pub mod sounds;
pub mod stage;
pub mod takeover;
mod takeover_ink;
mod toys;

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chessy::chessy_amie::HEAD_BELOW_DP;
use neue_core::ai::chessy::chessy_mood::ChessyMarks;
use neue_core::ai::chessy::chessy_mood_blend::ChessyMoodBlend;
use neue_core::ai::chessy::chessy_rig::{ChessyFrame, ChessyRig, MAX_STEP, Moment};
use neue_core::ai::chessy::speech_text::SpeechText;
use neue_kit::kit::Kit;
use neue_kit::layout::{Draws, Modifier, Node, Painter, Rect};
use neue_kit::tokens::Colors;
use skia_safe::{Canvas, IRect, Matrix};

use crate::ai_face::REST_SETTLE_MS;
use crate::shell::Ambient;
use figure::Figure;
use pictures::Assets;

/// The smallest she is drawn, in dp: kai wants her never too small to be read (`ChessySizes.MIN`).
pub const MIN: f32 = 104.0;
/// At the message box, where she lives (`ChessySizes.chat`).
pub const CHAT: f32 = 132.0;
/// The same on a phone.
pub const CHAT_PHONE: f32 = 112.0;
/// An empty conversation's hello (`ChessySizes.greeting`).
pub const GREETING: f32 = 168.0;

/// The pointer in her room (`drawPaw`), its middle at a point, `px` pixels a dp, squashed onto her while it is pressed.
pub fn paw(canvas: &Canvas, at: (f32, f32), px: f32, pressed: bool, look: &Colors) {
    ink::paw(canvas, at, px, pressed, look, 1.0);
}

/// Between two of her steps while she is lively, in milliseconds: sixty a second.
const FRAME_MS: i64 = 17;
/// Between calm ones, only her drift and her breath moving: a wait and a frame (`CALM_STEP_MS`).
const CALM_MS: i64 = 50 + FRAME_MS;
/// Between steps while she sleeps: about eight a second (`SLEEP_STEP_MS`).
const SLEEP_MS: i64 = 100 + FRAME_MS;
/// Later than this and nobody was drawing her: she goes on from where she stood.
const LOST_MS: i64 = 1_000;

/// One moment of her, as it is drawn.
struct Shown {
    frame: ChessyFrame,
    body: ChessyMarks,
    blend: ChessyMoodBlend,
    light: (f32, f32),
}

/// `ChessyAvatar`: her alive, `size` dp wide, stepped by the ticks she asks for. All times are the inputs' own, in
/// milliseconds.
pub struct LiveChessy {
    rig: ChessyRig,
    body: ChessyMarks,
    blend: ChessyMoodBlend,
    words: SpeechText,
    size: f32,
    /// Turning to a hand is lively, stepped every frame: her room and the takeover, where she answers it at once.
    answers_hand: bool,
    worn: Expression,
    /// What she is saying, so far; none while she is silent.
    saying: Option<String>,
    /// She talks, and nothing says in what words: her mouth goes as it will.
    talking: bool,
    last: Option<i64>,
    /// When she was first stepped with nobody there.
    rested: Option<i64>,
    /// Her middle in the window and her width, in pixels, once she has been laid out.
    stands: Option<[f32; 3]>,
    /// Her as she stands, which what is laid out draws whenever it is painted; none until she is first drawn.
    drawn: Rc<RefCell<Option<Rc<Shown>>>>,
    /// Her on the screen as she was last drawn with her aura.
    printed: Rc<RefCell<Option<Standing>>>,
}

/// Her on the screen: as she stood; by what matrix, in what box and through what opening; and her pixels.
type Standing = (Rc<Shown>, (Matrix, (i32, i32), Option<IRect>), ink::Printed);

impl LiveChessy {
    /// Her `size` dp wide, her blinks and glances as `seed` has them; `answers_hand` where she is petted.
    pub fn new(size: f32, seed: i32, answers_hand: bool) -> Self {
        LiveChessy {
            rig: ChessyRig::new(seed, false, 1.0),
            body: ChessyMarks::new(false),
            blend: ChessyMoodBlend::new(false),
            words: SpeechText::default(),
            size,
            answers_hand,
            worn: Expression::Idle,
            saying: None,
            talking: false,
            last: None,
            rested: None,
            stands: None,
            drawn: Rc::default(),
            printed: Rc::default(),
        }
    }

    /// What she wears.
    pub fn wears(&self) -> Expression {
        self.worn
    }

    /// What moves her, for a hand to flick her bell or an ear, or to carry her.
    pub fn rig(&mut self) -> &mut ChessyRig {
        &mut self.rig
    }

    /// Where she was laid out, for her to look at the pointer from.
    pub fn stands(&mut self, r: Rect) {
        let wide = r.width as f32;
        self.stands = Some([r.x as f32 + wide / 2.0, r.y as f32 + r.height as f32 * 0.45, wide]);
    }

    /// The same by her middle and her width, in the window's pixels.
    pub(super) fn stands_at(&mut self, at: [f32; 3]) {
        self.stands = Some(at);
    }

    /// Drawn `size` dp wide from now on.
    pub(super) fn resize(&mut self, size: f32) {
        self.size = size;
    }

    /// What she says, so far, for her mouth to follow; none once she has said it.
    pub fn says(&mut self, words: Option<&str>) {
        if self.saying.as_deref() != words {
            self.saying = words.map(ToString::to_string);
        }
    }

    /// She talks, or stops, with no words for her mouth to follow.
    pub(super) fn talks(&mut self, on: bool) {
        self.talking = on;
    }

    /// Whether something of her moves that a calm step would show as a jump.
    fn lively(&self) -> bool {
        self.rig.frame().lively || self.saying.is_some() || self.talking || self.body.busy() || self.blend.busy()
    }

    /// When her next step is due: at once before the first.
    pub fn due(&self) -> i64 {
        let every = match (self.lively(), self.worn) {
            (true, _) => FRAME_MS,
            (false, Expression::Sleeping) => SLEEP_MS,
            (false, _) => CALM_MS,
        };
        self.last.map_or(i64::MIN, |last| last + every)
    }

    /// The step she still wants though nobody is there ([`LiveFace::settles`](crate::ai_face::LiveFace::settles)).
    pub fn settles(&self, ambient: &Ambient) -> Option<i64> {
        self.last?;
        let due = self.due();
        let settling = self.rig.frame().lively || self.body.busy() || self.blend.busy();
        let still = ambient.awake(due) || !settling;
        (!still && self.rested.is_none_or(|from| due - from <= REST_SETTLE_MS)).then_some(due)
    }

    /// Steps her to `time`, wearing `expression`, looking at the pointer at `pointer` in the window or about her. Nothing
    /// before a step is due, but where she is to wear another mood. Whether she is to be drawn again.
    pub fn tick(&mut self, time: i64, ambient: &Ambient, expression: Expression, pointer: Option<(f32, f32)>) -> bool {
        if time < self.due() && self.worn == expression {
            return false;
        }
        self.rested = if ambient.awake(time) { None } else { self.rested.or(Some(time)) };
        let since = self.last.map(|last| time - last).filter(|since| (0..LOST_MS).contains(since));
        let dt = since.map_or(16.0, |ms| (ms as f32).min(MAX_STEP));
        self.last = Some(time);
        self.worn = expression;
        self.body.show(expression);
        self.body.step(dt / 1000.0);
        // A new mood arrives behind a blink; not the first.
        let was = self.blend.showing();
        self.blend.show(expression);
        if was.is_some_and(|was| was != expression) {
            self.rig.blink_now();
        }
        self.blend.step(dt / 1000.0);
        // A mood turned inward, or with its eyes shut, looks where it is going and not at the pointer.
        let mood = *self.blend.to();
        let aim =
            pointer.zip(self.stands).filter(|(_, [.., w])| mood.follows && *w > 0.0).map(|((x, y), [cx, cy, w])| {
                let toward = |v: f32| (v / (w * 1.5)).clamp(-1.0, 1.0);
                (toward(x - cx), toward(y - cy))
            });
        self.words.feed(self.saying.as_deref().unwrap_or_default());
        let [body_x, body_y, ..] = self.body.body();
        let moment = Moment {
            aim,
            talking: self.saying.is_some() || self.talking,
            blinks: mood.blinks(),
            blink_rate: mood.blink_rate,
            rest_x: mood.rest_x,
            rest_y: mood.rest_y,
            breath_period: mood.breath_period,
            breath_depth: mood.breath_depth,
            body_x,
            body_y,
            aim_lively: self.answers_hand,
        };
        let words = if self.talking { None } else { Some(&mut self.words) };
        self.rig.step(dt, &moment, words);
        // Nobody draws one that was never laid out.
        if self.drawn.borrow().is_some() {
            self.drawn.replace(Some(Rc::new(self.shown())));
        }
        true
    }

    /// Her as she stands, `all` her pictures; the empty place she will stand in while they are not here.
    pub fn node(&self, kit: &Kit, all: Option<&Rc<Assets>>) -> Node {
        let side = kit.px(self.size);
        let mut own = vec![Modifier::Width(side), Modifier::Height(side), Modifier::Describes("Chessy".to_string())];
        if let Some(all) = all {
            own.push(Modifier::Draw(Painter::unknown(self.paints(all))));
        }
        Node::space().outside(own)
    }

    /// What draws her in the box it is given, as she stands when it is painted.
    pub fn paints(&self, all: &Rc<Assets>) -> Rc<Draws> {
        self.drawn.borrow_mut().get_or_insert_with(|| Rc::new(self.shown()));
        let drawn = self.drawn.clone();
        let head = self.size < HEAD_BELOW_DP;
        let all = all.clone();
        Rc::new(move |canvas: &Canvas, r: Rect| {
            let Some(shown) = drawn.borrow().clone() else { return };
            let saved = canvas.save();
            canvas.translate((r.x as f32, r.y as f32));
            let figure = Figure {
                frame: &shown.frame,
                mood: *shown.blend.to(),
                body: Some(&shown.body),
                blend: Some(&shown.blend),
                head,
                light: shown.light,
            };
            figure::draw(canvas, (r.width as f32, r.height as f32), &all, &figure);
            canvas.restore_to_count(saved);
        })
    }

    /// What draws her in the box it is given with her aura round her, `t` seconds into it. Without a graphics card she is drawn
    /// once for all three of her, and not again while only the aura moves.
    pub(super) fn paints_glowing(&self, all: &Rc<Assets>, t: f32) -> Rc<Draws> {
        let (draws, now, printed) = (self.paints(all), self.drawn.clone(), self.printed.clone());
        Rc::new(move |canvas: &Canvas, r: Rect| {
            let (size, own) = ((r.width as f32, r.height as f32), Rect { x: 0, y: 0, ..r });
            let her = |canvas: &Canvas| draws(canvas, own);
            let stands = (canvas.local_to_device_as_3x3(), (r.width, r.height), canvas.device_clip_bounds());
            let Some(shown) = now.borrow().clone() else { return };
            let mut kept = printed.borrow_mut();
            let same = kept.as_ref().is_some_and(|(was, stood, _)| Rc::ptr_eq(was, &shown) && *stood == stands);
            if !same {
                *kept = ink::Printed::of(canvas, size, &her).map(|print| (shown, stands, print));
            }
            match kept.as_ref() {
                Some((.., print)) => ink::aura_of(canvas, size, t, print),
                None => ink::aura(canvas, size, t, &her),
            }
        })
    }

    fn shown(&self) -> Shown {
        // The light on her marks drifts slowly round them.
        let clock = self.last.unwrap_or_default() as f64 / 1000.0;
        let light = (((clock * 0.6).sin() * 0.7) as f32, ((clock * 0.45).cos() * 0.7) as f32);
        Shown { frame: self.rig.frame().clone(), body: self.body.clone(), blend: self.blend.clone(), light }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::ai::chessy::chessy_mood::ChessyMood;

    /// `draws` on paper, a byte a channel.
    fn painted(side: i32, draws: impl FnOnce(&Canvas)) -> Vec<u8> {
        neue_kit::fonts::draws_its_fastest();
        let mut surface = skia_safe::surfaces::raster_n32_premul((side * 2, side * 2)).expect("a surface");
        surface.canvas().clear(skia_safe::Color::WHITE);
        draws(surface.canvas());
        surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec()
    }

    #[test]
    fn drawn_once_for_her_and_her_aura_she_is_as_drawn_three_times() {
        let all = Rc::new(Assets::read().expect("her pictures"));
        let side = 300;
        for (i, worn) in [Expression::Idle, Expression::Love, Expression::Angry].into_iter().enumerate() {
            let mut her = LiveChessy::new(300.0, 5, true);
            for step in 0..40 {
                her.tick(step * FRAME_MS, &Ambient::default(), worn, None);
            }
            // Tearing and whole, upright and leaning.
            for t in 0..12 {
                let t = t as f32 / 12.0 + i as f32;
                let lies = |canvas: &Canvas| {
                    canvas.translate((150.0, 140.0)).rotate(t * 3.0, None).scale((1.02, 0.97));
                };
                let place = Rect { x: 0, y: 0, width: side, height: side };
                let (thrice, once) = (her.paints(&all), her.paints_glowing(&all, t));
                let thrice = painted(side, |canvas| {
                    lies(canvas);
                    ink::aura(canvas, (300.0, 300.0), t, &|canvas: &Canvas| thrice(canvas, place));
                });
                let first = painted(side, |canvas| {
                    lies(canvas);
                    once(canvas, place);
                });
                let again = painted(side, |canvas| {
                    lies(canvas);
                    once(canvas, place);
                });
                assert!(first == again, "what is kept of her is what was drawn");
                let by = |(a, b): (&[u8], &[u8])| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
                let off: Vec<u8> = thrice.chunks_exact(4).zip(first.chunks_exact(4)).map(by).collect();
                let seen = |most: u8| off.iter().filter(|by| **by > most).count();
                // Her copies' outlines alone, which slip by whole pixels here: of the ninety thousand of her box.
                assert!(seen(32) < 450 && seen(4) < 1_800, "{worn:?} at {t}: {} and {}", seen(32), seen(4));
            }
        }
    }

    /// The ticks she asks for from `from` for `ms`, given each as it falls due, as the window gives them.
    fn asked(her: &mut LiveChessy, ambient: &Ambient, worn: Expression, from: i64, ms: i64) -> Vec<i64> {
        let mut at = Vec::new();
        let mut now = from;
        while now < from + ms {
            assert!(her.tick(now, ambient, worn, None), "a tick she asked for is a step, at {now}");
            at.push(now);
            let next = Some(her.due()).filter(|due| ambient.awake(*due)).or_else(|| her.settles(ambient));
            let Some(next) = next else { break };
            assert!(next > now, "never the same moment twice");
            now = next;
        }
        at
    }

    #[test]
    fn she_steps_calmly_unless_she_is_lively_in_every_mood() {
        for worn in Expression::ENTRIES {
            let mut her = LiveChessy::new(132.0, 5, false);
            let ambient = Ambient::default();
            asked(&mut her, &ambient, worn, 0, 4_000);
            let from = her.due();
            let steps = asked(&mut her, &ambient, worn, from, 20_000).len();
            // Every frame for twenty seconds is about 1,180 of them, and never a calm one about 300.
            // In a mood whose eyes do not blink, Kotlin's rig waits for a blink that never comes (`ChessyRig.blinkSoon`) and
            // calls her lively for good, asleep too. That is Kotlin's fault and is ported; it is told to the lead for BUGS.md,
            // and when it is mended there and in the port this line goes.
            let most = if ChessyMood::of(worn).blinks() { 600 } else { 1_180 };
            assert!(steps <= most, "{worn:?}: {steps} in twenty seconds");
            assert!(!her.tick(her.due() - 1, &ambient, worn, None), "a tick too soon steps nothing");
        }
    }

    #[test]
    fn talking_she_steps_every_frame_and_her_mouth_moves_and_then_it_is_her_own() {
        use neue_core::ai::chessy::chessy_rig::ChessyMouth;
        let (mut her, ambient) = (LiveChessy::new(132.0, 5, false), Ambient::default());
        her.says(Some("So you want to take the second turn, and here is why. "));
        let mut open = 0;
        for i in 0..200 {
            her.tick(i * FRAME_MS, &ambient, Expression::Speaking, None);
            assert_eq!(her.due(), (i + 1) * FRAME_MS);
            open += i32::from(her.rig.frame().mouth == ChessyMouth::Open);
        }
        assert!((20..180).contains(&open), "open and shut: {open} of 200");
        her.says(None);
        her.tick(200 * FRAME_MS, &ambient, Expression::Speaking, None);
        assert_eq!(her.rig.frame().mouth, ChessyMouth::Own);
    }

    #[test]
    fn with_nobody_there_she_settles_and_asks_for_nothing() {
        for worn in Expression::ENTRIES {
            let mut her = LiveChessy::new(132.0, 9, false);
            let mut ambient = Ambient::default();
            ambient.input(1_000);
            asked(&mut her, &ambient, Expression::Idle, 1_000, 2_000);
            ambient.rest();
            let steps = asked(&mut her, &ambient, worn, 3_100, 60_000);
            let last = *steps.last().expect("she takes on the new mood");
            assert!(last - 3_100 <= REST_SETTLE_MS, "{worn:?} still moved at {last}");
            assert_eq!(her.settles(&ambient), None, "{worn:?}");
        }
    }

    #[test]
    fn she_looks_at_the_pointer_in_a_mood_that_follows_it_and_not_in_one_turned_inward() {
        let turned = |worn: Expression, x: f32| {
            let mut her = LiveChessy::new(132.0, 3, true);
            her.stands(Rect { x: 200, y: 200, width: 132, height: 132 });
            for i in 0..90 {
                her.tick(i * FRAME_MS, &Ambient::default(), worn, Some((x, 260.0)));
            }
            her.rig.frame().yaw()
        };
        assert!(turned(Expression::Idle, 900.0) - turned(Expression::Idle, -400.0) > 0.3);
        assert!((turned(Expression::Thinking, 900.0) - turned(Expression::Thinking, -400.0)).abs() < 1e-6);
    }

    #[test]
    fn until_her_pictures_are_here_her_place_is_kept() {
        use neue_kit::fonts::Fonts;
        use neue_kit::layout::{Constraints, measure};
        use neue_kit::tokens::{Look, tokens};
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 1.0);
        let placed = measure(&LiveChessy::new(132.0, 1, false).node(&kit, None), Constraints::fixed(132, 132));
        let read = placed.readings();
        assert_eq!((read.len(), read[0].value.as_str()), (1, "Chessy"));
    }
}
