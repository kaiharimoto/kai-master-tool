//! `core/present/SlideLayouts.kt`: the layouts a new slide starts from, ordinary elements anchored to the stage so they
//! re-flow round the camera; fresh ids ([`present_ids`]) and the easing curves ([`ease`]).
//!
//! Parity lane: `present-layouts`.

use crate::kotlin::random::Random;
use crate::present::placeholders;
use crate::present::present_model::{DeckFocus, Element, Fill, Para, Presentation, RunStyle, Slide, Stroke};
use crate::present::stage::slide_camera;

/// `BLANK`.
pub const BLANK: &str = "BLANK";
/// `TITLE`.
pub const TITLE: &str = "TITLE";
/// `TITLE_BODY`.
pub const TITLE_BODY: &str = "TITLE_BODY";
/// `TWO_COLUMN`.
pub const TWO_COLUMN: &str = "TWO_COLUMN";
/// `SECTION`.
pub const SECTION: &str = "SECTION";
/// `BIG_NUMBER`.
pub const BIG_NUMBER: &str = "BIG_NUMBER";
/// `CARD_FOCUS`.
pub const CARD_FOCUS: &str = "CARD_FOCUS";
/// `CARDS_ROW`.
pub const CARDS_ROW: &str = "CARDS_ROW";
/// `IMAGE_FULL`.
pub const IMAGE_FULL: &str = "IMAGE_FULL";
/// `QUOTE`.
pub const QUOTE: &str = "QUOTE";
/// `CAMERA_BIG`.
pub const CAMERA_BIG: &str = "CAMERA_BIG";
/// `END_CARD`.
pub const END_CARD: &str = "END_CARD";
/// `DECK`.
pub const DECK: &str = "DECK";

/// `all`, in the order they are offered.
pub const ALL: [&str; 13] = [
    TITLE, TITLE_BODY, TWO_COLUMN, SECTION, BIG_NUMBER, CARD_FOCUS, CARDS_ROW, IMAGE_FULL, QUOTE, CAMERA_BIG, END_CARD,
    DECK, BLANK,
];

/// `name(layout)`.
#[must_use]
pub fn name(layout: &str) -> &'static str {
    match layout {
        TITLE => "Title",
        TITLE_BODY => "Title and body",
        TWO_COLUMN => "Two columns",
        SECTION => "Section header",
        BIG_NUMBER => "Big number",
        CARD_FOCUS => "Card focus",
        CARDS_ROW => "Row of cards",
        IMAGE_FULL => "Full picture",
        QUOTE => "Quote",
        CAMERA_BIG => "Big camera",
        END_CARD => "End card",
        DECK => "Deck",
        _ => "Blank",
    }
}

/// Every run of its words at one size: a layout's headline, larger than the role's.
fn big(mut e: Element, size: f32) -> Element {
    for run in e.paras.iter_mut().flat_map(|p| p.runs.iter_mut()) {
        run.style.size = Some(size);
    }
    e
}

/// What a layout's elements are drawn with: an id each, in the order Kotlin draws them.
struct Making<'a> {
    random: &'a mut Random,
}

impl Making<'_> {
    fn el(&mut self, kind: &str, x: f32, y: f32, w: f32, h: f32) -> Element {
        let id = present_ids::next("e", self.random);
        Element { anchor: Element::ANCHOR_STAGE.to_string(), ..Element::placed(id, kind, x, y, w, h) }
    }

    /// A line of the layout's words: where it stands, its role, the words, and how they are set.
    fn text(&mut self, at: [f32; 4], role: &str, words: &str, align: &str, v: &str) -> Element {
        let e = self.el(Element::TEXT, at[0], at[1], at[2], at[3]);
        Element {
            paras: vec![Para::of(words, RunStyle::new(), align)],
            role: role.to_string(),
            v_align: v.to_string(),
            ..e
        }
    }

    fn guide(&mut self, x: f32, words: &str) -> Element {
        Element {
            shape: Element::SHAPE_ROUNDED.to_string(),
            corner: 24.0,
            fill: Some(Fill::solid("@surface")),
            stroke: Some(Stroke { color: "@line".to_string(), width: 3.0, dash: Stroke::DASH_DASHED.to_string() }),
            guide: true,
            paras: vec![Para::of(words, RunStyle::new(), Para::ALIGN_CENTER)],
            v_align: Element::V_MIDDLE.to_string(),
            role: Element::ROLE_CAPTION.to_string(),
            ..self.el(Element::SHAPE, x, 0.34, 0.4, 0.5)
        }
    }

    fn canvas_text(&mut self, at: [f32; 4], role: &str, words: &str) -> Element {
        let id = present_ids::next("e", self.random);
        Element {
            paras: vec![Para::plain(words)],
            role: role.to_string(),
            ..Element::placed(id, Element::TEXT, at[0], at[1], at[2], at[3])
        }
    }

    fn elements(&mut self, layout: &str) -> Vec<Element> {
        const LEFT: &str = Para::ALIGN_LEFT;
        const CENTER: &str = Para::ALIGN_CENTER;
        const TOP: &str = Element::V_TOP;
        const MIDDLE: &str = Element::V_MIDDLE;
        const BOTTOM: &str = Element::V_BOTTOM;
        const HEAD: &str = Element::ROLE_TITLE;
        const SUB: &str = Element::ROLE_SUBTITLE;
        const BODY: &str = Element::ROLE_BODY;
        const CAPTION: &str = Element::ROLE_CAPTION;
        match layout {
            TITLE => vec![
                big(self.text([0.04, 0.22, 0.92, 0.34], HEAD, "Deck profile", CENTER, BOTTOM), 132.0),
                self.text([0.1, 0.6, 0.8, 0.12], SUB, "Subtitle", CENTER, TOP),
            ],
            TITLE_BODY => vec![
                self.text([0.0, 0.0, 1.0, 0.16], HEAD, "Title", LEFT, MIDDLE),
                self.text([0.0, 0.2, 1.0, 0.78], BODY, "Body", LEFT, TOP),
            ],
            TWO_COLUMN => vec![
                self.text([0.0, 0.0, 1.0, 0.16], HEAD, "Title", LEFT, MIDDLE),
                self.text([0.0, 0.2, 0.48, 0.78], BODY, "Left", LEFT, TOP),
                self.text([0.52, 0.2, 0.48, 0.78], BODY, "Right", LEFT, TOP),
            ],
            SECTION => vec![
                Element { fill: Some(Fill::solid("@accent")), ..self.el(Element::SHAPE, 0.0, 0.44, 0.012, 0.2) },
                big(self.text([0.04, 0.3, 0.9, 0.26], HEAD, "Section", LEFT, BOTTOM), 112.0),
                self.text([0.04, 0.57, 0.9, 0.1], SUB, "What comes next", LEFT, TOP),
            ],
            BIG_NUMBER => vec![
                Element { stat: Some(placeholders::stat()), ..self.el(Element::STAT, 0.1, 0.18, 0.8, 0.5) },
                self.text([0.1, 0.74, 0.8, 0.12], CAPTION, "Why it matters", CENTER, TOP),
            ],
            CARD_FOCUS => vec![
                self.el(Element::CARD, 0.0, 0.02, 0.34, 0.96),
                self.text([0.4, 0.04, 0.6, 0.18], HEAD, "Card name", LEFT, MIDDLE),
                self.text([0.4, 0.26, 0.6, 0.7], BODY, "What it does for the deck", LEFT, TOP),
            ],
            CARDS_ROW => vec![
                self.text([0.0, 0.0, 1.0, 0.16], HEAD, "Title", LEFT, MIDDLE),
                Element { card_labels: true, ..self.el(Element::CARDS, 0.0, 0.22, 1.0, 0.6) },
                self.text([0.0, 0.86, 1.0, 0.12], CAPTION, "Caption", CENTER, TOP),
            ],
            IMAGE_FULL => vec![
                Element::placed(
                    present_ids::next("e", self.random),
                    Element::IMAGE,
                    0.0,
                    0.0,
                    Presentation::WIDTH,
                    Presentation::HEIGHT,
                ),
                self.text([0.0, 0.84, 1.0, 0.14], SUB, "Caption", LEFT, TOP),
            ],
            QUOTE => vec![
                self.text([0.08, 0.2, 0.84, 0.46], HEAD, "\u{201c}A line worth remembering.\u{201d}", CENTER, MIDDLE),
                self.text([0.2, 0.7, 0.6, 0.1], CAPTION, "\u{2014} Who said it", CENTER, TOP),
            ],
            // The camera itself moves to the big box, the slide's own, never a second frame.
            CAMERA_BIG => vec![
                self.canvas_text([1260.0, 200.0, 560.0, 200.0], HEAD, "Hi, I'm\u{2026}"),
                self.canvas_text([1260.0, 430.0, 560.0, 400.0], BODY, "Today's deck"),
            ],
            END_CARD => vec![
                big(self.text([0.05, 0.06, 0.9, 0.2], HEAD, "Thanks for watching", CENTER, MIDDLE), 104.0),
                self.guide(0.06, "Next video"),
                self.guide(0.54, "Subscribe"),
            ],
            _ => Vec::new(),
        }
    }
}

/// `slide(layout, random)`: a new slide of it, and for [`DECK`] the whole deck as its focus.
#[must_use]
pub fn slide(layout: &str, random: &mut Random) -> Slide {
    let id = present_ids::next("s", random);
    let elements = Making { random }.elements(layout);
    let deck = layout == DECK;
    let camera = layout == CAMERA_BIG;
    let title = if deck { "The deck" } else { "" };
    Slide {
        layout: layout.to_string(),
        elements,
        deck: deck.then(|| DeckFocus { title: title.to_string(), ..DeckFocus::whole() }),
        title: title.to_string(),
        camera: if camera { Slide::CAMERA_CUSTOM } else { Slide::CAMERA_DEFAULT }.to_string(),
        camera_box: camera.then(slide_camera::big),
        ..Slide::new(id)
    }
}

/// `PresentIds`: fresh ids, short and random.
pub mod present_ids {
    use crate::kotlin::random::Random;

    const ALPHABET: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";

    /// `next(prefix, random)`: the prefix and eight letters or digits.
    pub fn next(prefix: &str, random: &mut Random) -> String {
        let mut out = prefix.to_string();
        for _ in 0..8 {
            let i = usize::try_from(random.next_int_until(36)).unwrap_or(0);
            out.push(char::from(ALPHABET[i]));
        }
        out
    }
}

/// `Ease`: the easing curves, cubic and never springs.
pub mod ease {
    use crate::layout::coerce;

    /// `LINEAR`.
    pub const LINEAR: &str = "LINEAR";
    /// `OUT`.
    pub const OUT: &str = "OUT";
    /// `IN`.
    pub const IN: &str = "IN";
    /// `IN_OUT`.
    pub const IN_OUT: &str = "IN_OUT";

    /// `apply(curve, t)`: `t` from 0 to 1, eased; any other curve is [`OUT`].
    #[must_use]
    pub fn apply(curve: &str, t: f32) -> f32 {
        let x = coerce(t, 0.0, 1.0);
        let cube = |v: f32| v * v * v;
        match curve {
            LINEAR => x,
            IN => cube(x),
            IN_OUT => {
                if x < 0.5 {
                    4.0 * x * x * x
                } else {
                    1.0 - cube(-2.0 * x + 2.0) / 2.0
                }
            }
            _ => 1.0 - cube(1.0 - x),
        }
    }
}
