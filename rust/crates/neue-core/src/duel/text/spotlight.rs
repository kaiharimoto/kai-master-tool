//! `core/duel/text/Spotlight.kt`: Command mode's box over the table, where a duel is typed or spoken a line at a time:
//! what it shows for a line ([`view`]), which row is chosen and where the up arrow walks the history ([`up`], [`down`]),
//! when a digit picks a "did you mean" rather than typing ([`digit_picks`]).
//!
//! Everything is worded through the seat's own eyes: a hidden card is named by where it is, never by what it is. A cursor
//! is counted in UTF-16 units, as Kotlin counts it.
//!
//! Parity lane: `duel-spotlight`.

use std::rc::Rc;
use std::sync::LazyLock;

use crate::board::board_card::DuelPhase;
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction, Pile, Place};
use crate::duel::battle::{BattleOutcome, DuelBattle};
use crate::duel::rules::{self, Outcome};
use crate::duel::state::{Attack, DuelState, PileKind, index_of};
use crate::duel::verbs::{can_attack, name_of};
use crate::duel::view::DuelSight;
use crate::kotlin::{self, regex::Regex};

use super::command::Parsed;
use super::complete::{Kind, Suggestion, apply, suggest, within, word};
use super::preview::{Preview, preview};
use super::shortcut_line::ShortcutAsk;
use super::{Eyes, before, capital, distinct, joined, notation, units};

/// `Spotlight.Mode`: being typed in, listening, showing what was heard to confirm, answering.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Mode {
    #[default]
    Typing,
    Listening,
    Heard,
    Answer,
}

/// `Spotlight.State`: the box between keystrokes. `chosen` is the inked row (-1: none); `history_at` where the up arrow
/// stands in the history, 0 the newest; `shown_at` the duel's cursor when a heard move was shown.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct State {
    pub text: String,
    pub cursor: i32,
    pub chosen: i32,
    pub mode: Mode,
    pub heard: Option<String>,
    pub answer: Option<String>,
    pub history_at: Option<i32>,
    pub problem: Option<String>,
    pub shown_at: Option<i32>,
}

impl State {
    /// `State(text)`: the caret at its end, its first row chosen.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            cursor: length(text),
            chosen: if text.is_empty() { -1 } else { 0 },
            mode: Mode::Typing,
            heard: None,
            answer: None,
            history_at: None,
            problem: None,
            shown_at: None,
        }
    }

    /// `reopened(was, mode)`: the box opened again with nothing typed for it: what stands in it stays, but a question that was
    /// answered is over, or a "yes" said next would ask it again.
    #[must_use]
    pub fn reopened(self, mode: Mode) -> Self {
        if self.mode == Mode::Answer {
            Self { mode, ..Self::new("") }
        } else {
            Self { mode, answer: None, problem: None, ..self }
        }
    }

    /// `typed(text, cursor)`: the line changed by hand: the first row chosen again, and what was heard gone.
    #[must_use]
    pub fn typed(&self, text: &str, cursor: i32) -> Self {
        Self {
            cursor: cursor.clamp(0, length(text)),
            chosen: if kotlin::is_blank(text) { -1 } else { 0 },
            mode: if self.mode == Mode::Listening { self.mode } else { Mode::Typing },
            ..Self::new(text)
        }
    }

    /// `recalled()`: a line recalled from the history is typed, not heard.
    fn recalled(self) -> Self {
        if self.mode == Mode::Heard || self.heard.is_some() {
            Self { mode: Mode::Typing, heard: None, shown_at: None, ..self }
        } else {
            self
        }
    }

    /// The line at `at` of the history put in the box.
    fn walked(&self, line: &str, at: Option<i32>, chosen: i32) -> Self {
        Self { text: line.to_string(), cursor: length(line), history_at: at, chosen, ..self.clone() }
    }
}

/// `Spotlight.RowKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum RowKind {
    Move,
    Step,
    Fix,
    Complete,
    Recent,
    Try,
}

/// `Spotlight.Row`: one result: the move as a sentence, what it comes to, where it happens; `line` what Enter commits or
/// Tab takes, with `cursor` where the caret goes; `uid` the card whose art it shows; `number` the digit that picks it;
/// `makes`: Enter makes the move, else takes it into the line.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Row {
    pub kind: RowKind,
    pub words: String,
    pub consequence: Option<String>,
    pub coords: String,
    pub line: String,
    pub cursor: i32,
    pub uid: Option<i32>,
    pub number: Option<i32>,
    pub makes: bool,
}

impl Row {
    fn new(kind: RowKind, words: impl Into<String>, line: &str) -> Self {
        Self {
            kind,
            words: words.into(),
            consequence: None,
            coords: String::new(),
            line: line.to_string(),
            cursor: length(line),
            uid: None,
            number: None,
            makes: true,
        }
    }

    /// A row of moves made at `s`: its sentence, what it comes to, where and whose art.
    fn moving(
        kind: RowKind,
        actions: &[DuelAction],
        words: &str,
        s: &Rc<DuelState>,
        eyes: Eyes<'_>,
        line: &str,
    ) -> Result<Self, Thrown> {
        Ok(Self {
            consequence: consequence(actions, s, eyes)?,
            coords: coords(actions, s, eyes),
            uid: card(actions),
            ..Self::new(kind, sentence(actions, words, s, eyes), line)
        })
    }
}

/// `Spotlight.View`: what the box shows for its line: `label` [`DO`] or [`ASK`]; the results, best first; a question's
/// answer; why the line cannot be made as it stands; the recent lines and those to try of an empty box.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct View {
    pub label: &'static str,
    pub rows: Vec<Row>,
    pub answer: Option<String>,
    pub problem: Option<String>,
    pub preview: Option<Preview>,
    pub recent: Vec<String>,
    pub tries: Vec<Row>,
}

impl View {
    /// `fixes`: the "did you mean" rows.
    #[must_use]
    pub fn fixes(&self) -> Vec<&Row> {
        self.rows.iter().filter(|r| r.kind == RowKind::Fix).collect()
    }

    /// `choosable`: every row the arrows choose among: an empty box's lines to try, else the results.
    #[must_use]
    pub fn choosable(&self) -> &[Row] {
        if self.rows.is_empty() { &self.tries } else { &self.rows }
    }

    /// `asks`: whether the line is a question, answered rather than made.
    #[must_use]
    pub fn asks(&self) -> bool {
        self.label == ASK
    }
}

/// `DO`.
pub const DO: &str = "DO";
/// `ASK`.
pub const ASK: &str = "ASK";
/// `MOST`: most rows a box shows, the move first.
pub const MOST: usize = 5;
/// `HISTORY`: most lines kept in the history.
pub const HISTORY: usize = 50;

fn length(text: &str) -> i32 {
    index_of(kotlin::length(text))
}

fn key(line: &str) -> String {
    kotlin::lowercase(kotlin::trim(line))
}

/// `view(text, cursor, s, seat, catalog, history, secret, most, battle)`: the box for `text` with the caret at `cursor`:
/// the line's move or its steps or its "did you mean" choices, then completions. `battle`: what the attack just declared
/// comes to, offered first on an empty box.
pub fn view(
    text: &str,
    cursor: i32,
    s: &Rc<DuelState>,
    eyes: Eyes<'_>,
    history: &[String],
    most: usize,
    battle: Option<&BattleOutcome>,
) -> Result<View, Thrown> {
    if kotlin::is_blank(text) {
        return Ok(View {
            label: DO,
            rows: Vec::new(),
            answer: None,
            problem: None,
            preview: None,
            recent: recent(history, 3),
            tries: tries(s, eyes, 3, battle)?,
        });
    }
    let p = preview(text, s, eyes)?;
    let label = if asks(text, Some(&p.parsed)) { ASK } else { DO };
    let mut out =
        View { label, rows: Vec::new(), answer: None, problem: None, preview: None, recent: vec![], tries: vec![] };
    if matches!(p.parsed, Parsed::Query(_)) {
        return Ok(View { answer: Some(p.words.clone()), preview: Some(p), ..out });
    }
    out.rows = results(text, &p, s, eyes)?;
    if !p.ok {
        out.problem.clone_from(&p.problem);
    }
    if out.rows.len() < most {
        go_on(text, cursor, s, eyes, history, most, &mut out.rows)?;
    }
    out.preview = Some(p);
    Ok(out)
}

/// What the line itself comes to.
fn results(text: &str, p: &Preview, s: &Rc<DuelState>, eyes: Eyes<'_>) -> Result<Vec<Row>, Thrown> {
    let mut rows = Vec::new();
    match &p.parsed {
        Parsed::Many { parts, lines } if p.ok => {
            let mut state = s.clone();
            for (i, part) in parts.iter().enumerate() {
                let said = segment(&p.words, parts.len(), i)
                    .or_else(|| lines.get(i).map(String::as_str))
                    .unwrap_or(&part.said);
                let row = Row::moving(RowKind::Step, &part.actions, said, &state, eyes, text)?;
                rows.push(Row { number: Some(index_of(i) + 1), ..row });
                if let Ok(next) = rules::apply_all(&state, &part.actions, Some(eyes.seat))? {
                    state = next;
                }
            }
        }
        Parsed::Actions(part) => {
            let said = if kotlin::is_blank(&p.words) { &part.said } else { &p.words };
            let row = Row {
                coords: coords(&part.actions, s, eyes),
                uid: card(&part.actions),
                makes: p.ok,
                ..Row::new(RowKind::Move, sentence(&part.actions, said, s, eyes), text)
            };
            let consequence = if p.ok { consequence(&part.actions, s, eyes)? } else { p.problem.clone() };
            rows.push(Row { consequence, ..row });
        }
        Parsed::Ui(ui) => rows.push(Row { uid: ui.uid, ..Row::new(RowKind::Move, &p.words, text) }),
        Parsed::Ruling { .. } => rows.push(Row::new(RowKind::Move, &p.words, text)),
        Parsed::Shortcut { ask, .. } => {
            let uid = if let ShortcutAsk::Use { uid, .. } = ask { Some(*uid) } else { None };
            rows.push(Row { uid, ..Row::new(RowKind::Move, &p.words, text) });
        }
        Parsed::Problem(_) => {
            for (i, fix) in p.fixes.iter().take(3).enumerate() {
                let fp = preview(fix, s, eyes)?;
                let words = if fp.ok && !kotlin::is_blank(&fp.words) {
                    sentence(&fp.actions, &fp.words, s, eyes)
                } else {
                    p.choices.get(i).unwrap_or(fix).clone()
                };
                rows.push(Row {
                    consequence: if fp.ok { consequence(&fp.actions, s, eyes)? } else { None },
                    coords: coords(&fp.actions, s, eyes),
                    uid: card(&fp.actions),
                    number: Some(index_of(i) + 1),
                    makes: fp.ok,
                    ..Row::new(RowKind::Fix, words, fix)
                });
            }
        }
        _ => {}
    }
    Ok(rows)
}

/// What the line could go on to be, worded as the move it would make where it would make one.
fn go_on(
    text: &str,
    cursor: i32,
    s: &Rc<DuelState>,
    eyes: Eyes<'_>,
    history: &[String],
    most: usize,
    rows: &mut Vec<Row>,
) -> Result<(), Thrown> {
    let mut seen: Vec<String> = rows.iter().map(|r| key(&r.line)).collect();
    seen.push(key(text));
    for sug in suggest(text, cursor, s, eyes, history, 12)? {
        if rows.len() >= most {
            break;
        }
        let (line, at) = apply(text, cursor, &sug);
        let k = key(&line);
        if seen.contains(&k) {
            continue;
        }
        seen.push(k);
        let sp = preview(&line, s, eyes)?;
        let row = if sp.ok && matches!(sp.parsed, Parsed::Actions(_) | Parsed::Many { .. }) {
            let line = kotlin::trim_end(&line);
            let row = Row::moving(RowKind::Complete, &sp.actions, &sp.words, s, eyes, line)?;
            Row { cursor: at.min(length(line)), ..row }
        } else {
            let coord = notation::parse(&sug.insert).is_some();
            Row {
                coords: if coord { sug.insert.clone() } else { String::new() },
                cursor: at,
                uid: card_of(&sug, s, eyes)?,
                makes: false,
                ..Row::new(RowKind::Complete, &sug.label, &line)
            }
        };
        if !rows.iter().any(|r| r.words == row.words) {
            rows.push(row);
        }
    }
    Ok(())
}

/// `asks(text, p)`: the line is a question: it reads as one, or is put as one.
#[must_use]
pub fn asks(text: &str, parsed: Option<&Parsed>) -> bool {
    if matches!(parsed, Some(Parsed::Query(_))) {
        return true;
    }
    let t = kotlin::trim(text);
    let moves = matches!(parsed, Some(Parsed::Actions(_) | Parsed::Many { .. }));
    t.starts_with('?') || (t.ends_with('?') && !moves)
}

/// The history's lines, newest first, each once.
fn newest(history: &[String]) -> Vec<String> {
    distinct(history.iter().rev().map(|h| kotlin::trim(h).to_string()).filter(|h| !h.is_empty()))
}

/// `recent(history, most)`: the history's newest lines, newest first, each once.
#[must_use]
pub fn recent(history: &[String], most: usize) -> Vec<String> {
    let mut out = newest(history);
    out.truncate(most);
    out
}

/// `remember(history, line)`: `line` at the history's end, a repeat moved there, at most [`HISTORY`] kept.
#[must_use]
pub fn remember(history: &[String], line: &str) -> Vec<String> {
    let t = kotlin::trim(line);
    if t.is_empty() {
        return history.to_vec();
    }
    let mut out: Vec<String> = history.iter().filter(|h| *h != t).cloned().collect();
    out.push(t.to_string());
    out.split_off(out.len().saturating_sub(HISTORY))
}

/// `up(st, rows, history)`: on an empty or recalled line, an older line from the history; else the row above.
#[must_use]
pub fn up(st: &State, rows: i32, history: &[String]) -> State {
    if kotlin::is_blank(&st.text) || st.history_at.is_some() {
        let next = st.history_at.map_or(0, |at| at + 1);
        let Some(line) = line_at(history, next) else { return st.clone() };
        return State { answer: None, problem: None, ..st.walked(&line, Some(next), 0) }.recalled();
    }
    State { chosen: (st.chosen - 1).max(0).min((rows - 1).max(0)), ..st.clone() }
}

/// `down(st, rows, history)`: walking the history, a newer line, past the newest an empty box; else the row below.
#[must_use]
pub fn down(st: &State, rows: i32, history: &[String]) -> State {
    match st.history_at {
        Some(0) => st.walked("", None, -1).recalled(),
        Some(at) => match line_at(history, at - 1) {
            Some(line) => st.walked(&line, Some(at - 1), 0).recalled(),
            None => st.clone(),
        },
        None if rows == 0 => st.clone(),
        None => State { chosen: (st.chosen + 1).min(rows - 1), ..st.clone() },
    }
}

fn line_at(history: &[String], at: i32) -> Option<String> {
    usize::try_from(at).ok().and_then(|at| newest(history).into_iter().nth(at))
}

/// A word a digit would make a coordinate of.
static COORD_HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\??o?(h|m|s|gy|ban|ex|dk)$|^\??e$", false));

/// `digitPicks(text, cursor, digit, fixes)`: whether the digit key picks a "did you mean" choice rather than typing it:
/// only while choices show, the digit names one, and the word under the caret is no coordinate or number being typed.
#[must_use]
pub fn digit_picks(text: &str, cursor: i32, digit: i32, fixes: i32) -> bool {
    if fixes <= 0 || !(1..=fixes.min(3)).contains(&digit) {
        return false;
    }
    let text = units(text);
    let (word, _) = word(&text, within(cursor, text.len()));
    let word = kotlin::lowercase(&word);
    match word.chars().last() {
        None => true,
        Some(c) => c.len_utf16() == 1 && kotlin::is_letter_code_point(u32::from(c)) && !COORD_HEAD.matches(&word),
    }
}

// ---- an empty box -------------------------------------------------------------------------------------------------

/// `tries(s, seat, catalog, secret, most, battle)`: two or three lines to try on this table, each a whole move the preview
/// accepts, made from [`suggest`]'s own suggestions.
pub fn tries(
    s: &Rc<DuelState>,
    eyes: Eyes<'_>,
    most: usize,
    battle: Option<&BattleOutcome>,
) -> Result<Vec<Row>, Thrown> {
    let mut out: Vec<Row> = Vec::new();
    // An attack just declared: what battle comes to, first.
    if let Some(battle) = battle
        && let Some(fought) = battle_line(s, battle, eyes)
    {
        let p = preview(&fought, s, eyes)?;
        if p.ok {
            let words = DuelBattle::words(s, battle, eyes.catalog).join(" \u{00b7} ");
            out.push(Row {
                coords: coords(&p.actions, s, eyes),
                uid: battle.destroyed.first().copied(),
                ..Row::new(RowKind::Try, words, &fought)
            });
        }
    }
    let mut offer = |line: &str| -> Result<(), Thrown> {
        if out.len() >= most || out.iter().any(|r| r.line == line) {
            return Ok(());
        }
        let p = preview(line, s, eyes)?;
        if !p.ok {
            return Ok(());
        }
        let words = if matches!(p.parsed, Parsed::Query(_)) {
            let asked = before(&p.words, ":");
            format!("Ask: {}", if kotlin::is_blank(asked) { line } else { asked })
        } else {
            p.words
        };
        out.push(Row::moving(RowKind::Try, &p.actions, &words, s, eyes, line)?);
        Ok(())
    };
    // The first completion of a kind the line `head` is offered at its end.
    let next = |head: &str, kind: Kind| -> Result<Option<String>, Thrown> {
        let line = format!("{head} ");
        let all = suggest(&line, length(&line), s, eyes, &[], 8)?;
        Ok(all.into_iter().find(|sug| sug.kind == kind).map(|sug| format!("{head} {}", sug.insert)))
    };
    if s.active == eyes.seat {
        match s.phase {
            DuelPhase::Battle => {
                let attacker = s.on_field().into_iter().find(|u| can_attack(s, eyes.seat, *u));
                let at = attacker.and_then(|u| notation::coord_of(s, u, eyes.seat, eyes.secret));
                if let Some(at) = at
                    && let Some(line) = next(&format!("a {at}"), Kind::Zone)?
                {
                    offer(&line)?;
                }
            }
            DuelPhase::Main1 | DuelPhase::Main2 => {
                for head in ["s", "e"] {
                    if let Some(with_card) = next(head, Kind::Card)?
                        && let Some(line) = next(&with_card, Kind::Zone)?
                    {
                        offer(&line)?;
                    }
                }
            }
            _ => {}
        }
        offer(match s.phase {
            DuelPhase::Draw | DuelPhase::Standby => "m1",
            DuelPhase::Main1 => "bp",
            _ => "end",
        })?;
    }
    offer("hand")?;
    if !s.solo {
        offer("their field")?;
    }
    Ok(out)
}

/// `battleLine(s, o, seat, secret)`: the battle chip's moves as a line: "g om1; lp o -2700". None when a card has no
/// coordinate, or battle comes to nothing.
#[must_use]
pub fn battle_line(s: &DuelState, o: &BattleOutcome, eyes: Eyes<'_>) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for uid in &o.destroyed {
        parts.push(format!("g {}", notation::coord_of(s, *uid, eyes.seat, eyes.secret)?));
    }
    if let Some(damaged) = o.damaged
        && o.damage > 0
    {
        parts.push(format!("lp {}-{}", if damaged == eyes.seat { "" } else { "o " }, o.damage));
    }
    Some(parts.join("; ")).filter(|line| !line.is_empty())
}

// ---- the words beside the sentence --------------------------------------------------------------------------------

fn short(phase: DuelPhase) -> &'static str {
    match phase {
        DuelPhase::Draw => "dp",
        DuelPhase::Standby => "sp",
        DuelPhase::Main1 => "m1",
        DuelPhase::Battle => "bp",
        DuelPhase::Main2 => "m2",
        DuelPhase::End => "ep",
    }
}

/// `coords(actions, s, seat, secret)`: where a move happens: "h2 → m3", "m3 → direct", "dk → h". The first action that
/// moves or points at a card says it; a phase is its short word.
#[must_use]
pub fn coords(actions: &[DuelAction], s: &DuelState, eyes: Eyes<'_>) -> String {
    let seat = eyes.seat;
    let at = |uid: i32| notation::coord_of(s, uid, seat, eyes.secret).unwrap_or_else(|| "?".to_string());
    let slot = |p: &Place| notation::slot_coord(p, seat).unwrap_or_else(|| "?".to_string());
    let to = |p: &Place| match p {
        Place::Zone(_) => slot(p),
        // A hand is the hand, wherever in it the card lands; a pile is the pile.
        Place::Pile(p) if p.kind == PileKind::Hand => if p.seat == seat { "h" } else { "oh" }.to_string(),
        Place::Pile(p) => slot(&Place::Pile(Pile { at: None, ..*p })),
        Place::Under(u) => at(u.host),
        Place::Void => "out".to_string(),
    };
    let said = |a: &DuelAction| {
        Some(match a {
            DuelAction::Move(a) => format!("{} \u{2192} {}", at(a.uid), to(&a.to)),
            DuelAction::Attack(a) => {
                format!("{} \u{2192} {}", at(a.attacker), a.target.map_or_else(|| "direct".to_string(), at))
            }
            DuelAction::Target(a) => {
                let from = a.from.map(|u| format!("{} \u{2192} ", at(u))).unwrap_or_default();
                format!("{from}{}", joined(&a.to, ", ", |u| at(*u)))
            }
            DuelAction::Position(a) => at(a.uid),
            DuelAction::Counter(a) => at(a.uid),
            DuelAction::ChainAdd(a) => at(a.uid?),
            DuelAction::Reveal(a) => joined(&a.uids, ", ", |u| at(*u)),
            DuelAction::Token(a) => format!("\u{2192} {}", to(&Place::Zone(a.to))),
            DuelAction::Draw(a) if a.seat == seat => "dk \u{2192} h".to_string(),
            DuelAction::Draw(_) => "odk \u{2192} oh".to_string(),
            DuelAction::Phase(a) => short(a.phase).to_string(),
            DuelAction::EndTurn => "end".to_string(),
            DuelAction::Lp(a) => if a.seat == seat { "lp" } else { "olp" }.to_string(),
            _ => return None,
        })
    };
    actions.iter().find_map(said).unwrap_or_default()
}

/// `consequence(actions, s, seat, catalog)`: what an attack comes to by the printed numbers: "0 vs 3000 · A is destroyed,
/// you take 3000". A face-down defender says only that it is face-down. None for anything else.
pub fn consequence(actions: &[DuelAction], s: &Rc<DuelState>, eyes: Eyes<'_>) -> Result<Option<String>, Thrown> {
    let mut state = s.clone();
    for a in actions {
        if let DuelAction::Attack(a) = a {
            return Ok(battle(&state, a, eyes));
        }
        match rules::apply(&state, a, Some(eyes.seat))? {
            Outcome::Ok(next) => state = next,
            Outcome::Refused(_) => return Ok(None),
        }
    }
    Ok(None)
}

fn battle(s: &DuelState, a: &action::Attack, eyes: Eyes<'_>) -> Option<String> {
    let catalog = eyes.catalog;
    let power = DuelBattle::atk(s.card(a.attacker)?, catalog)?;
    let number = |n: Option<i32>| n.map_or_else(|| "?".to_string(), |n| n.to_string());
    let against = match a.target {
        None => format!("{power} direct"),
        Some(target) => {
            let target = s.card(target)?;
            if !target.face_up() {
                format!("{power} vs a face-down monster")
            } else if target.defense() {
                format!("{power} vs {} DEF", number(DuelBattle::def(target, catalog)))
            } else {
                format!("{power} vs {}", number(DuelBattle::atk(target, catalog)))
            }
        }
    };
    let declared = Attack { seat: a.seat, attacker: a.attacker, target: a.target };
    let Some(o) = DuelBattle::outcome(s, &declared, catalog) else { return Some(against) };
    let names: Vec<String> = o
        .destroyed
        .iter()
        .filter(|u| DuelSight::sees(s, **u, Some(eyes.seat)))
        .filter_map(|u| s.card(*u).map(|c| name_of(catalog, c)))
        .collect();
    let mut parts: Vec<String> = Vec::new();
    if !names.is_empty() {
        let are = if names.len() == 1 { "is" } else { "are" };
        parts.push(format!("{} {are} destroyed", names.join(" and ")));
    }
    if let Some(damaged) = o.damaged
        && o.damage > 0
    {
        parts.push(format!("{} take {}", if damaged == eyes.seat { "you" } else { "they" }, o.damage));
    }
    let comes = if parts.is_empty() { "nothing happens".to_string() } else { parts.join(", ") };
    Some(format!("{against} \u{00b7} {comes}"))
}

/// `sentence(actions, words, s, seat, catalog)`: an attack as a player says it, "A attacks B"; anything else as the
/// preview words it. A card is named only when the seat may see it.
#[must_use]
pub fn sentence(actions: &[DuelAction], words: &str, s: &DuelState, eyes: Eyes<'_>) -> String {
    let [DuelAction::Attack(a)] = actions else { return words.to_string() };
    let name = |uid: i32| {
        if let Some(c) = s.card(uid).filter(|_| seen(s, uid, eyes.seat)) {
            return name_of(eyes.catalog, c);
        }
        // Kotlin asks for the coordinate without the duel's secret here.
        let at = notation::coord_of(s, uid, eyes.seat, 0);
        format!("the face-down card in {}", at.as_deref().unwrap_or("that zone"))
    };
    let at = a.target.map_or_else(|| "directly".to_string(), name);
    format!("{} attacks {at}", capital(&name(a.attacker)))
}

/// The card a move is about, for the row's art: the first it moves or points at.
fn card(actions: &[DuelAction]) -> Option<i32> {
    actions.iter().find_map(|a| match a {
        DuelAction::Move(a) => Some(a.uid),
        DuelAction::Attack(a) => Some(a.attacker),
        DuelAction::Target(a) => a.from.or_else(|| a.to.first().copied()),
        DuelAction::Position(a) => Some(a.uid),
        DuelAction::Counter(a) => Some(a.uid),
        DuelAction::ChainAdd(a) => a.uid,
        DuelAction::Reveal(a) => a.uids.first().copied(),
        _ => None,
    })
}

/// A completion's card, when it names one by its coordinate.
fn card_of(sug: &Suggestion, s: &DuelState, eyes: Eyes<'_>) -> Result<Option<i32>, Thrown> {
    if matches!(sug.kind, Kind::Card | Kind::Zone) {
        notation::at_word(s, &sug.insert, eyes.seat, eyes.secret)
    } else {
        Ok(None)
    }
}

/// Step `i` of a `;` line's words, when the preview joined exactly one phrase per step.
fn segment(words: &str, parts: usize, i: usize) -> Option<&str> {
    let all: Vec<&str> = words.split("; ").collect();
    if all.len() == parts { all.get(i).copied() } else { None }
}

/// `seen(s, uid, seat)`: whether the seat may name `uid`, so a row may show its face.
#[must_use]
pub fn seen(s: &DuelState, uid: i32, seat: i32) -> bool {
    DuelSight::sees(s, uid, Some(seat))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B616: "yes" after a question asked it again, since the microphone opened the box with the question still in it.
    #[test]
    fn a_question_answered_is_over_as_the_box_is_opened_again() {
        let asked = State { mode: Mode::Answer, answer: Some("Empty".into()), ..State::new("their gy?") };
        assert_eq!(asked.reopened(Mode::Listening).text, "");
        // A move shown and not yet made is what a "yes" is for.
        let heard = State { mode: Mode::Heard, problem: Some("The table changed".into()), ..State::new("s h1 m3") };
        let again = heard.reopened(Mode::Listening);
        assert_eq!((again.text.as_str(), again.problem), ("s h1 m3", None));
    }
}
