//! The face of whoever is the assistant, Ai or Chessy in Ai's place (`AiAvatar`'s own choice, `LocalChessy`): one thing for a
//! page to hold, laid out, ticked and asked when its next step is due without knowing which of them it is.
//!
//! Chessy is never drawn smaller than she can be read ([`chessy::MIN`]): where there is no room for her, her line stands in
//! her place (`ChessyTag`, `ChessyLineText`), which never moves and asks for nothing.

use std::rc::Rc;

use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chessy::chessy_line;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node, Rect};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use crate::ai_face::{self, LiveFace};
use crate::chessy::pictures::{Assets, Pictures};
use crate::chessy::{self, LiveChessy};
use crate::shell::{Ambient, App, Held, keys};

impl Held for Pictures {
    fn make(app: &App) -> Self {
        let mut pictures = Pictures::default();
        pictures.ask(&app.waker);
        pictures
    }
}

enum Who {
    Ai(Box<LiveFace>),
    Chessy {
        her: Box<LiveChessy>,
        pictures: Option<Rc<Assets>>,
    },
    /// Chessy where she has no room: her line, and the mood it wears.
    Line(Expression),
}

/// The assistant's face, `size` dp wide.
pub struct Assistant {
    who: Who,
    size: f32,
    seed: i32,
    /// What it is found by where it stands.
    spot: &'static str,
}

impl Assistant {
    /// Ai's face, or Chessy's where `chessy`, `size` dp wide; its blinks come as `seed` has them.
    pub fn new(size: f32, seed: i32, chessy: bool) -> Self {
        let who = match chessy {
            false => Who::Ai(Box::new(LiveFace::new(size, seed))),
            true if size < chessy::MIN => Who::Line(Expression::Idle),
            true => Who::Chessy { her: Box::new(LiveChessy::new(size, seed, false)), pictures: None },
        };
        Assistant { who, size, seed, spot: "" }
    }

    /// Found by `spot` where it stands.
    #[must_use]
    pub fn called(mut self, spot: &'static str) -> Self {
        self.spot = spot;
        self
    }

    /// Whether it wears `expression` already.
    pub fn wears(&self, expression: Expression) -> bool {
        match &self.who {
            Who::Ai(face) => face.rig().expression() == expression,
            Who::Chessy { her, .. } => her.wears() == expression,
            Who::Line(worn) => *worn == expression,
        }
    }

    /// Whether it is Chessy.
    pub fn is_chessy(&self) -> bool {
        !matches!(self.who, Who::Ai(_))
    }

    /// Another of them, or another size; nothing where it is so already.
    pub fn become_as(&mut self, size: f32, chessy: bool) {
        if self.is_chessy() != chessy || self.size.to_bits() != size.to_bits() {
            *self = Assistant::new(size, self.seed, chessy).called(self.spot);
        }
    }

    /// Takes in Chessy's pictures as they come, for the page to ask after an input and when a thread wakes it. Whether she is
    /// to be drawn again.
    pub fn follow(&mut self, app: &mut App) -> bool {
        let Who::Chessy { pictures: pictures @ None, .. } = &mut self.who else { return false };
        *pictures = app.with(|kept: &mut Pictures, _| {
            kept.follow();
            kept.here().cloned()
        });
        pictures.is_some()
    }

    /// Where it was laid out, for its eyes to follow the pointer from.
    pub fn stands(&mut self, r: Rect) {
        match &mut self.who {
            Who::Ai(face) => face.stands(r),
            Who::Chessy { her, .. } => her.stands(r),
            Who::Line(_) => {}
        }
    }

    /// What it says, so far, for Chessy's mouth to follow; none once it is said. Ai's face has no mouth.
    pub fn says(&mut self, words: Option<&str>) {
        if let Who::Chessy { her, .. } = &mut self.who {
            her.says(words);
        }
    }

    /// When its next step is due, for [`Page::ambient`](crate::shell::Page::ambient); none for what never moves.
    pub fn due(&self) -> Option<i64> {
        match &self.who {
            Who::Ai(face) => Some(face.due()),
            Who::Chessy { her, .. } => Some(her.due()),
            Who::Line(_) => None,
        }
    }

    /// The step it still wants though nobody is there, for [`Page::wakes`](crate::shell::Page::wakes).
    pub fn settles(&self, ambient: &Ambient) -> Option<i64> {
        match &self.who {
            Who::Ai(face) => face.settles(ambient),
            Who::Chessy { her, .. } => her.settles(ambient),
            Who::Line(_) => None,
        }
    }

    /// Steps it to `time`, wearing `expression`, its eyes on the pointer. Whether it is to be drawn again.
    pub fn tick(&mut self, time: i64, ambient: &Ambient, expression: Expression, pointer: Option<(f32, f32)>) -> bool {
        match &mut self.who {
            Who::Ai(face) => face.tick(time, ambient, expression, pointer),
            Who::Chessy { her, .. } => her.tick(time, ambient, expression, pointer),
            Who::Line(worn) => std::mem::replace(worn, expression) != expression,
        }
    }

    /// It as it stands; Ai's is said as `name`.
    pub fn node(&self, kit: &Kit, name: &str) -> Node {
        self.spotted(match &self.who {
            Who::Ai(face) => face.node(kit, name),
            Who::Chessy { her, pictures } => her.node(kit, pictures.as_ref()),
            // Only a phone has a place for her with no room.
            Who::Line(worn) => line(kit, *worn, true, false),
        })
    }

    fn spotted(&self, node: Node) -> Node {
        if self.spot.is_empty() { node } else { node.outside(vec![Modifier::Named(self.spot.into())]) }
    }
}

/// `AiBadge`, the bar's way to the assistant, `height` dp high: the live face alone, or Chessy's line, with no box, no name
/// and nothing running. A press opens or closes the panel, and its caption says which; `short` is a phone's bar.
pub fn badge(
    kit: &Kit,
    face: &Assistant,
    name: &str,
    height: f32,
    (open, set_up, short): (bool, bool, bool),
    press: Press,
) -> Node {
    let ask = format!("Ask {name}");
    let (does, tip) = match (open, set_up) {
        (true, _) => ("Close", format!("Close {name}")),
        (false, false) => (ask.as_str(), format!("Set up {name}: connect it to a model")),
        (false, true) => {
            (ask.as_str(), format!("{name}: your assistant. Right-click or hold to look into what it knows"))
        }
    };
    let press = press.caption(does).tip(&tip, keys(DeskAction::AiPanel).as_deref()).with_menu();
    let high = kit.px(height);
    let (shown, wide) = match &face.who {
        Who::Line(worn) => (face.spotted(line(kit, *worn, short, false)), Modifier::WidthIn(high, INFINITY)),
        _ => (face.node(kit, name), Modifier::Width(high)),
    };
    Node::stack((Bias::CENTER, Bias::CENTER), vec![shown]).outside(vec![Modifier::Height(high), wide]).pressing(press)
}

/// How wide the face is in a badge `height` dp high.
pub fn in_badge(height: f32) -> f32 {
    (height - 4.0).min(ai_face::BAR + 8.0)
}

/// `ChessyLineText`: her line where her name would stand in chrome, `chessy:~$` and the emoticon of her mood; `short` in a
/// phone's bar, `byline` at the head of a reply. A screen reader hears her name and never a face's punctuation.
pub fn line(kit: &Kit, worn: Expression, short: bool, byline: bool) -> Node {
    said(kit, &chessy_line::line(worn, short), byline)
}

/// `ChessyFaceText`: her emoticon alone, where a mark stands with no name beside it.
pub fn emoticon(kit: &Kit, worn: Expression) -> Node {
    said(kit, chessy_line::of(worn), true)
}

fn said(kit: &Kit, words: &str, byline: bool) -> Node {
    let role = if byline { Role::CodeByline } else { Role::Code };
    kit.nu_text(words, role, kit.colors.ink, Some(1), TextAlign::Start)
        .outside(vec![Modifier::Says(chessy_line::SPOKEN.to_string())])
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_kit::fonts::{Fonts, MONO, MONO_MEDIUM};
    use neue_kit::layout::{Constraints, measure};
    use neue_kit::tokens::{Look, tokens};

    #[test]
    fn she_is_drawn_from_a_hundred_and_four_dp_and_never_smaller() {
        assert!(Assistant::new(chessy::MIN, 1, true).due().is_some(), "she moves");
        assert!(Assistant::new(chessy::MIN - 0.5, 1, true).due().is_none(), "her line does not");
    }

    #[test]
    fn her_line_has_every_letter_in_the_code_family() {
        let fonts = Fonts::new().expect("the fonts");
        for file in [MONO, MONO_MEDIUM] {
            let face = fonts.face(file).expect("the face");
            for mood in Expression::ENTRIES {
                for c in chessy_line::line(mood, false).chars() {
                    assert_ne!(face.unichar_to_glyph(c as i32), 0, "{file} has no {c:?} for {mood:?}");
                }
            }
        }
    }

    #[test]
    fn chessy_with_no_room_is_her_line_and_asks_for_nothing() {
        let mut small = Assistant::new(44.0, 1, true);
        let here = Ambient::default();
        assert!(small.is_chessy());
        assert_eq!((small.due(), small.settles(&here)), (None, None));
        assert!(small.tick(1, &here, Expression::Thinking, None), "another mood is another line");
        assert!(!small.tick(2, &here, Expression::Thinking, None));
    }

    #[test]
    fn another_of_them_begins_afresh_and_the_same_one_goes_on() {
        let mut face = Assistant::new(132.0, 1, false);
        assert!(!face.is_chessy());
        face.become_as(132.0, true);
        assert!(face.is_chessy());
        let _ = face.tick(1_000, &Ambient::default(), Expression::Idle, None);
        let due = face.due();
        face.become_as(132.0, true);
        assert_eq!(face.due(), due, "the same one is not made again");
    }

    #[test]
    fn the_badge_is_as_high_as_it_is_told_and_says_what_a_press_does() {
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 1.0);
        let face = Assistant::new(in_badge(32.0), 1, false);
        let made = |face: &Assistant, open| {
            let node = badge(&kit, face, "Ai", 32.0, (open, true, false), Press::new("assistant"));
            measure(&node, Constraints::up_to(400, 400))
        };
        let shut = made(&face, false);
        assert_eq!((shut.bounds.width, shut.bounds.height), (32, 32));
        let line = made(&Assistant::new(28.0, 1, true), true);
        assert!(
            line.bounds.width > 100 && line.bounds.height == 32,
            "her line is as wide as it reads: {:?}",
            line.bounds
        );
        assert!(line.readings().iter().any(|r| r.value == "chessy"), "said as her name");
        assert!((in_badge(40.0) - 36.0).abs() < 1e-6 && (in_badge(60.0) - 36.0).abs() < 1e-6);
    }
}
