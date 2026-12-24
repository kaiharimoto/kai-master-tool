//! Words on a page that a hand may choose, to copy them (`SelectionContainer`): the box they stand in is
//! [`Modifier::Chosen`](crate::layout::Modifier::Chosen), and all the words in it are chosen as one run, from one place to another.

use skia_safe::Color;

use crate::layout::{Drawn, Placed, Seen, clipped};
use crate::text::byte_of_unit;

/// A place in a box's words: which of its texts, in the order they stand, and the byte in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Spot {
    /// Which text.
    pub text: usize,
    /// The byte in it.
    pub byte: usize,
}

/// A box whose words may be chosen, by its name, and what of them is: its first place, its last, and the colour behind it.
#[derive(Debug, Clone, PartialEq)]
pub struct Choosing {
    /// What the box is called.
    pub name: String,
    /// What is chosen.
    pub chosen: Option<(Spot, Spot)>,
    /// The colour behind it.
    pub colour: Color,
}

impl Placed {
    /// What is chosen of the words inside, marked to be painted.
    pub(crate) fn mark_chosen(&mut self, of: &Choosing) {
        let Some((from, to)) = of.chosen else { return };
        let mut at = 0;
        self.each_text(&mut |placed| {
            if (from.text..=to.text).contains(&at)
                && let Some((text, (paragraph, ..))) = placed.text.as_deref().zip(placed.paragraph.as_ref())
            {
                let first = if at == from.text { from.byte } else { 0 };
                let last = if at == to.text { to.byte } else { text.len() };
                let boxes = (first < last).then(|| crate::text::boxes(text, paragraph, (first, last)));
                placed.chosen = boxes.map(|boxes| (boxes, of.colour));
            }
            at += 1;
        });
    }

    fn each_text(&mut self, does: &mut impl FnMut(&mut Placed)) {
        if self.paragraph.is_some() && self.text.is_some() {
            does(self);
        }
        for child in &mut self.children {
            child.each_text(does);
        }
    }

    fn texts<'a>(&'a self, out: &mut Vec<&'a Placed>) {
        if self.paragraph.is_some() && self.text.is_some() {
            out.push(self);
        }
        for child in &self.children {
            child.texts(out);
        }
    }

    /// The name of the box at `x`, `y` whose words may be chosen; none where something to press, or in the way of a press, is
    /// over them there.
    pub fn chooses_at(&self, x: f32, y: f32) -> Option<&str> {
        let mut found = None;
        self.chooses_within((x, y), None, Drawn::AS_LAID, &mut found);
        found
    }

    fn chooses_within<'a>(&'a self, at: (f32, f32), clip: Option<[f32; 4]>, drawn: Drawn, found: &mut Option<&'a str>) {
        if !matches!(self.seen(), Seen::Drawn(_)) {
            return;
        }
        let drawn = self.layered(drawn);
        let own = drawn.rect(self.bounds);
        let on = clipped(own, clip);
        if at.0 >= on[0] && at.1 >= on[1] && at.0 < on[2] && at.1 < on[3] {
            if self.press.is_some() {
                *found = None;
            }
            if let Some(of) = &self.choosing {
                *found = Some(&of.name);
            }
        }
        let inner = if self.clip { Some(clipped(self.reach(own, drawn.size()), clip)) } else { clip };
        for child in &self.children {
            child.chooses_within(at, inner, drawn, found);
        }
    }

    fn choosing_called(&self, name: &str) -> Option<&Placed> {
        if self.choosing.as_ref().is_some_and(|of| of.name == name) {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.choosing_called(name))
    }

    /// The place in the words of the box called `name` that is nearest to `x`, `y`.
    pub fn spot(&self, name: &str, x: f32, y: f32) -> Option<Spot> {
        let mut texts = Vec::new();
        self.choosing_called(name)?.texts(&mut texts);
        let off = |at: f32, from: i32, long: i32| (from as f32 - at).max(at - (from + long) as f32).max(0.0);
        let away = |placed: &Placed| {
            let r = placed.bounds;
            (off(y, r.y, r.height), off(x, r.x, r.width))
        };
        let near = |a: (f32, f32), b: (f32, f32)| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1));
        let (text, placed) = texts.iter().enumerate().min_by(|a, b| near(away(a.1), away(b.1)))?;
        let (words, (paragraph, left, top)) = placed.text.as_ref().zip(placed.paragraph.as_ref())?;
        let r = placed.bounds;
        let byte = if y < r.y as f32 {
            0
        } else if y >= (r.y + r.height) as f32 {
            words.len()
        } else {
            let at = paragraph.get_glyph_position_at_coordinate((x - left, y - top));
            byte_of_unit(words, usize::try_from(at.position).unwrap_or_default())
        };
        Some(Spot { text, byte })
    }

    /// The words of the box called `name`, a text at a time in the order they stand.
    pub fn words_in(&self, name: &str) -> Option<Vec<&str>> {
        let mut texts = Vec::new();
        self.choosing_called(name)?.texts(&mut texts);
        Some(texts.iter().filter_map(|placed| placed.text.as_deref()).collect())
    }

    /// What stands between two places in the words of the box called `name`: a text beside the one before it after a space, and
    /// one under it on a line of its own.
    pub fn words_between(&self, name: &str, (from, to): (Spot, Spot)) -> String {
        let mut texts = Vec::new();
        if let Some(of) = self.choosing_called(name) {
            of.texts(&mut texts);
        }
        let mut out = String::new();
        let mut before: Option<&Placed> = None;
        for (at, placed) in texts.iter().enumerate().filter(|(at, _)| (from.text..=to.text).contains(at)) {
            let words = placed.text.as_deref().unwrap_or_default();
            let first = if at == from.text { from.byte } else { 0 };
            let last = if at == to.text { to.byte } else { words.len() };
            let Some(words) = words.get(first..last).filter(|words| !words.is_empty()) else { continue };
            if let Some(before) = before {
                let beside = placed.bounds.y < before.bounds.y + before.bounds.height;
                out.push(if beside { ' ' } else { '\n' });
            }
            out.push_str(words);
            before = Some(placed);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::{Choosing, Spot};
    use crate::fonts::Fonts;
    use crate::kit::Kit;
    use crate::layout::{Bias, Constraints, Modifier, Node, Placed, measure};
    use crate::press::Press;
    use crate::tokens::{Look, tokens};

    fn laid(chosen: Option<(Spot, Spot)>) -> Placed {
        let kit = Kit::new(Fonts::new().expect("the family"), *tokens().colors(Look::Light, false), 1.0);
        let row = Node::row(8, Bias::START, vec![kit.words("One", false, false), kit.words("beside", false, false)]);
        let link = kit.words("Pressed", false, false).pressing(Press::new("link"));
        let texts = vec![kit.words("Paper lanterns", false, false), row, link, kit.words("The end", false, false)];
        let of = Choosing { name: "words".into(), chosen, colour: kit.colors.selection };
        let node = Node::column(10, Bias::START, texts).with(Modifier::Chosen(of));
        measure(&node, Constraints::up_to(400, 400))
    }

    #[test]
    fn a_place_is_the_nearest_words_and_what_is_between_two_is_read_in_order() {
        let placed = laid(None);
        assert_eq!(placed.chooses_at(3.0, 3.0), Some("words"));
        assert_eq!(placed.spot("words", 1.0, 3.0), Some(Spot { text: 0, byte: 0 }));
        assert_eq!(placed.spot("words", -50.0, -50.0), Some(Spot { text: 0, byte: 0 }), "above all of it");
        let end = placed.spot("words", 0.0, 4000.0).expect("the end");
        assert_eq!(end, Spot { text: 4, byte: "The end".len() });
        assert_eq!(
            placed.words_between("words", (Spot { text: 0, byte: 6 }, end)),
            "lanterns\nOne beside\nPressed\nThe end"
        );
        assert_eq!(placed.words_between("words", (Spot { text: 1, byte: 0 }, Spot { text: 1, byte: 2 })), "On");
        assert!(placed.spot("another", 0.0, 0.0).is_none() && placed.words_between("another", (end, end)).is_empty());
        assert_eq!(placed.words_in("words").map(|all| all.len()), Some(5));
    }

    #[test]
    fn what_is_pressed_in_it_is_still_pressed_and_only_what_is_chosen_is_marked() {
        let placed = laid(Some((Spot { text: 1, byte: 1 }, Spot { text: 2, byte: 3 })));
        let [left, top, right, foot] = placed.press_at("link").expect("the link");
        assert_eq!(placed.chooses_at(f32::midpoint(left, right), f32::midpoint(top, foot)), None);
        let mut all = Vec::new();
        placed.texts(&mut all);
        let marked: Vec<bool> = all.iter().map(|placed| placed.chosen.is_some()).collect();
        assert_eq!(marked, [false, true, true, false, false]);
    }
}
