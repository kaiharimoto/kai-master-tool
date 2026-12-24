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
use neue_kit::layout::{Bias, Modifier, Node};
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
const FOLLOWS: usize = 3;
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
    for l in &duels.net.lines {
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
        vec![kit.label("Log", false), kit.label(&played.to_string(), true).weighted(1.0, true)]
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
    let named = |(i, line): (usize, &Line)| row(v, line).outside(vec![Modifier::Named(format!("{ROW}{i}"))]);
    let rows: Vec<Node> = lines(v, viewer).iter().enumerate().map(named).collect();
    v.duels.log_lines.set(i32::try_from(rows.len()).unwrap_or(i32::MAX));
    let list = Node::column(0, Bias::START, rows).outside(vec![
        Modifier::Named(LIST.into()),
        Modifier::FillMaxWidth,
        Modifier::VerticalScrolled(0, v.app.scrolled(LIST)),
    ]);
    inside.push(list.weighted(1.0, true));
    inside.push(Node::space().with(Modifier::Height(y)));
    if !v.duels.log_pick.is_empty() && !guests && !watching {
        inside.push(pick_bar(v));
    }
    let (said, caret) = written(v.writing, SAY, &v.duels.chat);
    let online = "Say something \u{b7} / for a command \u{b7} Enter";
    let empty = if v.duels.networked() { online } else { "Say something \u{b7} Enter" };
    let field = kit.dense_typed(said, empty, caret);
    let field = field.pressing(Press::field(SAY)).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(y, y, y, y)]);
    if !watching {
        inside.push(field);
    }
    if covered > 0 {
        inside.push(Node::space().with(Modifier::Height(covered)));
    }
    Node::column(0, Bias::START, inside).outside(vec![Modifier::Width(width), Modifier::Height(height)])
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
        Line::Noted(text) => spaced(kit.words(text, true, false), 4.0, 4.0),
        Line::Done { text, mine, struck, entry } => {
            let picked = entry.is_some_and(|i| v.duels.log_pick.contains(&i));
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
        duels.say(app, &text);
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
    let rows = drawn.placed.targets(ROW);
    let below = rows.iter().rev().take_while(|(_, [_, top, _, foot])| foot <= top).count();
    if below > FOLLOWS || at >= most {
        return false;
    }
    app.scrolls.insert(LIST.into(), most as f32);
    true
}
