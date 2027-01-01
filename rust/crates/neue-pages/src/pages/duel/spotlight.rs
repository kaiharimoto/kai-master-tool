//! The Spotlight (`Spotlight.kt`, `DuelSpotlightState.kt`): the box over the table where a duel is typed a line at a time.
//! What it shows of a line is worked out in core ([`neue_core::duel::text::spotlight`]) through this seat's own eyes; here
//! are its state, the lines made before, its keys, and how it is drawn, with the table dimmed behind it but for what the
//! line touches.
//!
//! The lines made are kept a seat apart in `duel/lines.txt`, a line `seat<TAB>line`: a line names cards, so one typed at a
//! seat is never recalled at the other.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use neue_core::duel::action::Place;
use neue_core::duel::battle::DuelBattle;
use neue_core::duel::text::Eyes;
use neue_core::duel::text::preview::preview;
use neue_core::duel::text::spotlight::{self, HISTORY, MOST, Mode, Row, RowKind, State};
use neue_core::kotlin;
use neue_core::layout::duel_layout::DuelLayout;
use neue_core::layout::slot::Slot;
use neue_core::model::card::CardId;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::text::{Caret, byte_of_unit};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::chrome::{action, glyph, over};
use super::duels::Duels;
use super::line::Ran;
use super::marks;
use super::rails::keys;
use super::scene::seen_box;
use super::table::{Layers, View, line_of};
use super::voice::Phase;
use crate::ai::hearing;
use crate::desk::Input;
use crate::faces;
use crate::parts;
use crate::shell::{App, Field};
use crate::sound::ORDINARY;

/// The histories' file (`Duels.LINES`).
pub const LINES: &str = "lines.txt";

/// The box, and everything it does not cover, where a press closes it.
pub(super) const BOX: &str = "duel:spot";
pub(super) const AWAY: &str = "duel:spot:away";
/// What is pressed in it.
pub(super) const FIELD: &str = "duel:spot:field";
pub(super) const SHUT: &str = "duel:spot:shut";
pub(super) const ROW: &str = "duel:spot:row:";
pub(super) const RECENT: &str = "duel:spot:recent:";

/// Over every card and the table's chrome (`SPOT_DIM_Z`).
const DIM_Z: f32 = 200.0;
/// The box's width, and the least a window leaves beside it, on a desk and on a phone, dp.
const WIDE: f32 = 760.0;
const BESIDE: f32 = 32.0;
const BESIDE_PHONE: f32 = 16.0;
/// How far down it stands: this much of the height, or this many dp from the top or the foot; and on a phone.
const DOWN: f32 = 0.12;
const EDGE: f32 = 16.0;
const DOWN_PHONE: f32 = 8.0;
/// The least it is taken to be high, and how far round what is lit it keeps clear, dp.
const LEAST: f32 = 120.0;
const CLEAR: f32 = 8.0;
/// The box's own margin, dp.
const MARGIN: f32 = 20.0;

/// The box's state and the lines made from it, per seat.
#[derive(Default)]
pub struct Spot {
    /// The box: open with its line, or shut.
    pub open: Option<State>,
    /// Its line as a hand left it, with what is chosen of it and its steps back: the open line's own while it says the same.
    line: Field,
    /// The lines made at each seat, oldest first.
    lines: BTreeMap<i32, Vec<String>>,
    /// The line last read, and what it was read of.
    read: RefCell<Option<(Of, Rc<spotlight::View>)>>,
    /// What the chosen row marks on the table.
    marked: RefCell<Option<(MarkedOf, Rc<Marks>)>>,
}

/// What a line's reading depends on: its words, its caret, the log's turn, the seat, that seat's newest line and the pool.
type Of = (String, i32, u64, i32, Option<String>, usize);

/// What the marks depend on: the chosen line, the log's turn and the seat.
type MarkedOf = (String, u64, i32);

/// `SpotMarks`: the cards a line touches, and where they go.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marks {
    /// The cards.
    pub touched: Vec<i32>,
    /// The places.
    pub dest: Vec<Place>,
}

/// The histories a file of lines holds (`Duels.load`): a line `seat<TAB>line`, or one with no seat, the first's; the newest
/// [`HISTORY`] of each.
pub fn read_lines(text: &str) -> BTreeMap<i32, Vec<String>> {
    let mut out: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for l in kotlin::lines(text) {
        let (seat, line) = match l.split_once('\t').filter(|(seat, _)| !seat.is_empty()) {
            Some((seat, line)) => (kotlin::to_int_or_null(seat), line),
            None => (Some(0), l),
        };
        let line = kotlin::trim(line);
        if let Some(seat) = seat.filter(|_| !line.is_empty()) {
            out.entry(seat).or_default().push(line.to_string());
        }
    }
    for lines in out.values_mut() {
        lines.drain(..lines.len().saturating_sub(HISTORY));
    }
    out
}

/// The same written out (`writeLines`).
pub fn write_lines(lines: &BTreeMap<i32, Vec<String>>) -> String {
    let all = lines.iter().flat_map(|(seat, lines)| lines.iter().map(move |line| format!("{seat}\t{line}")));
    all.collect::<Vec<_>>().join("\n")
}

/// Where a field's caret stands, in UTF-16 units.
fn cursor_of(field: &Field) -> i32 {
    i32::try_from(field.text()[..field.caret().at].encode_utf16().count()).unwrap_or(i32::MAX)
}

impl Spot {
    /// The lines kept in `lines`.
    pub(super) fn of(lines: BTreeMap<i32, Vec<String>>) -> Self {
        Spot { lines, ..Spot::default() }
    }

    /// The open line as a field to write in. One put there since by something else, a completion or a line made before, is new:
    /// nothing of it is chosen, and there are no steps to go back.
    fn field(&self, st: &State) -> Field {
        if self.line.text() == st.text && cursor_of(&self.line) == st.cursor {
            return self.line.clone();
        }
        Field::at(st.text.clone(), byte_of_unit(&st.text, usize::try_from(st.cursor).unwrap_or(0)))
    }
}

impl Duels {
    /// `lineHistory`: the lines made at the seat at the bottom of the table, oldest first.
    pub fn line_history(&self) -> &[String] {
        self.spot.lines.get(&self.bottom).map_or(&[], Vec::as_slice)
    }

    /// `openSpotlight(text, mode)`: the box opened on `text`, the letter that opened it or a line. Open already, it keeps its
    /// line where only its mode changes. Nothing opens over a replay, or with no duel.
    pub fn open_spotlight(&mut self, text: &str, mode: Mode) {
        if self.shown().is_none() || self.replay.is_some() || self.spectating() {
            return;
        }
        let was = self.spot.open.take().filter(|_| text.is_empty());
        self.spot.open = Some(if let Some(was) = was {
            was.reopened(mode)
        } else {
            self.spot.line = Field::default();
            State { mode, ..State::new(text) }
        });
    }

    /// `closeSpotlight()`.
    pub fn close_spotlight(&mut self) {
        self.spot.open = None;
    }

    /// `rememberLine(line)`: a line made at the bottom seat, kept in its history, newest last.
    pub fn remember_line(&mut self, line: &str) {
        let next = spotlight::remember(self.line_history(), line);
        if next == self.line_history() {
            return;
        }
        self.spot.lines.insert(self.bottom, next);
        let text = write_lines(&self.spot.lines);
        self.keep(LINES, &text, "The lines made");
    }

    /// `spotView`: the box's reading of its line on this table, with what the battle of an attack just declared comes to.
    pub fn spot_view(&self, app: &App) -> Option<Rc<spotlight::View>> {
        let st = self.spot.open.as_ref()?;
        let g = self.shown()?;
        let cards = app.builder.cards.cards().as_ptr() as usize;
        let newest = self.line_history().last().cloned();
        let of: Of = (st.text.clone(), st.cursor, self.turn(), self.bottom, newest, cards);
        if let Some((kept, view)) = &*self.spot.read.borrow()
            && *kept == of
        {
            return Some(view.clone());
        }
        let pool = self.pool(app);
        let eyes = Eyes { seat: self.bottom, catalog: &pool, secret: g.header.seed };
        // At a room's table it is this player's part, and the log is the host's to read.
        let battle = if self.in_room() {
            self.battle_owed(app)
        } else {
            DuelBattle::pending(g, &pool).filter(|b| b.attack.seat == self.bottom || g.state.solo)
        };
        let view = spotlight::view(&st.text, st.cursor, &g.state, eyes, self.line_history(), MOST, battle.as_ref());
        let view = Rc::new(view.unwrap_or_else(|thrown| spotlight::View {
            label: spotlight::DO,
            rows: Vec::new(),
            answer: None,
            problem: Some(thrown.what.to_string()),
            preview: None,
            recent: Vec::new(),
            tries: Vec::new(),
        }));
        *self.spot.read.borrow_mut() = Some((of, view.clone()));
        Some(view)
    }

    /// The row the keys are on, held to the rows there are; below nought for none.
    fn spot_row(&self, view: &spotlight::View) -> i32 {
        let rows = i32::try_from(view.choosable().len()).unwrap_or(0);
        self.spot.open.as_ref().map_or(-1, |st| st.chosen.min(rows - 1))
    }

    /// What the table keeps lit: the chosen row's cards and where they go, else the line's own. None for an empty line, or
    /// while the box listens.
    pub fn spot_marks(&self, app: &App) -> Option<Rc<Marks>> {
        let st = self.spot.open.as_ref()?;
        let view = self.spot_view(app)?;
        let row = usize::try_from(self.spot_row(&view)).ok().and_then(|at| view.choosable().get(at));
        let line = row.map_or(st.text.as_str(), |row| row.line.as_str());
        if kotlin::is_blank(line) || st.mode == Mode::Listening {
            return None;
        }
        let of = (line.to_string(), self.turn(), self.bottom);
        if let Some((kept, marks)) = &*self.spot.marked.borrow()
            && *kept == of
        {
            return Some(marks.clone());
        }
        let g = self.shown()?;
        let pool = self.pool(app);
        let eyes = Eyes { seat: self.bottom, catalog: &pool, secret: g.header.seed };
        let marks =
            preview(line, &g.state, eyes).map(|p| Marks { touched: p.touched, dest: p.dest }).unwrap_or_default();
        let marks = Rc::new(marks);
        *self.spot.marked.borrow_mut() = Some((of, marks.clone()));
        Some(marks)
    }

    /// The box's line and caret as a field left them.
    fn spot_wrote(&mut self, field: &Field) {
        let Some(st) = &mut self.spot.open else { return };
        let cursor = cursor_of(field);
        if field.text() == st.text {
            st.cursor = cursor;
        } else {
            *st = st.typed(field.text(), cursor);
        }
        self.spot.line = field.clone();
    }

    /// The open line handed over as any field that has the keys is. Whether the box is open.
    pub(super) fn spot_edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        let Some(st) = &self.spot.open else { return false };
        let mut field = self.spot.field(st);
        change(&mut field);
        self.spot_wrote(&field);
        true
    }

    /// Words typed into the open box. Whether they were its.
    pub(super) fn spot_typed(&mut self, words: &str) -> bool {
        let Some(st) = &self.spot.open else { return false };
        let mut field = self.spot.field(st);
        let typed = field.typed(words);
        if typed {
            self.spot_wrote(&field);
        }
        typed
    }

    /// The whole line as an input method holds it.
    pub(super) fn spot_said(&mut self, words: &str) {
        self.spot_wrote(&Field::new(words.replace('\n', " ")));
    }

    /// `spotKey`: a key while the box is open. Whether it was one of its own; what is left types.
    pub(super) fn spot_key(&mut self, app: &App, input: &Input<'_>) -> bool {
        let (Input::Key(key, ctrl, shift, alt) | Input::Again(key, ctrl, shift, alt)) = *input else { return false };
        let again = matches!(input, Input::Again(..));
        let Some(st) = self.spot.open.clone() else { return false };
        let Some(view) = self.spot_view(app) else { return false };
        let rows = i32::try_from(view.choosable().len()).unwrap_or(0);
        match key {
            // Held down, they are one press.
            "enter" | "tab" if again => {}
            "enter" if ctrl => self.spot_chat(app),
            "enter" => self.spot_enter(app, shift),
            "tab" => self.spot_take(&view),
            "up" => self.spot.open = Some(spotlight::up(&st, rows, self.line_history())),
            "down" => self.spot.open = Some(spotlight::down(&st, rows, self.line_history())),
            "1" | "2" | "3" if !(ctrl || shift || alt) => {
                let digit = key.parse().unwrap_or(0);
                let fixes = view.fixes();
                let n = i32::try_from(fixes.len()).unwrap_or(0);
                if !spotlight::digit_picks(&st.text, st.cursor, digit, n) {
                    return false;
                }
                if let Some(fix) = usize::try_from(digit - 1).ok().and_then(|at| fixes.get(at)) {
                    self.spot.open = Some(st.typed(&fix.line, length(&fix.line)));
                }
            }
            key if !(ctrl || alt) => {
                let mut field = self.spot.field(&st);
                if !field.key(key) {
                    return false;
                }
                self.spot_wrote(&field);
            }
            _ => return false,
        }
        true
    }

    /// `spotChoose`: a row clicked: made when it makes a move, else taken into the line. An empty box's lines to try are made.
    pub(super) fn spot_choose(&mut self, app: &App, at: usize) {
        let Some(view) = self.spot_view(app) else { return };
        let makes = view.rows.get(at).is_none_or(|row| row.makes);
        let Some(st) = &mut self.spot.open else { return };
        st.chosen = i32::try_from(at).unwrap_or(-1);
        if makes {
            self.spot_enter(app, false);
        } else {
            self.spot_take(&view);
        }
    }

    /// A recent line put in the box, to be read again before it is made.
    pub(super) fn spot_recent(&mut self, app: &App, at: usize) {
        let line = self.spot_view(app).and_then(|view| view.recent.get(at).cloned());
        if let (Some(line), Some(st)) = (line, &mut self.spot.open) {
            *st = st.typed(&line, length(&line));
        }
    }

    /// `spotTake`: the chosen row into the line; the line's own move takes the first completion instead.
    fn spot_take(&mut self, view: &spotlight::View) {
        let Some(st) = &mut self.spot.open else { return };
        let rows = view.choosable();
        let own = |row: &&Row| matches!(row.kind, RowKind::Move | RowKind::Step);
        let goes = |row: &&Row| matches!(row.kind, RowKind::Fix | RowKind::Complete | RowKind::Try);
        let chosen = usize::try_from(st.chosen).ok().and_then(|at| rows.get(at)).filter(|row| !own(row));
        if let Some(row) = chosen.or_else(|| rows.iter().find(goes)) {
            *st = State { chosen: 0, ..st.typed(&row.line, row.cursor) };
        }
    }

    /// `spotEnter(keep)`: the chosen row made, or taken where it is no move yet. `keep` leaves the box open for the next.
    pub fn spot_enter(&mut self, app: &App, keep: bool) {
        let Some(st) = self.spot.open.clone() else { return };
        let Some(cursor) = self.shown().map(|g| i32::try_from(g.cursor).unwrap_or(i32::MAX)) else { return };
        if st.mode == Mode::Listening {
            return;
        }
        if st.mode == Mode::Answer && st.answer.is_some() {
            self.spot.open = keep.then(|| State::new(""));
            return;
        }
        // A move heard and confirmed after the table moved is shown again, never made blind.
        if st.mode == Mode::Heard && st.shown_at.is_some_and(|at| at != cursor) {
            let problem = "The table changed. Check the move, then say \u{201c}yes\u{201d} or press Enter.";
            self.spot.open = Some(State { shown_at: Some(cursor), problem: Some(problem.into()), ..st });
            return self.read_out(app, "The table changed. Check the move again.");
        }
        let Some(view) = self.spot_view(app) else { return };
        let row = usize::try_from(st.chosen).ok().and_then(|at| view.choosable().get(at));
        let line = match row {
            None => st.text.clone(),
            Some(row) if matches!(row.kind, RowKind::Move | RowKind::Step) => st.text.clone(),
            Some(row) if !row.makes => return self.spot_take(&view),
            Some(row) => row.line.clone(),
        };
        if kotlin::is_blank(&line) {
            return self.close_spotlight();
        }
        self.spot_make(app, &line, keep, st.heard);
    }

    /// `spotMake(line, keep, heard)`: a line made through the duel's one door; what came of it shown in the box, or the box
    /// closed.
    pub(super) fn spot_make(&mut self, app: &App, line: &str, keep: bool, heard: Option<String>) {
        let shown = State { heard, ..State::new(line) };
        let words = |ran: &Ran| ran.words();
        self.spot.open = match self.run_quietly(app, line) {
            Ran::Moved | Ran::Chrome => keep.then(|| State::new("")),
            Ran::Answered(said) => {
                self.read_out(app, &said);
                Some(State { mode: Mode::Answer, answer: Some(said), ..shown })
            }
            Ran::Refused(why) => Some(State { problem: Some(why), ..shown }),
            // The steps made stay made, and only what is left waits in the box.
            ran @ Ran::Partial { .. } => {
                let problem = words(&ran);
                let Ran::Partial { rest, .. } = ran else { return };
                Some(State { problem, ..State::new(&rest) })
            }
        };
    }

    /// `spotChat`: the words said across the table.
    fn spot_chat(&mut self, app: &App) {
        let said = self.spot.open.as_ref().map(|st| kotlin::trim(&st.text).to_string()).unwrap_or_default();
        if !said.is_empty() {
            self.say(app, &said);
            self.close_spotlight();
        }
    }
}

fn length(text: &str) -> i32 {
    i32::try_from(kotlin::length(text)).unwrap_or(i32::MAX)
}

// ---- drawn --------------------------------------------------------------------------------------------------------

/// `placeBox`: where a place is drawn: a zone's frame, a pile's, a hand's band; none under a card.
pub(super) fn place_box(l: &DuelLayout, p: &Place) -> Option<Slot> {
    match p {
        Place::Zone(z) => l.zone(*z),
        Place::Pile(p) => l.pile(p.seat, p.kind),
        _ => None,
    }
}

/// `SpotlightDim`: the table behind the box, dimmed but for the cards its line touches and the places they go.
pub(super) fn dim(v: &View<'_>, out: &mut Layers<'_>) {
    if v.duels.spot.open.is_none() {
        return;
    }
    let (kit, l) = (v.kit, v.layout());
    let marks = v.duels.spot_marks(v.app).unwrap_or_default();
    let lit = marks.touched.iter().filter_map(|uid| v.shown(*uid)).map(|f| seen_box(&f)).collect();
    let dest = marks.dest.iter().filter_map(|p| place_box(l, p)).collect();
    let node = Node::space().with(Modifier::Draw(marks::spot_dim(kit, lit, dest)));
    out.put(
        DIM_Z,
        (0.0, 0.0),
        node.outside(vec![Modifier::Width(kit.px(l.width)), Modifier::Height(kit.px(l.height))]),
    );
}

/// The vertical spans, dp from the table's top, of what the line marks (`markSpans`).
fn spans(v: &View<'_>) -> Vec<(f32, f32)> {
    let Some(marks) = v.duels.spot_marks(v.app) else { return Vec::new() };
    let places = marks.touched.iter().filter_map(|uid| v.state().place_of(*uid)).chain(marks.dest.iter().copied());
    places.filter_map(|p| place_box(v.layout(), &p)).map(|b| (b.top - CLEAR, b.bottom() + CLEAR)).collect()
}

/// `SpotlightLayer`: the box over the table and its rails, `width` × `height` pixels of them, and round it what a press
/// closes it on.
pub(super) fn layer(v: &View<'_>, (width, height): (i32, i32)) -> Option<Node> {
    let kit = v.kit;
    let st = v.duels.spot.open.as_ref()?;
    let view = v.duels.spot_view(v.app)?;
    let (wide, tall) = (width as f32 / kit.density, height as f32 / kit.density);
    let phone = v.app.builder.form.phone();
    let w = kit.px(if phone { wide - BESIDE_PHONE } else { WIDE.min(wide - BESIDE) });
    let bounds = Constraints { min_width: w, max_width: w, min_height: 0, max_height: INFINITY };
    let column = drawn(v, st, &view, phone, false);
    let high = measure(&column, bounds).bounds.height;
    // Whose ear it is stays in sight where a phone lying down has large letters: what is heard goes into the line above it.
    let tight = phone && hearing::table_says(v.app, v.duels) && high > kit.px(tall - DOWN_PHONE - EDGE);
    let column = if tight { drawn(v, st, &view, phone, true) } else { column };
    let high = high as f32 / kit.density;
    let top = if phone { DOWN_PHONE } else { stands(&spans(v), high.max(LEAST), tall) };
    let most = kit.px(tall - top - EDGE).max(0);
    let held = column.outside(vec![
        Modifier::Width(w),
        Modifier::HeightIn(0, most),
        over(kit),
        Modifier::Press(Press::hold()),
        Modifier::Named(BOX.into()),
    ]);
    let away = Node::space().outside(vec![
        Modifier::Press(Press::new(AWAY)),
        Modifier::Width(width),
        Modifier::Height(height),
    ]);
    let left = neue_kit::layout::kotlin_round((width - w) as f32 / 2.0);
    Some(
        Node::place(vec![(0, 0), (left, kit.px(top))], vec![away, held])
            .outside(vec![Modifier::Width(width), Modifier::Height(height)]),
    )
}

/// What the box holds from its top; `tight`, whose ear it is right under what is heard, and nothing else.
fn drawn(v: &View<'_>, st: &State, view: &spotlight::View, phone: bool, tight: bool) -> Node {
    let kit = v.kit;
    let mut parts = Vec::new();
    if let Some(heard) = st.heard.as_ref().filter(|_| st.mode != Mode::Listening) {
        let said = line_of(kit, &format!("\u{201c}{heard}\u{201d}"), false, true, 2);
        let (x, y) = (kit.px(MARGIN), kit.px(12.0));
        parts.push(said.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, y, x, 0)]));
    }
    parts.push(header(v, st, view, tight));
    if tight {
        let (words, x) = (kit.nu_text(ORDINARY, Role::Label, kit.colors.quiet, None, TextAlign::Left), kit.px(MARGIN));
        parts.push(words.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, 0, x, kit.px(8.0))]));
    } else {
        parts.push(body(v, st, view));
        parts.push(space(kit, 8.0));
        parts.push(footer(v, st, view, phone));
    }
    Node::column(0, Bias::START, parts)
}

/// How far down a box `high` stands in `all`, dp: high by default, at the very top or at the foot where it would hide what
/// the line touches.
fn stands(spans: &[(f32, f32)], high: f32, all: f32) -> f32 {
    let hides =
        |top: f32| -> f64 { spans.iter().map(|(a, b)| f64::from((b.min(top + high) - a.max(top)).max(0.0))).sum() };
    let places = [all * DOWN, EDGE, all - high - EDGE];
    let mut best: Option<(f32, f64)> = None;
    for top in places.into_iter().filter(|top| *top >= 0.0) {
        let hidden = hides(top);
        if best.is_none_or(|(_, least)| hidden < least) {
            best = Some((top, hidden));
        }
    }
    best.map_or(EDGE, |(top, _)| top)
}

fn space(kit: &Kit, dp: f32) -> Node {
    Node::space().with(Modifier::Height(kit.px(dp)))
}

/// Do or Ask in Label, the line in Title, the word to hold to speak, and the way out.
fn header(v: &View<'_>, st: &State, view: &spotlight::View, tight: bool) -> Node {
    let kit = v.kit;
    let asks = if view.asks() { "Ask" } else { "Do" };
    let label =
        Node::stack((Bias::START, Bias::START), vec![kit.label(asks, true)]).with(Modifier::Width(kit.px(34.0)));
    let mut inside = Vec::new();
    if st.text.is_empty() {
        let partial = Some(v.duels.voice.partial.as_str()).filter(|words| tight && !kotlin::is_blank(words));
        let words = match st.mode {
            Mode::Listening => partial.unwrap_or("Listening\u{2026}"),
            _ => "Type a move, or ask",
        };
        inside.push(kit.nu_text(words, Role::Title, kit.colors.quiet, Some(1), TextAlign::Left));
    }
    inside.push(typed(kit, st, v.duels.spot.field(st).caret()));
    let field = Node::stack((Bias::START, Bias::CENTER), inside)
        .is(Is::a(What::Field).called("Type a move, or ask"))
        .outside(vec![Modifier::Named(FIELD.into()), Modifier::Press(Press::field(FIELD))]);
    let out = if kit.touch {
        glyph(kit, SHUT, "\u{d7}", "Close", None)
    } else {
        action(kit, SHUT, "Esc", ActionStyle::default(), Some("Close"))
    };
    let (start, end, y) = (kit.px(MARGIN), kit.px(12.0), kit.px(14.0));
    // `h.voice?.Mic`: the Lounge's page has none.
    let mic = (!v.app.guest).then(|| super::bar::speak(kit, v.app, &v.duels.voice, 28.0));
    let row = [label, field.weighted(1.0, true)].into_iter().chain(mic).chain([out]).collect();
    Node::row(kit.px(14.0), Bias::CENTER, row)
        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(start, y, end, y)])
}

/// The line on its one line, its caret always in sight: a longer one than its room runs out at its start.
fn typed(kit: &Kit, st: &State, caret: Caret) -> Node {
    let before = kit.width_of(&st.text[..caret.at], Role::Title) + kit.px(2.0);
    let read = vec![Modifier::FillMaxWidth, Modifier::Editable(st.text.clone()), Modifier::Silent];
    let (kit, text) = (kit.clone(), st.text.clone());
    Node::build((Bias::START, Bias::START), move |room| {
        let words = kit.typed_as(&text, Role::Title, Some(caret), None);
        let off = if room.max_width == INFINITY { 0 } else { (before - room.max_width).max(0) };
        if off == 0 {
            return words;
        }
        let high = measure(&words, Constraints::up_to(INFINITY, INFINITY)).bounds.height;
        Node::place(vec![(-off, 0)], vec![words]).outside(vec![
            Modifier::Clip,
            Modifier::FillMaxWidth,
            Modifier::Height(high),
        ])
    })
    .outside(read)
}

/// `Listening`: how loud it hears, the words so far, and that letting go sends them.
fn listening(v: &View<'_>, st: &State) -> Node {
    let (kit, voice) = (v.kit, &v.duels.voice);
    let title = kit.nu_text("Listening", Role::Title, kit.colors.ink, Some(1), TextAlign::Left);
    let level = vec![title, kit.label(&format!("{} %", voice.percent()), true)];
    let level = Node::column(0, Bias::START, level).with(Modifier::WidthIn(kit.px(96.0), INFINITY));
    let so_far = Some(voice.partial.as_str()).filter(|words| !kotlin::is_blank(words)).or(st.heard.as_deref());
    let mut said = Vec::new();
    if let Some(words) = so_far.filter(|words| !kotlin::is_blank(words)) {
        said.push(line_of(kit, &format!("\u{201c}{words}\u{201d}"), false, false, 2));
    }
    let next = if voice.phase == Phase::Writing { "Writing out what you said\u{2026}" } else { "Let go to send" };
    said.push(kit.words(next, false, true));
    let said = Node::column(0, Bias::START, said).weighted(1.0, true);
    let (x, y) = (kit.px(MARGIN), kit.px(14.0));
    Node::row(kit.px(16.0), Bias::CENTER, vec![level, said])
        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, y, x, y)])
}

/// The results, or what the box is doing: listening, an answer, the lines made before and lines to try.
fn body(v: &View<'_>, st: &State, view: &spotlight::View) -> Node {
    let kit = v.kit;
    let chosen = v.duels.spot_row(view);
    let row = |i: usize, row: &Row| result_row(v, i, row, i32::try_from(i) == Ok(chosen));
    let x = kit.px(MARGIN);
    let mut out = Vec::new();
    if st.mode == Mode::Listening {
        out.push(listening(v, st));
        if hearing::table_says(v.app, v.duels) {
            let (words, y) = (line_of(kit, ORDINARY, false, true, 6), kit.px(4.0));
            out.push(words.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, 0, x, y)]));
        }
    } else if let Some(answer) = st.answer.as_ref().filter(|_| st.mode == Mode::Answer).or(view.answer.as_ref()) {
        out.push(answered(kit, answer));
    } else if kotlin::is_blank(&st.text) {
        // What went wrong with no line to say it of: no microphone, or words nothing was heard in.
        if let Some(problem) = &st.problem {
            let (words, y) = (line_of(kit, problem, true, false, 3), kit.px(6.0));
            out.push(words.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, y, x, y)]));
        }
        if !view.recent.is_empty() {
            out.push(section(kit, "Recent"));
            out.extend(view.recent.iter().enumerate().map(|(i, line)| recent_row(kit, i, line)));
        }
        if !view.tries.is_empty() {
            out.push(section(kit, "Try"));
            out.extend(view.tries.iter().enumerate().map(|(i, tried)| row(i, tried)));
        }
        if st.problem.is_none() && view.recent.is_empty() && view.tries.is_empty() {
            let words = kit.words("Type a move, a question, or hold M and say it.", false, true);
            out.push(words.outside(vec![Modifier::Padding(x, kit.px(8.0), x, kit.px(8.0))]));
        }
    } else {
        if let Some(problem) = st.problem.as_ref().or(view.problem.as_ref()) {
            // Medium where the box refused the line, Text where it only warns.
            let (words, y) = (line_of(kit, problem, st.problem.is_some(), false, 3), kit.px(6.0));
            out.push(words.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, y, x, y)]));
        }
        if view.rows.iter().any(|row| row.kind == RowKind::Fix) {
            out.push(section(kit, "Did you mean"));
        }
        for (i, r) in view.rows.iter().enumerate() {
            let turns = i > 0 && r.kind == RowKind::Complete && view.rows[i - 1].kind != RowKind::Complete;
            if turns {
                out.push(space(kit, 12.0));
            }
            out.push(row(i, r));
        }
    }
    let y = kit.px(8.0);
    Node::column(0, Bias::START, out).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, y, 0, y)])
}

fn section(kit: &Kit, words: &str) -> Node {
    let x = kit.px(MARGIN);
    kit.label(words, true).outside(vec![Modifier::Padding(x, kit.px(8.0), x, kit.px(4.0))])
}

fn recent_row(kit: &Kit, i: usize, line: &str) -> Node {
    let x = kit.px(MARGIN);
    let row = vec![kit.label("\u{2191}", true), line_of(kit, line, false, false, 1)];
    Node::row(kit.px(10.0), Bias::CENTER, row).outside(vec![
        Modifier::FillMaxWidth,
        Modifier::HeightIn(kit.px(tokens().grid.line as f32), INFINITY),
        Modifier::Press(Press::new(format!("{RECENT}{i}")).caption("Put it in the line")),
        Modifier::Padding(x, 0, x, 0),
    ])
}

/// `ResultRow`: the focus's mark on the chosen one, its number, its card's art, the sentence and what it comes to, and the
/// coordinates at the right. The chosen sentence is in Medium.
fn result_row(v: &View<'_>, i: usize, row: &Row, chosen: bool) -> Node {
    let kit = v.kit;
    let mut cells = vec![crate::cursor::focus_mark(kit, chosen)];
    if let Some(n) = row.number {
        let number = kit.label(&n.to_string(), true);
        cells.push(Node::stack((Bias::START, Bias::START), vec![number]).with(Modifier::Width(kit.px(14.0))));
    }
    cells.push(art(v, i, row.uid));
    let mut words = vec![line_of(kit, &row.words, chosen, false, 2)];
    words.extend(row.consequence.as_ref().map(|comes| line_of(kit, comes, false, true, 2)));
    cells.push(Node::column(0, Bias::START, words).weighted(1.0, true));
    if !row.coords.is_empty() {
        cells.push(kit.label(&row.coords, true));
    }
    let caption = if row.makes { "Make it" } else { "Take it" };
    let y = kit.px(6.0);
    Node::row(kit.px(12.0), Bias::CENTER, cells).outside(vec![
        Modifier::FillMaxWidth,
        Modifier::Press(Press::new(format!("{ROW}{i}")).caption(caption)),
        Modifier::Padding(kit.px(8.0), y, kit.px(MARGIN), y),
    ])
}

/// `ArtBox`: a card's own art where this seat may see it, its back where not, and an empty box for a move with no card.
fn art(v: &View<'_>, i: usize, uid: Option<i32>) -> Node {
    let (kit, s) = (v.kit, v.state());
    let size = (26.0, 38.0);
    let empty = Node::space().with(Modifier::Width(kit.px(size.0))).with(Modifier::Height(kit.px(size.1)));
    let Some(inst) = uid.and_then(|uid| s.card(uid)) else { return empty };
    let known = spotlight::seen(s, inst.uid, v.duels.bottom) && !(inst.token && inst.code == 0);
    match v.app.builder.cards.by_id(CardId(inst.code)).filter(|_| known) {
        // Below nought, a card read beside the table: these are past the inspector's.
        Some(card) => parts::small(kit, v.app, faces::Slot::Said(i32::try_from(i).unwrap_or(0)), card, size),
        None => empty.with(Modifier::Draw(crate::card_back::back(1.0))),
    }
}

/// A question answered: "Their field: om2: \u{2026}; om3: \u{2026}" is its head in Label and a line a place.
fn answered(kit: &Kit, text: &str) -> Node {
    let (head, tail) = text.split_once(": ").unwrap_or(("", ""));
    let listed = !head.is_empty() && text.contains("; ");
    let mut out = Vec::new();
    if listed {
        out.push(kit.label(head, false));
        let tail = tail.strip_suffix('.').unwrap_or(tail);
        out.extend(tail.split("; ").map(|item| line_of(kit, item, false, false, 2)));
    } else {
        out.push(line_of(kit, text, false, false, 12));
    }
    let (x, y) = (kit.px(MARGIN), kit.px(10.0));
    Node::column(0, Bias::START, out).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, y, x, y)])
}

/// The keys on one line, each beside its words; a finger's box says what to tap.
fn footer(v: &View<'_>, st: &State, view: &spotlight::View, phone: bool) -> Node {
    let kit = v.kit;
    let mut row = Vec::new();
    if kit.touch {
        let words = match st.mode {
            Mode::Listening => "Let go to send",
            // The Lounge's page has no microphone.
            _ if v.app.guest => "Tap a row to make it",
            _ => "Tap a row to make it \u{b7} hold the microphone to speak",
        };
        row.push(kit.words(words, false, true));
    } else {
        let picks = view.fixes().len();
        let picks_words = format!("1 to {picks}");
        let hints: Vec<(&str, &str)> = match st.mode {
            Mode::Listening => vec![("M", "held, listening"), ("Esc", "close")],
            Mode::Heard => vec![("Enter", "or say \u{201c}yes\u{201d} to make it"), ("Esc", "or \u{201c}no\u{201d}")],
            Mode::Answer => vec![("Enter", "close"), ("\u{2191}", "lines made before")],
            Mode::Typing => {
                let mut hints = vec![("\u{2191} \u{2193}", "choose"), ("Enter", "make it"), ("Tab", "take")];
                if picks > 0 {
                    hints.push((&picks_words, "pick"));
                }
                hints
            }
        };
        for (key, words) in hints {
            row.extend(keys(kit, key));
            row.push(kit.label(words, false).outside(vec![Modifier::Padding(0, 0, kit.px(10.0), 0)]));
        }
        row.push(Node::space().weighted(1.0, true));
        if st.mode == Mode::Typing && !phone {
            row.extend(keys(kit, "Shift Enter"));
            row.push(kit.label("make it, keep typing", true));
        }
    }
    let (x, y) = (kit.px(MARGIN), kit.px(10.0));
    Node::row(kit.px(6.0), Bias::CENTER, row).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, y, x, y)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_kept_are_each_seat_s_own_and_the_newest_fifty() {
        let read = read_lines("0\tdraw\n1\t s h1 m1 \nend\n\n2x\tlost\n\tone with no seat\n0\t\n1\tbp");
        assert_eq!(read[&0], ["draw", "end", "one with no seat"]);
        assert_eq!(read[&1], ["s h1 m1", "bp"]);
        assert_eq!(read.len(), 2);
        assert_eq!(write_lines(&read), "0\tdraw\n0\tend\n0\tone with no seat\n1\ts h1 m1\n1\tbp");
        let many: String = (0..60).map(|i| format!("0\tlp -{i}\n")).collect::<Vec<_>>().concat();
        let kept = &read_lines(&many)[&0];
        assert_eq!((kept.len(), kept[0].as_str(), kept[49].as_str()), (50, "lp -10", "lp -59"));
    }

    #[test]
    fn it_stands_where_it_hides_least_of_what_the_line_touches() {
        let at = |lit: &[(f32, f32)], tall, foot, top: f32| (stands(lit, tall, foot) - top).abs() < 0.01;
        assert!(at(&[], 120.0, 1000.0, 120.0), "high by default");
        assert!(at(&[(130.0, 230.0)], 200.0, 1000.0, 784.0), "at the foot where the top is in the way");
        assert!(at(&[(230.0, 990.0)], 200.0, 1000.0, 16.0), "at the very top where only that is free");
        assert!(at(&[(130.0, 230.0)], 200.0, 180.0, 16.0), "a table shorter than it");
    }
}
