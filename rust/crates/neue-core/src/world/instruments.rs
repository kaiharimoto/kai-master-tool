//! `core/world/Instruments.kt`: Ai World's instruments, the studies built once in the app, tested, and run in one step.
//! Each takes a JSON object and gives lines for the terminal, boards, and an answer to build on. The hand ones are
//! [`super::hand_instruments`]'s, the deck's [`super::deck_instruments`]'s, the logged games' and the goldfish's their own.
//!
//! A refusal is Kotlin's message, which teaches.
//!
//! Parity lanes: `world-hands`, `world-decks`, `world-games`, `world-goldfish`, `world-forms`.

use std::sync::LazyLock;

use crate::ai::{distinct, distinct_by, double_to_int, double_to_long, first_max, first_min, take, units};
use crate::duel::text::name_score;
use crate::hand::name_list::{self, LongName};
use crate::json::{Element, Object};
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::kotlinx::Set;
use crate::model::card::{Card, CardId};
use crate::model::deck::DeckEntry;

use super::card_text;
use super::goals::{self, Goal};
use super::hand_math::Bound;
use super::world::BoardKind;
use super::world_api::{Shown, WorldHost, number, str_of};
use super::{deck_instruments, goldfish_instrument, hand_instruments, matchup_instrument};

/// `Instruments.Result`.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// The terminal's lines.
    pub lines: Vec<String>,
    /// The boards it pins.
    pub boards: Vec<Shown>,
    /// What it found, to build on.
    pub answer: Element,
}

/// `Instruments.Spec`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    /// Its name.
    pub name: &'static str,
    /// The few words a tool's description lists it by.
    pub short: &'static str,
    /// What it does.
    pub summary: &'static str,
    /// Each argument, with its default.
    pub args: &'static str,
}

/// `Instruments.ALL`.
pub const SPECS: &[Spec] = &[
    Spec {
        name: "openings",
        short: "opening odds, bricks, each card's worth",
        summary: "Opening hands: the exact odds of each condition going first (5 cards) and second (6), checked by a seeded simulation; for the goal, the failing hands by what they hold and how much each card lifts the odds.",
        args: "deck (a deck's id or name; the open deck by default), conditions (a list; a condition is groups or cards compared with numbers — 'Starters>=1 & Hand traps>=1', 'Starters>=1 | Extenders>=2' (& binds tighter than |), 'any(Ash Blossom & Joyous Spring, Infinite Impermanence)>=1', 'Bricks<2'; one per group by default), groups ({name: [card names or passcodes]}; the deck's own groups by default), goal (which condition to break down: its number from 1, default 1), trials (simulated hands each way, default 50000, 0 for exact only, at most 1000000), seed (default 1), samples (hands shown, 0–6, default 3)",
    },
    Spec {
        name: "ratios",
        short: "a card's or group's copies swept",
        summary: "A ratio sweep: a condition's exact odds as a card's or a group's copies change, the deck kept at its size by cutting what you name (a tech's worth: what each copy adds, and what it costs elsewhere).",
        args: "deck (a deck's id or name; the open deck by default), condition, card (a Main Deck card, swept from 0 to 3 copies) or group (a group, swept around its count) or grow (blanks to add, the deck growing), from and to (the copies or group count to sweep), cut (a card or group that makes room; default a card the condition does not name), also (a second condition to watch, like 'Starters>=1'), keep_size (default true), groups ({name: [card names or passcodes]}; the deck's own groups by default)",
    },
    Spec {
        name: "optimize",
        short: "best role counts and the frontier",
        summary: "A consistency optimiser: given roles with bounds and a goal over them, every count is tried exactly and the best kept; with a second goal, the frontier between them.",
        args: "roles ({Starters: [8, 15], 'Hand traps': [9, 12], Bricks: 2} — counts, a [min, max] or a fixed number; the rest of the deck is 'other'), goal (a condition over the roles), versus (a second goal: the frontier between the two), size (40 or [40, 42]), turn (first, second or both — the mean — default both), top (rows, default 10), deck (a deck's id or name; the open deck by default) (its groups give the current counts)",
    },
    Spec {
        name: "draws",
        short: "odds of seeing it by turn N",
        summary: "Draw-into odds: the exact chance of having seen a card, a group or a condition by each of your turns, going first and second, with extra cards seen per turn.",
        args: "deck (a deck's id or name; the open deck by default), target (a card or group: at least one) or conditions, turns (default 5, at most 20), extra (cards seen beyond the draw each turn: a number, or a list per turn), groups ({name: [card names or passcodes]}; the deck's own groups by default)",
    },
    Spec {
        name: "combos",
        short: "odds of opening each combo",
        summary: "Combo odds: for each saved combo (or ones given), the exact chance of opening every card it needs, the chance of opening any of them, and how much each adds.",
        args: "deck (a deck's id or name; the open deck by default), combos (a list of {name, needs: [cards or groups]}; the deck's saved combos by default), groups ({name: [card names or passcodes]}; the deck's own groups by default)",
    },
    Spec {
        name: "siding",
        short: "a side plan's effect on the odds",
        summary: "A side plan checked: the cards in and out against the deck, and each condition's exact odds before and after, going first and second.",
        args: "deck (a deck's id or name; the open deck by default), out and in (lists like ['2 Called by the Grave', 'Droll & Lock Bird'], or {card: copies}; in comes from the Side Deck), conditions (default one per group), groups ({name: [card names or passcodes]}; the deck's own groups by default)",
    },
    Spec {
        name: "card_web",
        short: "who searches or summons whom",
        summary: "The deck's card web read off the cards' own text — by name and by property (\"add 1 Level 1 FIRE monster\"), materials too — with each link's verb, hubs, stand-alone cards and each card's access (its copies and its searchers).",
        args: "deck (a deck's id or name; the open deck by default), include (main, extra, side; default main and extra)",
    },
    Spec {
        name: "composition",
        short: "what the deck is made of",
        summary: "The deck's make-up: kinds and subtypes, Levels, Attributes, Types, what the cards do (searches, negates, hand traps — read off the text), the Extra Deck and the ATK curve.",
        args: "deck (a deck's id or name; the open deck by default)",
    },
    Spec {
        name: "matchups",
        short: "logged games, how sure, the field",
        summary: "Logged games (Prep) as matchups: win rates going first and second and before and after siding, shrunk toward 50 % for few games, best of three with 95 % intervals, what is clear and what is noise, why games were lost, and the match win to expect against a field.",
        args: "deck (whose games; the open deck's by default, 'all' for every deck), shares ({opponent: percent of the field}; the event's field by default)",
    },
    Spec {
        name: "goldfish",
        short: "how often the written effects reach an end board",
        summary: "The goldfish: of N hands dealt from a seed, in how many the written effects the app trusts (compiled and checked) reach a target end board in one turn with no opponent, and by which lines — or, given a saved combo, in how many that line gets there. A lower bound: cards with no written effect are played as inert, and hands the search could not finish count as not reached. Any hand opens as a replay.",
        args: "deck (a deck's id or name; the open deck by default), target (a kept target's id or name — fx_target names one — or {name, all: [conditions]}), going ('first' or 'second', default first), hands (default 2000 on the desk, 500 on a phone, at most 20000), seed (default 1), budget (engine moves a hand, default 20000), combo (a saved combo's name: that line only)",
    },
];

/// `Instruments.GUIDE`: how an instrument is built, for Ai to make its own to the same standard.
pub const GUIDE: &str = include_str!("prelude/guide.md");

/// `Instruments.ALL.map { it.name }`.
pub fn names() -> Vec<&'static str> {
    SPECS.iter().map(|s| s.name).collect()
}

/// `Instruments.ALL.joinToString { it.name }`.
pub(crate) fn names_in_line() -> String {
    names().join(", ")
}

/// `Instruments.list()`.
#[must_use]
pub fn list() -> String {
    let each = SPECS.iter().map(|s| format!("- {}: {} Args: {}.\n", s.name, s.summary, s.args));
    each.collect::<String>() + "- guide: how an instrument is built \u{2014} read it before writing your own."
}

/// `Instruments.brief()`: one short line each, for a tool's description.
pub fn brief() -> String {
    SPECS.iter().map(|s| format!("{} ({})", s.name, s.short)).collect::<Vec<_>>().join("; ")
}

/// `Instruments.run(name, args, host)`.
///
/// # Errors
///
/// Why it could not run, in words that teach.
pub fn run(name: &str, args: &Object, host: &dyn WorldHost) -> Result<Answer, String> {
    let told = |text: &str| {
        let lines = kotlin::lines(text).into_iter().map(str::to_string).collect();
        Ok(Answer { lines, boards: Vec::new(), answer: Element::string(text) })
    };
    match kotlin::lowercase(kotlin::trim(name)).replace('-', "_").as_str() {
        "openings" | "opening" => hand_instruments::openings(args, host),
        "ratios" | "ratio" => hand_instruments::ratios(args, host),
        "optimize" | "optimise" | "optimizer" => hand_instruments::optimize(args, host),
        "draws" | "draw" | "draw_into" => hand_instruments::draws(args, host),
        "combos" | "combo" | "combo_odds" => hand_instruments::combos(args, host),
        "siding" | "side" | "side_plan" => hand_instruments::siding(args, host),
        "card_web" | "web" => deck_instruments::card_web(args, host),
        "composition" => deck_instruments::composition(args, host),
        "matchups" | "matchup" => matchup_instrument::matchups(args, host),
        "goldfish" => goldfish_instrument::run(args, host),
        "guide" => told(GUIDE),
        "list" => told(&list()),
        _ => Err(format!("no instrument \u{201c}{name}\u{201d} \u{2014} one of {}, or list or guide", names_in_line())),
    }
}

/// `Instruments.DeckRead`: the deck an instrument studies, its cards, and its groups as card names.
pub struct DeckRead<'h> {
    /// The deck.
    pub entry: DeckEntry,
    /// Its cards, by the passcode it holds each by, in the deck's order.
    pub cards: Vec<(CardId, Card)>,
    /// Its groups, each the names of its cards.
    pub groups: Vec<(String, Set<String>)>,
    /// The Main Deck, by name.
    pub main: Vec<String>,
    /// What the reading found worth saying.
    pub notes: Vec<String>,
    /// Every card of the deck, by name, once.
    pub all_names: Vec<String>,
    host: &'h dyn WorldHost,
}

/// `Instruments.Resolved`: goals' words as sets of card names, and each goal as bounds on them.
pub struct Resolved {
    /// A set a word.
    pub sets: Vec<Vec<String>>,
    /// The goals.
    pub goals: Vec<Vec<Vec<Bound>>>,
}

/// `, did you mean “x”?`, or nothing.
pub(crate) fn meant(name: Option<String>) -> String {
    name.map(|n| format!(" \u{2014} did you mean \u{201c}{n}\u{201d}?")).unwrap_or_default()
}

/// `firstOrNull { it.key.equals(name, ignoreCase = true) }`.
pub(crate) fn group_named<'g>(groups: &'g [(String, Set<String>)], name: &str) -> Option<&'g (String, Set<String>)> {
    groups.iter().find(|(k, _)| kotlin::equals_ignore_case(k, name))
}

/// The groups' names in a line, or `none`.
pub(crate) fn group_names(groups: &[(String, Set<String>)], none: &str) -> String {
    let all = groups.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join(", ");
    if all.is_empty() { none.to_string() } else { all }
}

/// What stands in the brackets of `any(…)`.
pub(crate) fn any_of(word: &str) -> Option<String> {
    static ANY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^any\s*\((.*)\)$", true));
    ANY.find(word).map(|m| m.group(1).to_string())
}

/// A piece of a list as [`split_list`] leaves it, with no quotes.
pub(crate) fn unquoted(piece: &str) -> String {
    kotlin::trim(&piece.replace('"', "")).to_string()
}

impl<'h> DeckRead<'h> {
    fn new(
        entry: DeckEntry,
        cards: Vec<(CardId, Card)>,
        groups: Vec<(String, Set<String>)>,
        host: &'h dyn WorldHost,
    ) -> Self {
        let mut read = Self { entry, cards, groups, main: Vec::new(), notes: Vec::new(), all_names: Vec::new(), host };
        read.main = read.entry.deck.main.iter().map(|id| read.name(*id)).collect();
        let deck = &read.entry.deck;
        read.all_names = distinct(deck.main.iter().chain(&deck.extra).chain(&deck.side).map(|id| read.name(*id)));
        read
    }

    /// The same deck with these groups instead.
    pub(crate) fn grouped(&self, groups: Vec<(String, Set<String>)>) -> Self {
        Self::new(self.entry.clone(), self.cards.clone(), groups, self.host)
    }

    /// `name(id)`: a card's name, `#` and its passcode when the pool does not know it.
    #[must_use]
    pub fn name(&self, id: CardId) -> String {
        self.by_id(id).map_or_else(|| format!("#{}", id.0), |c| c.name.clone())
    }

    /// `cards[id]`.
    pub(crate) fn by_id(&self, id: CardId) -> Option<&Card> {
        self.cards.iter().find(|(k, _)| *k == id).map(|(_, c)| c)
    }

    /// `card(name)`.
    pub(crate) fn card(&self, name: &str) -> Option<&Card> {
        self.cards.iter().map(|(_, c)| c).find(|c| c.name == name)
    }

    /// `groups[name]`.
    pub(crate) fn group(&self, name: &str) -> Option<&Set<String>> {
        self.groups.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    /// `canonical(word)`: a card's name as the deck spells it, whatever the case; else the pool's.
    #[must_use]
    pub fn canonical(&self, word: &str) -> Option<String> {
        let own = self.all_names.iter().find(|n| kotlin::equals_ignore_case(n, word)).cloned();
        own.or_else(|| self.host.card_named(word).map(|c| c.name.clone()))
    }

    /// `members(word)`: a group, a card by name, `any(a, b)`, or `reach(X)`, X and the cards that search it.
    ///
    /// # Errors
    ///
    /// The word is neither.
    pub fn members(&self, word: &str) -> Result<Vec<String>, String> {
        static REACH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^reach\s*\((.*)\)$", true));
        let w = kotlin::trim(word);
        let each = |inner: &str| -> Result<Vec<String>, String> {
            // A list's refusal may ask for quotes round a comma: then a comparison sign is not their only use.
            let both = |why: String| {
                let asks = why.ends_with(name_list::ADVICE);
                if asks { why.replace("Quote a name only when it holds", "Quote a name that holds") } else { why }
            };
            name_list::read(inner, &self.long_names(), |x| self.members(&unquoted(x))).map(distinct).map_err(both)
        };
        if let Some(inner) = any_of(w) {
            return each(&inner);
        }
        if let Some(m) = REACH.find(w) {
            let mut targets = each(m.group(1))?;
            targets.extend(self.searchers_of(&targets));
            return Ok(targets);
        }
        if let Some((_, members)) = group_named(&self.groups, w) {
            return Ok(members.0.clone());
        }
        if let Some(name) = self.canonical(w) {
            return Ok(vec![name]);
        }
        Err(format!(
            "\u{201c}{w}\u{201d} is neither a group ({}) nor a card{}. Quote a name only when it holds a comparison sign; any(a, b)>=1 is one of several",
            group_names(&self.groups, "this deck has none"),
            meant(self.suggest(w))
        ))
    }

    /// The deck's groups and cards whose names a list would cut at their commas.
    fn long_names(&self) -> Vec<LongName<String>> {
        let groups = self.groups.iter().filter_map(|(g, members)| LongName::of(g, || members.0.clone()));
        let apart = |n: &&String| group_named(&self.groups, n).is_none();
        let cards = self.all_names.iter().filter(apart).filter_map(|n| LongName::of(n, || vec![n.clone()]));
        groups.chain(cards).collect()
    }

    /// `searchersOf(targets)`: the deck's cards whose text searches one of them from the Deck.
    #[must_use]
    pub fn searchers_of(&self, targets: &[String]) -> Vec<String> {
        let deck = &self.entry.deck;
        let ids = deck.main.iter().chain(&deck.extra);
        let cards = distinct_by(ids.filter_map(|id| self.by_id(*id)), |c| c.name.clone());
        let wanted: Vec<&&Card> = cards.iter().filter(|c| targets.contains(&c.name)).collect();
        let searches = |a: &&&Card| {
            !targets.contains(&a.name)
                && card_text::links(a)
                    .iter()
                    .any(|l| l.verb == "searches" && l.filter.specific() && wanted.iter().any(|b| l.filter.matches(b)))
        };
        cards.iter().filter(searches).map(|c| c.name.clone()).collect()
    }

    /// `suggest(w)`: the closest card name in the deck, by the command line's name score, then by letters changed.
    #[must_use]
    pub fn suggest(&self, w: &str) -> Option<String> {
        let scored = self.all_names.iter().map(|n| (n, name_score::of(w, n))).filter(|(_, s)| *s > 0);
        let far = |n: &String| edit_distance(&kotlin::lowercase(n), &kotlin::lowercase(w));
        first_max(scored, |(_, s)| *s)
            .map(|(n, _)| n)
            .or_else(|| first_min(&self.all_names, |n| far(n)).filter(|n| far(n) <= 3))
            .cloned()
    }

    /// `resolve(goals, deck, warn)`, `deck` the cards it is asked of. A word with no card there is noted when `warn` is.
    ///
    /// # Errors
    ///
    /// A word is neither a group nor a card.
    pub fn resolve(&mut self, goals: &[Goal], deck: &[String], warn: bool) -> Result<Resolved, String> {
        let words = distinct_by(goals.iter().flat_map(Goal::words), |w| kotlin::lowercase(w));
        let sets = words.iter().map(|w| self.members(w)).collect::<Result<Vec<_>, _>>()?;
        if warn {
            for (w, _) in words.iter().zip(&sets).filter(|(_, s)| !deck.iter().any(|c| s.contains(c))) {
                self.note(format!(
                    "\u{201c}{w}\u{201d} has no Main Deck card in this deck: every clause on it counts 0"
                ));
            }
        }
        let low: Vec<String> = words.iter().map(|w| kotlin::lowercase(w)).collect();
        let at = |word: &str| low.iter().position(|w| *w == kotlin::lowercase(word)).unwrap_or(0);
        let bound = |c: &goals::Clause| Bound { set: at(&c.word), min: c.min, max: c.max };
        let goals = goals.iter().map(|g| g.any.iter().map(|all| all.iter().map(bound).collect()).collect()).collect();
        Ok(Resolved { sets, goals })
    }

    /// `note(text)`: once each.
    pub fn note(&mut self, text: String) {
        if !self.notes.contains(&text) {
            self.notes.push(text);
        }
    }
}

/// `Instruments.deckFor(args, host)`: the deck named by id or name, or the open one, its cards and its groups.
///
/// # Errors
///
/// No such deck, no such card, or groups that are no groups.
pub fn deck_for<'h>(args: &Object, host: &'h dyn WorldHost) -> Result<DeckRead<'h>, String> {
    let asked = str_of(args, "deck").map(kotlin::trim).filter(|a| !a.is_empty());
    let found = match asked {
        None => host.deck(None),
        Some(a) if kotlin::equals_ignore_case(a, "open") => host.deck(None),
        Some(a) => host.deck(Some(a)),
    };
    let named = |a: &str| host.decks().into_iter().find(|d| kotlin::equals_ignore_case(&d.name, a));
    let Some(found) = found.or_else(|| asked.and_then(named)) else {
        return Err(match asked {
            None => {
                "no deck is open: open one in the builder, or give deck: an id or name from ygo.decks()".to_string()
            }
            Some(a) => format!(
                "no deck \u{201c}{a}\u{201d}: give a deck's id or name (ygo.decks() lists them), or leave deck out for the open deck"
            ),
        });
    };
    // A change saved nowhere: out and in, one copy a name, studied as the deck.
    let (entry, changed) = variant(&found, &names_of(args.get("out")), &names_of(args.get("in")), host)?;
    if entry.deck.main.is_empty() {
        return Err(format!("\u{201c}{}\u{201d} has no Main Deck to study", entry.name));
    }
    let deck = &entry.deck;
    let ids = distinct(deck.main.iter().chain(&deck.extra).chain(&deck.side).copied());
    let cards = ids.into_iter().filter_map(|id| host.card_by_id(id.0).map(|c| (id, c.clone()))).collect();
    let read = DeckRead::new(entry, cards, Vec::new(), host);
    let groups = match args.get("groups") {
        Some(Element::Object(given)) => {
            given.entries().map(|(g, v)| given_group(&read, g, v)).collect::<Result<Vec<_>, _>>()?
        }
        None | Some(Element::Null) => {
            // A member the deck holds by another printing is named by the pool: names are one card's, any printing.
            let name = |c: &i32| read.by_id(CardId(*c)).or_else(|| host.card_by_id(*c)).map(|c| c.name.clone());
            let kept = host.groups(&read.entry.id).into_iter();
            kept.map(|(g, codes)| (g, Set(distinct(codes.iter().filter_map(name))))).collect()
        }
        Some(_) => {
            return Err(
                "groups is an object of lists, like {\"Starters\": [\"Snake-Eye Ash\"], \"Hand traps\": [\"Ash Blossom & Joyous Spring\"]}"
                    .to_string(),
            );
        }
    };
    let mut read = read.grouped(groups);
    if !changed.is_empty() {
        read.note(format!("Studied with {} (saved nowhere)", changed.join(", ")));
    }
    for (g, names) in read.groups.clone() {
        for n in names.0.iter().filter(|n| !read.all_names.contains(n)).cloned().collect::<Vec<_>>() {
            read.note(format!("\u{201c}{n}\u{201d} (group \u{201c}{g}\u{201d}) is not in this deck: it counts 0 here"));
        }
    }
    Ok(read)
}

fn given_group(read: &DeckRead, g: &str, v: &Element) -> Result<(String, Set<String>), String> {
    let one = |e: &Element| -> Option<Result<String, String>> {
        let content = match e {
            Element::Null => "",
            Element::Primitive { content, .. } => content.as_str(),
            _ => return None,
        };
        if let Some(code) = kotlin::to_double_or_null(content).map(double_to_int) {
            let known = read.by_id(CardId(code)).or_else(|| read.host.card_by_id(code)).map(|c| c.name.clone());
            return Some(known.ok_or_else(|| format!("no card has the passcode {code} (group \u{201c}{g}\u{201d})")));
        }
        let raw = kotlin::trim(content);
        Some(read.canonical(raw).ok_or_else(|| {
            format!(
                "\u{201c}{raw}\u{201d} (group \u{201c}{g}\u{201d}) is no card in this deck or the pool{}: use full names as ygo.deck() lists them, or passcodes",
                meant(read.suggest(raw))
            )
        }))
    };
    let items = match v {
        Element::Array(items) => items.as_slice(),
        Element::Object(_) => {
            return Err(format!("groups.{g} is a list of card names, like [\"Ash Blossom & Joyous Spring\"]"));
        }
        one => std::slice::from_ref(one),
    };
    let names = items.iter().filter_map(one).collect::<Result<Vec<_>, _>>()?;
    Ok((g.to_string(), Set(distinct(names))))
}

/// A list of names from an argument: a list, or one name.
fn names_of(e: Option<&Element>) -> Vec<String> {
    let items = match e {
        Some(Element::Array(items)) => items.as_slice(),
        Some(one @ Element::Primitive { .. }) => std::slice::from_ref(one),
        _ => &[],
    };
    let name = |e: &Element| match e {
        Element::Primitive { content, .. } => Some(kotlin::trim(content).to_string()).filter(|n| !n.is_empty()),
        _ => None,
    };
    items.iter().filter_map(name).collect()
}

/// `Instruments.variant(entry, out, into, host)`: one copy of each of `out` taken out and one of each of `into` put in,
/// and the change in words.
///
/// # Errors
///
/// A name is no card's, or the deck holds none to take out.
pub fn variant(
    entry: &DeckEntry,
    out: &[String],
    into: &[String],
    host: &dyn WorldHost,
) -> Result<(DeckEntry, Vec<String>), String> {
    let mut next = entry.clone();
    let mut said = Vec::new();
    let card = |n: &str| {
        let found = host.card_named(n).or_else(|| kotlin::to_int_or_null(n).and_then(|id| host.card_by_id(id)));
        found.ok_or_else(|| format!("\u{201c}{n}\u{201d} is no card: use its full name, as search finds it"))
    };
    for n in out {
        let c = card(n)?;
        let codes = c.passcodes();
        let last = |ids: &[CardId]| ids.iter().rposition(|id| codes.contains(id));
        if let Some(i) = last(&next.deck.main) {
            next.deck.main.remove(i);
        } else if let Some(i) = last(&next.deck.extra) {
            next.deck.extra.remove(i);
        } else {
            return Err(format!("\u{201c}{}\u{201d} holds no {} to take out", entry.name, c.name));
        }
        said.push(format!("\u{2212}1 {}", c.name));
    }
    for n in into {
        let c = card(n)?;
        let part = if c.is_extra_deck() { &mut next.deck.extra } else { &mut next.deck.main };
        part.push(c.id);
        said.push(format!("+1 {}", c.name));
    }
    Ok((next, said))
}

/// `Instruments.claims(answer, most)`: each number of an answer with the words that name it, as it may be quoted.
#[must_use]
pub fn claims(answer: &Element, most: usize) -> Vec<String> {
    let mut out = Vec::new();
    walk(answer, "", most, &mut out);
    out
}

fn is_text(e: &Element) -> bool {
    matches!(e, Element::Primitive { is_string: true, .. })
}

fn walk(e: &Element, path: &str, most: usize, out: &mut Vec<String>) {
    if out.len() >= most {
        return;
    }
    let blank = kotlin::is_blank;
    match e {
        Element::Object(o) => {
            // An object's first words (a condition, a card's name) name the numbers beside it.
            let label =
                o.entries().map(|(_, v)| v).find(|v| is_text(v)).and_then(Element::content).map(|t| take(t, 48));
            let parts: Vec<String> = Some(path.to_string()).filter(|p| !blank(p)).into_iter().chain(label).collect();
            let at = parts.join(" \u{b7} ");
            for (k, v) in o.entries().filter(|(_, v)| !is_text(v)) {
                walk(v, &if blank(&at) { k.to_string() } else { format!("{at} \u{b7} {k}") }, most, out);
            }
        }
        Element::Array(items) => items.iter().for_each(|v| walk(v, path, most, out)),
        Element::Primitive { content, is_string: false } => {
            let Some(d) = kotlin::to_double_or_null(content) else { return };
            let round = f64::round_ties_even;
            // Kotlin's `d != round(d)`: not a number differs from itself.
            let differs = d.partial_cmp(&round(d)) != Some(std::cmp::Ordering::Equal);
            let v = if d.abs() < 1.0 && differs {
                pct(d)
            } else if differs {
                kotlin::double_to_string(round(d * 100.0) / 100.0)
            } else {
                double_to_long(d).to_string()
            };
            out.push(format!("{}: {v}", if blank(path) { "value" } else { path }));
        }
        _ => {}
    }
}

/// `Instruments.splitList(text)`: names at commas, never inside quotes or brackets.
#[must_use]
pub fn split_list(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    let mut depth = 0_i32;
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                continue;
            }
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(String::new());
                continue;
            }
            _ => {}
        }
        out.last_mut().expect("a name").push(c);
    }
    out.iter().map(|n| kotlin::trim(n).to_string()).filter(|n| !n.is_empty()).collect()
}

/// `Instruments.conditionsOf(args, read)`: a list, or one, else one a group, the first four, and the starters with the
/// cards that search them.
///
/// # Errors
///
/// None to guess from, too many, or one that does not read.
pub fn conditions_of(args: &Object, read: &DeckRead) -> Result<Vec<Goal>, String> {
    let given = match args.get("conditions") {
        Some(Element::Array(items)) => {
            Some(items.iter().filter_map(|e| super::world_show::content(Some(e))).map(str::to_string).collect())
        }
        _ => str_of(args, "conditions").or_else(|| str_of(args, "condition")).map(|c| vec![c.to_string()]),
    };
    let guessed = || {
        let groups = read.groups.iter().take(4).map(|(g, _)| format!("\"{g}\">=1"));
        groups.chain(starters_with_searchers(read)).collect::<Vec<String>>()
    };
    let texts: Vec<String> = match given {
        Some(texts) => texts,
        None if read.groups.is_empty() => {
            return Err(format!(
                "give conditions, like [\"Starters>=1\", \"{}\"] \u{2014} the deck has no groups to guess from",
                goals::EXAMPLE
            ));
        }
        None => guessed(),
    };
    if texts.is_empty() {
        return Err("conditions is empty: give one or more, like [\"Starters>=1\"]".to_string());
    }
    if texts.len() > 12 {
        return Err(format!("at most 12 conditions at once ({} given)", texts.len()));
    }
    texts.iter().map(|t| goals::parse(t)).collect()
}

fn starters_with_searchers(read: &DeckRead) -> Option<String> {
    let (name, members) = read.groups.iter().find(|(k, _)| kotlin::contains_ignore_case(k, "starter"))?;
    if name.contains([',', '(', ')', '"']) || read.searchers_of(&members.0).is_empty() {
        return None;
    }
    Some(format!("reach({name})>=1"))
}

/// `Instruments.pct(p)`.
#[must_use]
pub fn pct(p: f64) -> String {
    if p.is_nan() {
        return "\u{2014}".to_string();
    }
    format!("{}%", kotlin::double_to_string((p * 1000.0).round_ties_even() / 10.0))
}

/// `Instruments.points(d)`: percentage points, signed.
#[must_use]
pub fn points(d: f64) -> String {
    let v = (d * 1000.0).round_ties_even() / 10.0;
    format!("{}{}", if v > 0.0 { "+" } else { "" }, kotlin::double_to_string(v))
}

/// `Instruments.shown(id, title, kind, payload, note)`.
pub(crate) fn shown(id: &str, title: &str, kind: BoardKind, payload: String, note: &str) -> Shown {
    Shown { id: Some(id.to_string()), title: take(title, 120), kind, payload, note: take(note, 400) }
}

/// `Instruments.cardsText(groups)`: a cards board's text, each name once with its count, in brackets.
#[must_use]
pub fn cards_text(groups: &[(String, Vec<String>)]) -> String {
    let one = |(label, names): &(String, Vec<String>)| {
        let lines: Vec<String> = counted(names).iter().map(|(n, k)| format!("{k} [[{n}]]")).collect();
        format!("## {label}\n{}", lines.join("\n"))
    };
    groups.iter().map(one).collect::<Vec<_>>().join("\n")
}

/// `groupingBy { it }.eachCount()`, in the order first seen.
pub(crate) fn counted<K: PartialEq + Clone>(xs: &[K]) -> Vec<(K, i32)> {
    let mut out: Vec<(K, i32)> = Vec::new();
    for x in xs {
        match out.iter_mut().find(|(k, _)| k == x) {
            Some((_, n)) => *n += 1,
            None => out.push((x.clone(), 1)),
        }
    }
    out
}

fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b) = (units(a), units(b));
    let mut d: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut prev = d[0];
        d[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let t = d[j + 1];
            d[j + 1] = (t + 1).min(d[j] + 1).min(prev + usize::from(x != y));
            prev = t;
        }
    }
    d[b.len()]
}

/// `args.int(key)`.
pub(crate) fn int(args: &Object, key: &str) -> Option<i32> {
    number(args, key).map(double_to_int)
}

/// `args.num(key)?.toLong()`.
pub(crate) fn long(args: &Object, key: &str) -> Option<i64> {
    number(args, key).map(double_to_long)
}
