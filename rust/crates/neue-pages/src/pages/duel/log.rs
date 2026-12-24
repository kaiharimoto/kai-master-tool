//! The duel's log beside the table (`DuelLog.kt`): every move in words as the eyes looking may read it, a head at each turn,
//! what was said across the table, and the box to say something in. A line picked can be gone back to: the next move goes in
//! after it. Ai's side of it comes with Ai (R7.8), and a span kept as a combo with the combos (R7.3d).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::duel::action::DuelAction;
use neue_core::duel::effects::script_book::ScriptBook;
use neue_core::duel::folds::DuelFolds;
use neue_core::duel::log::DuelGame;
use neue_core::duel::text::words;
use neue_core::duel::verbs::{DuelCardInfo, DuelCatalog};
use neue_core::kotlin;
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;

use super::chrome::action;
use super::combos;
use super::duels::Duels;
use super::line::Ran;
use super::rails::turn_tally;
use super::table::{View, line_of};
use crate::parts::{Writing, written};
use crate::shell::{App, Drawn};

/// The box the lines scroll in, and what is pressed in the rail.
pub(super) const LIST: &str = "scroll:duel:log";
pub(super) const LINE: &str = "duel:line:";
pub(super) const SAY: &str = "duel:say";
const INSERT: &str = "duel:log:insert";
const COMBO: &str = "duel:log:combo";
const CLEAR: &str = "duel:log:clear";
const COMBOS: &str = "duel:combos";
/// A log with no more lines than this out of sight below follows its end.
const FOLLOWS: i32 = 3;
/// Each line of it, by its place.
const ROW: &str = "duel:log:row:";

/// One entry in words, and whether the table took it (`LogRead`).
#[derive(Debug, Clone)]
struct Read {
    text: String,
    applied: bool,
}

/// What the pool says of the cards of the duel, each asked once before its log is read.
type Known = Rc<RefCell<HashMap<i32, Option<DuelCardInfo>>>>;

struct Cards(Known);

impl DuelCatalog for Cards {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        self.0.borrow().get(&code).cloned().flatten()
    }
}

/// What they were read of: the duel by its id, its seed and when it was made; the eyes; the pool; and the written effects.
type Of = ((String, i64, i64), Option<i32>, (usize, u64));

/// The log's words, read once an entry and kept (`logFolds`): a move reads one entry, an undo or a redo none.
#[derive(Default)]
pub(super) struct Kept {
    of: Option<Of>,
    known: Known,
    folds: Option<DuelFolds<Read>>,
    heights: Heights,
}

/// How tall each line of the log is, measured as it comes and kept: only the lines in view are laid out again in a frame.
#[derive(Default)]
struct Heights {
    /// What they were measured for: the rail's width, and the pixels a dp and the size words are set at, as bits.
    at: (i32, u32, u32),
    /// Each line as it was measured, and whether it was picked, which sets it in medium.
    of: Vec<(Line, bool, i32)>,
}

impl Heights {
    /// The heights of `lines` in a rail `width` pixels wide, each with whether it is picked.
    fn of(&mut self, v: &View<'_>, lines: &[Line], width: i32) -> Vec<i32> {
        let at = (width, v.kit.density.to_bits(), v.kit.text_scale.to_bits());
        if self.at != at {
            *self = Heights { at, of: Vec::new() };
        }
        self.of.truncate(lines.len());
        for (i, line) in lines.iter().enumerate() {
            let picked = is_picked(v, line);
            if self.of.get(i).is_some_and(|(was, had, _)| was == line && *had == picked) {
                continue;
            }
            let tall = measure(&row(v, line), Constraints::up_to(width, INFINITY)).bounds.height;
            let now = (line.clone(), picked, tall);
            if let Some(kept) = self.of.get_mut(i) { *kept = now } else { self.of.push(now) }
        }
        self.of.iter().map(|(_, _, tall)| *tall).collect()
    }
}

/// A column of rows this tall, as a lazy list lays them out: the ones a box no taller than `most` can show once it is scrolled
/// `by` down them, and nothing but their room for the rest. Where the box stops is not known here, so what it could show at
/// either is laid out.
fn in_view(heights: &[i32], by: i32, most: i32, row: impl Fn(usize) -> Node) -> Node {
    let whole: i32 = heights.iter().sum();
    let from = by.min(whole - most).max(0);
    let to = by.max(0).saturating_add(most);
    let (mut above, mut below, mut top) = (0, 0, 0);
    let mut inside = vec![];
    for (i, tall) in heights.iter().enumerate() {
        if top + tall <= from {
            above += tall;
        } else if top >= to {
            below += tall;
        } else {
            inside.push(row(i));
        }
        top += tall;
    }
    let room = |tall: i32| Node::space().with(Modifier::Height(tall));
    inside.insert(0, room(above));
    inside.push(room(below));
    Node::column(0, Bias::START, inside)
}

impl Kept {
    fn reads(&mut self, app: &App, duels: &Duels, game: &DuelGame, viewer: Option<i32>) -> Vec<Read> {
        let pool = duels.pool(app);
        let cards = (app.builder.cards.cards().as_ptr() as usize, duels.effects.revision());
        let of = (game.header.id.clone(), game.header.seed, game.header.created);
        let same = self.of.as_ref().is_some_and(|(h, v, c)| *h == of && *v == viewer && *c == cards);
        if !same {
            self.of = Some((of, viewer, cards));
            self.known = Known::default();
            let catalog = Cards(self.known.clone());
            let book = duels.effects.written().map_or_else(|| Rc::new(ScriptBook::empty()), |sc| sc.book.clone());
            let read = move |e: &_, before: &_, after: &_, applied| {
                read_of(e, (before, after), viewer, (&catalog, &book), applied)
            };
            self.folds = Some(DuelFolds::new(&game.header, Some(Box::new(read))));
        }
        let mut codes: Vec<i32> =
            game.header.seats.iter().flat_map(|s| s.main.iter().chain(&s.extra).copied()).collect();
        codes.extend(game.state.cards.values().map(|c| c.code));
        codes.extend(game.entries.iter().filter_map(|e| match &e.action {
            DuelAction::Token(t) => Some(t.code),
            _ => None,
        }));
        for code in codes {
            if !self.known.borrow().contains_key(&code) {
                let info = pool.info(code);
                self.known.borrow_mut().insert(code, info);
            }
        }
        let Some(folds) = &mut self.folds else { return Vec::new() };
        folds.sync(&game.entries).map(|f| f.results(game.played().len()).to_vec()).unwrap_or_default()
    }
}

fn read_of(
    e: &neue_core::duel::log::DuelEntry,
    (before, after): (&neue_core::duel::state::DuelState, &neue_core::duel::state::DuelState),
    viewer: Option<i32>,
    (catalog, book): (&dyn DuelCatalog, &ScriptBook),
    applied: bool,
) -> Read {
    let text = if e.action == DuelAction::EndTurn {
        format!("Turn {} \u{b7} {}", after.turn, words::seat_name(after, after.active))
    } else {
        words::say(before, after, e, viewer, catalog, book).unwrap_or_default()
    };
    Read { text, applied }
}

/// A line of the log (`LogLine`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Line {
    /// A turn's head.
    Turn(String),
    /// A move, by its entry where it may be picked.
    Done { text: String, mine: bool, struck: bool, entry: Option<i32> },
    /// A note the table makes.
    Noted(String),
    /// What was said across the table.
    Said(String),
    /// What Ai answered in a Lounge room.
    Answered(String),
}

/// The lines of throws still in the air, and what each says until it lands: that it was thrown, never what it will read.
fn in_the_air(v: &View<'_>, game: &DuelGame) -> Vec<(usize, String)> {
    let dice = v.dice.borrow();
    let last = |thrown: &dyn Fn(&DuelAction) -> bool| game.played().iter().rposition(|e| thrown(&e.action));
    let mut out = Vec::new();
    for seat in 0..2 {
        let name = words::seat_name(&game.state, seat);
        if dice.rolling(seat) {
            let roll = last(&|a| matches!(a, DuelAction::OpeningRoll(r) if r.seat == seat));
            out.extend(roll.map(|i| (i, format!("{name} throws the dice\u{2026}"))));
        }
        if dice.tossed(seat, false) {
            let one = last(&|a| matches!(a, DuelAction::Dice(d) if d.seat == seat));
            out.extend(one.map(|i| (i, format!("{name} rolls a die\u{2026}"))));
        }
        if dice.tossed(seat, true) {
            let coin = last(&|a| matches!(a, DuelAction::Coin(c) if c.seat == seat));
            out.extend(coin.map(|i| (i, format!("{name} tosses a coin\u{2026}"))));
        }
    }
    out
}

/// `logLines`: the log as it is read from the bottom seat.
pub(super) fn lines(v: &View<'_>, viewer: Option<i32>) -> Vec<Line> {
    if guests(v.duels) {
        return sent(v.duels);
    }
    let Some(game) = v.duels.shown() else { return Vec::new() };
    let reads = v.log.borrow_mut().reads(v.app, v.duels, game, viewer);
    let opening = format!("Turn {}", game.header.start.as_ref().map_or(1, |s| s.turn));
    let in_air = in_the_air(v, game);
    let mut out = Vec::new();
    for (i, (e, r)) in game.entries.iter().zip(reads).enumerate().skip(game.floor) {
        if i == game.floor {
            out.push(Line::Turn(opening.clone()));
        }
        if let Some((_, words)) = in_air.iter().find(|(at, _)| *at == i) {
            let mine = e.seat == Some(v.duels.bottom);
            out.push(Line::Done { text: words.clone(), mine, struck: false, entry: i32::try_from(i).ok() });
            continue;
        }
        out.push(match &e.action {
            DuelAction::Chat(_) => Line::Said(r.text),
            DuelAction::EndTurn => Line::Turn(r.text),
            DuelAction::Note(_) => Line::Noted(r.text),
            DuelAction::Thinking(_) | DuelAction::Ping(_) => {
                Line::Done { text: r.text, mine: false, struck: false, entry: None }
            }
            _ => Line::Done {
                text: r.text,
                mine: e.seat == Some(v.duels.bottom),
                struck: !r.applied,
                entry: i32::try_from(i).ok(),
            },
        });
    }
    if out.is_empty() {
        out.push(Line::Turn(opening));
    }
    out
}

/// Whether the log is the lines the host sent: a guest has none of its own.
fn guests(duels: &Duels) -> bool {
    duels.net.guest() && duels.replay.is_none()
}

/// `remoteLog`: the lines the host sent, a head at each new turn.
fn sent(duels: &Duels) -> Vec<Line> {
    let mut out = Vec::new();
    let mut turn = 0;
    // A room's own words stand among the moves, by when each was said.
    // And its talk with Ai: what is asked and what is answered.
    let room = duels.net.room.as_ref();
    let talk = room.and_then(|room| room.talk());
    let mut said: Vec<(i64, Line)> =
        room.map_or(&[][..], |room| room.said()).iter().map(|(at, words)| (*at, Line::Said(words.clone()))).collect();
    said.extend(
        talk.into_iter()
            .flat_map(|talk| &talk.lines)
            .map(|(at, ai, words)| (*at, if *ai { Line::Answered(words.clone()) } else { Line::Said(words.clone()) })),
    );
    said.sort_by_key(|(at, _)| *at);
    let mut said = said.into_iter().peekable();
    for l in &duels.net.lines {
        while let Some((_, line)) = said.next_if(|(at, _)| *at < l.at) {
            out.push(line);
        }
        if l.turn != turn {
            turn = l.turn;
            out.push(Line::Turn(format!("Turn {turn}")));
        }
        out.push(if l.chat {
            Line::Said(l.text.clone())
        } else {
            let mine = l.seat == Some(duels.my_seat());
            Line::Done { text: l.text.clone(), mine, struck: false, entry: None }
        });
    }
    out.extend(said.map(|(_, line)| line));
    // While it answers and has written nothing yet, a line in its place; then its words as they come.
    out.extend(
        talk.filter(|talk| talk.thinking)
            .map(|talk| Line::Answered(if talk.writing.is_empty() { "\u{2026}".into() } else { talk.writing.clone() })),
    );
    out
}

/// The least of a log that a soft keyboard leaves, dp: the box it is typed into, and on a phone lying down no more.
const LEAST: f32 = 44.0;
/// The least with room for its head as well.
const HEADED: f32 = 120.0;

/// `DuelLogRail`: the log `size` pixels big, a soft keyboard over the last `covered` of them (`imePadding`), which the box to
/// type into stands clear of.
pub(super) fn rail(v: &View<'_>, viewer: Option<i32>, (width, height): (i32, i32), covered: i32) -> Node {
    let kit = v.kit;
    let covered = covered.min(height - kit.px(LEAST)).max(0);
    let (x, y) = (kit.px(12.0), kit.px(8.0));
    let guests = guests(v.duels);
    let played = v.duels.shown().map_or(0, |g| g.played().len() - g.floor.min(g.played().len()));
    let played = if guests { v.duels.net.lines.len() } else { played };
    // A match's log is read, not written: no box to type in, and nothing to do with a line of it.
    let watching = v.duels.spectating();
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    let head = Node::row(
        kit.px(6.0),
        Bias::CENTER,
        vec![kit.section("Log"), kit.label(&played.to_string(), true).weighted(1.0, true)]
            .into_iter()
            // Combos are played at the person's own table, never into a match being watched.
            .chain([if watching { Node::space() } else { action(kit, COMBOS, "Combos", opens, None) }])
            .collect(),
    )
    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, y, x, y)]);
    let mut inside = Vec::new();
    if covered == 0 || height - covered >= kit.px(HEADED) {
        inside.push(head);
        inside.extend(turn_tally(v, viewer));
    }
    let lines = lines(v, viewer);
    v.duels.log_lines.set(i32::try_from(lines.len()).unwrap_or(i32::MAX));
    let heights = v.log.borrow_mut().heights.of(v, &lines, width);
    let by = v.app.scrolled(LIST);
    let named = |i: usize| row(v, &lines[i]).outside(vec![Modifier::Named(format!("{ROW}{i}"))]);
    let list = in_view(&heights, by, height, named).outside(vec![
        Modifier::Named(LIST.into()),
        Modifier::FillMaxWidth,
        Modifier::VerticalScrolled(0, by),
    ]);
    inside.push(list.weighted(1.0, true));
    inside.push(Node::space().with(Modifier::Height(y)));
    if !v.duels.log_pick.is_empty() && !guests && !watching {
        inside.push(pick_bar(v));
    }
    let (said, caret) = written(v.writing, SAY, &v.duels.chat);
    let online = "Say something \u{b7} / for a command \u{b7} Enter";
    let to_ai = "Say something to Ai \u{b7} / for a command \u{b7} Enter";
    let empty = match () {
        () if v.duels.ai_in_room() => to_ai,
        () if v.duels.networked() => online,
        () => "Say something \u{b7} Enter",
    };
    let field = kit.dense_typed(said, empty, caret);
    let field = field.pressing(Press::field(SAY)).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(y, y, y, y)]);
    // Kotlin's own window says it too, unless the person's own Ai is there to be asked.
    let has_none = v.duels.in_room() && !v.duels.ai_in_room();
    if has_none && (v.app.guest || !v.app.settings().ai.enabled) {
        let words = kit.words("Ai is not in this room: kai can let it in from the room's page", false, true);
        inside.push(words.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, kit.px(6.0), x, 0)]));
    }
    if !watching {
        inside.push(field);
    }
    if covered > 0 {
        inside.push(Node::space().with(Modifier::Height(covered)));
    }
    Node::column(0, Bias::START, inside).outside(vec![Modifier::Width(width), Modifier::Height(height)])
}

/// Whether a line is one picked.
fn is_picked(v: &View<'_>, line: &Line) -> bool {
    matches!(line, Line::Done { entry: Some(i), .. } if v.duels.log_pick.contains(i))
}

fn row(v: &View<'_>, line: &Line) -> Node {
    let kit = v.kit;
    let x = kit.px(12.0);
    let spaced = |node: Node, top: f32, bottom: f32| {
        node.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, kit.px(top), x, kit.px(bottom))])
    };
    match line {
        Line::Turn(text) => spaced(kit.label(text, false), 12.0, 2.0),
        Line::Said(text) => spaced(kit.words(text, false, false), 2.0, 2.0),
        // Its name over its words, so they read apart from the table's lines.
        Line::Answered(text) => {
            let parts = vec![kit.label("Ai", true), kit.words(text, false, false)];
            spaced(Node::column(kit.px(2.0), Bias::START, parts), 6.0, 6.0)
        }
        Line::Noted(text) => spaced(kit.words(text, true, false), 4.0, 4.0),
        Line::Done { text, mine, struck, entry } => {
            let picked = is_picked(v, line);
            let said = if *struck { format!("{text}, no longer fits") } else { text.clone() };
            let row = spaced(kit.words(&said, picked, *struck || (!mine && !picked)), 2.0, 2.0);
            let Some(i) = entry else { return row };
            let press = Press::new(format!("{LINE}{i}")).caption(if picked { "Unpick" } else { "Pick" });
            row.outside(vec![Modifier::FillMaxWidth, Modifier::Press(press), Modifier::WordsOver])
        }
    }
}

/// `PickBar`: a line picked, and what to do with it.
fn pick_bar(v: &View<'_>) -> Node {
    let (kit, d) = (v.kit, v.duels);
    let plain = ActionStyle::default;
    let mut row = Vec::new();
    if d.log_pick.len() == 1 {
        let words = if d.insert_after.is_none() { "Insert here" } else { "Insert at the end" };
        row.push(action(kit, INSERT, words, plain(), None));
    }
    row.push(action(kit, COMBO, "Save as combo", plain(), None));
    row.push(Node::space().weighted(1.0, true));
    row.push(action(kit, CLEAR, "Clear", plain(), None));
    let mut inside = Vec::new();
    if let Some(after) = d.insert_after {
        inside.push(line_of(
            kit,
            &format!("Your next move goes in after line {}.", after - 1),
            false,
            false,
            usize::MAX,
        ));
    }
    inside.push(Node::row(0, Bias::CENTER, row).outside(vec![kit.flush_start(), Modifier::FillMaxWidth]));
    Node::column(0, Bias::START, inside)
        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(kit.px(12.0), kit.px(8.0), kit.px(4.0), 0)])
}

/// What is pressed in the log is done; whether it was the log's.
pub(super) fn chose(app: &mut App, duels: &mut Duels, name: &str) -> bool {
    if let Some(i) = name.strip_prefix(LINE).and_then(|n| n.parse().ok()) {
        duels.pick_line(i);
        return true;
    }
    match name {
        INSERT => {
            duels.insert_after = match duels.insert_after {
                None => duels.log_pick.first().map(|i| i + 1),
                Some(_) => None,
            }
        }
        CLEAR => {
            duels.log_pick = Vec::new();
            duels.insert_after = None;
        }
        COMBO => duels.save_span(app),
        COMBOS => combos::open(app, duels),
        _ => return false,
    }
    true
}

/// `submit`: what was typed in the log's box is a command where it starts with a slash, else words across the table.
pub(super) fn submit(app: &mut App, duels: &mut Duels, writing: &mut Writing) {
    let text = kotlin::trim(writing.field.text()).to_string();
    if text.is_empty() {
        return;
    }
    let Some(line) = text.strip_prefix('/') else {
        if duels.asks_ai_of_room(&text) || duels.says_to_room(&text) {
            duels.chat = String::new();
        } else {
            duels.say(app, &text);
        }
        *writing = Writing::new(SAY, &duels.chat, false);
        return;
    };
    let ran = duels.run_line(app, line);
    if let Ran::Partial { rest, .. } = &ran {
        duels.chat = format!("/{rest}");
        duels.problem = ran.words();
    } else if ran.ok() {
        duels.chat = String::new();
    }
    *writing = Writing::new(SAY, &duels.chat, false);
}

/// After the log is laid out again: where lines have come since, a reader who still sees one of its last few goes on to its
/// end. More of them at once than that, or a log opened with more than it shows, stay where they are. Whether the list moved.
pub(super) fn follow(app: &mut App, drawn: &Drawn<'_>, read: &mut Option<i32>) -> bool {
    let Some((at, most)) = drawn.placed.scroll(LIST) else {
        *read = None;
        app.scrolls.remove(LIST);
        return false;
    };
    let lines = app.held::<Duels>().map_or(0, |d| d.log_lines.get());
    if read.replace(lines) == Some(lines) {
        return false;
    }
    // Only the lines round what is in view are laid out: how many are under it is told by the number of the last one seen.
    let rows = drawn.placed.targets(ROW);
    let seen = rows.iter().filter(|(_, [_, top, _, foot])| foot > top);
    let last = seen.filter_map(|(name, _)| name.strip_prefix(ROW)?.parse::<i32>().ok()).max();
    if lines - last.map_or(0, |last| last + 1) > FOLLOWS || at >= most {
        return false;
    }
    app.scrolls.insert(LIST.into(), most as f32);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::kotlin::random::Random;

    /// How far a list is scrolled and may be, and its rows.
    type Stands = (Option<(i32, i32)>, Vec<(String, [f32; 4])>);

    /// Where every row that is seen stands, of a column in a box `most` high at the most, scrolled `by`.
    fn stands(column: Node, most: i32, by: i32) -> Stands {
        let list = column.outside(vec![Modifier::Named("list".into()), Modifier::VerticalScrolled(0, by)]);
        let placed = measure(&list, Constraints::up_to(50, most));
        let seen = |r: &[f32; 4]| r[2] > r[0] && r[3] > r[1];
        (placed.scroll("list"), placed.targets("row").into_iter().filter(|(_, r)| seen(r)).collect())
    }

    /// Whatever the lines' heights, the box's and the scroll, past its end too: what can be seen stands where a column laid
    /// out whole has it, and it scrolls as far.
    #[test]
    fn what_is_in_view_stands_as_it_does_in_the_whole_list() {
        let (mut random, mut seen) = (Random::new(7), 0);
        for _ in 0..400 {
            let mut below = |n: i32| random.next_int_until(n);
            let heights: Vec<i32> = (0..below(60)).map(|_| below(5) * 9).collect();
            let (most, by) = (1 + below(120), below(1_600) - 100);
            // The box may be lower than the most it could be.
            let boxed = (most - below(20)).max(1);
            let row = |i: usize| {
                let one = Node::space().with(Modifier::Height(heights[i]));
                one.outside(vec![Modifier::Named(format!("row{i}")), Modifier::FillMaxWidth])
            };
            let laid = std::cell::Cell::new(0);
            let some = in_view(&heights, by, most, |i| {
                laid.set(laid.get() + heights[i]);
                row(i)
            });
            let whole = Node::column(0, Bias::START, (0..heights.len()).map(row).collect());
            let (some, whole) = (stands(some, boxed, by), stands(whole, boxed, by));
            assert_eq!(some, whole, "{heights:?} {boxed} {by}");
            seen += whole.1.len();
            assert!(laid.get() <= 2 * most + 2 * 36, "{} of {most}", laid.get());
        }
        assert!(seen > 400, "{seen} rows were seen");
    }
}
