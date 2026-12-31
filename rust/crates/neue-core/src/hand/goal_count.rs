//! `core/hand/GoalCount.kt`: a deck's questions counted exactly, going first and going second, its asks and its
//! condition together. What searches what, read off the cards' text, is handed in ([`Searchers`]).
//!
//! Parity lane: `goal-count`.

use crate::deck::deck_groups::DeckGroups;
use crate::hand::hand_goal::{self, Ask, HandGoal};
use crate::kotlin;
use crate::model::card::CardId;
use crate::world::goals;
use crate::world::hand_math::{Bound, HandCounter, MAX_SETS};

/// `GoalCount.UNGROUPED`: the word for cards in no group.
pub const UNGROUPED: &str = "Ungrouped";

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
    /// Whether a name is a card's that could stand in the deck: one it has none of then counts as nought copies, and [`absent`]
    /// names it, so that a question is not lost with a card's last copy (B601).
    pub known: Option<&'a dyn Fn(&str) -> bool>,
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

/// `GoalCount.absent(…)`: the cards a goal's condition names that the deck holds no copy of, as it writes them, in its order; none
/// where it does not read.
#[must_use]
pub fn absent(goal: &HandGoal, over: Over) -> Vec<String> {
    if kotlin::is_blank(&goal.condition) {
        return Vec::new();
    }
    Counted::of(goal, Over { searchers: None, ..over }).map(|counted| counted.absent).unwrap_or_default()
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
    /// The cards named that the deck has none of.
    absent: Vec<String>,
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
        let mut absent = Vec::new();
        let sets = words.iter().map(|w| members(w, over, &mut absent)).collect::<Result<Vec<_>, _>>()?;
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
        Ok(Self { counter, branches, absent })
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

fn members(word: &Word, over: Over, absent: &mut Vec<String>) -> Result<Vec<CardId>, String> {
    let groups = over.groups;
    match word {
        Word::Group(id) if id == hand_goal::UNGROUPED => Ok(picked(over.main, |c| groups.group_of(c).is_none())),
        Word::Group(id) => Ok(picked(over.main, |c| groups.group_of(c) == Some(id))),
        Word::Named(text) => named(text, over, absent),
    }
}

/// What is between the brackets of `word (…)`, a pattern Kotlin reads with `^word\s*\((.*)\)$`, case ignored.
pub(super) fn inside<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let head = text.get(..word.len()).filter(|h| h.eq_ignore_ascii_case(word))?;
    let rest = text[head.len()..].trim_start_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r']).strip_prefix('(')?;
    let rest = rest.strip_suffix('\u{85}').unwrap_or(rest).strip_suffix(')')?;
    (!rest.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])).then_some(rest)
}

pub(super) fn named(text: &str, over: Over, absent: &mut Vec<String>) -> Result<Vec<CardId>, String> {
    let Over { main, groups, name, .. } = over;
    let t = kotlin::trim(text);
    if let Some(list) = inside(t, "any") {
        let mut all = Vec::new();
        let is = |w: &str| {
            groups.groups.iter().any(|g| kotlin::equals_ignore_case(&g.name, w))
                || main.iter().any(|c| name(*c).is_some_and(|n| kotlin::equals_ignore_case(&n, w)))
                || over.known.is_some_and(|known| known(w))
        };
        for one in goals::listed(list, &is) {
            all.extend(named(&one, over, absent)?);
        }
        return Ok(all);
    }
    if let Some(target) = inside(t, "reach") {
        let find = over.searchers.ok_or("reach(\u{2026}) needs the cards' text, which is not read here.")?;
        let mut targets = named(target, over, absent)?;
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
    // A passcode is its card, whichever printing the deck has of it.
    let code = kotlin::to_int(t).ok().filter(|_| t.bytes().all(|b| b.is_ascii_digit())).and_then(|n| name(CardId(n)));
    let t = code.as_deref().unwrap_or(t);
    let cards = picked(main, |c| name(c).is_some_and(|n| kotlin::equals_ignore_case(&n, t)));
    if !cards.is_empty() {
        return Ok(cards);
    }
    if over.known.is_some_and(|known| known(t)) {
        if !absent.iter().any(|a| a == t) {
            absent.push(t.to_string());
        }
        return Ok(Vec::new());
    }
    let mut known: Vec<&str> = groups.ordered().iter().map(|g| g.name.as_str()).collect();
    known.push(UNGROUPED);
    Err(format!("\u{201c}{t}\u{201d} is neither a group ({}) nor a card in the Main Deck.", known.join(", ")))
}
