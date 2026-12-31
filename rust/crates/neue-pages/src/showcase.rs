//! A card full screen, turning with the phone (`Showcase.kt`): the whole card as large as the window allows, turned against
//! the hand's turn as a card held in the hand seems to stay put in the room, or its art alone, covering the window and
//! sliding a little behind the glass. The tilt is the phone's; at a desk the pointer across the window stands in for it. It
//! is read as the card is painted, so turning it lays nothing out.
//!
//! The card may move and nothing else may: the two controls in the corner stand still. A press anywhere else, Back or Esc
//! closes it.

use std::rc::Rc;

use neue_core::layout::art_frame::ArtFrame;
use neue_core::layout::showcase::{self, Placement};
use neue_core::model::card::Card;
use neue_core::motion::lean_pose::{LeanPose, MAX_DEGREES};
use neue_kit::grounds::Ground;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Layer, Modifier, Node, Painter, Rect, kotlin_round};
use neue_kit::press::Press;
use neue_kit::tokens::{Look, tokens};
use skia_safe::M44;

use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::foil::{Shine, Style, leaning};
use crate::light::Lights;
use crate::motion::Glide;
use crate::shell::{After, App, Dialog, Stands};

const CARD: &str = "showcase:card";
const ART: &str = "showcase:art";
const CLOSE: &str = "showcase:close";

/// How far the whole card turns at the tilt's edge, in degrees (`TURN_DEGREES`), and how far its art alone does.
const TURN: f32 = 16.0;
const ART_TURN: f32 = 4.0;

/// `NuMotion.BASE`: how long it takes to come, in milliseconds.
const COMES: i64 = 180;

/// One card shown full screen.
struct Showcase {
    card: Card,
    /// Its art alone.
    art: bool,
    /// How far it has come.
    shown: Glide,
}

/// Opens `card` full screen over everything.
pub fn open(app: &mut App, card: &Card) {
    let mut shown = Glide::still(0.0, COMES);
    shown.aim(1.0);
    app.faces.show_whole(Some(app.faces.worn(card.id.0)));
    app.open_dialog(Showcase { card: card.clone(), art: false, shown });
}

/// Whether a card is shown full screen.
pub fn is_open(app: &App) -> bool {
    app.dialog_is::<Showcase>()
}

/// The tilt it is seen at: the phone's, else where the pointer is across the window, else level.
fn tilt(lights: &Lights, (w, h): (f32, f32)) -> (f32, f32) {
    let across = |(x, y): (f32, f32)| ((x / w * 2.0 - 1.0).clamp(-1.0, 1.0), (y / h * 2.0 - 1.0).clamp(-1.0, 1.0));
    let hand = lights.hand().map(across);
    lights.tilt().or(hand).unwrap_or_default()
}

/// A card's art alone, covering a window: its frame, the window, and how much larger it is drawn at the tilt's edge.
#[derive(Clone, Copy)]
struct Alone {
    frame: ArtFrame,
    window: (f32, f32),
    grows: f32,
}

impl Alone {
    /// Growing as much as it takes for the art to cover the window however it is tilted (B887): [`showcase::art`] leaves room for it to
    /// slide, and it turns as well, which takes one edge of it away from the eye. Level it is as large as that makes it.
    fn covering(frame: ArtFrame, window: (f32, f32)) -> Self {
        let sized = |n: u8| Self { frame, window, grows: f32::from(n) * 0.005 };
        (0..=u8::MAX).map(sized).find(Self::covers).unwrap_or_else(|| sized(0))
    }

    fn place(&self, tilt: (f32, f32)) -> Placement {
        showcase::art(&self.frame, self.window, CARD_RATIO, tilt)
    }

    /// What it is drawn through at tilt `x`, `y`, from `level`, where it stands level: it turns, slides as it does, and grows about the
    /// window's middle.
    fn through(&self, (x, y): (f32, f32), level: Rect) -> M44 {
        let now = self.place((x, y));
        let slid = M44::translate((now.left as i32 - level.x) as f32, (now.top as i32 - level.y) as f32, 0.0);
        let turned =
            leaning(&art_pose((x, y)), level).map_or_else(|| slid.clone(), |turned| M44::concat(&slid, &turned));
        let grown = 1.0 + self.grows * x.abs().max(y.abs());
        let middle = (self.window.0 / 2.0, self.window.1 / 2.0);
        let larger = M44::scale(grown, grown, 1.0);
        let about = M44::concat(&M44::translate(middle.0, middle.1, 0.0), &larger);
        M44::concat(&M44::concat(&about, &M44::translate(-middle.0, -middle.1, 0.0)), &turned)
    }

    /// Whether the window's every corner is on the art, however it is tilted.
    fn covers(&self) -> bool {
        let level = stands(&self.place((0.0, 0.0)));
        let (wide, high) = (level.width as f32, level.height as f32);
        // Less than half a pixel short is seen by nobody.
        let art = [
            level.x as f32 + self.frame.left * wide - 0.5,
            level.y as f32 + self.frame.top * high - 0.5,
            level.x as f32 + self.frame.right * wide + 0.5,
            level.y as f32 + self.frame.bottom * high + 0.5,
        ];
        let some = || (-4..=4_i8).map(|n| f32::from(n) / 4.0);
        some().flat_map(|x| some().map(move |y| (x, y))).all(|tilt| {
            let Some(back) = self.through(tilt, level).to_m33().invert() else { return false };
            let (w, h) = self.window;
            [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].into_iter().all(|corner| {
                let on = back.map_point(corner);
                on.x >= art[0] && on.y >= art[1] && on.x <= art[2] && on.y <= art[3]
            })
        })
    }
}

/// Where a card is laid out, in whole pixels.
fn stands(place: &Placement) -> Rect {
    let (width, height) = (kotlin_round(place.width), kotlin_round(place.height));
    Rect { x: place.left as i32, y: place.top as i32, width, height }
}

/// How a card's art alone turns at a tilt.
fn art_pose((x, y): (f32, f32)) -> LeanPose {
    LeanPose { rotation_x: -y * ART_TURN, rotation_y: x * ART_TURN, ..LeanPose::REST }
}

impl Showcase {
    fn face(&self, kit: &Kit, app: &App, (width, height): (i32, i32)) -> Node {
        let window = (width as f32, height as f32);
        // Its art alone, the card is several times the window (B880).
        let alone = ArtFrame::of(&self.card.frame_type).filter(|_| self.art);
        let alone = alone.map(|frame| Alone::covering(frame, window));
        let level = stands(&match alone {
            Some(alone) => alone.place((0.0, 0.0)),
            None => showcase::card(window.0, window.1, CARD_RATIO),
        });
        let lights = app.faces.shared_lights();
        let layer = Layer(Rc::new(move |bounds: Rect| {
            let (x, y) = tilt(&lights, window);
            let pose = match alone {
                Some(_) => art_pose((x, y)),
                // Turned against the hand: the card seems to stay put as the phone turns round it.
                None => LeanPose { rotation_x: y * TURN, rotation_y: -x * TURN, ..LeanPose::REST },
            };
            lights.covered();
            lights.leans(Slot::Shown, Some(pose.light(MAX_DEGREES)));
            alone.map_or_else(|| leaning(&pose, bounds), |alone| Some(alone.through((x, y), bounds)))
        }));
        let state = &app.builder;
        let corner_mark = state.corner(&state.marks(), &self.card, None);
        // Shown for its foil: with the foil off, it is Holo's.
        let shine = match app.shine() {
            Shine { style: Style::Off, names } => Shine { style: Style::Holo, names },
            shine => shine,
        };
        app.faces.shine(shine);
        let shown = Shown { corner: corner_mark, shines: true, ..Shown::default() };
        let face = faces::face(kit, &app.faces, Slot::Shown, &self.card, level.width, level.height, shown);
        app.faces.shine(app.shine());
        Node::place(
            vec![(level.x, level.y)],
            vec![face.outside(vec![
                // It covers the window and turns with the hand: there is no part of it to be painted by itself.
                Modifier::Draw(Painter::unknown(Rc::new(|_, _| ()))),
                Modifier::Layer(layer),
            ])],
        )
    }

    /// The two controls in the top corner.
    fn controls(&self, kit: &Kit) -> Node {
        let mut row = Vec::new();
        if ArtFrame::of(&self.card.frame_type).is_some() {
            let one = |word: &str, name: &str, on: bool| kit.chosen_word(word, on, on).pressing(Press::new(name));
            row.push(Node::row(0, Bias::CENTER, vec![one("Card", CARD, !self.art), one("Art", ART, self.art)]));
        }
        row.push(kit.glyph("\u{d7}", false, false).pressing(Press::labelled(CLOSE, "Close")));
        let inset = kit.px(12.0);
        let held = Modifier::Press(Press::hold());
        // On paper of their own, over the art (`hold()`).
        let paper = Modifier::Ground(Ground::Paper(kit.colors.paper));
        Node::row(kit.px(8.0), Bias::CENTER, row).outside(vec![
            Modifier::Padding(inset, inset, inset, inset),
            paper,
            held,
        ])
    }
}

impl Dialog for Showcase {
    fn title(&self, _app: &App) -> String {
        self.card.name.clone()
    }

    fn stands(&self) -> Stands {
        Stands::Over
    }

    fn whole(&self, kit: &Kit, app: &App, size: (i32, i32)) -> Node {
        // It stands in the other look: light on a dark page, dark on a light one (`TurnedOver`).
        let look = if app.look().0 == Look::Light { Look::Dark } else { Look::Light };
        let kit = &Kit { colors: *tokens().colors(look, app.look().1), ..kit.clone() };
        let mut over = vec![
            self.face(kit, app, size),
            Node::stack((Bias::END, Bias::START), vec![self.controls(kit)]).with(Modifier::FillMaxSize),
        ];
        if app.faces.lights().tilt().is_none() && app.builder.form.touch() {
            let inset = kit.px(24.0);
            let words = kit.label("No tilt sensor, or it is off in Settings", true);
            let words = words.outside(vec![Modifier::Padding(inset, inset, inset, inset)]);
            over.push(Node::stack((Bias::CENTER, Bias::END), vec![words]).with(Modifier::FillMaxSize));
        }
        let close = Press::new(CLOSE).caption("Close");
        Node::stack((Bias::START, Bias::START), over).outside(vec![
            Modifier::FillMaxSize,
            Modifier::Alpha(self.shown.at()),
            Modifier::Ground(Ground::Paper(kit.colors.paper)),
            Modifier::Press(close),
            Modifier::Clip,
        ])
    }

    fn shows_cards(&self) -> bool {
        true
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CARD => self.art = false,
            ART => self.art = true,
            _ => {
                self.put_away(app);
                return After::Closes;
            }
        }
        After::Stays
    }

    fn put_away(&mut self, app: &mut App) {
        app.faces.lights().hold(false);
        app.faces.show_whole(None);
    }

    fn wakes(&self) -> Option<i64> {
        self.shown.moving().then_some(i64::MIN)
    }

    fn tick(&mut self, app: &mut App, time: i64) -> bool {
        let moved = self.shown.step(time);
        // All the way in, it covers the cards.
        app.faces.lights().hold(!self.shown.moving());
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B887: with the pointer in a far corner, or the phone tipped all the way, a strip of the card's frame was there.
    #[test]
    fn a_cards_art_covers_the_window_however_it_is_tilted_and_is_little_larger_for_it() {
        for kind in ["effect", "xyz", "link", "spell", "effect_pendulum"] {
            let frame = ArtFrame::of(kind).expect("it has art");
            for window in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 2400.0), (2400.0, 1080.0), (1600.0, 2560.0)] {
                // Upright, Kotlin's size does not; where one way has room to spare it may.
                let was = Alone { frame, window, grows: 0.0 }.covers();
                assert!(!was || window != (1080.0, 2400.0), "{kind}");
                let alone = Alone::covering(frame, window);
                assert!(
                    alone.covers() && alone.grows < 0.06 && was == (alone.grows <= 0.0),
                    "{kind} {window:?}: {}",
                    alone.grows
                );
            }
        }
    }
}
