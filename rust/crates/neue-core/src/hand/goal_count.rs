//! `core/hand/GoalCount.kt`: a deck's questions counted exactly, going first and going second, its asks and its
//! condition together. What searches what, read off the cards' text, is handed in ([`Searchers`]).
//!
//! Parity lane: `goal-count`.

use crate::ai::distinct;
use crate::deck::deck_groups::DeckGroups;
use crate::hand::hand_goal::{self, Ask, HandGoal};
use crate::hand::look::{self, Place};
use crate::hand::name_list::{self, LongName};
use crate::kotlin;
use crate::model::card::CardId;
use crate::world::goals;
use crate::world::hand_math::{Bound, HandCounter, MAX_SETS};

/// `GoalCount.UNGROUPED`: the word for cards in no group.
pub const UNGROUPED: &str = "Ungrouped";

/// How a look is written.
const LOOK_EXAMPLE: &str = "next(3, Traps)>=1 or next(3 after 1, Traps)>=1";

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

/// What a clause counts, where, and between which counts.
type Asked = (Word, Place, (i32, i32));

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
    /// Each card's sets, and the clauses, for a goal that looks past the hand.
    looks: Option<(Vec<u64>, Vec<Vec<look::Clause>>)>,
    /// The cards named that the deck has none of.
    absent: Vec<String>,
}

impl Counted {
    fn of(goal: &HandGoal, over: Over) -> Result<Self, String> {
        let grouped = |(group, ask): &(String, Ask)| Some((Word::Group(group.clone()), Place::Hand, range(*ask)?));
        let asks: Vec<Asked> = goal.asks.iter().filter_map(grouped).collect();
        let alternatives: Vec<Vec<Asked>> = if kotlin::is_blank(&goal.condition) {
            vec![Vec::new()]
        } else {
            let read = goals::parse(&goal.condition)?;
            let named = |c: goals::Clause| {
                let (place, word) = next(&c.word).unwrap_or((Place::Hand, &c.word));
                (Word::Named(word.to_string()), place, (c.min, c.max))
            };
            read.any.into_iter().map(|all| all.into_iter().map(named).collect()).collect()
        };
        let mut words: Vec<&Word> = Vec::new();
        for (w, _, _) in asks.iter().chain(alternatives.iter().flatten()) {
            if !words.contains(&w) {
                words.push(w);
            }
        }
        let mut absent = Vec::new();
        let sets = words.iter().map(|w| members(w, over, &mut absent)).collect::<Result<Vec<_>, _>>()?;
        if sets.len() > MAX_SETS {
            return Err(format!("at most {MAX_SETS} groups and cards at once"));
        }
        let set = |w: &Word| words.iter().position(|x| *x == w).expect("a word counted");
        let bound = |(w, _, (min, max)): &Asked| Bound { set: set(w), min: *min, max: *max };
        let looks = asks.iter().chain(alternatives.iter().flatten()).any(|(_, place, _)| *place != Place::Hand);
        let looks = looks.then(|| {
            let sets_of = |c: &CardId| sets.iter().rev().fold(0, |all, s| all << 1 | u64::from(s.contains(c)));
            let clause =
                |(w, place, (min, max)): &Asked| look::Clause { place: *place, set: set(w), min: *min, max: *max };
            let clauses = alternatives.iter().map(|alt| asks.iter().chain(alt).map(clause).collect()).collect();
            (over.main.iter().map(sets_of).collect(), clauses)
        });
        let branches = alternatives.iter().map(|alt| asks.iter().chain(alt).map(bound).collect()).collect();
        let said = |ids: &[CardId]| ids.iter().map(|id| id.0.to_string()).collect::<Vec<_>>();
        let counter = HandCounter::of(&said(over.main), &sets.iter().map(|s| said(s)).collect::<Vec<_>>());
        Ok(Self { counter, branches, looks, absent })
    }

    fn at(&self, hand: i32) -> Result<f64, String> {
        if let Some((deck, clauses)) = &self.looks {
            return look::probability(deck, clauses, hand);
        }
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
        Word::Named(text) => {
            // `reach(…)` nests as a list does, and is no list.
            name_list::not_too_deep(text)?;
            members_named(text, over, absent)
        }
    }
}

/// What is between the brackets of `word (…)`, a pattern Kotlin reads with `^word\s*\((.*)\)$`, case ignored.
fn inside<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let head = text.get(..word.len()).filter(|h| h.eq_ignore_ascii_case(word))?;
    let rest = text[head.len()..].trim_start_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r']).strip_prefix('(')?;
    let rest = rest.strip_suffix('\u{85}').unwrap_or(rest).strip_suffix(')')?;
    (!rest.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])).then_some(rest)
}

/// The place and the word of `next(3, …)` or `next(3 after 1, …)`; none for any other word.
pub(crate) fn next(text: &str) -> Option<(Place, &str)> {
    let (head, word) = inside(kotlin::trim(text), "next")?.split_once(',')?;
    let head = kotlin::lowercase(head);
    let mut said = head.split_ascii_whitespace();
    let count = |n: &str| n.bytes().all(|b| b.is_ascii_digit()).then(|| n.parse::<i32>().ok()).flatten();
    let cards = count(said.next()?).filter(|n| *n > 0)?;
    let after = match (said.next(), said.next(), said.next()) {
        (None, ..) => 0,
        (Some("after"), Some(n), None) => count(n)?,
        _ => return None,
    };
    // The name after the comma may stand in quotes, as it may anywhere.
    let word = kotlin::trim(word);
    let bare = word.strip_prefix('"').and_then(|w| w.strip_suffix('"')).filter(|w| !w.contains('"'));
    Some((Place::Next { cards, after }, kotlin::trim(bare.unwrap_or(word))))
}

/// What a name stands for: cards of the deck, or a card it has none of.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Member {
    Card(CardId),
    Absent(String),
}

/// A word's cards; what the deck has none of goes to `absent`. The deck's own names are tried first, so that a piece of one
/// of them is never taken for another card it lacks.
fn members_named(text: &str, over: Over, absent: &mut Vec<String>) -> Result<Vec<CardId>, String> {
    let here = named(text, Over { known: None, ..over });
    let read = if over.known.is_some() { here.or_else(|_| named(text, over)) } else { here }?;
    let mut cards = Vec::new();
    for member in read {
        match member {
            Member::Card(id) => cards.push(id),
            Member::Absent(name) if !absent.contains(&name) => absent.push(name),
            Member::Absent(_) => {}
        }
    }
    Ok(cards)
}

fn named(text: &str, over: Over) -> Result<Vec<Member>, String> {
    let of = |ids: Vec<CardId>| ids.into_iter().map(Member::Card).collect::<Vec<_>>();
    let Over { main, groups, .. } = over;
    let t = kotlin::trim(text);
    if let Some(list) = inside(t, "any") {
        return name_list::read(list, &long_names(over), |w| named(w.trim_matches('"'), over));
    }
    if let Some(target) = inside(t, "reach") {
        let find = over.searchers.ok_or("reach(\u{2026}) needs the cards' text, which is not read here.")?;
        let mut targets = named(target, over)?;
        let cards: Vec<CardId> =
            targets.iter().filter_map(|m| if let Member::Card(id) = m { Some(*id) } else { None }).collect();
        targets.extend(of(find(&cards).into_iter().filter(|c| main.contains(c)).collect()));
        return Ok(targets);
    }
    if kotlin::equals_ignore_case(t, UNGROUPED) {
        return Ok(of(picked(main, |c| groups.group_of(c).is_none())));
    }
    if let Some(cards) = by_name(t, over) {
        return Ok(of(cards));
    }
    if let Some(cards) = by_passcode(t, over) {
        return Ok(of(cards));
    }
    if over.known.is_some_and(|known| known(t)) {
        return Ok(vec![Member::Absent(t.to_string())]);
    }
    if inside(t, "next").is_some() {
        return Err(format!(
            "\u{201c}{t}\u{201d} is no look at the Deck: write it like {LOOK_EXAMPLE}, outside any other brackets."
        ));
    }
    let mut known: Vec<&str> = groups.ordered().iter().map(|g| g.name.as_str()).collect();
    known.push(UNGROUPED);
    Err(format!("\u{201c}{t}\u{201d} is neither a group ({}) nor a card in the Main Deck.", known.join(", ")))
}

/// The cards of the group or the card named just `t`, whatever else that name could be read as.
fn by_name(t: &str, over: Over) -> Option<Vec<CardId>> {
    let Over { main, groups, name, .. } = over;
    if let Some(g) = groups.groups.iter().find(|g| kotlin::equals_ignore_case(&g.name, t)) {
        return Some(picked(main, |c| groups.group_of(c) == Some(&g.id)));
    }
    let cards = picked(main, |c| name(c).is_some_and(|n| kotlin::equals_ignore_case(&n, t)));
    (!cards.is_empty()).then_some(cards)
}

/// The cards of the passcode `t`, by whichever artwork the deck holds; none when it is no passcode of the Main Deck.
fn by_passcode(t: &str, over: Over) -> Option<Vec<CardId>> {
    let code = t.bytes().all(|b| b.is_ascii_digit()).then(|| t.parse().ok())?.map(CardId)?;
    if !over.main.contains(&code) {
        return None;
    }
    let own = (over.name)(code);
    Some(picked(over.main, |c| c == code || own.is_some() && (over.name)(c) == own))
}

/// The groups and the Main Deck's cards whose names a list would cut at their commas. By name alone, never as a condition
/// reads a word: a name may look like a list itself.
fn long_names(over: Over) -> Vec<LongName<Member>> {
    let mut names: Vec<String> = over.groups.groups.iter().map(|g| g.name.clone()).collect();
    names.extend(over.main.iter().filter_map(|c| (over.name)(*c)));
    distinct(names)
        .iter()
        .filter_map(|n| {
            LongName::of(n, || by_name(n, over).unwrap_or_default().into_iter().map(Member::Card).collect())
        })
        .collect()
}
