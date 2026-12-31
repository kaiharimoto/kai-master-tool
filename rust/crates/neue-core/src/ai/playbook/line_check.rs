//! `core/ai/playbook/LineCheck.kt`: what checking a playbook line on the effects engine found, in words, and what it does
//! to the entry: only a verified run sets [`Play::check`], and one that found the line does not follow lets an earlier
//! engine check go; and the run ([`run`]), the line followed by [`line_follow`] from a hand of its needs and cards that do
//! nothing.
//!
//! Parity lanes: `ai-line-check`, `line-follow` (the run).

use crate::ai::take;
use crate::duel::effects::card_script::{Filter, filter};
use crate::duel::effects::fx_library::FxStatus;
use crate::duel::effects::goldfish::deck::GoldfishDeck;
use crate::duel::effects::goldfish::end_board::{BoardCond, EndBoard, board_cond::Matched};
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::effects::goldfish::{goldfish_search, hands};
use crate::duel::mapper::line_follow::{self, Line, follow};
use crate::duel::mapper::map_deal::MapDeal;
use crate::duel::mapper::{map_search, map_work, starter_table};

use super::line_read::{self, BoardCard, Cards, Read, Where};
use super::playbook::{Check, Confidence, ENGINE, Going, Kind, Play, Playbook, line_print};

/// `LineCheck.MOST`: entries one call checks at most.
pub const MOST: i32 = 5;
/// `LineCheck.SECONDS`: and the seconds it may take.
pub const SECONDS: i32 = 60;
/// `LineCheck.SEEDS`: deck orders a line must follow on when a script reads the Deck's order.
pub const SEEDS: i32 = 3;

/// `LineCheck.BUDGET`: engine moves a line may take.
pub const BUDGET: i32 = goldfish_search::DEFAULT_BUDGET;

/// `Verdict.Verified`: every step followed in order, the board met, no script with an open warning used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    /// `seeds`.
    pub seeds: Vec<i64>,
    /// `first`.
    pub first: bool,
    /// `steps`.
    pub steps: i32,
    /// `used`: the cards whose scripts the line used.
    pub used: Vec<i32>,
    /// `untested`: and of those, the ones no test has checked.
    pub untested: Vec<i32>,
    /// `library`.
    pub library: String,
    /// `moves`.
    pub moves: i32,
    /// `spare`: cards besides its needs it spent where any card would do.
    pub spare: i32,
    /// `extra`: cards whose effects it used though no step names them.
    pub extra: Vec<i32>,
}

/// `Verdict`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// `Verified`.
    Verified(Verified),
    /// `Stopped`: every way was searched and none made step `at` (-1 the hand itself, the steps' count the board).
    Stopped {
        /// `at`.
        at: i32,
        /// `why`.
        why: String,
    },
    /// `Undecided`: the search was cut short: nothing is proven either way.
    Undecided {
        /// `at`: the furthest step.
        at: i32,
        /// `why`.
        why: String,
    },
    /// `NotDecidable`: cards the line needs that no trusted script plays.
    NotDecidable {
        /// `cards`.
        cards: Vec<i32>,
    },
    /// `Unread`: what the entry says that could not be read.
    Unread {
        /// `words`.
        words: Vec<String>,
    },
    /// `Warned`: it follows only through scripts with warnings the person has not accepted.
    Warned {
        /// `cards`.
        cards: Vec<i32>,
    },
    /// `Leans`: it follows only by spending a card besides its needs that an effect asks for by kind.
    Leans {
        /// `why`.
        why: String,
    },
}

/// A card's name by its code.
type Name<'a> = &'a dyn Fn(i32) -> String;

fn names(cards: &[i32], name: Name<'_>) -> String {
    cards.iter().map(|c| name(*c)).collect::<Vec<_>>().join(", ")
}

/// A line read against a deck, ready to be followed: its deck by canonical card, what its words said, the target of its
/// board and what is Set on it.
pub(crate) struct Reading {
    pub main: Vec<i32>,
    pub extra: Vec<i32>,
    pub read: Read,
    pub target: EndBoard,
    pub sets: Vec<BoardCard>,
    pub first: bool,
    pub ordered: bool,
    pub zones: bool,
}

impl Reading {
    /// `play` read for `deck`, its target called `id`.
    pub fn of(id: &str, play: &Play, deck: &GoldfishDeck, kit: &GoldfishKit, by_name: ByName<'_>) -> Self {
        let main: Vec<i32> = deck.main.iter().map(|c| kit.canonical(*c)).collect();
        let extra: Vec<i32> = deck.extra.iter().map(|c| kit.canonical(*c)).collect();
        let held = crate::ai::distinct(main.iter().chain(&extra).copied());
        let names: Vec<(i32, String)> = held.into_iter().map(|c| (c, kit.name(c))).collect();
        let cards = Cards {
            deck: &names,
            by_name: &|n| by_name(n).map(|c| kit.canonical(c)),
            monster: &|c| kit.facts.get(c).is_some_and(|f| f.monster()),
        };
        let read = line_read::read(play, &cards);
        let all = read.board.iter().filter_map(|b| {
            let m = Matched { where_: Filter::Name(filter::Name { card: b.card }), n: b.n };
            match b.place {
                Where::Field => Some(BoardCond::Controls(m)),
                Where::Gy => Some(BoardCond::InGy(m)),
                Where::Hand => Some(BoardCond::Holds(m)),
                Where::Banished => Some(BoardCond::Banished(m)),
                Where::Set => None,
            }
        });
        let target = EndBoard {
            id: id.to_string(),
            name: play.title.clone(),
            deck: deck.id.clone().unwrap_or_default(),
            all: all.collect(),
            by: "person".to_string(),
            at: 0,
        };
        Self {
            sets: read.board.iter().filter(|b| b.place == Where::Set).copied().collect(),
            first: play.going != Going::Second,
            ordered: !map_work::order_free(&main, &extra, kit),
            zones: map_work::zones_matter(&main, &extra, kit),
            main,
            extra,
            read,
            target,
        }
    }

    /// The cards it names that this deck does not hold, in words.
    pub fn outside(&self) -> Option<String> {
        let each: Vec<String> = self.read.outside.iter().map(|(n, at)| format!("{n} ({at})")).collect();
        (!each.is_empty()).then(|| format!("this deck holds no {}", each.join("; ")))
    }

    /// What of `play` could not be read.
    pub fn unread(&self, play: &Play) -> Vec<String> {
        let mut out = self.read.unread.clone();
        if play.steps.is_empty() {
            out.push("no steps".to_string());
        }
        if self.read.board.is_empty() && self.read.unread.is_empty() {
            out.push("no end board to reach".to_string());
        }
        out
    }

    /// The cards it names, its needs first, then its steps and its board.
    pub fn named(&self) -> Vec<i32> {
        let r = &self.read;
        let steps = r.steps.iter().map(|s| s.card);
        r.needs.iter().copied().chain(steps).chain(r.board.iter().map(|b| b.card)).collect()
    }

    /// The cards it names that no trusted script plays, each once.
    pub fn inert(&self, kit: &GoldfishKit) -> Vec<i32> {
        crate::ai::distinct(self.named().into_iter().filter(|c| kit.inert(*c)))
    }

    /// The first card it needs more copies of than the Main Deck holds: the card, how many, and how many are held.
    pub fn short(&self) -> Option<(i32, usize, usize)> {
        let copies = |of: &[i32], c: i32| of.iter().filter(|x| **x == c).count();
        let short = self.read.needs.iter().find(|c| copies(&self.read.needs, **c) > copies(&self.main, **c))?;
        Some((*short, copies(&self.read.needs, *short), copies(&self.main, *short)))
    }

    /// What follows it, `fodder` dealt beside its needs.
    pub fn line<'a>(
        &'a self,
        kit: &'a GoldfishKit,
        budget: i32,
        cancelled: &'a dyn Fn() -> bool,
        fodder: &'a [i32],
    ) -> Line<'a> {
        Line {
            kit,
            steps: &self.read.steps,
            target: &self.target,
            sets: &self.sets,
            budget,
            depth: map_search::DEFAULT_DEPTH,
            ordered: self.ordered,
            zones_matter: self.zones,
            cancelled,
            fodder,
        }
    }
}

/// A card's passcode by its printed name.
pub type ByName<'a> = &'a dyn Fn(&str) -> Option<i32>;

/// `LineCheck.run(play, deck, kit, byName, seed, budget, cancelled)`: `play` followed step by step from a hand of its
/// needs and the deck's cards that do nothing, on every deck order it must; anything short of every step and its board
/// is no check.
///
/// # Panics
///
/// A hand the table refuses, where Kotlin's `check` throws.
#[must_use]
pub fn run(
    play: &Play,
    deck: &GoldfishDeck,
    kit: &GoldfishKit,
    by_name: ByName<'_>,
    seed: i64,
    budget: i32,
    cancelled: &dyn Fn() -> bool,
) -> Verdict {
    if play.kind != Kind::Line {
        let words = format!("{} is a {}: only a line is followed on the engine", play.id, play.kind.word());
        return Verdict::Unread { words: vec![words] };
    }
    let line = Reading::of("line-check", play, deck, kit, by_name);
    let undealt = |why: String| Verdict::Stopped { at: -1, why };
    if let Some(why) = line.outside() {
        return undealt(why);
    }
    let words = line.unread(play);
    if !words.is_empty() {
        return Verdict::Unread { words };
    }
    let cards = line.inert(kit);
    if !cards.is_empty() {
        return Verdict::NotDecidable { cards };
    }
    if let Some((c, n, held)) = line.short() {
        let name = kit.name(c);
        return undealt(if line.extra.contains(&c) {
            format!("the hand cannot be dealt: {name} is an Extra Deck card, which no hand holds")
        } else {
            format!("the hand cannot be dealt: it needs {n} {name}, and the Main Deck holds {held}")
        });
    }
    let (needs, room) = (&line.read.needs, hands::size(line.first));
    if needs.len() > room {
        let going = if line.first { "first" } else { "second" };
        let n = needs.len();
        return undealt(format!("the hand cannot be dealt: it needs {n} cards, and a hand going {going} holds {room}"));
    }
    follow_all(play, &line, kit, seed, budget, cancelled)
}

/// The line followed on each deck order it must follow on: one, or [`SEEDS`] when a script reads the Deck's order.
fn follow_all(
    play: &Play,
    line: &Reading,
    kit: &GoldfishKit,
    seed: i64,
    budget: i32,
    cancelled: &dyn Fn() -> bool,
) -> Verdict {
    let steps = &line.read.steps;
    let fodder = starter_table::fodder(&line.read.needs, &line.main, kit, line.first);
    let orders = if line.ordered { SEEDS } else { 1 };
    let seeds: Vec<i64> = (0..orders).map(|k| seed.wrapping_add(i64::from(k))).collect();
    let (mut used, mut moves, mut spare) = (Vec::<i32>::new(), 0_i32, 0);
    let dealt = "a hand the table deals";
    for s in &seeds {
        let on = if seeds.len() > 1 {
            format!(
                " (deck order {s}: this deck's scripts read the Deck's order, so every one of {} orders must follow)",
                seeds.len()
            )
        } else {
            String::new()
        };
        let deal = MapDeal::new(line.read.needs.clone(), line.first, *s, fodder.clone());
        let table = deal.table(&line.main, &line.extra, kit).expect(dealt);
        let out = follow(line.line(kit, budget, cancelled, &deal.fodder_uids(&table)), &table);
        moves = moves.wrapping_add(out.moves);
        if !out.reached {
            return fell_short(&out, steps.len(), &on);
        }
        if out.spare == 0 && !fodder.is_empty() {
            // Its needs alone must do it too: an effect may have counted the cards beside them.
            let bare = line_follow::bare(&deal, &line.main, &line.extra, kit).expect(dealt);
            let alone = follow(line.line(kit, budget, cancelled, &[]), &bare);
            moves = moves.wrapping_add(alone.moves);
            if !alone.reached {
                return if !alone.complete && alone.warned.is_empty() && !alone.leaned {
                    let why = alone.cut.unwrap_or_else(|| CUT.to_string()) + " with only its needs in hand" + &on;
                    Verdict::Undecided { at: step(alone.furthest), why }
                } else {
                    let why = "it gets there only with other cards in hand beside its needs — an effect counts the hand \
                               or asks it for a kind of card, and the cards dealt beside the needs happened to be \
                               enough; with its needs alone it does not";
                    Verdict::Leans { why: why.to_string() + &on }
                };
            }
        }
        for c in out.used {
            if !used.contains(&c) {
                used.push(c);
            }
        }
        spare = spare.max(out.spare);
    }
    used.sort_unstable();
    let mut all = used.clone();
    all.extend(line.named());
    let written: Vec<i32> = used.iter().copied().filter(|c| kit.book.has(*c)).collect();
    let extra = written.iter().copied().filter(|c| steps.iter().all(|s| s.card != *c)).collect();
    let untested = written.into_iter().filter(|c| kit.trust.status(*c) != Some(FxStatus::Verified)).collect();
    Verdict::Verified(Verified {
        seeds,
        first: line.first,
        steps: step(play.steps.len()),
        used,
        untested,
        library: kit.trust.library(&all),
        moves,
        spare: step(spare),
        extra,
    })
}

const CUT: &str = "the search was cut short";

fn step(n: usize) -> i32 {
    i32::try_from(n).expect("a line's steps")
}

/// What following a line that did not get there found.
fn fell_short(out: &line_follow::Outcome, steps: usize, on: &str) -> Verdict {
    let at = step(out.furthest);
    if !out.warned.is_empty() {
        let mut cards = out.warned.clone();
        cards.sort_unstable();
        return Verdict::Warned { cards };
    }
    if out.leaned {
        let why = "it gets there only by spending a card besides its needs that an effect asks for by its kind — the cards \
                   dealt beside the needs happened to be such cards, and a real hand may hold none";
        return Verdict::Leans { why: why.to_string() + on };
    }
    if !out.complete {
        return Verdict::Undecided { at, why: out.cut.clone().unwrap_or_else(|| CUT.to_string()) + on };
    }
    let why = if out.furthest >= steps {
        "every step was made, but no way of making them ended on the board it says"
    } else {
        "no way of making the steps before it lets it be made"
    };
    Verdict::Stopped { at, why: why.to_string() + on }
}

/// `LineCheck.note(v, name)`: what a verified check proves, in words: the check's note.
#[must_use]
pub fn note(v: &Verified, name: Name<'_>) -> String {
    let s = |n: i32| if n == 1 { "" } else { "s" };
    let order = match v.seeds.as_slice() {
        [one] => format!("seed {one})"),
        many => {
            let (from, to) = (many.first().unwrap_or(&0), many.last().unwrap_or(&0));
            format!("deck orders {from}–{to})")
        }
    };
    let mut out = format!(
        "Followed its {} step{} in order, card by card, on the written effects (going {}, {order}: the hand held its needs \
         and only cards that do nothing, and the turn ended on its board.",
        v.steps,
        s(v.steps),
        if v.first { "first" } else { "second" },
    );
    if v.spare > 0 {
        out += &format!(
            " It spent {} card{} besides its needs where any card would do (a cost such as “discard 1 card”).",
            v.spare,
            s(v.spare)
        );
    }
    if !v.extra.is_empty() {
        out += &format!(" It also used {}, which no step names (a trigger on the way).", names(&v.extra, name));
    }
    if !v.untested.is_empty() {
        out += &format!(
            " Untested scripts: {} — the line works as they are written; no test has checked them.",
            names(&v.untested, name)
        );
    }
    out
}

/// `LineCheck.check(play, v, deck, at, name)`: the check a verified run sets on `play`, `deck` the deck's print.
#[must_use]
pub fn check(play: &Play, v: &Verified, deck: &str, at: i64, name: Name<'_>) -> Check {
    Check {
        tool: ENGINE.to_string(),
        at,
        seed: v.seeds.first().copied(),
        note: note(v, name),
        entry: line_print(play),
        deck: deck.to_string(),
        library: v.library.clone(),
        first: Some(v.first),
        cards: crate::ai::distinct(v.used.iter().copied()),
    }
}

/// `LineCheck.words(play, v, name)`: a verdict in words, for the answer.
#[must_use]
pub fn words(play: &Play, v: &Verdict, name: Name<'_>) -> String {
    let head = format!("{} “{}”", play.id, take(&play.title, 80));
    let made = |at: i32| usize::try_from(at).is_ok_and(|at| at >= play.steps.len());
    let step = |at: i32| {
        let Some(s) = usize::try_from(at).ok().and_then(|i| play.steps.get(i)) else { return "the board".to_string() };
        let verb = line_read::verb(&s.action).map(|v| format!(", read as its {}", v.words())).unwrap_or_default();
        format!("step {} ({}: {}{verb})", at + 1, s.card, take(&s.action, 80))
    };
    match v {
        Verdict::Verified(v) => format!("{head}: its steps and end board verified. {}", note(v, name)),
        Verdict::Stopped { at, why } if *at < 0 => format!("{head}: not verified — {why}."),
        Verdict::Stopped { at, why } if made(*at) => {
            format!("{head}: not verified — {why}. The end board as read: {}.", take(&play.end_board, 200))
        }
        Verdict::Stopped { at, why } => format!(
            "{head}: not verified — it stops at {}: {why}. Every way was searched, with only its needs and cards that do \
             nothing in hand.",
            step(*at)
        ),
        Verdict::Undecided { at, why } => {
            let furthest = if made(*at) { "every step made".to_string() } else { step(*at) };
            format!("{head}: undecided — {why}; the furthest it had got was {furthest}. Nothing is proven either way.")
        }
        Verdict::NotDecidable { cards } => {
            let (have, play) = if cards.len() == 1 { ("has", "it plays") } else { ("have", "they play") };
            format!(
                "{head}: cannot be decided — {} {have} no written effect the engine trusts, so {play} as cards that do \
                 nothing. fx_request offers them to the person to have them written.",
                names(cards, name)
            )
        }
        Verdict::Unread { words } => format!(
            "{head}: not read — {}. Write the steps with card names as printed, and the end board as cards and where they \
             end, e.g. “Card A, Card B on the field; Card C in GY; set Card D; Card E in hand; Card F banished”.",
            words.join("; ")
        ),
        Verdict::Warned { cards } => format!(
            "{head}: it follows, but only through scripts with warnings the person has not accepted: {}. Not verified until \
             they accept or fix them in the Effects app.",
            names(cards, name)
        ),
        Verdict::Leans { why } => {
            format!("{head}: not verified — {why}. Name the card it spends in needs, then check it again.")
        }
    }
}

/// `LineCheck.Applied`: the playbook after, what to say, and whether it changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// `book`.
    pub book: Playbook,
    /// `words`.
    pub words: String,
    /// `changed`.
    pub changed: bool,
}

/// `LineCheck.apply(book, id, ran, verdict, check, now)`: a verdict kept on an entry, read again after the run: only when
/// its print is still `ran`. Verified sets `check`; a run that found it does not follow lets an earlier engine check go;
/// undecided changes nothing.
#[must_use]
pub fn apply(book: &Playbook, id: &str, ran: &str, verdict: &Verdict, check: Option<&Check>, now: i64) -> Applied {
    let kept = |words: String| Applied { book: book.clone(), words, changed: false };
    let Some(e) = book.entry(id) else { return kept(format!("{id} is gone: nothing kept.")) };
    if line_print(e) != ran {
        return kept(format!("{id} changed while it was checked: nothing kept — check it again."));
    }
    let by = e.check.as_ref().map(|c| c.tool.as_str());
    match verdict {
        Verdict::Verified(_) => {
            let Some(c) = check else { return kept(String::new()) };
            // A line the Mapper made and kept is proven by its own moves played again: that proof stays.
            if let Some(tool) = by.filter(|t| e.checked() && *t != ENGINE) {
                return kept(format!("{id} is already proven by the {tool}: its proof is kept."));
            }
            let proven = Play {
                check: Some(c.clone()),
                confidence: Confidence::Verified,
                updated_at: (e.updated_at + 1).max(now),
                ..e.clone()
            };
            Applied { book: book.with(&proven), words: format!("Kept on {id}: verified by the engine."), changed: true }
        }
        Verdict::Undecided { .. } => kept(String::new()),
        _ => match by {
            Some(ENGINE) => {
                let let_go = Play { check: None, updated_at: (e.updated_at + 1).max(now), ..e.clone() };
                let words =
                    format!("Its earlier engine check no longer stands and is removed: {id} is no longer verified.");
                Applied { book: book.with(&let_go), words, changed: true }
            }
            // The Mapper's proof is its own moves played again, not a reading of the entry's words: it stands.
            Some(tool) if e.checked() => kept(format!(
                "{id} stays proven by the {tool}, which played its own moves again; this check followed its words."
            )),
            _ => kept(String::new()),
        },
    }
}
