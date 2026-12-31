//! The slides down the left (`SlideSorter`): a press opens one, with Shift a run is picked and with Ctrl one more; a mouse carries
//! a row from anywhere on it and a finger by its number, so that it can run along the list; a section is named where it begins.

use neue_core::input::present_input::{self, PresentAction, PresentPress, PresentTarget};
use neue_core::kotlin;
use neue_core::present::edit::editor_edits::SlidePicks;
use neue_core::present::edit::present_edits;
use neue_core::present::present_model::{Presentation, Slide};
use neue_core::present::slide_layouts;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use std::sync::Arc;

use super::{aloud, menus};
use crate::parts::{self, Writing};
use crate::present::actions;
use crate::present::holder::Presentations;
use crate::present::marks;
use crate::present::stand::{self, Cards, Look, Place};
use crate::shell::{App, Drawn};

/// The list's scrolling box, and the boxes a row is carried out of.
const LIST: &str = "scroll:present:sorter";
const CARRY: &str = "carry:present:sorter";
const GRIP: &str = "swipe:present:grip:";
/// A slide's row, and its section's name, each with its id after it.
pub(super) const ROW: &str = "present:row:";
const SECTION: &str = "present:section:";
/// The field a section is named in.
pub(super) const NAMING: &str = "present:naming";
const NEW: &str = "present:sorter:new";

/// Round the list, between rows, a number's width and the room after it, in dp.
const ROUND: f32 = 10.0;
const GAP: f32 = 8.0;
const NUMBER: f32 = 18.0;
const AFTER: f32 = 6.0;

/// Rows on their way to another place.
pub(super) struct Carry {
    id: String,
    ids: Vec<String>,
    /// Where the pointer was, and how far it and the list have gone.
    from: f32,
    by: f32,
    /// The rows as they stood.
    rows: Vec<(String, [f32; 4])>,
    /// How far a row and the room after it reach.
    step: f32,
}

/// The list in `width` by `height` pixels.
pub(super) fn draw(
    kit: &Kit,
    app: &App,
    present: &Presentations,
    (p, carry): (&Arc<Presentation>, Option<&Carry>),
    (width, height): (i32, i32),
    writing: Option<&Writing>,
) -> Node {
    let cards = Cards::new(kit, app, present, Place::Sorter, p);
    let current = present.slide().map(|slide| slide.id.clone()).unwrap_or_default();
    let picked = present.picked_slides();
    let from = app.scrolled(LIST);
    let wide = width - 2 * kit.px(ROUND);
    let row_high = stand::high(wide - kit.px(NUMBER) - kit.px(AFTER));
    let mut top = kit.px(ROUND);
    let mut rows = Vec::new();
    for (i, slide) in p.slides.iter().enumerate() {
        let nth = picked.iter().position(|id| *id == slide.id).filter(|_| picked.len() > 1);
        let mut item = Vec::new();
        let head = section(kit, present, slide, writing);
        top += head.as_ref().map_or(0, |head| {
            neue_kit::layout::measure(head, neue_kit::layout::Constraints::up_to(wide, INFINITY)).bounds.height
        });
        item.extend(head);
        let seen = top + row_high > from - height && top < from + 2 * height;
        top += row_high + kit.px(GAP);
        let away = carry.is_some_and(|carry| carry.ids.contains(&slide.id));
        let row = if seen && !away {
            let on = nth.map(|nth| (nth + 1, picked.len()));
            row(kit, &cards, (p, i), (wide, row_high), (slide.id == current, on))
        } else {
            Node::space().outside(vec![Modifier::Width(wide), Modifier::Height(row_high)])
        };
        let press = Press::labelled(format!("{ROW}{}", slide.id), format!("Slide {}", i + 1)).with_menu();
        // Which is in view is said beside its name: a name that changes under the keys is read out again, after the slide turned to.
        let mut press = press.told(aloud::slide(p, i));
        if app.listened && slide.id == current {
            press = press.caption("In view");
        }
        item.push(row.pressing(press));
        rows.push(Node::column(0, Bias::START, item));
    }
    let new = kit.action("New slide", ActionStyle::default()).pressing(Press::new(NEW));
    rows.push(new.outside(vec![kit.flush_start()]));
    let round = kit.px(ROUND);
    Node::column(kit.px(GAP), Bias::START, rows)
        .with(Modifier::Padding(round, round, round, round))
        .outside(vec![Modifier::Width(width), Modifier::Height(height), Modifier::VerticalScrolled(0, from)])
        .named(LIST)
        .named(CARRY)
}

/// A slide's row: its number, and its picture with what is said over it. `on` is whether it is the one in view, and which of
/// those picked it is.
fn row(
    kit: &Kit,
    cards: &Cards<'_>,
    (p, i): (&Arc<Presentation>, usize),
    (wide, high): (i32, i32),
    (current, nth): (bool, Option<(usize, usize)>),
) -> Node {
    let slide = &p.slides[i];
    let on = current || nth.is_some();
    let number = Node::stack((Bias::START, Bias::START), vec![kit.label(&format!("{:02}", i + 1), !on)])
        .outside(vec![Modifier::Width(kit.px(NUMBER)), Modifier::Height(high)])
        .named(format!("{GRIP}{}", slide.id));
    let size = (wide - kit.px(NUMBER) - kit.px(AFTER), high);
    let picture = marks::edged(kit, stand::node(cards, p, i, size, &Look::default()), size, on);
    let picture = if slide.hidden { picture.outside(vec![Modifier::Alpha(0.4)]) } else { picture };
    let over = |words: &str, pad: f32, down: Bias| {
        let ground = neue_kit::grounds::Ground::Over(kit.colors.paper);
        let words = kit
            .label(words, false)
            .outside(vec![Modifier::Ground(ground), Modifier::Padding(kit.px(pad), 0, kit.px(pad), 0)]);
        let fill = vec![Modifier::Width(size.0), Modifier::Height(size.1)];
        Node::stack((Bias::END, down), vec![words]).outside(fill)
    };
    let mut layers = vec![picture];
    if let Some(ms) = slide.duration_ms {
        layers.push(over(&format!("{}:{:02}", ms / 60_000, ms / 1_000 % 60), 3.0, Bias::END));
    }
    if let Some((nth, all)) = nth {
        layers.push(over(&format!("{nth} of {all}"), 4.0, Bias::START));
    }
    let picture = Node::stack((Bias::START, Bias::START), layers);
    Node::row(kit.px(AFTER), Bias::START, vec![number, picture]).with(Modifier::Width(wide))
}

/// The name of the section a slide begins, or the field it is named in.
fn section(kit: &Kit, present: &Presentations, slide: &Slide, writing: Option<&Writing>) -> Option<Node> {
    let name = slide.section.as_ref()?;
    if present.naming_section.as_ref() == Some(&slide.id) {
        let (said, caret) = parts::written(writing, NAMING, name);
        let field = kit.dense_typed(said, "Section name", caret);
        let press = Modifier::Press(Press::field(NAMING));
        let field = field.outside(vec![Modifier::FillMaxWidth, press]).named(NAMING);
        return Some(field.outside(vec![Modifier::Padding(0, kit.px(4.0), 0, 0)]));
    }
    let words = if kotlin::is_blank(name) { "Untitled section" } else { name };
    let press = Press::new(format!("{SECTION}{}", slide.id)).caption("Rename");
    let mut words = kit.label(words, false);
    if kit.touch {
        words = Node::stack((Bias::START, Bias::CENTER), vec![words]).with(Modifier::HeightIn(kit.line(), INFINITY));
    }
    let words = words.pressing(press);
    Some(words.outside(vec![Modifier::Padding(0, kit.px(6.0), 0, kit.px(2.0))]))
}

/// The rows on their way, over the window.
pub(super) fn over(kit: &Kit, app: &App, present: &Presentations, carry: &Carry) -> Vec<Node> {
    let Some(p) = present.open() else { return Vec::new() };
    let cards = Cards::new(kit, app, present, Place::Sorter, p);
    let current = present.slide().map(|slide| slide.id.clone());
    let place = |(id, r): &(String, [f32; 4])| {
        let i = p.index_of(id)?;
        let size = ((r[2] - r[0]).round() as i32, (r[3] - r[1]).round() as i32);
        let row = row(kit, &cards, (p, i), size, (current.as_ref() == Some(id), None));
        let at = (r[0].round() as i32, (r[1] + carry.by).round() as i32);
        let row = row.outside(vec![Modifier::Alpha(0.85)]);
        Some(Node::place(vec![at], vec![row]).with(Modifier::FillMaxSize))
    };
    carry.rows.iter().filter_map(place).collect()
}

impl Carry {
    /// Begun on the row under a press at `at`; none where there is no row there.
    pub(super) fn begin(present: &Presentations, drawn: &Drawn<'_>, at: (f32, f32)) -> Option<Self> {
        let (press, r) = drawn.placed.pressed(at.0, at.1)?;
        let id = press.name.strip_prefix(ROW)?.to_string();
        let picked = present.picked_slides();
        let ids = if picked.len() > 1 && picked.contains(&id) { picked } else { vec![id.clone()] };
        let rows = ids.iter().filter_map(|id| Some((id.clone(), drawn.placed.whole(&format!("{ROW}{id}"))?)));
        let step = r[3] - r[1] + GAP * drawn.density;
        Some(Carry { rows: rows.collect(), id, ids, from: at.1, by: 0.0, step })
    }

    /// The pointer is at `y` now. Near the list's top or foot the list runs on under it, and the rows with it.
    pub(super) fn moved(&mut self, app: &mut App, drawn: &Drawn<'_>, y: f32) {
        self.by += y - self.from;
        self.from = y;
        let Some(list) = drawn.placed.whole(LIST) else { return };
        let (edge, run) = (self.step * 0.6, self.step * 0.15);
        let by = if y < list[1] + edge {
            -run
        } else if y > list[3] - edge {
            run
        } else {
            return;
        };
        let Some((_, most)) = drawn.placed.scroll(LIST) else { return };
        let was = app.scrolls.get(LIST).copied().unwrap_or(0.0).clamp(0.0, most.max(0) as f32);
        app.scrolls.insert(LIST.to_string(), (was + by).clamp(0.0, most.max(0) as f32));
        // The rows stay under the pointer; what they passed is counted.
        let ran = app.scrolls.get(LIST).copied().unwrap_or(0.0) - was;
        self.rows.iter_mut().for_each(|(_, r)| (r[1], r[3]) = (r[1] - ran, r[3] - ran));
        self.by += ran;
    }

    /// Let go of: the slides stand where they were carried to.
    pub(super) fn drop(self, present: &mut Presentations) {
        let by = (self.by / self.step).round() as i32;
        let Some(open) = present.open() else { return };
        let (Some(from), count) = (open.index_of(&self.id), open.slides.len()) else { return };
        if by == 0 {
            return;
        }
        let (from, count) = (i32::try_from(from).unwrap_or(0), i32::try_from(count).unwrap_or(i32::MAX));
        let to = (from + by + i32::from(by > 0)).clamp(0, count);
        let n = self.ids.len();
        let label = if n == 1 { "Move slide".to_string() } else { format!("Move {n} slides") };
        present.edit(&label, None, |p, _| present_edits::move_slides(p, &self.ids, to));
    }
}

/// A press on a slide in the list: it opens, or a run or one more of them is picked.
fn open_slide(app: &App, present: &mut Presentations, id: &str) {
    let held = app.holding;
    let finger = app.builder.form.touch();
    let press = PresentPress { finger, shift: held.shift, ctrl: held.ctrl, ..PresentPress::new(PresentTarget::Sorter) };
    if present_input::classify(press) != Some(PresentAction::OpenSlide) {
        return;
    }
    let Some(open) = present.open() else { return };
    let order: Vec<String> = open.slides.iter().map(|slide| slide.id.clone()).collect();
    let current = present.slide().map_or_else(|| id.to_string(), |slide| slide.id.clone());
    let picks = SlidePicks { current, picked: present.picked.clone() };
    let next = picks.click(&order, id, press.shift, press.ctrl || finger && present.select_several);
    present.turn_to(Some(&next.current));
    present.picked = next.picked;
    present.selection.clear();
    present.writing = None;
    present.sorter_focused = true;
}

/// Something of the list's pressed. Whether it was.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    if name == NEW {
        menus::with(app, |present| actions::add_slide(present, slide_layouts::TITLE_BODY));
    } else if let Some(id) = name.strip_prefix(ROW) {
        app.with(|present: &mut Presentations, app| open_slide(app, present, id));
    } else if let Some(id) = name.strip_prefix(SECTION) {
        app.with(|present: &mut Presentations, _| present.naming_section = Some(id.to_string()));
    } else {
        return false;
    }
    true
}

/// The row of slide `id` brought into view when it is not whole in it, or when the list `begins`: another way of turning to one
/// never touches the list.
pub(super) fn follow(app: &mut App, drawn: &Drawn<'_>, id: &str, begins: bool) -> bool {
    let of = || {
        let (row, list) = (drawn.placed.whole(&format!("{ROW}{id}"))?, drawn.placed.whole(LIST)?);
        let (at, most) = drawn.placed.scroll(LIST)?;
        let whole = row[1] >= list[1] && row[3] <= list[3];
        // It at the top of a list that begins, and the one before it there otherwise.
        let before = if begins { 0.0 } else { row[3] - row[1] + GAP * drawn.density };
        let to = at as f32 + row[1] - list[1] - ROUND * drawn.density - before;
        (begins || !whole).then(|| to.clamp(0.0, most.max(0) as f32))
    };
    let Some(to) = of() else { return false };
    app.scrolls.insert(LIST.to_string(), to);
    true
}
