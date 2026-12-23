//! `core/hand/GoalCount.kt`: a deck's questions counted exactly, going first and going second, its asks and its
//! condition together. What searches what, read off the cards' text, is handed in ([`Searchers`]).
//!
//! Parity lane: `goal-count`.

use crate::deck::deck_groups::DeckGroups;
use crate::hand::hand_goal::{Ask, HandGoal};
use crate::kotlin;
use crate::model::card::CardId;
use crate::world::goals;
use crate::world::hand_math::{Bound, HandCounter, MAX_SETS};

/// `HandGoal.UNGROUPED`: the id an ask names the ungrouped cards by.
const UNGROUPED_ID: &str = " ungrouped";

/// `GoalCount.UNGROUPED`: the word for cards in no group.
const UNGROUPED: &str = "Ungrouped";

/// `GoalCount.Odds`: a goal's chance going first, with five cards, and going second, with six.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Odds {
    /// `first`.
    pub first: f64,
    /// `second`.
    pub second: f64,
}

/// `GoalCount.Steps`: one copy fewer, the deck as it is, and one more.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Steps {
    /// `less`: none where there is no copy to cut.
    pub less: Option<Odds>,
    /// `now`.
    pub now: Odds,
    /// `more`.
    pub more: Odds,
}

/// The cards of a deck that search one of these, for `reach(…)`.
pub type Searchers<'a> = &'a dyn Fn(&[CardId]) -> Vec<CardId>;

/// What a question is counted over: a Main Deck, its groups, a card's name, and what searches what if it is known.
#[derive(Clone, Copy)]
pub struct Over<'a> {
    /// The Main Deck.
    pub main: &'a [CardId],
    /// Its groups.
    pub groups: &'a DeckGroups,
    /// A card's name.
    pub name: &'a dyn Fn(CardId) -> Option<String>,
    /// What searches what.
    pub searchers: Option<Searchers<'a>>,
}

/// `GoalCount.odds(goal, main, groups, name, searchers)`.
///
/// # Errors
///
/// The condition does not read, names what is neither group nor card, or is too much to count, in Kotlin's words.
pub fn odds(goal: &HandGoal, over: Over) -> Result<Odds, String> {
    let counted = Counted::of(goal, over)?;
    Ok(Odds { first: counted.at(5)?, second: counted.at(6)? })
}

/// `GoalCount.steps(goal, main, card, groups, name)`: the last copy of `card` cut, and one more put after the rest.
///
/// # Errors
///
/// As [`odds`].
pub fn steps(goal: &HandGoal, card: CardId, over: Over) -> Result<Steps, String> {
    let now = odds(goal, over)?;
    let less = match over.main.iter().rposition(|id| *id == card) {
        None => None,
        Some(i) => {
            let mut main = over.main.to_vec();
            main.remove(i);
            Some(odds(goal, Over { main: &main, ..over })?)
        }
    };
    let more: Vec<CardId> = over.main.iter().copied().chain([card]).collect();
    Ok(Steps { less, now, more: odds(goal, Over { main: &more, ..over })? })
}

/// `GoalCount.problem(…)`: why a goal's condition cannot be counted on this deck; none when it can.
#[must_use]
pub fn problem(goal: &HandGoal, over: Over) -> Option<String> {
    if kotlin::is_blank(&goal.condition) { None } else { Counted::of(goal, over).err() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Word {
    Group(String),
    Named(String),
}

/// `Ask.min` and `Ask.max`; none for one that asks nothing.
fn range(ask: Ask) -> Option<(i32, i32)> {
    const NO_CEILING: i32 = 60;
    match ask {
        Ask::Any => None,
        Ask::AtLeast1 => Some((1, NO_CEILING)),
        Ask::AtLeast2 => Some((2, NO_CEILING)),
        Ask::AtMost1 => Some((0, 1)),
        Ask::None => Some((0, 0)),
    }
}

/// `GoalCount.Counted`: the goal laid over the deck once.
struct Counted {
    counter: HandCounter,
    branches: Vec<Vec<Bound>>,
}

impl Counted {
    fn of(goal: &HandGoal, over: Over) -> Result<Self, String> {
        let asks: Vec<(Word, (i32, i32))> =
            goal.asks.iter().filter_map(|(group, ask)| Some((Word::Group(group.clone()), range(*ask)?))).collect();
        let alternatives: Vec<Vec<(Word, (i32, i32))>> = if kotlin::is_blank(&goal.condition) {
            vec![Vec::new()]
        } else {
            let read = goals::parse(&goal.condition)?;
            let named = |c: goals::Clause| (Word::Named(c.word), (c.min, c.max));
            read.any.into_iter().map(|all| all.into_iter().map(named).collect()).collect()
        };
        let mut words: Vec<&Word> = Vec::new();
        for (w, _) in asks.iter().chain(alternatives.iter().flatten()) {
            if !words.contains(&w) {
                words.push(w);
            }
        }
        let sets = words.iter().map(|w| members(w, over)).collect::<Result<Vec<_>, _>>()?;
        if sets.len() > MAX_SETS {
            return Err(format!("at most {MAX_SETS} groups and cards at once"));
        }
        let bound = |(w, (min, max)): &(Word, (i32, i32))| Bound {
            set: words.iter().position(|x| *x == w).expect("a word counted"),
            min: *min,
            max: *max,
        };
        let branches = alternatives.iter().map(|alt| asks.iter().chain(alt).map(bound).collect()).collect();
        let said = |ids: &[CardId]| ids.iter().map(|id| id.0.to_string()).collect::<Vec<_>>();
        let counter = HandCounter::of(&said(over.main), &sets.iter().map(|s| said(s)).collect::<Vec<_>>());
        Ok(Self { counter, branches })
    }

    fn at(&self, hand: i32) -> Result<f64, String> {
        if self.branches.iter().all(Vec::is_empty) {
            return Ok(1.0);
        }
        self.counter
            .probability(&self.branches, hand)
            .map_err(|_| "too many groups at once to count exactly".to_string())
    }
}

fn picked(main: &[CardId], keep: impl Fn(CardId) -> bool) -> Vec<CardId> {
    main.iter().copied().filter(|id| keep(*id)).collect()
}

fn members(word: &Word, over: Over) -> Result<Vec<CardId>, String> {
    let groups = over.groups;
    match word {
        Word::Group(id) if id == UNGROUPED_ID => Ok(picked(over.main, |c| groups.group_of(c).is_none())),
        Word::Group(id) => Ok(picked(over.main, |c| groups.group_of(c) == Some(id))),
        Word::Named(text) => named(text, over),
    }
}

/// What is between the brackets of `word (…)`, a pattern Kotlin reads with `^word\s*\((.*)\)$`, case ignored.
fn inside<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let head = text.get(..word.len()).filter(|h| h.eq_ignore_ascii_case(word))?;
    let rest = text[head.len()..].trim_start_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r']).strip_prefix('(')?;
    let rest = rest.strip_suffix('\u{85}').unwrap_or(rest).strip_suffix(')')?;
    (!rest.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])).then_some(rest)
}

fn named(text: &str, over: Over) -> Result<Vec<CardId>, String> {
    let Over { main, groups, name, .. } = over;
    let t = kotlin::trim(text);
    if let Some(list) = inside(t, "any") {
        return each_of(list, over);
    }
    if let Some(target) = inside(t, "reach") {
        let find = over.searchers.ok_or("reach(\u{2026}) needs the cards' text, which is not read here.")?;
        let mut targets = named(target, over)?;
        let found = find(&targets);
        targets.extend(found.into_iter().filter(|c| main.contains(c)));
        return Ok(targets);
    }
    if kotlin::equals_ignore_case(t, UNGROUPED) {
        return Ok(picked(main, |c| groups.group_of(c).is_none()));
    }
    if let Some(g) = groups.groups.iter().find(|g| kotlin::equals_ignore_case(&g.name, t)) {
        return Ok(picked(main, |c| groups.group_of(c) == Some(&g.id)));
    }
    let cards = picked(main, |c| name(c).is_some_and(|n| kotlin::equals_ignore_case(&n, t)));
    if !cards.is_empty() {
        return Ok(cards);
    }
    if let Some(cards) = by_passcode(t, over) {
        return Ok(cards);
    }
    let mut known: Vec<&str> = groups.ordered().iter().map(|g| g.name.as_str()).collect();
    known.push(UNGROUPED);
    Err(format!("\u{201c}{t}\u{201d} is neither a group ({}) nor a card in the Main Deck.", known.join(", ")))
}

/// The cards of the passcode `t`, by whichever artwork the deck holds; none when it is no passcode of the Main Deck.
fn by_passcode(t: &str, over: Over) -> Option<Vec<CardId>> {
    let code = t.bytes().all(|b| b.is_ascii_digit()).then(|| t.parse().ok())?.map(CardId)?;
    let own = (over.name)(code);
    let same = |c: CardId| c == code || own.as_ref().is_some_and(|n| (over.name)(c).as_ref() == Some(n));
    let cards = picked(over.main, same);
    (!cards.is_empty()).then_some(cards)
}

/// The names between the commas of `any(…)`. A name may hold commas of its own, so the pieces are joined into the
/// deck's names, the longest first, in a way that uses every piece; a name in quotes is never joined to its neighbours.
///
/// # Errors
///
/// No way of reading the list uses every piece: the first piece that names nothing, in [`named`]'s words.
fn each_of(list: &str, over: Over) -> Result<Vec<CardId>, String> {
    let pieces: Vec<&str> =
        kotlin::split(list, ',').map(kotlin::trim).filter(|p| !p.trim_matches('"').is_empty()).collect();
    let long = names_with_commas(over);
    // Each way on from a piece: how many pieces it takes, and its cards. The longest first.
    let ways: Vec<Vec<(usize, Vec<CardId>)>> = (0..pieces.len())
        .map(|i| {
            let joined =
                long.iter().filter(|n| written(&pieces[i..], &n.parts)).map(|n| (n.parts.len(), n.cards.clone()));
            joined.chain(named(pieces[i].trim_matches('"'), over).ok().map(|cards| (1, cards))).collect()
        })
        .collect();
    // From the last piece back: whether what is left from here can be read to its end.
    let mut reads = vec![false; pieces.len() + 1];
    reads[pieces.len()] = true;
    for i in (0..pieces.len()).rev() {
        reads[i] = ways[i].iter().any(|(n, _)| reads[i + n]);
    }
    let whole = reads[0];
    let mut all = Vec::new();
    let mut i = 0;
    while i < pieces.len() {
        match ways[i].iter().find(|(n, _)| !whole || reads[i + n]) {
            Some((n, cards)) => {
                all.extend(cards);
                i += n;
            }
            None => return named(pieces[i].trim_matches('"'), over),
        }
    }
    Ok(all)
}

/// A name of the deck with a comma in it: what is between its commas, and its cards.
struct LongName {
    parts: Vec<String>,
    cards: Vec<CardId>,
}

/// The groups' and the Main Deck's names that hold a comma, the one with the most first.
fn names_with_commas(over: Over) -> Vec<LongName> {
    let groups = over.groups.groups.iter().map(|g| g.name.clone());
    let mut names: Vec<String> = Vec::new();
    for name in groups.chain(over.main.iter().filter_map(|c| (over.name)(*c))) {
        if name.contains(',') && !names.contains(&name) {
            names.push(name);
        }
    }
    let read = |name: String| {
        let cards = named(&name, over).ok()?;
        Some(LongName { parts: kotlin::split(&name, ',').map(|p| kotlin::trim(p).to_string()).collect(), cards })
    };
    let mut long: Vec<LongName> = names.into_iter().filter_map(read).collect();
    long.sort_by_key(|n| std::cmp::Reverse(n.parts.len()));
    long
}

/// Whether `pieces` begin with a name's parts, the whole of it in quotes or none of it.
fn written(pieces: &[&str], parts: &[String]) -> bool {
    let Some(pieces) = pieces.get(..parts.len()) else { return false };
    let last = parts.len() - 1;
    let same = |quoted: bool| {
        pieces.iter().zip(parts).enumerate().all(|(i, (piece, part))| {
            let open = if quoted && i == 0 { piece.strip_prefix('"') } else { Some(*piece) };
            let bare = open.and_then(|p| if quoted && i == last { p.strip_suffix('"') } else { Some(p) });
            bare.is_some_and(|p| kotlin::equals_ignore_case(kotlin::trim(p), part))
        })
    };
    same(false) || same(true)
}
