//! The duel's log beside the table (`DuelLog.kt`): every move in words as the eyes looking may read it, a head at each turn,
//! what was said across the table, and the box to say something in. A line picked can be gone back to: the next move goes in
//! after it. What Ai says at a table it sits at stands among the lines by when it was said, its thinking and what it did behind
//! the head's Thinking, and under them stand the buttons that cue it and the question it asks ([`super::at_table`]).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::duel::action::DuelAction;
use neue_core::duel::ai::cue::AiCue;
use neue_core::duel::ai::secrets::{self, Redactor};
use neue_core::duel::effects::script_book::ScriptBook;
use neue_core::duel::folds::DuelFolds;
use neue_core::duel::log::DuelGame;
use neue_core::duel::lounge::lounge_words::TABLE;
use neue_core::duel::text::words;
use neue_core::duel::verbs::{DuelCardInfo, DuelCatalog};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, Placed, measure};
use neue_kit::press::Press;
use skia_safe::textlayout::Paragraph;

use super::at_table::{Cue, Want};
use super::chrome::{action, key_of};
use super::combos;
use super::dice::Dice;
use super::duels::Duels;
use super::library::ai_name;
use super::line::Ran;
use super::rails::turn_tally;
use super::table::{View, line_of};
use crate::ai::AiState;
use crate::ai::at_table::{self as ais, Said};
use crate::ai::{face, hands};
use crate::builder::Form;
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
/// Ai's part of the rail: its thinking shown, a new conversation, and the foot's first button and the others beside it.
const THINKING: &str = "duel:log:thinking";
const TOPIC: &str = "duel:log:topic";
const CUE: &str = "duel:log:cue";
const CATCH_UP: &str = "duel:log:catch-up";
const RESPOND: &str = "duel:log:respond";
/// Ai's own place in the head, this many dp square: the bar has none on this page.
const BADGE: f32 = 28.0;
/// A log with no more lines than this out of sight below follows its end.
const FOLLOWS: i32 = 3;
/// The room either side of a line, dp.
const EDGE: f32 = 12.0;
/// Each line of it, by its place.
const ROW: &str = "duel:log:row:";
/// The table says who goes first a moment before the first line of the duel it deals.
const AS_IT_BEGAN: i64 = 2_000;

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
    talk: Option<Talked>,
    /// How many lines it had when it was last laid out to its end, and how far down that was; none where it stood higher.
    end: Option<(i32, i32)>,
    /// The duel whose lines were last laid out: another's, or a log just opened, stands at its end (B121).
    duel: Option<String>,
}

/// Ai's lines as they were read: of which conversation, on which table, by which seat's eyes, and whether with its thinking.
struct Talked {
    of: (u64, u64, i32, bool, usize),
    redactor: Redactor,
    said: Vec<(i64, Said)>,
}

/// How tall a line is, and how narrow and how wide the rail may be for it to be as tall.
///
/// Words are broken where the next does not fit. A rail narrower than the one they were broken in, and no narrower than their
/// longest line, breaks them at the same places; and words on one line are on one line in any wider.
#[derive(Clone, Copy)]
struct Tall {
    height: i32,
    least: i32,
    most: i32,
}

impl Tall {
    /// `line` measured in a rail `width` pixels wide.
    fn of(v: &View<'_>, line: &Line, width: i32) -> Self {
        let placed = measure(&row(v, line, width), Constraints::up_to(width, INFINITY));
        let height = placed.bounds.height;
        // What Ai says is more than words.
        let words = if matches!(line, Line::Ai(_) | Line::Answered(_)) { None } else { words_of(&placed) };
        let Some(words) = words else { return Tall { height, least: width, most: width } };
        // A pixel more than the longest line, whose width is said to a hundredth.
        let longest = asked_width(words) + 1 + 2 * v.kit.px(EDGE);
        Tall { height, least: longest.min(width), most: if words.line_number() == 1 { INFINITY } else { width } }
    }

    fn stands_in(self, width: i32) -> bool {
        (self.least..=self.most).contains(&width)
    }
}

/// The words laid out in a row.
fn words_of(placed: &Placed) -> Option<&Paragraph> {
    placed.paragraph.as_ref().map(|(words, ..)| &**words).or_else(|| placed.children.iter().find_map(words_of))
}

/// How many whole pixels the longest line of `words` takes.
fn asked_width(words: &Paragraph) -> i32 {
    words.longest_line().ceil() as i32
}

/// How tall each line of the log is, measured as it comes and kept: only the lines in view are laid out again in a frame.
#[derive(Default)]
struct Heights {
    /// What they were measured for: the pixels a dp and the size words are set at, as bits.
    at: (u32, u32),
    /// Each line as it was measured, and whether it was picked, which sets it in medium.
    of: Vec<(Line, bool, Tall)>,
}

impl Heights {
    /// The heights of `lines` in a rail `width` pixels wide, each with whether it is picked.
    fn of(&mut self, v: &View<'_>, lines: &[Line], width: i32) -> Vec<i32> {
        let at = (v.kit.density.to_bits(), v.kit.text_scale.to_bits());
        if self.at != at {
            *self = Heights { at, of: Vec::new() };
        }
        self.of.truncate(lines.len());
        for (i, line) in lines.iter().enumerate() {
            // A line of Ai's that is folded or opened by hand is measured again as a picked one is.
            let picked = is_picked(v, line) || matches!(line, Line::Ai(said) if ais::opened(v.app, said));
            if self.of.get(i).is_some_and(|(was, had, tall)| was == line && *had == picked && tall.stands_in(width)) {
                continue;
            }
            let now = (line.clone(), picked, Tall::of(v, line, width));
            if let Some(kept) = self.of.get_mut(i) { *kept = now } else { self.of.push(now) }
        }
        self.of.iter().map(|(_, _, tall)| tall.height).collect()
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
#[derive(Debug, Clone, PartialEq)]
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
    /// A line of Ai's.
    Ai(Said),
}

/// The lines of throws still in the air, and what each says until it lands: that it was thrown, never what it will read.
fn in_the_air(dice: &Dice, game: &DuelGame) -> Vec<(usize, String)> {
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
    let mut out = moves(v.app, v.duels, (v.log, v.dice), viewer);
    let Some(ai) = v.app.held::<AiState>().filter(|_| v.duels.talking(v.app) && !v.duels.spectating()) else {
        return out.into_iter().map(|(_, line)| line).collect();
    };
    let mut log = v.log.borrow_mut();
    let Some(talk) = talked(v, ai, &mut log.talk) else {
        return out.into_iter().map(|(_, line)| line).collect();
    };
    if !talk.said.is_empty() {
        out.extend(talk.said.iter().map(|(at, said)| (*at, Line::Ai(said.clone()))));
        out.sort_by_key(|(at, _)| *at);
    }
    let mut out: Vec<Line> = out.into_iter().map(|(_, line)| line).collect();
    if ai.running() {
        let thinking = v.app.settings().duel.ai_thinking;
        out.extend(ais::arriving(ai, thinking, &|words| talk.redactor.arriving(words)).into_iter().map(Line::Ai));
    }
    out
}

/// The same with none of Ai's, each with when it was, which Ai's lines are set among them by.
fn moves(
    app: &App,
    duels: &Duels,
    (log, dice): (&RefCell<Kept>, &RefCell<Dice>),
    viewer: Option<i32>,
) -> Vec<(i64, Line)> {
    let Some(game) = duels.shown() else { return Vec::new() };
    let reads = log.borrow_mut().reads(app, duels, game, viewer);
    let opening = format!("Turn {}", game.header.start.as_ref().map_or(1, |s| s.turn));
    let in_air = in_the_air(&dice.borrow(), game);
    let (mut out, mut at) = (Vec::new(), Vec::new());
    for (i, (e, r)) in game.entries.iter().zip(reads).enumerate().skip(game.floor) {
        if i == game.floor {
            out.push(Line::Turn(opening.clone()));
            at.push(e.at);
        }
        at.push(e.at);
        if let Some((_, words)) = in_air.iter().find(|(at, _)| *at == i) {
            let mine = e.seat == Some(duels.bottom);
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
                mine: e.seat == Some(duels.bottom),
                struck: !r.applied,
                entry: i32::try_from(i).ok(),
            },
        });
    }
    if out.is_empty() {
        out.push(Line::Turn(opening));
        at.push(0);
    }
    at.into_iter().zip(out).collect()
}

/// How far a listener was told of the table: whose log, its lines, and what the box to type a move in answered or refused.
#[derive(Default)]
pub(super) struct Heard {
    of: Option<String>,
    /// Whose eyes read it, and the seat they sit at.
    eyes: (Option<i32>, i32),
    lines: Vec<String>,
    box_said: Option<String>,
}

/// As many of the lines that came at once as are said, the newest.
const HEARD: usize = 6;

/// What came to the table since `was`, in the words the log has for the seat that listens: moves as they are made, one taken back,
/// and what the box answers. Begun as the table stands.
pub(super) fn heard(
    app: &App,
    duels: &Duels,
    kept: (&RefCell<Kept>, &RefCell<Dice>),
    viewer: Option<i32>,
    was: &mut Option<Heard>,
) {
    let of = duels.shown().map(|g| g.header.id.clone());
    let lines = if guests(duels) {
        sent(duels)
    } else {
        moves(app, duels, kept, viewer).into_iter().map(|(_, line)| line).collect()
    };
    let words = |line: Line| match line {
        Line::Turn(words) | Line::Noted(words) | Line::Said(words) | Line::Answered(words) => words,
        Line::Done { text, .. } => text,
        Line::Ai(_) => String::new(),
    };
    let lines: Vec<String> = lines.into_iter().map(words).collect();
    let open = duels.spot.open.as_ref();
    let box_said = open.and_then(|open| open.problem.clone().or_else(|| open.answer.clone()));
    let now = Heard { of, eyes: (viewer, duels.bottom), lines, box_said };
    if let Some(was) = was.as_ref() {
        if now.box_said != was.box_said {
            app.says(now.box_said.as_deref().unwrap_or_default());
        }
        if now.eyes == was.eyes || now.of != was.of {
            app.says(&news(was, &now));
        } else if let Some(game) = duels.shown().filter(|_| now.eyes.1 != was.eyes.1) {
            // The same moves in another seat's words are no news: only who sits there now.
            app.says(&format!("{}'s seat", words::seat_name(&game.state, duels.bottom)));
        }
    }
    *was = Some(now);
}

/// The lines of `now` that `was` had not, or the first of those taken back.
fn news(was: &Heard, now: &Heard) -> String {
    let had: &[String] = if was.of == now.of { &was.lines } else { &[] };
    let same = had.iter().zip(&now.lines).take_while(|(had, now)| had == now).count();
    let fresh = &now.lines[same..];
    if fresh.is_empty() {
        return had.get(same).map(|gone| format!("Taken back: {gone}")).unwrap_or_default();
    }
    fresh[fresh.len().saturating_sub(HEARD)..].join(". ")
}

/// Ai's lines, read again when its conversation, the table or whose eyes read it is another. What it holds is read off its own
/// table, whatever replay is on show.
fn talked<'a>(v: &View<'_>, ai: &AiState, kept: &'a mut Option<Talked>) -> Option<&'a Talked> {
    let game = v.duels.game.as_ref()?;
    let prefs = &v.app.settings().duel;
    let seat = if game.state.solo { 0 } else { prefs.ai_seat };
    let ai_prefs = &v.app.settings().ai;
    let of = (ai.version(), v.duels.turn(), seat, prefs.ai_thinking, ai.not_checked(ai_prefs).len());
    if kept.as_ref().is_none_or(|kept| kept.of != of) {
        let redactor = secrets::redactor(&game.state, 1 - seat, seat, &v.duels.pool(v.app));
        let said = ais::lines(ai, ai_prefs, prefs.ai_thinking, &|words| redactor.redact(words));
        *kept = Some(Talked { of, redactor, said });
    }
    kept.as_ref()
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
    // What the table itself said of the duel before is no news of this one; what the players said to each other stays.
    let begun = duels.net.lines.first().map_or(0, |line| line.at) - AS_IT_BEGAN;
    let old = |at: i64, words: &str| at < begun && words.strip_prefix(TABLE).is_some_and(|rest| rest.starts_with(':'));
    let spoken = room.map_or(&[][..], |room| room.said()).iter().filter(|(at, words)| !old(*at, words));
    let mut said: Vec<(i64, Line)> = spoken.map(|(at, words)| (*at, Line::Said(words.clone()))).collect();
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
const LEAST: f32 = 40.0;
/// The least with room for its head as well.
pub(super) const HEADED: f32 = 144.0;

/// A log in a tab lower than this on a phone lying down, dp, has its lines before its head and Ai's buttons, which left it none.
const LOW: f32 = 230.0;

/// Whether Ai has no part in this duel yet: nobody of its sits here, and it is not talking.
fn alone(v: &View<'_>) -> bool {
    let duels = v.duels;
    duels.cue_now(v.app) == AiCue::YourMove && !duels.talking(v.app) && !duels.search_on(v.app, false)
}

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
    // Combos are played at the person's own table, never into a match being watched; and a friend in a browser has none.
    let mut ends = Vec::new();
    ends.extend((!watching && !v.app.guest).then(|| action(kit, COMBOS, "Combos", opens, None)));
    ends.extend(hands::enabled(v.app).then(|| face::badge(kit, v.app, face::At::Log, BADGE, hands::LOG)));
    let head = headed(
        kit,
        played,
        ais_head(v).into_iter().chain([Node::row(kit.px(6.0), Bias::CENTER, ends)]).collect(),
        width - 2 * x,
    )
    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, y, x, y)]);
    let mut inside = Vec::new();
    // The tab over it says what it is, and Combos are under Table. Not Kotlin's.
    let low_tab = v.app.builder.form == (Form::Phone { tall: false })
        && v.layout().log_in_inspector
        && height - covered < kit.px(LOW);
    if (covered == 0 || height - covered >= kit.px(HEADED)) && !low_tab {
        inside.push(head);
        inside.extend(turn_tally(v, viewer));
    }
    let lines = lines(v, viewer);
    let count = i32::try_from(lines.len()).unwrap_or(i32::MAX);
    v.duels.log_lines.set(count);
    let heights = v.log.borrow_mut().heights.of(v, &lines, width);
    // A reader at the end goes on to the end of what has come since, at once: laid out where it was, all of the page would be
    // laid out again to take it there ([`follow`]).
    let fresh = v.log.borrow().duel.as_ref() != v.duels.shown().map(|g| &g.header.id);
    let by = match (v.log.borrow().end, v.app.scrolled(LIST)) {
        _ if fresh => heights.iter().sum(),
        (Some((was, most)), by) if by >= most && count > was && count - was <= FOLLOWS => heights.iter().sum(),
        (_, by) => by,
    };
    let named = |i: usize| row(v, &lines[i], width).outside(vec![Modifier::Named(format!("{ROW}{i}"))]);
    let list = in_view(&heights, by, height, named).outside(vec![
        Modifier::Named(LIST.into()),
        Modifier::FillMaxWidth,
        Modifier::VerticalScrolled(0, by),
    ]);
    inside.push(list.weighted(1.0, true));
    // A finger's line and nothing over it, or as much of one as there is.
    let low = kit.touch && covered > 0 && height - covered < kit.line() + y;
    if !low {
        inside.push(Node::space().with(Modifier::Height(y)));
    }
    if !v.duels.log_pick.is_empty() && !guests && !watching {
        inside.push(pick_bar(v));
    }
    // Where a soft keyboard leaves little, the box alone stands over it.
    let roomy = covered == 0 || height - covered >= kit.px(HEADED);
    if !guests && !watching && v.duels.replay.is_none() && roomy && !(low_tab && alone(v)) {
        inside.extend(foot(v, width));
    }
    let (said, caret) = written(v.writing, SAY, &v.duels.chat);
    let online = "Say something \u{b7} / for a command \u{b7} Enter";
    let to = |name: &str| format!("Say something to {name} \u{b7} / for a command \u{b7} Enter");
    let empty = match () {
        () if v.duels.ai_in_room() => to("Ai"),
        () if v.duels.ai_at_table(v.app) => to(ai_name(v.app)),
        () if v.duels.networked() => online.to_string(),
        () => "Say something \u{b7} Enter".to_string(),
    };
    // A finger's line has the room round it in it.
    let round = if kit.touch { 0 } else { y };
    let field = kit.dense_typed(said, &empty, caret);
    let mut field =
        field.pressing(Press::field(SAY)).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(y, round, y, round)]);
    if low {
        field = field.outside(vec![Modifier::HeightIn(0, height - covered)]);
    }
    // Kotlin's own window says it too, unless the person's own Ai is there to be asked.
    let has_none = v.duels.in_room() && !v.duels.ai_in_room();
    if has_none && roomy && (v.app.guest || !v.app.settings().ai.enabled) {
        let host = v.app.held::<crate::lounge::client::Client>().map_or("the host", |client| client.lounge.host());
        let words = format!("Ai is not in this room: {host} can let it in from the room's page");
        let words = kit.words(&words, false, true);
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

fn row(v: &View<'_>, line: &Line, width: i32) -> Node {
    let kit = v.kit;
    let x = kit.px(EDGE);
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
        Line::Ai(_) if crate::GUESTS_ALONE => Node::space(),
        Line::Ai(said) => {
            let around = match said {
                Said::Reply(_) => 6.0,
                Said::Thought { .. } => 4.0,
                Said::Queued(_) => 2.0,
                Said::Did { .. } | Said::Checked { .. } => 0.0,
            };
            spaced(ais::draw(kit, v.app, said, width - 2 * x), around, around)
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

/// The rail's head, `width` pixels: how much was played, and `words` that stay on or are pressed. With large letters they go on to a line of
/// their own where one does not hold them: the last of them read "C\u{2026}".
fn headed(kit: &neue_kit::kit::Kit, played: usize, words: Vec<Node>, width: i32) -> Node {
    let gap = kit.px(6.0);
    let of = [kit.section("Log"), kit.label(&played.to_string(), true)];
    let whole = |n: &Node| measure(n, Constraints::up_to(INFINITY, INFINITY)).bounds.width + gap;
    if kit.large() && of.iter().chain(&words).map(whole).sum::<i32>() > width + gap {
        let lines = vec![Node::row(gap, Bias::CENTER, of.into()), Node::flow_across(gap, Bias::CENTER, 0, words)];
        return Node::column(0, Bias::START, lines);
    }
    let [log, played] = of;
    let mut row = vec![log, played.weighted(1.0, true)];
    row.extend(words);
    Node::row(gap, Bias::CENTER, row)
}

/// Ai's words in the rail's head: its thinking shown or not, and a new conversation.
fn ais_head(v: &View<'_>) -> Vec<Node> {
    let (kit, duels) = (v.kit, v.duels);
    if !duels.ai_at_table(v.app) || duels.spectating() {
        return Vec::new();
    }
    let thinking = v.app.settings().duel.ai_thinking;
    let style = ActionStyle { toggled: Some(thinking), ..ActionStyle::default() };
    let caption = if thinking { "Hide its thinking" } else { "Show its thinking" };
    let mut out = vec![action(kit, THINKING, "Thinking", style, Some(caption))];
    let answering = v.app.held::<AiState>().is_some_and(AiState::running);
    if duels.talking(v.app) && !answering {
        let caption = format!("Start a new conversation with {}", ai_name(v.app));
        out.push(action(kit, TOPIC, "New topic", ActionStyle::default(), Some(&caption)));
    }
    out
}

/// `AiCues`: the question Ai asks, or the buttons that hand it a cue, the first the same as the key's; none where no Ai sits.
fn foot(v: &View<'_>, width: i32) -> Option<Node> {
    let (kit, app, duels) = (v.kit, v.app, v.duels);
    if !duels.ai_at_table(app) {
        return None;
    }
    let edge = kit.px(8.0);
    if duels.talking(app)
        && app.held::<AiState>().is_some_and(AiState::questioned)
        && let Some(asks) = ais::question(kit, app, width - 2 * edge)
    {
        return Some(asks.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(edge, edge, edge, edge)]));
    }
    let ai = ai_name(app);
    let answer = key_of(DeskAction::DuelAiAnswer);
    let button = |name: &str, words: &str, primary: bool, tip: &str, key: Option<&str>| {
        let style = ActionStyle { primary, ..ActionStyle::default() };
        kit.action(words, style).pressing(Press::new(name).tip(tip, key))
    };
    let says = |words: &str, quiet: bool| line_of(kit, words, false, quiet, 1).weighted(1.0, true);
    let answer = answer.as_deref();
    let row = match duels.cue_now(app) {
        // A table put back by Undo or Redo: the search does nothing on it by itself, and says that it waits.
        _ if duels.search_waits(app) => {
            let (who, _) = duels.the_apps_seat(app).unwrap_or_default();
            let tip = format!("{who} goes on from the table as it stands");
            vec![says(&format!("{who} waits for you"), false), button(CUE, "Go on", true, &tip, answer)]
        }
        // Woken by a watch: the person's moves wait on its answer, unless they go on.
        AiCue::DontWait => {
            let waits = if duels.ai.answer.held.is_some() {
                format!("{ai} may respond before the phase moves on")
            } else {
                format!("{ai} may respond: your move waits")
            };
            let tip = format!("Go on without {ai}'s answer");
            vec![ais::mark(kit, app), says(&waits, false), button(CUE, "Don't wait", false, &tip, answer)]
        }
        AiCue::Busy => {
            let doing = app.held::<AiState>().and_then(ais::doing).unwrap_or_else(|| format!("{ai} is thinking"));
            let stops = key_of(DeskAction::Dismiss);
            let tip = format!("Stop {ai} where it is");
            vec![ais::mark(kit, app), says(&doing, false), button(CUE, "Stop", false, &tip, stops.as_deref())]
        }
        AiCue::Done => {
            let tip = format!("Tell {ai} you have responded");
            vec![says("Respond on the table, then:", false), button(CUE, "Done", true, &tip, answer)]
        }
        AiCue::NoResponse => {
            let tip = format!("Let {ai}'s link resolve");
            let respond = action(kit, RESPOND, "Respond", ActionStyle::default(), None);
            let none = button(CUE, "No response", true, &tip, answer);
            if kit.large() {
                vec![Node::flow_across(kit.px(6.0), Bias::CENTER, 0, vec![none, respond]).weighted(1.0, true)]
            } else {
                vec![none, respond, Node::space().weighted(1.0, true)]
            }
        }
        AiCue::Pass => {
            let tip = format!("Pass priority to {ai}");
            vec![button(CUE, "Over to you", true, &tip, answer), says("or keep acting: you hold priority", true)]
        }
        // The app takes its turns by itself: whose it is, and nothing to hand over.
        AiCue::YourMove if duels.the_apps_seat(app).is_some() => {
            let (who, its) = duels.the_apps_seat(app).unwrap_or_default();
            let rolls = duels.state().and_then(|s| s.opening.as_ref()).is_some_and(|o| !o.decided());
            let whose = if rolls {
                String::new()
            } else if its {
                format!("{who}'s turn")
            } else {
                "Your turn".to_string()
            };
            vec![says(&whose, false)]
        }
        AiCue::YourMove => {
            let tip = format!("{ai} responds, or plays its turn");
            let catch = key_of(DeskAction::DuelAiCatchUp);
            let reads = format!("{ai} reads what you did and asks; it moves nothing");
            let mine = button(CUE, Cue::YourMove.both().0, true, &tip, answer);
            let catches = button(CATCH_UP, Cue::CatchUp.both().0, false, &reads, catch.as_deref());
            let waits = duels.ai_waits(app).then(|| format!("{ai} waits for you"));
            if kit.large() {
                // On a tablet the second read "C\u{2026}": they go on to another line.
                let words = waits.map(|words| line_of(kit, &words, false, true, 1));
                let ways = [mine, catches].into_iter().chain(words).collect();
                vec![Node::flow_across(kit.px(6.0), Bias::CENTER, 0, ways).weighted(1.0, true)]
            } else {
                let rest = waits.map_or_else(|| Node::space().weighted(1.0, true), |words| says(&words, true));
                vec![mine, catches, rest]
            }
        }
    };
    let row = Node::row(kit.px(6.0), Bias::CENTER, row)
        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(edge, edge, edge, 0)]);
    let watches = duels.watched_kinds(app).filter(|_| !duels.ai.answer.going).map(|kinds| {
        let words = line_of(kit, &format!("{ai} is watching for {kinds}"), false, true, 2);
        words.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(kit.px(12.0), kit.px(6.0), kit.px(12.0), 0)])
    });
    Some(Node::column(0, Bias::START, watches.into_iter().chain([row]).collect()))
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
        THINKING => app.update_settings(|s| s.duel.ai_thinking = !s.duel.ai_thinking),
        TOPIC => duels.new_topic(),
        CATCH_UP => duels.hand(app, Cue::CatchUp),
        RESPOND => duels.ai.responding = true,
        CUE => match duels.cue_now(app) {
            AiCue::Busy => duels.ai.wants.push(Want::Stop),
            cue => duels.give(app, cue),
        },
        _ => return false,
    }
    true
}

/// `submit`: what was typed in the log's box is a command where it starts with a slash, else words across the table.
pub(super) fn submit(app: &mut App, duels: &mut Duels, writing: &mut Writing) -> bool {
    let text = kotlin::trim(writing.field.text()).to_string();
    if text.is_empty() {
        return false;
    }
    let Some(line) = text.strip_prefix('/') else {
        if duels.asks_ai_of_room(&text) || duels.says_to_room(&text) {
            duels.chat = String::new();
        } else if duels.ai_at_table(app) {
            // Said to Ai too, where it sits here: while it answers, it is read when it finishes.
            duels.say_to_ai(app, &text);
        } else {
            duels.say(app, &text);
        }
        *writing = Writing::new(SAY, &duels.chat, false);
        return false;
    };
    let ran = duels.run_line(app, line);
    if let Ran::Partial { rest, .. } = &ran {
        duels.chat = format!("/{rest}");
        duels.problem = ran.words();
    } else if ran.ok() {
        duels.chat = String::new();
        // A Shortcut that asks has the keys: typed on, they would land in this box.
        if duels.choosing().is_some() {
            return true;
        }
    }
    *writing = Writing::new(SAY, &duels.chat, false);
    false
}

/// After the log is laid out again: where lines have come since, a reader who still sees one of its last few goes on to its
/// end. More of them at once than that stay where they are. Whether the list moved.
pub(super) fn follow(
    app: &mut App,
    drawn: &Drawn<'_>,
    (read, kept): (&mut Option<(i32, usize)>, &RefCell<Kept>),
) -> bool {
    let kept = &mut *kept.borrow_mut();
    let end = &mut kept.end;
    let Some((at, most)) = drawn.placed.scroll(LIST) else {
        (*read, *end, kept.duel) = (None, None, None);
        app.scrolls.remove(LIST);
        return false;
    };
    let lines = app.held::<Duels>().map_or(0, |d| d.log_lines.get());
    kept.duel = app.held::<Duels>().and_then(Duels::shown).map(|g| g.header.id.clone());
    *end = (at >= most).then_some((lines, most));
    // Laid out at its end already, its scroll is said to be there.
    if at >= most && app.scrolled(LIST) < most {
        app.scrolls.insert(LIST.into(), most as f32);
    }
    // So does a reader at the end while an answer is arriving.
    let arrived = app.held::<AiState>().map_or(0, ais::arrived);
    if read.replace((lines, arrived)) == Some((lines, arrived)) {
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
