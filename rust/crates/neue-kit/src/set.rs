//! Words as they were last set, kept with their fonts: a page is laid out anew for every change of it, and nearly all of its words
//! are what they were. Setting them is half of what laying a page out costs a slow processor.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use skia_safe::textlayout::Paragraph;

use crate::layout::Constraints;
use crate::text::Words;

/// Words laid out, to be drawn wherever and as often as they are asked for.
#[derive(Clone)]
pub(crate) struct Set {
    pub paragraph: Rc<Paragraph>,
    /// How wide they were laid out, and how wide their box asks to be.
    pub laid: f32,
    pub width: i32,
    /// How tall they are.
    pub tall: i32,
    pub ink: Ink,
}

/// How far what is drawn of some words reaches from where they are drawn from: asked of Skia once, however often they are laid out.
pub(crate) type Ink = Rc<OnceCell<skia_safe::Rect>>;

/// Everything that how words are set depends on. Where the caret stands and what is chosen are found in them afterwards.
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct Key {
    text: String,
    font: String,
    weight: i32,
    /// Their size, line, tracking, pixels a dp and the least of those, bit for bit.
    sizes: [u32; 5],
    colour: u32,
    raster: (i32, i32, bool),
    align: i32,
    max_lines: Option<usize>,
    struck: bool,
    field: bool,
    widened: bool,
    within: [i32; 3],
}

impl Key {
    /// None for words set in runs of their own or being composed: there are few, and they change as they are typed.
    pub fn of(words: &Words, constraints: Constraints) -> Option<Self> {
        if !words.spans.is_empty() || words.composing.is_some() {
            return None;
        }
        let (role, raster) = (&words.role, &words.raster);
        Some(Key {
            text: words.text.clone(),
            font: role.font.clone(),
            weight: role.weight,
            sizes: [
                role.size,
                role.line_height,
                role.letter_spacing_thousandths_of_em,
                words.density,
                words.least.unwrap_or(0.0),
            ]
            .map(f32::to_bits),
            colour: u32::from_be_bytes([words.colour.a(), words.colour.r(), words.colour.g(), words.colour.b()]),
            raster: (raster.edging as i32, raster.hinting as i32, raster.subpixel),
            align: words.align as i32,
            max_lines: words.max_lines,
            struck: words.struck,
            field: words.field,
            widened: words.fonts.is_widened(),
            within: [constraints.min_width, constraints.max_width, constraints.max_height],
        })
    }
}

/// How many are kept before the ones not asked for since are let go of, and how many bytes of words. A line of words set takes
/// fourteen kilobytes, so twice this many are fourteen megabytes; a page has a hundred or two.
const MOST: usize = 500;
const LONGEST: usize = 100_000;

/// The words set lately, in two halves: the ones asked for since the last were let go of, and the ones before.
#[derive(Default)]
pub(crate) struct Sets(RefCell<Halves>);

#[derive(Default)]
struct Halves {
    now: HashMap<Key, Set>,
    before: HashMap<Key, Set>,
    bytes: usize,
}

impl Sets {
    /// The words of `key`, set by `sets` where they are not here.
    pub fn of(&self, key: Key, sets: impl FnOnce() -> Set) -> Set {
        let mut kept = self.0.borrow_mut();
        if let Some(set) = kept.now.get(&key) {
            return set.clone();
        }
        let set = kept.before.remove(&key).unwrap_or_else(sets);
        if kept.now.len() >= MOST || kept.bytes >= LONGEST {
            kept.before = std::mem::take(&mut kept.now);
            kept.bytes = 0;
        }
        kept.bytes += key.text.len();
        kept.now.insert(key, set.clone());
        set
    }

    /// How many are kept.
    #[cfg(test)]
    pub fn held(&self) -> usize {
        let kept = self.0.borrow();
        kept.now.len() + kept.before.len()
    }
}

#[cfg(test)]
mod tests {
    use skia_safe::textlayout::TextAlign;
    use skia_safe::{Color, surfaces};

    use super::*;
    use crate::fonts::Fonts;
    use crate::layout::{Node, measure};
    use crate::text::{Look, Raster, Span};
    use crate::tokens::tokens;

    fn words(fonts: &Fonts, text: &str) -> Words {
        Words {
            fonts: fonts.clone(),
            role: tokens().types.text.clone(),
            colour: Color::BLACK,
            density: 1.0,
            raster: Raster::compose(),
            text: text.to_string(),
            align: TextAlign::Left,
            max_lines: None,
            composing: None,
            caret: None,
            chosen: None,
            struck: false,
            spans: Vec::new(),
            first: 0,
            field: false,
            least: None,
        }
    }

    /// One thing of some words made another.
    type Change = fn(&mut Words);

    /// `words` laid out within `within` and painted: their size and their pixels.
    fn drawn(words: &Words, within: Constraints) -> (i32, i32, Vec<u8>) {
        let mut placed = measure(&Node::text(words.clone()), within);
        let mut surface = surfaces::raster_n32_premul((400, 200)).expect("a surface");
        surface.canvas().clear(Color::WHITE);
        placed.paint(surface.canvas());
        let pixels = surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec();
        (placed.bounds.width, placed.bounds.height, pixels)
    }

    #[test]
    fn words_kept_are_as_words_set_anew_whatever_of_them_differs() {
        let fonts = Fonts::new().expect("the fonts");
        let plain = words(&fonts, "What a hand of five says, and what the sixth card adds to it.");
        // How letters are rasterised is not among them: Skia keeps what it shaped without asking for that, and no window changes it.
        let changes: [Change; 13] = [
            |_| {},
            |w| w.text.push('!'),
            |w| w.role = tokens().types.text_medium.clone(),
            |w| w.role = tokens().types.title.clone(),
            |w| w.role.size += 1.0,
            |w| w.role.line_height += 4.0,
            |w| w.role.letter_spacing_thousandths_of_em = 40.0,
            |w| w.colour = Color::RED,
            |w| w.density = 1.25,
            |w| w.align = TextAlign::Right,
            |w| w.max_lines = Some(1),
            |w| w.struck = true,
            |w| (w.field, w.max_lines) = (true, Some(1)),
        ];
        let within = [Constraints::up_to(400, 200), Constraints::up_to(150, 200), Constraints::fixed(300, 60)];
        // Once to be kept, among the others, and once from what is kept.
        for again in 0..2 {
            for (i, change) in changes.into_iter().enumerate() {
                for within in within {
                    let mut one = plain.clone();
                    change(&mut one);
                    let anew = Words { fonts: Fonts::new().expect("the fonts"), ..one.clone() };
                    assert!(drawn(&one, within) == drawn(&anew, within), "change {i} within {within:?}, time {again}");
                }
            }
        }
        assert_eq!(fonts.sets().held(), changes.len() * within.len(), "each is one of its own");
        // The caret and what is chosen are not of them.
        let caret = Words { caret: Some((4, Color::RED)), chosen: Some(((2, 9), Color::BLUE)), ..plain.clone() };
        let anew = Words { fonts: Fonts::new().expect("the fonts"), ..caret.clone() };
        let same = drawn(&caret, within[0]) == drawn(&anew, within[0]);
        assert!(same, "with a caret and some of them chosen");
        assert_eq!(fonts.sets().held(), changes.len() * within.len());
    }

    /// Two that differ in one thing alone, one after the other from the same fonts: the second is never the first again.
    #[test]
    fn words_that_differ_in_one_thing_alone_are_never_taken_for_each_other() {
        let fonts = Fonts::new().expect("the fonts");
        let plain = words(&fonts, "What a hand of five says, and what the sixth card adds to it.");
        let three = Words { max_lines: Some(3), ..plain.clone() };
        let right = Words { align: TextAlign::Right, ..words(&fonts, "Short") };
        // A letter the family lacks.
        let foreign = words(&fonts, "Lantern \u{30fb}\u{30fb}\u{30fb}");
        let widened = Words { fonts: fonts.clone().widened(), ..foreign.clone() };
        let look = Look { medium: true, ..Look::default() };
        let run = Words { spans: vec![Span { of: 0..20, look, ..Span::default() }], ..plain.clone() };
        let line = drawn(&words(&fonts, "What"), Constraints::up_to(400, 200)).1;
        let narrow = |tall: i32| Constraints::up_to(150, tall);
        let pairs = [
            ("the most height", (&three, narrow(line * 3)), (&three, narrow(line))),
            ("the least width", (&right, Constraints::up_to(300, 200)), (&right, Constraints::fixed(300, 200))),
            ("the widened fonts", (&foreign, Constraints::up_to(400, 200)), (&widened, Constraints::up_to(400, 200))),
            ("runs of their own", (&plain, Constraints::up_to(400, 200)), (&run, Constraints::up_to(400, 200))),
        ];
        for (what, one, other) in pairs {
            let fresh = |words: &Words| {
                let own = Fonts::new().expect("the fonts");
                Words { fonts: if words.fonts.is_widened() { own.widened() } else { own }, ..words.clone() }
            };
            let (first, second) = (drawn(one.0, one.1), drawn(other.0, other.1));
            assert!(first == drawn(&fresh(one.0), one.1), "{what}: the first");
            assert!(second == drawn(&fresh(other.0), other.1), "{what}: the second");
            assert!(first != second, "{what} is seen in them, or this asks nothing");
        }
    }

    /// Large letters set down where they would be cut, as large as there is room for and never under their own size: what is cut
    /// at that too stays as large as it was asked for.
    #[test]
    fn what_is_whole_at_its_own_size_is_not_cut_by_larger_letters() {
        let fonts = Fonts::new().expect("the fonts");
        let set = |words: &Words, within: Constraints| {
            let placed = crate::layout::measure(&crate::layout::Node::text(words.clone()), within);
            let cut = placed.paragraph.as_ref().is_some_and(|(paragraph, ..)| paragraph.did_exceed_max_lines());
            (placed.bounds.width, placed.bounds.height, cut)
        };
        let line = |text: &str, density: f32| Words { max_lines: Some(1), density, ..words(&fonts, text) };
        let ask = |words: &Words| set(words, Constraints::up_to(4_000, 200));
        let own = ask(&line("27.1\u{2013}51.0 %", 1.0));
        let room = Constraints::up_to(own.0 * 3 / 2, 200);
        let large = Words { least: Some(1.0), ..line("27.1\u{2013}51.0 %", 2.0) };
        assert!(set(&Words { least: None, ..large.clone() }, room).2);
        let seen = set(&large, room);
        assert!(!seen.2);
        assert!(seen.1 > own.1 * 5 / 4 && seen.1 < own.1 * 3 / 2 + 2, "{} of {}", seen.1, own.1);
        // With room for it nothing changes, and what no size helps stays large.
        assert_eq!(set(&large, Constraints::up_to(4_000, 200)).1, ask(&line("27.1\u{2013}51.0 %", 2.0)).1);
        let long = Words { least: Some(1.0), ..line("What a hand of five says, and what the sixth adds", 2.0) };
        assert_eq!(set(&long, room).1, ask(&line("What", 2.0)).1);
    }

    #[test]
    fn no_more_are_kept_than_may_be_and_the_ones_on_the_page_stay() {
        let fonts = Fonts::new().expect("the fonts");
        let within = Constraints::up_to(400, 200);
        let mut stays = 0;
        for i in 0..MOST * 3 {
            let sets = || {
                stays += 1;
                Set {
                    paragraph: Rc::new(words(&fonts, "").paragraph()),
                    laid: 0.0,
                    width: 0,
                    tall: 0,
                    ink: Ink::default(),
                }
            };
            fonts.sets().of(Key::of(&words(&fonts, "on the page"), within).expect("plain"), sets);
            let gone = Set {
                paragraph: Rc::new(words(&fonts, "").paragraph()),
                laid: 0.0,
                width: 0,
                tall: 0,
                ink: Ink::default(),
            };
            fonts.sets().of(Key::of(&words(&fonts, &i.to_string()), within).expect("plain"), || gone);
            assert!(fonts.sets().held() <= MOST * 2);
        }
        assert_eq!(stays, 1, "set once, and asked for all along");
    }
}
