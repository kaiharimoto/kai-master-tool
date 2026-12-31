//! What several pages are made of (`kit/Parts.kt`, `pages/PageHeader.kt`): a page with nothing on it, its head where no bar
//! has it, a deck's faces, a grid as wide as it can be, and a line being written.

use neue_core::kotlin;
use neue_core::library::deck_library::deck_covers;
use neue_core::model::card::{Card, CardId};
use neue_core::siding::deck_siding::counted;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::text::Caret;
use neue_kit::tokens::tokens;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use crate::desk::Input;
use crate::faces::{self, Shown, Slot};
use crate::library;
use crate::shell::{App, Field, Room};

/// Whether `c` is a figure, of whatever script (`Char::isDigit`): a person types the figures their keyboard has.
pub(crate) fn is_figure(c: char) -> bool {
    u16::try_from(u32::from(c)).is_ok_and(kotlin::is_digit)
}

/// What a field for a whole number keeps of what is typed in it: the figures, `most` of them at most.
pub(crate) fn figures(said: &str, most: usize) -> String {
    said.chars().filter(|c| is_figure(*c)).take(most).collect()
}

/// Under this many dp a page's head stands on the page and not in the bar (`PageHeader`).
const HEADED: f32 = 600.0;

/// Whether a page's head stands on the page: a phone's, whose bar names the page, and a narrow window's.
pub(crate) fn headed(kit: &Kit, app: &App, room: Room) -> bool {
    headed_under(kit, app, room, HEADED)
}

/// The same for a page whose actions need more of the bar: on the page under `least` dp, and more as the letters are larger.
pub(crate) fn headed_under(kit: &Kit, app: &App, room: Room, least: f32) -> bool {
    app.builder.form.phone() || under(kit, room.width, least)
}

/// Whether it is a phone lying down (`lyingDown`): width for two parts side by side, and height for one.
pub(crate) fn lying(app: &App) -> bool {
    app.builder.form == (crate::builder::Form::Phone { tall: false })
}

/// Whether `width` pixels are under `least` dp, which is more as the letters are larger.
pub(crate) fn under(kit: &Kit, width: i32, least: f32) -> bool {
    (width as f32 / kit.density) < least * kit.text_scale
}

/// `EndsOrLines`: `start` at one end of a line `width` pixels wide and `end` at the other, `middle` in what they leave; where
/// they do not both fit, `end` has a line of its own under it.
pub(crate) fn ends(kit: &Kit, width: i32, gap: i32, start: Vec<Node>, middle: Node, end: Vec<Node>) -> Node {
    let (start, end) = (Node::row(gap, Bias::CENTER, start), Node::row(gap, Bias::CENTER, end));
    let across = |node: &Node| measure(node, Constraints::up_to(INFINITY, INFINITY)).bounds.width;
    if across(&start) + across(&end) + 2 * gap <= width {
        return Node::row(gap, Bias::CENTER, vec![start, middle.weighted(1.0, true), end]).with(Modifier::FillMaxWidth);
    }
    let under = Node::stack((Bias::END, Bias::CENTER), vec![end]).with(Modifier::FillMaxWidth);
    let above = Node::row(gap, Bias::CENTER, vec![start, middle.weighted(1.0, true)]).with(Modifier::FillMaxWidth);
    Node::column(kit.px(tokens().grid.unit as f32), Bias::START, vec![above, under])
}

/// `PageHeader` where no bar has it: its subject, its detail, then its actions, wrapping.
pub(crate) fn head(kit: &Kit, subject: &str, detail: Option<&str>, actions: Vec<Node>) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    let (margin, down, between) = (px(grid.phone_margin), px(grid.unit * 3), px(grid.unit * 2));
    let actions = Node::flow(px(grid.phone_gutter), Along::Start, between, actions);
    let mut said = vec![kit.words(subject, false, true)];
    said.extend(detail.map(|detail| kit.label(detail, true)));
    said.push(actions);
    Node::column(between, Bias::START, said)
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(margin, down, margin, down))
}

/// Nothing to show (`EmptyState`): a sentence, a line under it, and what to do about it.
pub(crate) fn empty(kit: &Kit, title: &str, line: &str, action: Option<Node>) -> Node {
    empty_in(kit, title, line, action, 32.0)
}

/// The same, `inset` dp from the sides.
pub(crate) fn empty_in(kit: &Kit, title: &str, line: &str, action: Option<Node>, inset: f32) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    let title = kit
        .nu_text(title, Role::Title, kit.colors.ink, Some(3), TextAlign::Left)
        .is(Is::a(What::Heading))
        .outside(vec![Modifier::WidthIn(0, px(672))]);
    let line = kit.words(line, false, false).outside(vec![Modifier::WidthIn(0, px(448))]);
    let mut said = vec![title, line];
    said.extend(action.map(|node| node.outside(vec![Modifier::Padding(0, px(grid.unit * 2), 0, 0)])));
    let (across, down) = (kit.px(inset), px(grid.line * 2));
    Node::column(px(grid.unit * 2), Bias::START, said).with(Modifier::Padding(across, down, across, down))
}

/// The box a page's few words scroll in.
const EMPTY: &str = "scroll:empty";

/// A page's few words, which scroll where they are taller than the page.
pub(crate) fn empty_scrolls(kit: &Kit, app: &App, said: Node) -> Node {
    let scrolls = Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(EMPTY));
    said.outside(vec![Modifier::FillMaxSize, scrolls]).named(EMPTY)
}

/// How wide each column of `room` pixels is: as many as fit at their least, the pixels left over to the first of them
/// (`GridCells.Adaptive`).
pub(crate) fn columns(room: i32, least: i32, between: i32) -> Vec<i32> {
    let n = ((room + between) / (least + between)).max(1);
    let cells = room - between * (n - 1);
    (0..n).map(|i| cells / n + i32::from(i < cells % n)).collect()
}

/// How wide each of `n` children that share `room` pixels alike is (`Row`'s weights): each its rounded share, and a pixel
/// more or less from the first on until they fill it.
pub(crate) fn shares(room: i32, n: i32) -> Vec<i32> {
    let each = kotlin_round(room as f32 / n.max(1) as f32);
    let mut left = room - each * n;
    let one = |_| {
        let by = left.signum();
        left -= by;
        (each + by).max(0)
    };
    (0..n).map(one).collect()
}

/// The cards a deck in a web is known by: those chosen for its cover that are still in it, else its three most-played of the
/// Main Deck.
pub(crate) fn known_by<'a>(app: &'a App, stored: &StoredDeck) -> Vec<&'a Card> {
    let (chosen, deck) = (library::covers(app, &stored.entry.id), &stored.entry.deck);
    let ids: Vec<CardId> = if chosen.is_empty() {
        let mut played = counted(&deck.main);
        played.sort_by_key(|(_, copies)| std::cmp::Reverse(*copies));
        played.into_iter().map(|(id, _)| id).take(deck_covers::MAX).collect()
    } else {
        deck_covers::shown(chosen, deck)
    };
    ids.into_iter().filter_map(|id| app.builder.cards.by_id(id)).collect()
}

/// A card's face, `size` dp, as a small mark of a deck: no foil and nothing on it.
pub(crate) fn small(kit: &Kit, app: &App, slot: Slot, card: &Card, size: (f32, f32)) -> Node {
    let shown = Shown { corner: app.builder.plainly(card), ..Shown::default() };
    faces::face(kit, &app.faces, slot, card, kit.px(size.0), kit.px(size.1), shown)
}

/// A line, or a few, being written on a page: which, its words and where its caret is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Writing {
    /// What the page calls the field.
    pub name: String,
    /// Its words.
    pub field: Field,
    /// Whether it may be several lines.
    lines: bool,
}

/// What an input did to what is being written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wrote {
    /// It was not for the field.
    Nothing,
    /// The caret moved.
    Moved,
    /// The words are others.
    Changed,
    /// It is done with: Enter on a field of one line.
    Done,
}

impl Writing {
    /// Whether it may be several lines.
    pub fn many_lines(&self) -> bool {
        self.lines
    }

    /// The keys put in the field called `name`, which says `text`, the caret after it.
    pub fn new(name: &str, text: &str, lines: bool) -> Self {
        Writing { name: name.to_string(), field: Field::new(text), lines }
    }

    /// Its words cut to `text`, what of them is kept as they are typed; the caret after them when that cut any.
    pub fn kept(&mut self, text: String) {
        if self.field.text() != text {
            self.field.cut_to(text);
        }
    }

    /// An input, while the field has the keys.
    pub fn takes(&mut self, input: &Input<'_>) -> Wrote {
        let was = self.field.text().to_string();
        let took = match *input {
            Input::Key("enter", false, _, false) | Input::Again("enter", false, _, false) if self.lines => {
                self.field.broken();
                true
            }
            Input::Key("enter", false, _, false) => return Wrote::Done,
            Input::Key(key, false, shift, false) | Input::Again(key, false, shift, false)
                if self.lines && self.field.line_key(key, shift) =>
            {
                true
            }
            Input::Key(key, false, _, false) | Input::Again(key, false, _, false) => self.field.key(key),
            // Pasted, and of several lines.
            Input::Typed(words) if self.lines && words != "\n" => {
                let mut lines = words.split('\n');
                let mut took = lines.next().is_some_and(|first| self.field.typed(first));
                for line in lines {
                    self.field.broken();
                    self.field.typed(line);
                    took = true;
                }
                took
            }
            Input::Typed(words) => self.field.typed(words),
            Input::Query(words) => {
                self.field.say(if self.lines { words.to_string() } else { words.replace('\n', " ") });
                true
            }
            _ => false,
        };
        match (took, self.field.text() == was) {
            (false, _) => Wrote::Nothing,
            (true, true) => Wrote::Moved,
            (true, false) => Wrote::Changed,
        }
    }
}

/// What a page or a dialog answers of its [`Writing`] when its field is asked for (`edits`).
pub(crate) fn edits(writing: &mut Option<Writing>, change: &mut dyn FnMut(&mut Field)) -> bool {
    writing.as_mut().is_some_and(|writing| {
        change(&mut writing.field);
        true
    })
}

/// The words of the field called `name`, and its caret while it is the one being written.
pub(crate) fn written<'a>(writing: Option<&'a Writing>, name: &str, kept: &'a str) -> (&'a str, Option<Caret>) {
    match writing.filter(|w| w.name == name) {
        Some(w) => (w.field.text(), Some(w.field.caret())),
        None => (kept, None),
    }
}

/// How many lines of a note are in sight before it scrolls.
const NOTE_LINES: i32 = 6;

/// `field` called `name` to a screen reader, where the words over it or its example are not what it is.
pub(crate) fn called(field: Node, name: &str) -> Node {
    field.outside(vec![Modifier::Is(Box::new(Is::a(What::Field).called(name)))])
}

/// A few lines kept as they are typed (`NotesField`): `placeholder` in quiet while there are none. `scrolled` is how far
/// down it stands, in the box called `scroll:…` its name says.
pub(crate) fn notes(kit: &Kit, app: &App, name: &str, (said, caret): (&str, Option<Caret>), placeholder: &str) -> Node {
    let mut inside = Vec::new();
    if said.is_empty() {
        inside.push(kit.nu_text(placeholder, Role::Text, kit.colors.quiet, Some(2), TextAlign::Left));
    }
    let scroll = format!("scroll:{name}");
    let line = (20.0 * kit.sp(Role::Text)).round() as i32;
    // A note with nothing in it is a line tall, where a field of one line is a pixel more (`Words::tall`).
    let tall = said.is_empty().then_some(Modifier::Height(line));
    let read = [Modifier::FillMaxWidth, Modifier::Editable(said.to_string()), Modifier::Silent];
    let typed = kit.typed(said, caret, None).outside(read.into_iter().chain(tall).collect());
    let typed = typed
        .outside(vec![Modifier::HeightIn(0, line * NOTE_LINES), Modifier::VerticalScrolled(0, app.scrolled(&scroll))]);
    inside.push(typed.named(scroll));
    let (across, down) = (kit.px(10.0), kit.px(8.0));
    let is = Is::a(What::Field).called(placeholder);
    Node::stack((Bias::START, Bias::START), inside).is(is).outside(vec![
        Modifier::FillMaxWidth,
        Modifier::HeightIn(kit.px(56.0), neue_kit::layout::INFINITY),
        Modifier::Press(Press::field(name)),
        Modifier::Named(name.to_string()),
        Modifier::Padding(across, down, across, down),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_many_columns_as_fit_and_the_pixels_left_over_to_the_first() {
        assert_eq!(columns(868, 96, 8), [102, 102, 102, 102, 101, 101, 101, 101]);
        assert_eq!(columns(95, 96, 8), [95], "never none");
        assert_eq!(columns(200, 96, 8), [96, 96]);
        assert_eq!(columns(199, 96, 8), [199]);
    }

    #[test]
    fn a_row_s_weights_fill_it_the_odd_pixels_from_the_first_on() {
        assert_eq!(shares(100, 3), [34, 33, 33]);
        assert_eq!(shares(101, 3), [33, 34, 34]);
        assert_eq!(shares(99, 3), [33, 33, 33]);
    }

    #[test]
    fn enter_ends_a_line_and_breaks_a_note() {
        let mut line = Writing::new("name", "Spring", false);
        assert_eq!(line.takes(&Input::Typed("s")), Wrote::Changed);
        assert_eq!(line.takes(&Input::Key("left", false, false, false)), Wrote::Moved);
        assert_eq!(line.takes(&Input::Key("a", false, false, false)), Wrote::Nothing);
        assert_eq!(line.takes(&Input::Query("a\nb")), Wrote::Changed);
        assert_eq!(line.field.text(), "a b");
        assert_eq!(line.takes(&Input::Key("enter", false, false, false)), Wrote::Done);
        let mut note = Writing::new("notes", "ab", true);
        assert_eq!(note.takes(&Input::Typed("\n")), Wrote::Nothing, "Enter's own character");
        assert_eq!(note.takes(&Input::Typed("1\n2")), Wrote::Changed);
        assert_eq!(note.field.text(), "ab1\n2");
        note = Writing::new("notes", "ab", true);
        note.takes(&Input::Key("left", false, false, false));
        assert_eq!(note.takes(&Input::Key("enter", false, false, false)), Wrote::Changed);
        assert_eq!((note.field.text(), note.field.caret().at), ("a\nb", 2));
        assert_eq!(note.takes(&Input::Query("c\nd")), Wrote::Changed);
        assert_eq!(note.field.text(), "c\nd");
    }
}
