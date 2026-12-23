//! Chessy, drawn (`ai/chessy/`): the cat girl who takes Ai's place, live from the pictures kai approved. Every layer is a
//! mesh bent by `neue_core::ai::chessy`'s rig and warp: her head turns in depth toward the pointer, her hair, bows and bell
//! swing after it, she breathes, blinks, twitches an ear, and talks. What moves is the rig's; these files draw its frames.
//!
//! - [`pictures`]: her pack and her pictures, decoded off the window's thread.
//! - [`figure`]: one frame of her, in any mood and on her way to another.
//! - [`mesh`]: a picture as a grid of triangles.
//! - `ink`: her marks, filled with the cards' foil.
//! - [`LiveChessy`]: her alive, asking for its next step and no more, as [`LiveFace`](crate::ai_face::LiveFace) does.

pub mod figure;
mod ink;
mod mesh;
pub mod pictures;

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chessy::chessy_amie::HEAD_BELOW_DP;
use neue_core::ai::chessy::chessy_mood::ChessyMarks;
use neue_core::ai::chessy::chessy_mood_blend::ChessyMoodBlend;
use neue_core::ai::chessy::chessy_rig::{ChessyFrame, ChessyRig, MAX_STEP, Moment};
use neue_core::ai::chessy::speech_text::SpeechText;
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node, Painter, Rect};
use skia_safe::Canvas;

use crate::ai_face::REST_SETTLE_MS;
use crate::shell::Ambient;
use figure::Figure;
use pictures::Assets;

/// The smallest she is drawn, in dp: kai wants her never too small to be read (`ChessySizes.MIN`).
pub const MIN: f32 = 104.0;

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
    last: Option<i64>,
    /// When she was first stepped with nobody there.
    rested: Option<i64>,
    /// Her middle in the window and her width, in pixels, once she has been laid out.
    stands: Option<[f32; 3]>,
    drawn: RefCell<Option<Rc<Shown>>>,
}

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
            last: None,
            rested: None,
            stands: None,
            drawn: RefCell::new(None),
        }
    }

    /// What moves her, for a hand to flick her bell or an ear, or to carry her.
    pub fn rig(&mut self) -> &mut ChessyRig {
        &mut self.rig
    }

    /// Where she was laid out, for her to look at the pointer from.
    pub fn stands(&mut self, r: Rect) {
        let (x, y, w, h) = (r.x as f32, r.y as f32, r.width as f32, r.height as f32);
        self.stands = Some([x + w / 2.0, y + h * 0.45, w]);
    }

    /// What she says, so far, for her mouth to follow; none once she has said it.
    pub fn says(&mut self, words: Option<&str>) {
        if self.saying.as_deref() != words {
            self.saying = words.map(ToString::to_string);
        }
    }

    /// Whether something of her moves that a calm step would show as a jump.
    fn lively(&self) -> bool {
        self.rig.frame().lively || self.saying.is_some() || self.body.busy() || self.blend.busy()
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
            talking: self.saying.is_some(),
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
        self.rig.step(dt, &moment, Some(&mut self.words));
        self.drawn.replace(None);
        true
    }

    /// Her as she stands, `all` her pictures; the empty place she will stand in while they are not here.
    pub fn node(&self, kit: &Kit, all: Option<&Rc<Assets>>) -> Node {
        let side = kit.px(self.size);
        let mut own = vec![Modifier::Width(side), Modifier::Height(side), Modifier::Describes("Chessy".to_string())];
        if let Some(all) = all.cloned() {
            let shown = self.drawn.borrow_mut().get_or_insert_with(|| Rc::new(self.shown())).clone();
            let head = self.size < HEAD_BELOW_DP;
            own.push(Modifier::Draw(Painter(Rc::new(move |canvas: &Canvas, r: Rect| {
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
            }))));
        }
        Node::space().outside(own)
    }

    fn shown(&self) -> Shown {
        // The light on her marks drifts slowly round them.
        let clock = self.last.unwrap_or_default() as f64 / 1000.0;
        let light = (((clock * 0.6).sin() * 0.7) as f32, ((clock * 0.45).cos() * 0.7) as f32);
        Shown { frame: self.rig.frame().clone(), body: self.body.clone(), blend: self.blend.clone(), light }
    }
}
