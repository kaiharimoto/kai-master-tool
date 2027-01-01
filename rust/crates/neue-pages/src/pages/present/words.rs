//! Words written where they stand (`TextEditLayer`): a caret and what is picked of them, over the element as the slide draws it.
//! Every change goes into the element's own runs ([`rich_text::edit`]), and a stretch of typing is one step of Undo.

use neue_core::kotlin;
use neue_core::present::edit::rich_text;
use neue_core::present::present_codec::geometry;
use neue_core::present::present_model::{Element, Presentation};
use neue_core::present::stage::webcam_layout::Box;
use neue_core::present::themes;
use neue_kit::text::{Caret, Raster};

use super::canvas;
use crate::letters;
use crate::present::actions;
use crate::present::holder::Presentations;
use crate::present::marks::Written;
use crate::present::paint::words::{self, Laid, Setting};

/// What a stretch of typing is called in Undo.
const TYPING: &str = "Type";

/// The words being written: whose, and from where to where of them is picked, in UTF-16 units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Words {
    id: String,
    /// Where what is picked began, and where the caret is.
    from: usize,
    at: usize,
    /// Whether a press is picking them.
    pub picking: bool,
    /// What they say, as they were last read.
    said: String,
}

/// The words of an element, their paragraphs joined by line ends.
pub(super) fn plain(e: &Element) -> String {
    rich_text::flatten(&e.paras).0
}

/// How far its words stand in from a box's sides.
fn inset(e: &Element) -> f32 {
    if e.kind == Element::SHAPE { e.padding.max(24.0) } else { e.padding }
}

fn laid(present: &Presentations, e: &Element, b: &Box, raster: Raster) -> Option<(Laid, f32)> {
    let theme = themes::of_presentation(present.open()?);
    let set = Setting { faces: present.faces(), theme: &theme, raster };
    Some(words::standing(set, e, (b.w, b.h), inset(e)))
}

/// The caret and what is picked, for the canvas to draw.
pub(super) fn marks(present: &Presentations, words: &Words, stage: &Box, raster: Raster) -> Option<Written> {
    let e = present.slide()?.element(&words.id)?;
    let at = geometry::of(e, stage);
    let (laid, top) = laid(present, e, &at, raster)?;
    let by = (inset(e), top);
    let (from, to) = words.span();
    let picked = laid.picked(from, to).into_iter().map(|r| r.with_offset(by)).collect();
    let caret = laid.caret(words.at).with_offset(by);
    Some(Written { at, rotation: e.rotation, picked, caret })
}

impl Words {
    /// Begun on the element being written, all of its words picked.
    pub(super) fn begin(present: &Presentations) -> Option<Self> {
        let id = present.writing.clone()?;
        let said = plain(present.slide()?.element(&id)?);
        Some(Words { id, from: 0, at: kotlin::length(&said), picking: false, said })
    }

    /// What they say.
    pub(super) fn said(&self) -> &str {
        &self.said
    }

    /// What a reader knows them by, what they say, and where the caret is in that, in bytes.
    pub(super) fn told(&self) -> (String, String, Caret) {
        let byte = |unit: usize| {
            let mut units = 0;
            let letter = self.said.char_indices().find(|(_, c)| {
                units += c.len_utf16();
                units > unit
            });
            letter.map_or(self.said.len(), |(at, _)| at)
        };
        let caret = Caret { at: byte(self.at), from: byte(self.from) };
        (format!("{}{}", canvas::ITEM, self.id), self.said.clone(), caret)
    }

    /// Reads them again.
    pub(super) fn read(&mut self, present: &Presentations) {
        if let Some(e) = present.slide().and_then(|slide| slide.element(&self.id)) {
            self.said = plain(e);
        }
    }

    /// Whether it is still what is being written.
    pub(super) fn is(&self, present: &Presentations) -> bool {
        present.writing.as_ref() == Some(&self.id)
    }

    /// What is picked, the first unit first.
    pub(super) fn span(&self) -> (usize, usize) {
        (self.from.min(self.at), self.from.max(self.at))
    }

    fn text(&self, present: &Presentations) -> Option<Vec<u16>> {
        Some(plain(present.slide()?.element(&self.id)?).encode_utf16().collect())
    }

    /// Whether the last step, or with `on` the one undone last, is typing in these words and in no others.
    pub(super) fn typed(&self, present: &Presentations, on: bool) -> bool {
        let ((undoes, redoes), (undone, redone)) = (present.steps(), present.beside());
        let (label, then) = if on { (redoes, redone) } else { (undoes, undone) };
        let says = |p: &Presentation| p.slides.iter().find_map(|slide| slide.element(&self.id)).map(plain);
        label == Some(TYPING) && then.as_deref().and_then(says) != present.open().and_then(|p| says(p))
    }

    /// The words picked.
    pub(super) fn picked(&self, present: &Presentations) -> Option<String> {
        let text = self.text(present)?;
        let (from, to) = self.held(&text);
        (from < to).then(|| String::from_utf16_lossy(&text[from..to]))
    }

    /// What is picked, within the words as they are now: Undo may have taken some of them.
    fn held(&self, text: &[u16]) -> (usize, usize) {
        let (from, to) = self.span();
        (from.min(text.len()), to.min(text.len()))
    }

    /// `words` in place of what is picked, or at the caret.
    pub(super) fn put(&mut self, present: &mut Presentations, words: &str) {
        let Some(text) = self.text(present) else { return };
        let (from, to) = self.held(&text);
        self.replace(present, &text, (from, to), words);
    }

    fn replace(&mut self, present: &mut Presentations, text: &[u16], (from, to): (usize, usize), words: &str) {
        let mut next: Vec<u16> = text[..from].to_vec();
        next.extend(words.encode_utf16());
        self.at = next.len();
        self.from = self.at;
        next.extend(&text[to..]);
        let next = String::from_utf16_lossy(&next);
        let label = format!("type-{}", self.id);
        actions::on_elements(present, std::slice::from_ref(&self.id), TYPING, Some(&label), |e| {
            let paras = rich_text::edit(&e.paras, &next);
            Element { paras, ..e }
        });
    }

    /// The whole of the words made `text`, as an input method holds them, the caret where they stop being what they were.
    pub(super) fn made(&mut self, present: &mut Presentations, text: &str) {
        let Some(was) = self.text(present) else { return };
        let now: Vec<u16> = text.encode_utf16().collect();
        let same = |a: &mut dyn Iterator<Item = (&u16, &u16)>| a.take_while(|(a, b)| a == b).count();
        let head = same(&mut was.iter().zip(&now));
        // Two characters may share a half: what stays is whole ones.
        let head = head - usize::from(head > 0 && (0xD800..0xDC00).contains(&now[head - 1]));
        let most = was.len().min(now.len()) - head;
        let tail = same(&mut was.iter().rev().zip(now.iter().rev())).min(most);
        let tail = tail - usize::from(tail > 0 && (0xDC00..0xE000).contains(&now[now.len() - tail]));
        if was != now {
            let words = String::from_utf16_lossy(&now[head..now.len() - tail]);
            self.replace(present, &was, (head, was.len() - tail), &words);
        }
    }

    /// A key while they are written. Whether it was theirs.
    pub(super) fn key(
        &mut self,
        present: &mut Presentations,
        key: &str,
        (ctrl, shift): (bool, bool),
        raster: Raster,
    ) -> bool {
        let Some(text) = self.text(present) else { return false };
        let (from, to) = self.held(&text);
        self.at = self.at.min(text.len());
        let before = |at: usize| step(&text, at, false, ctrl);
        let after = |at: usize| step(&text, at, true, ctrl);
        // In a paragraph read from the right, Left goes on.
        let turned = matches!(key, "left" | "right") && self.is_turned(present, raster);
        let key = match key {
            "left" if turned => "right",
            "right" if turned => "left",
            key => key,
        };
        let at = match key {
            "enter" if !ctrl => {
                self.replace(present, &text, (from, to), "\n");
                return true;
            }
            "backspace" => {
                let gone = if from < to {
                    (from, to)
                } else {
                    (if ctrl { before(from) } else { taken_back(&text, from) }, from)
                };
                self.replace(present, &text, gone, "");
                return true;
            }
            "delete" => {
                let gone = if from < to { (from, to) } else { (from, after(from)) };
                self.replace(present, &text, gone, "");
                return true;
            }
            "a" if ctrl => {
                (self.from, self.at) = (0, text.len());
                return true;
            }
            "left" if from < to && !shift => from,
            "right" if from < to && !shift => to,
            "left" => before(self.at),
            "right" => after(self.at),
            "home" if ctrl => 0,
            "end" if ctrl => text.len(),
            "home" | "end" | "up" | "down" => match self.beside(present, key, raster) {
                Some(at) => at,
                None => return false,
            },
            _ => return false,
        };
        self.at = at;
        if !shift {
            self.from = at;
        }
        true
    }

    /// Whether the paragraph the caret is in is read from the right.
    fn is_turned(&self, present: &Presentations, raster: Raster) -> bool {
        let laid = || {
            let e = present.slide()?.element(&self.id)?;
            let show = present.stands.show(present.open()?);
            laid(present, e, &geometry::of(e, &show.stage(i32::try_from(present.slide_index()).ok()?)), raster)
        };
        laid().is_some_and(|(laid, _)| laid.is_from_the_right(self.at))
    }

    /// The unit a key goes to that reads the lines: either end of this one, or the one over or under it.
    fn beside(&self, present: &Presentations, key: &str, raster: Raster) -> Option<usize> {
        let e = present.slide()?.element(&self.id)?;
        let show = present.stands.show(present.open()?);
        let stage = show.stage(i32::try_from(present.slide_index()).ok()?);
        let (laid, _) = laid(present, e, &geometry::of(e, &stage), raster)?;
        let caret = laid.caret(self.at);
        let far = f32::from(i16::MAX);
        let (start, end) = if laid.is_from_the_right(self.at) { (far, 0.0) } else { (0.0, far) };
        let (x, y) = match key {
            "home" => (start, caret.center_y()),
            "end" => (end, caret.center_y()),
            "up" => (caret.left, caret.top - caret.height() / 2.0),
            _ => (caret.left, caret.bottom + caret.height() / 2.0),
        };
        if key == "up" && y < 0.0 {
            return Some(0);
        }
        if key == "down" && y > laid.height() {
            return Some(self.text(present)?.len());
        }
        Some(laid.unit_at(x, y))
    }

    /// A press at `at` on the slide, or the pointer there while one is held: whether it is on the words' own box.
    pub(super) fn pointed(&mut self, present: &Presentations, at: (f32, f32), began: bool, raster: Raster) -> bool {
        let of = || {
            let e = present.slide()?.element(&self.id)?;
            let show = present.stands.show(present.open()?);
            let b = geometry::of(e, &show.stage(i32::try_from(present.slide_index()).ok()?));
            let (laid, top) = laid(present, e, &b, raster)?;
            // The point in the box's own axes, from its corner.
            let (sin, cos) = (-e.rotation).to_radians().sin_cos();
            let (dx, dy) = (at.0 - b.cx(), at.1 - b.cy());
            let own = (dx * cos - dy * sin + b.w / 2.0, dx * sin + dy * cos + b.h / 2.0);
            let within = (0.0..=b.w).contains(&own.0) && (0.0..=b.h).contains(&own.1);
            Some((within, laid.unit_at(own.0 - inset(e), own.1 - top)))
        };
        let Some((within, unit)) = of() else { return false };
        if began && !within {
            return false;
        }
        self.at = unit;
        if began {
            (self.from, self.picking) = (unit, true);
        }
        true
    }
}

/// The unit a step before or after `at`: a whole letter, or a whole word.
fn step(text: &[u16], at: usize, on: bool, word: bool) -> usize {
    let of = |units: &[u16]| String::from_utf16_lossy(units);
    let units = |text: &str| text.encode_utf16().count();
    if on {
        let after = of(&text[at.min(text.len())..]);
        let by = if word { letters::first_word(&after) } else { letters::first(&after) };
        at + units(&after[..by])
    } else {
        let before = of(&text[..at.min(text.len())]);
        let by = if word { letters::last_word(&before) } else { letters::last(&before) };
        units(&before[..before.len() - by])
    }
}

/// Where Backspace takes the words back to from the unit `at`.
fn taken_back(text: &[u16], at: usize) -> usize {
    let before = String::from_utf16_lossy(&text[..at.min(text.len())]);
    before[..before.len() - letters::taken_back(&before)].encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_a_whole_character_or_a_whole_word() {
        let text: Vec<u16> = "ab \u{1f0cf}cd".encode_utf16().collect();
        assert_eq!((step(&text, 2, true, false), step(&text, 3, true, false)), (3, 5));
        assert_eq!((step(&text, 5, false, false), step(&text, 0, false, false)), (3, 0));
        assert_eq!((step(&text, 7, true, false), step(&text, 0, true, true)), (7, 2));
        assert_eq!((step(&text, 2, true, true), step(&text, 5, true, true), step(&text, 7, false, true)), (5, 7, 5));
        assert_eq!(step(&text, 5, false, true), 3, "an emoji is a word of its own");
        // One of several signs is stepped over whole, and Backspace takes it whole, but only the accent of a letter.
        let text: Vec<u16> = "e\u{301}\u{1f469}\u{200d}\u{1f680}".encode_utf16().collect();
        assert_eq!((step(&text, 0, true, false), step(&text, 2, true, false), step(&text, 7, false, false)), (2, 7, 2));
        assert_eq!((taken_back(&text, 7), taken_back(&text, 2), taken_back(&text, 0)), (2, 1, 0));
    }
}
