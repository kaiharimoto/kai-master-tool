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

impl Showcase {
    fn face(&self, kit: &Kit, app: &App, (width, height): (i32, i32)) -> Node {
        let window = (width as f32, height as f32);
        let frame = ArtFrame::of(&self.card.frame_type).filter(|_| self.art);
        let place = match &frame {
            Some(frame) => showcase::art(frame, window, CARD_RATIO, (0.0, 0.0)),
            None => showcase::card(window.0, window.1, CARD_RATIO),
        };
        // Its art alone, the card is several times the window (B880).
        let size = (kotlin_round(place.width), kotlin_round(place.height));
        let corner = |p: &Placement| (p.left as i32, p.top as i32);
        let (left, top) = corner(&place);
        let lights = app.faces.shared_lights();
        let layer = Layer(Rc::new(move |bounds: Rect| {
            let (x, y) = tilt(&lights, window);
            let pose = match frame {
                Some(_) => LeanPose { rotation_x: -y * ART_TURN, rotation_y: x * ART_TURN, ..LeanPose::REST },
                // Turned against the hand: the card seems to stay put as the phone turns round it.
                None => LeanPose { rotation_x: y * TURN, rotation_y: -x * TURN, ..LeanPose::REST },
            };
            lights.covered();
            lights.leans(Slot::Shown, Some(pose.light(MAX_DEGREES)));
            let turned = leaning(&pose, bounds);
            // The art slides as it turns.
            let Some(frame) = &frame else { return turned };
            let now = corner(&showcase::art(frame, window, CARD_RATIO, (x, y)));
            let slid = M44::translate((now.0 - left) as f32, (now.1 - top) as f32, 0.0);
            Some(match turned {
                Some(turned) => M44::concat(&slid, &turned),
                None => slid,
            })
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
        let face = faces::face(kit, &app.faces, Slot::Shown, &self.card, size.0, size.1, shown);
        app.faces.shine(app.shine());
        Node::place(
            vec![(left, top)],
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
