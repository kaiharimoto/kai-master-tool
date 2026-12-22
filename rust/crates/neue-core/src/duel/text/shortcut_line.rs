//! `core/duel/text/ShortcutLine.kt`: a Shortcut asked for by a line ([`ShortcutAsk`]), the choices the line gives with it
//! ([`ShortcutAnswers`]), and what reads them as the engine asks ([`AnswerChooser`]). **Never a guess**: a word that names
//! cards of more than one name equally well settles nothing, and the choice is asked back with the names it could mean.
//!
//! Parity lane: `duel-shortcuts`.

use std::rc::Rc;

use crate::board::board_card::CardPosition;
use crate::duel::Thrown;
use crate::duel::action::{Place, Zone};
use crate::duel::effects::fx_engine::{self, Chooser, Decision, Purpose};
use crate::duel::shortcuts::{Names, ShortcutResult, Shortcuts};
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::verbs::{DuelCatalog, name_of};
use crate::duel::view::DuelSight;
use crate::kotlin;

use super::{distinct, name_score, notation};

/// `ShortcutAsk`: a card's Shortcut used, or the chain resolved as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutAsk {
    /// `u h2`, `u h2 e2`: `uid`'s Shortcut `effect`, none for the only one, or asked.
    Use {
        /// `uid`.
        uid: i32,
        /// `effect`.
        effect: Option<String>,
        /// `answers`.
        answers: ShortcutAnswers,
    },
    /// `resolve by shortcut`, `resolve all by shortcut`.
    Resolve {
        /// `all`.
        all: bool,
        /// `answers`.
        answers: ShortcutAnswers,
    },
}

impl ShortcutAsk {
    /// The answers its line gave.
    #[must_use]
    pub fn answers(&self) -> &ShortcutAnswers {
        match self {
            Self::Use { answers, .. } | Self::Resolve { answers, .. } => answers,
        }
    }
}

/// `ShortcutAnswers`: the choices a line gives with a Shortcut: `pick=`, `target=`, `zone=`, `option=`, `declare=`,
/// `order=` and `pos=`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct ShortcutAnswers {
    pub pick: Vec<String>,
    pub target: Vec<String>,
    pub zone: Vec<String>,
    pub option: Vec<String>,
    pub declare: Vec<String>,
    pub order: Vec<i32>,
    pub pos: Vec<String>,
}

/// `ShortcutAnswers.KEYS`: the keys a line gives answers by, with the words that mean the same.
pub const KEYS: &[(&str, &str)] = &[
    ("pick", "pick"),
    ("picks", "pick"),
    ("choose", "pick"),
    ("target", "target"),
    ("targets", "target"),
    ("zone", "zone"),
    ("zones", "zone"),
    ("option", "option"),
    ("opt", "option"),
    ("declare", "declare"),
    ("order", "order"),
    ("pos", "pos"),
    ("position", "pos"),
    ("positions", "pos"),
];

fn key_of(word: &str) -> Option<&'static str> {
    let (key, _) = word.split_once('=')?;
    let key = kotlin::lowercase(key);
    KEYS.iter().find(|(k, _)| *k == key).map(|(_, means)| *means)
}

impl ShortcutAnswers {
    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// `words()`: the answers as a line writes them.
    #[must_use]
    pub fn words(&self) -> String {
        let order: Vec<String> = self.order.iter().map(ToString::to_string).collect();
        let all = [
            ("pick", &self.pick),
            ("target", &self.target),
            ("zone", &self.zone),
            ("pos", &self.pos),
            ("option", &self.option),
            ("declare", &self.declare),
            ("order", &order),
        ];
        let given = all.iter().filter(|(_, values)| !values.is_empty());
        given.fold(String::new(), |said, (key, values)| said + " " + key + "=" + &values.join(","))
    }

    /// `starts(word)`: whether it begins an answer: `pick=…`.
    #[must_use]
    pub fn starts(word: &str) -> bool {
        key_of(word).is_some()
    }

    /// `split(words)`: the words before the first answer, and the answers: a key's value runs to the next key, so a name
    /// with spaces needs no quotes.
    #[must_use]
    pub fn split(words: &[String]) -> (Vec<String>, Self) {
        let mut out = Self::default();
        let Some(at) = words.iter().position(|w| Self::starts(w)) else { return (words.to_vec(), out) };
        let mut runs: Vec<(&str, String)> = Vec::new();
        for w in &words[at..] {
            if let (Some(key), Some((_, value))) = (key_of(w), w.split_once('=')) {
                runs.push((key, value.to_string()));
            } else if let Some((_, run)) = runs.last_mut() {
                run.push(' ');
                run.push_str(w);
            }
        }
        for (key, run) in runs {
            let quotes = |c: char| matches!(c, '"' | '\u{201c}' | '\u{201d}');
            let values = run.split(',').map(|v| kotlin::trim(v).trim_matches(quotes).to_string());
            let values = values.filter(|v| !v.is_empty());
            match key {
                "pick" => out.pick.extend(values),
                "target" => out.target.extend(values),
                "zone" => out.zone.extend(values),
                "option" => out.option.extend(values),
                "declare" => out.declare.extend(values),
                "order" => out.order.extend(values.filter_map(|v| kotlin::to_int_or_null(&v))),
                _ => out.pos.extend(values),
            }
        }
        (words[..at].to_vec(), out)
    }
}

fn index(at: usize) -> i32 {
    crate::duel::state::index_of(at)
}

/// The one an answer of one index points at.
fn single<T: Copy>(among: &[T], answer: &[i32]) -> Option<T> {
    let [one] = answer else { return None };
    usize::try_from(*one).ok().and_then(|i| among.get(i)).copied()
}

/// `AnswerChooser`: answers from a line's answers, reading cards by coordinate or by name as the seat would name them. A
/// choice they do not settle goes to `fallback`, or with none cancels the use and leaves [`AnswerChooser::question`].
///
/// `zone=` and `pos=` (and `pick=`) are read in step with the engine's decisions, those it settled without asking too.
pub struct AnswerChooser<'a> {
    s: &'a DuelState,
    seat: i32,
    catalog: &'a dyn DuelCatalog,
    secret: i64,
    fallback: Option<&'a mut dyn Chooser>,
    names: Option<Names>,
    picks: Vec<String>,
    targets: Vec<String>,
    zones: Vec<String>,
    options: Vec<String>,
    declares: Vec<String>,
    order: Vec<i32>,
    positions: Vec<String>,
    /// The position given with the monster zone just taken.
    paired: Option<String>,
    /// A monster zone was just taken: the next position decision is its own.
    zone_took: bool,
    /// `question`: the choice asked back, in words.
    pub question: Option<String>,
    /// A word that named more than one card, said when the choice is asked back.
    ambiguous: Option<String>,
}

impl<'a> AnswerChooser<'a> {
    /// `AnswerChooser(answers, s, seat, catalog, secret, fallback, names)`.
    #[must_use]
    pub fn new(
        answers: &ShortcutAnswers,
        s: &'a DuelState,
        seat: i32,
        catalog: &'a dyn DuelCatalog,
        secret: i64,
        fallback: Option<&'a mut dyn Chooser>,
        names: Option<Names>,
    ) -> Self {
        let a = answers.clone();
        Self {
            s,
            seat,
            catalog,
            secret,
            fallback,
            names,
            picks: a.pick,
            targets: a.target,
            zones: a.zone,
            options: a.option,
            declares: a.declare,
            order: a.order,
            positions: a.pos,
            paired: None,
            zone_took: false,
            question: None,
            ambiguous: None,
        }
    }

    /// The fallback's own name for an open declaration: what `ShortcutAsking`'s two choosers ask second.
    pub(crate) fn fallback_name(&mut self, d: &Decision) -> Option<i32> {
        self.fallback.as_mut().and_then(|f| f.name(d))
    }

    /// Whether a card choice reads `target=`: a target's, when it has any left; else it reads `pick=`. Asked once a
    /// decision, before any word is spent.
    fn aimed(&self, purpose: Purpose) -> bool {
        purpose == Purpose::Target && !self.targets.is_empty()
    }

    fn queue(&mut self, aimed: bool) -> &mut Vec<String> {
        if aimed { &mut self.targets } else { &mut self.picks }
    }

    fn is_slot(&self, z: &Zone, word: &str) -> bool {
        notation::slot_coord(&Place::Zone(*z), self.seat).is_some_and(|c| kotlin::equals_ignore_case(&c, word))
    }

    /// `z` taken with `allowed` positions: the next `pos=` word goes with it, when there is a choice or it says the fixed
    /// one.
    fn pair(&mut self, z: &Zone, allowed: &[CardPosition]) {
        if !matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz) {
            return;
        }
        self.zone_took = true;
        self.paired = match (self.positions.first(), allowed) {
            (None, _) => None,
            (Some(next), [only]) => {
                if position_of(next) == Some(*only) {
                    self.positions.remove(0);
                }
                None
            }
            _ => Some(self.positions.remove(0)),
        };
    }

    fn answer(&mut self, d: &Decision) -> Option<Vec<i32>> {
        match d {
            Decision::Cards(c) => {
                let aimed = self.aimed(c.purpose);
                if self.queue(aimed).is_empty() {
                    return None;
                }
                // Each answer taken by the card it names best that is not chosen yet; one naming none stays for later.
                let mut chosen: Vec<i32> = Vec::new();
                let mut at = 0;
                while index(chosen.len()) < c.max {
                    let Some(w) = self.queue(aimed).get(at).cloned() else { break };
                    match self.best(&w, &c.among, &chosen) {
                        Some(i) => {
                            chosen.push(i);
                            self.queue(aimed).remove(at);
                        }
                        None if self.ambiguous.is_some() => return None,
                        None => at += 1,
                    }
                }
                (index(chosen.len()) >= c.min).then_some(chosen)
            }
            Decision::Zone { among, positions, .. } => {
                let k = self.zones.iter().position(|w| among.iter().any(|z| self.is_slot(z, w)))?;
                let w = self.zones.remove(k);
                let i = among.iter().position(|z| self.is_slot(z, &w))?;
                self.pair(&among[i], positions);
                Some(vec![index(i)])
            }
            Decision::Position { among, .. } => {
                let mine = self.paired.take();
                let from_zone = std::mem::take(&mut self.zone_took);
                let at = |w: &str| position_of(w).and_then(|p| among.iter().position(|x| *x == p));
                if let Some(i) = mine.as_deref().and_then(at) {
                    return Some(vec![index(i)]);
                }
                if from_zone { None } else { take(&mut self.positions, at) }
            }
            Decision::YesNo { .. } => take(&mut self.options, |w| match kotlin::lowercase(w).as_str() {
                "yes" | "y" | "1" => Some(1),
                "no" | "n" | "0" => Some(0),
                _ => None,
            }),
            Decision::Option { among, .. } => {
                let ambiguous = &mut self.ambiguous;
                take(&mut self.options, |w| {
                    let number = kotlin::to_int_or_null(w).and_then(|n| usize::try_from(n.wrapping_sub(1)).ok());
                    number
                        .filter(|n| *n < among.len())
                        .or_else(|| among.iter().position(|a| kotlin::equals_ignore_case(a, w)))
                        .or_else(|| best_word(w, among, ambiguous))
                })
            }
            Decision::Declare { among, open, .. } => {
                let ambiguous = &mut self.ambiguous;
                take(&mut self.declares, |w| {
                    // A name may be any card: only an exact name settles one off the table; on it, the best clear match.
                    let exact = among.iter().position(|a| kotlin::equals_ignore_case(a, kotlin::trim(w)));
                    exact.or_else(|| if *open { None } else { best_word(w, among, ambiguous) })
                })
            }
            Decision::Order { .. } => {
                let order: Vec<i32> = self.order.iter().map(|i| i.wrapping_sub(1)).collect();
                (!order.is_empty()).then_some(order)
            }
        }
    }

    /// The one of `among` not `chosen` yet that `w` names best: a coordinate exactly, else a name the seat may give at the
    /// best score; none when none does, or when the best names more than one card name.
    fn best(&mut self, w: &str, among: &[i32], chosen: &[i32]) -> Option<i32> {
        let free = || among.iter().enumerate().map(|(i, u)| (index(i), *u)).filter(|(i, _)| !chosen.contains(i));
        if notation::parse(w).is_some() {
            return free().find(|(_, u)| self.names_card(*u, w)).map(|(i, _)| i);
        }
        let mut top = 0;
        let mut tops: Vec<(i32, String)> = Vec::new();
        for (i, u) in free() {
            let Some(card) = self.s.card(u) else { continue };
            if !self.nameable(u) {
                continue;
            }
            let name = name_of(self.catalog, card);
            let score = name_score::of(w, &name);
            if score < 70 {
                continue;
            }
            if score > top {
                top = score;
                tops.clear();
            }
            if score == top {
                tops.push((i, name));
            }
        }
        let could = distinct(tops.iter().map(|(_, n)| n.clone()));
        if could.len() > 1 {
            self.ambiguous = Some(format!("\u{201c}{w}\u{201d} could be {}", could.join(" or ")));
            return None;
        }
        tops.first().map(|(i, _)| *i)
    }

    /// Whether `w` names `uid`: its coordinate, or, a card the seat may name, its name.
    fn names_card(&self, uid: i32, w: &str) -> bool {
        if notation::parse(w).is_some() {
            // The seat is one of the table's two, so every coordinate is a place of it.
            return notation::at_word(self.s, w, self.seat, self.secret).ok().flatten() == Some(uid)
                || self.coord(uid).is_some_and(|c| kotlin::equals_ignore_case(&c, w));
        }
        let Some(card) = self.s.card(uid) else { return false };
        self.nameable(uid) && name_score::of(w, &name_of(self.catalog, card)) >= 70
    }

    fn coord(&self, uid: i32) -> Option<String> {
        notation::coord_of(self.s, uid, self.seat, self.secret)
    }

    /// A card the seat may name: one it sees, or one of its own Deck or Extra Deck, as a search shows them.
    fn nameable(&self, uid: i32) -> bool {
        if DuelSight::sees(self.s, uid, Some(self.seat)) {
            return true;
        }
        let Some(card) = self.s.card(uid) else { return false };
        let own =
            matches!(self.s.place_of(uid), Some(Place::Pile(p)) if matches!(p.kind, PileKind::Deck | PileKind::Extra));
        card.owner == self.seat && own
    }

    fn label(&self, uid: i32) -> String {
        let card = self.s.card(uid).filter(|_| self.nameable(uid));
        match (card.map(|c| name_of(self.catalog, c)), self.coord(uid)) {
            (Some(name), Some(coord)) => format!("{name} ({coord})"),
            (Some(name), None) => name,
            (None, coord) => coord.unwrap_or_else(|| "a hidden card".to_string()),
        }
    }

    fn ask(&self, d: &Decision) -> String {
        const DOT: &str = " \u{00b7} ";
        match d {
            Decision::Cards(c) => {
                let key = if c.purpose == Purpose::Target { "target" } else { "pick" };
                let n = if c.min == c.max { c.min.to_string() } else { format!("{} to {}", c.min, c.max) };
                let among: Vec<String> = c.among.iter().map(|u| self.label(*u)).collect();
                format!("{}: which {n}? Say {key}=\u{2026}, among: {}", c.why, among.join(DOT))
            }
            Decision::Zone { among, .. } => {
                let coords = among.iter().filter_map(|z| notation::slot_coord(&Place::Zone(*z), self.seat));
                format!("Which zone? Say zone=\u{2026}, among: {}", coords.collect::<Vec<_>>().join(DOT))
            }
            Decision::Position { among, .. } => {
                let words: Vec<&str> = among.iter().map(|p| position_word(*p)).collect();
                format!("Which position? Say pos=\u{2026}, among: {}", words.join(DOT))
            }
            Decision::YesNo { why, .. } => format!("{why}? Say option=yes or option=no"),
            Decision::Option { among, .. } => format!("Which? Say option=\u{2026}, among: {}", among.join(DOT)),
            Decision::Declare { among, open, .. } => {
                let mut shown = among[..among.len().min(DECLARE_SHOWN)].join(DOT);
                if among.len() > DECLARE_SHOWN {
                    shown.push_str(" \u{2026}");
                }
                if !open {
                    return format!("Declare which? Say declare=\u{2026}, among: {shown}");
                }
                let table = if shown.is_empty() { String::new() } else { format!(" \u{2014} on the table: {shown}") };
                format!("Declare which card? Say declare=\u{2026} with any card's exact name{table}")
            }
            // Only the seat's own triggers are named, and only where it may name them.
            Decision::Order { triggers, .. } => {
                let named = triggers.iter().enumerate().map(|(i, p)| {
                    let card = self.s.card(p.uid).filter(|_| self.nameable(p.uid));
                    let name = card.map_or_else(|| "a card".to_string(), |c| name_of(self.catalog, c));
                    format!("{} {name}", i + 1)
                });
                let list = named.collect::<Vec<_>>().join(DOT);
                format!("In which order on the chain? Say order=\u{2026}, numbering: {list}")
            }
        }
    }
}

impl Chooser for AnswerChooser<'_> {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        let a = self.answer(d);
        let why = self.ambiguous.take();
        if let Some(a) = a.filter(|a| fx_engine::legal(d, a)) {
            return a;
        }
        if let Some(f) = &mut self.fallback {
            return f.choose(d);
        }
        let why = why.map_or_else(String::new, |w| format!("{w}. "));
        self.question = Some(why + &self.ask(d));
        fx_engine::CANCEL.to_vec()
    }

    fn name(&mut self, d: &Decision) -> Option<i32> {
        let Decision::Declare { among, open: true, .. } = d else { return None };
        let w = self.declares.first()?.clone();
        let exact = kotlin::trim(&w);
        // A name on the table first, by the list's own words, so a declaration answered there keeps its index.
        if among.iter().any(|a| kotlin::equals_ignore_case(a, exact)) {
            return None;
        }
        let found = distinct(self.names.as_ref().map(|n| n(exact)).unwrap_or_default());
        match found.as_slice() {
            [] => None,
            [one] => {
                self.declares.remove(0);
                Some(*one)
            }
            _ => {
                self.ambiguous = Some(format!("\u{201c}{w}\u{201d} is the name of more than one card"));
                None
            }
        }
    }

    fn told(&mut self, d: &Decision, answer: &[i32]) {
        match d {
            Decision::Zone { among, positions, .. } => {
                let Some(z) = single(among, answer) else { return };
                if let Some(k) = self.zones.iter().position(|w| self.is_slot(&z, w)) {
                    self.zones.remove(k);
                    self.pair(&z, positions);
                }
            }
            Decision::Position { among, .. } => {
                // The word its zone took is spent; with no zone before it, the next word is spent when it says that
                // position.
                if self.zone_took {
                    self.paired = None;
                } else if let Some(p) = single(among, answer)
                    && self.positions.first().is_some_and(|w| position_of(w) == Some(p))
                {
                    self.positions.remove(0);
                }
                self.zone_took = false;
            }
            Decision::Cards(c) => {
                let aimed = self.aimed(c.purpose);
                for uid in answer.iter().filter_map(|i| usize::try_from(*i).ok().and_then(|i| c.among.get(i))) {
                    let queue = if aimed { &self.targets } else { &self.picks };
                    if let Some(k) = queue.iter().position(|w| self.names_card(*uid, w)) {
                        self.queue(aimed).remove(k);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The one of `among` (words) that `w` names best, at the best score; none when none or more than one does.
fn best_word(w: &str, among: &[String], ambiguous: &mut Option<String>) -> Option<usize> {
    let scored: Vec<(usize, i32)> =
        among.iter().enumerate().map(|(i, a)| (i, name_score::of(w, a))).filter(|(_, n)| *n >= 70).collect();
    let top = scored.iter().map(|(_, n)| *n).max()?;
    let tops: Vec<usize> = scored.iter().filter(|(_, n)| *n == top).map(|(i, _)| *i).collect();
    if distinct(tops.iter().map(|i| kotlin::lowercase(&among[*i]))).len() > 1 {
        let could: Vec<&str> = tops.iter().map(|i| among[*i].as_str()).collect();
        *ambiguous = Some(format!("\u{201c}{w}\u{201d} could be {}", could.join(" or ")));
        return None;
    }
    tops.first().copied()
}

/// The first of `queue` that `at` finds in the decision, taken out.
fn take(queue: &mut Vec<String>, mut at: impl FnMut(&str) -> Option<usize>) -> Option<Vec<i32>> {
    let (k, i) = queue.iter().enumerate().find_map(|(k, w)| at(w).map(|i| (k, i)))?;
    queue.remove(k);
    Some(vec![index(i)])
}

/// `DECLARE_SHOWN`.
const DECLARE_SHOWN: usize = 24;

/// `AnswerChooser.positionWord(p)`: a position as a line writes it.
#[must_use]
pub fn position_word(p: CardPosition) -> &'static str {
    match p {
        CardPosition::FaceUpAtk => "atk",
        CardPosition::FaceUpDef => "def",
        CardPosition::FaceDownDef | CardPosition::FaceDownAtk => "set",
    }
}

/// `AnswerChooser.positionOf(w)`: the position a line's word means.
#[must_use]
pub fn position_of(w: &str) -> Option<CardPosition> {
    match kotlin::lowercase(kotlin::trim(w)).as_str() {
        "atk" | "attack" | "a" => Some(CardPosition::FaceUpAtk),
        "def" | "defense" | "defence" | "d" => Some(CardPosition::FaceUpDef),
        "set" | "facedown" | "face-down" | "fd" => Some(CardPosition::FaceDownDef),
        _ => None,
    }
}

/// `ShortcutLine.run(ask, …)`: `ask` made on `s` by `seat`, every choice the chooser's.
pub fn run(
    ask: &ShortcutAsk,
    shortcuts: &Shortcuts,
    s: &Rc<DuelState>,
    seat: i32,
    catalog: &dyn DuelCatalog,
    chooser: &mut dyn Chooser,
) -> Result<ShortcutResult, Thrown> {
    match ask {
        ShortcutAsk::Use { uid, effect, .. } => Ok(shortcuts.used(s, seat, *uid, effect.as_deref(), chooser)),
        ShortcutAsk::Resolve { all, .. } => shortcuts.resolve(s, seat, catalog, chooser, *all),
    }
}

/// `ShortcutLine.answered(ask, …)`: `ask` made with the choices its line gave. One they do not settle goes to
/// `fallback`; with none, nothing is made and the choice is asked back.
pub fn answered<'a>(
    ask: &ShortcutAsk,
    shortcuts: &Shortcuts,
    s: &'a Rc<DuelState>,
    seat: i32,
    catalog: &'a dyn DuelCatalog,
    secret: i64,
    fallback: Option<&'a mut (dyn Chooser + 'a)>,
) -> Result<ShortcutResult, Thrown> {
    let mut chooser = AnswerChooser::new(ask.answers(), s, seat, catalog, secret, fallback, shortcuts.names.clone());
    let r = run(ask, shortcuts, s, seat, catalog, &mut chooser)?;
    if r.cancelled {
        return Ok(ShortcutResult::no(chooser.question.as_deref().unwrap_or("Cancelled")));
    }
    Ok(r)
}
