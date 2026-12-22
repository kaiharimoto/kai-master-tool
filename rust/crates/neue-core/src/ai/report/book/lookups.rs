//! `core/ai/report/book/Lookups.kt`: tables worked out from the deck. The first is a card whose use is arithmetic on
//! what the Extra Deck holds: two Xyz Monsters of one Rank and a Fusion Monster whose Level makes a total. The other
//! finds the ways through the Deck from a card in hand to one wanted.
//!
//! Parity lane: `guide-facts`.

use super::guide_book::{Frame, Position};
use super::guide_facts;
use crate::kotlin;

/// `CardStats`: what the book knows of a card when it works something out from the deck. Handed in, never stored.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CardStats {
    /// Its frame, YGOPRODeck's `frameType`.
    pub frame: String,
    /// Its Level, or its Rank.
    pub level: Option<i32>,
    /// Its Type.
    pub race: Option<String>,
    /// Its Attribute.
    pub attribute: Option<String>,
    /// Its ATK.
    pub atk: Option<i32>,
    /// Its DEF.
    pub def: Option<i32>,
    /// How many copies the list in force lets a deck run; 3 unless said.
    pub limit: i32,
}

/// What the book is told of a card by its name.
pub type Stats<'a> = &'a dyn Fn(&str) -> Option<CardStats>;

impl CardStats {
    /// `fusion`.
    #[must_use]
    pub fn fusion(&self) -> bool {
        kotlin::contains_ignore_case(&self.frame, "fusion")
    }

    /// `xyz`.
    #[must_use]
    pub fn xyz(&self) -> bool {
        kotlin::contains_ignore_case(&self.frame, "xyz")
    }

    /// `isMonster`: by its frame, not a Spell, a Trap, a token or a skill.
    #[must_use]
    pub fn is_monster(&self) -> bool {
        !["spell", "trap", "token", "skill"].iter().any(|f| kotlin::contains_ignore_case(&self.frame, f))
    }
}

/// `Lookups.Cell`: its words and, under them, a label's; blank where nothing fits.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cell {
    /// Its words.
    pub main: String,
    /// The label's.
    pub under: String,
}

/// `Lookups.Key`: what stands behind a head, each card once with its copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// The head.
    pub head: String,
    /// Its cards.
    pub cards: Vec<(String, i32)>,
}

/// `Lookups.Table`: a worked-out table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupTable {
    /// What its rows are.
    pub rows_label: String,
    /// What its columns are.
    pub cols_label: String,
    /// The rows' heads.
    pub row_heads: Vec<String>,
    /// The columns'.
    pub col_heads: Vec<String>,
    /// A row of cells a row head.
    pub cells: Vec<Vec<Cell>>,
    /// What stands behind each head.
    pub key: Vec<Key>,
    /// How to read it.
    pub note: String,
    /// What a row with nothing in it says.
    pub none: String,
    /// What the small figure under a cell is.
    pub under: String,
}

/// `Lookups.CANNONS`.
pub const CANNONS: &str = "cannons";
/// `Lookups.SMALL_WORLD`.
pub const SMALL_WORLD: &str = "small-world";
/// `Lookups.NAMES`.
pub const NAMES: &[&str] = &[CANNONS, SMALL_WORLD];
/// `Lookups.CARD_NAME`: the card the first lookup is about, as printed.
pub const CARD_NAME: &str = "Simultaneous Equation Cannons";

/// Cards by a Level or a Rank, in the order the numbers were first met.
type ByLevel = Vec<(i32, Vec<(String, i32)>)>;

/// `Lookups.of(name, extra, stats, from, to)`: the table `name` makes, or none when it cannot make one.
#[must_use]
pub fn of(name: &str, extra: &[String], stats: Stats, from: Option<i32>, to: Option<i32>) -> Option<LookupTable> {
    if name == CANNONS { cannons(&Cannons::of(extra, stats), from, to) } else { None }
}

/// `Lookups.Cannons`: each Rank with at least two Xyz Monsters, each Level with a Fusion Monster, and the Ranks held
/// singly.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cannons {
    /// The Ranks, with the cards behind each.
    pub ranks: ByLevel,
    /// The Levels.
    pub levels: ByLevel,
    /// The Ranks with a single Xyz Monster.
    pub lone: Vec<i32>,
}

/// `Lookups.Cannons.Split`: one way a total pays a target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split {
    /// The total.
    pub n: i32,
    /// The Xyz Monsters' Rank.
    pub rank: i32,
    /// The Fusion Monster's Level.
    pub level: i32,
    /// Whether this Extra Deck holds them.
    pub paid: bool,
    /// What it lacks, in words.
    pub needs: Option<String>,
}

fn has(by: &ByLevel, n: i32) -> bool {
    by.iter().any(|(k, _)| *k == n)
}

fn behind(by: &ByLevel, n: i32) -> &[(String, i32)] {
    by.iter().find(|(k, _)| *k == n).map_or(&[], |(_, cards)| cards.as_slice())
}

fn sorted(by: &ByLevel) -> Vec<i32> {
    let mut out: Vec<i32> = by.iter().map(|(k, _)| *k).collect();
    out.sort_unstable();
    out
}

// The method's sums. A guide's file may hold any number in a hand and a card any Level, and Kotlin's sums go round.

/// The cards in both hands and on the field.
pub(crate) fn in_all(pos: &Position) -> i32 {
    let (you, them) = (&pos.you, &pos.them);
    [you.field(), them.hand, them.field()].into_iter().fold(you.hand, i32::wrapping_add)
}

/// The Level that makes a total of `n` beside two Xyz of Rank `r`.
fn made_by(n: i32, r: i32) -> i32 {
    n.wrapping_sub(r.wrapping_mul(2))
}

/// The total two Xyz of Rank `r` and a Fusion of Level `f` make.
fn total(f: i32, r: i32) -> i32 {
    f.wrapping_add(r.wrapping_mul(2))
}

/// The Rank and the Level that make a total of `n` and clear a Level or Rank `t`.
fn solution(n: i32, t: i32) -> (i32, i32) {
    (n.wrapping_sub(t), t.wrapping_mul(2).wrapping_sub(n))
}

impl Cannons {
    /// `Cannons.of(extra, stats)`.
    #[must_use]
    pub fn of(extra: &[String], stats: Stats) -> Self {
        let counted = guide_facts::counted(extra);
        let by = |wanted: &dyn Fn(&CardStats) -> bool| {
            let mut out: ByLevel = Vec::new();
            for (name, copies) in &counted {
                let Some(level) = stats(name).filter(|s| wanted(s)).and_then(|s| s.level) else { continue };
                match out.iter_mut().find(|(k, _)| *k == level) {
                    Some((_, cards)) => cards.push((name.clone(), *copies)),
                    None => out.push((level, vec![(name.clone(), *copies)])),
                }
            }
            out
        };
        let xyz = by(&CardStats::xyz);
        let held = |cards: &[(String, i32)]| cards.iter().map(|(_, n)| n).sum::<i32>();
        let lone = xyz.iter().filter(|(_, cards)| held(cards) == 1).map(|(k, _)| *k).collect();
        let ranks = xyz.into_iter().filter(|(_, cards)| held(cards) >= 2).collect();
        Self { ranks, levels: by(&CardStats::fusion), lone }
    }

    /// `splits(t)`: every total that can pay a Level or Rank `t` by the arithmetic alone, smallest first, over the
    /// Ranks (0 to 13) and Fusion Levels (1 to 12) there are.
    #[must_use]
    pub fn splits(&self, t: i32) -> Vec<Split> {
        (0..=13)
            .filter_map(|r| {
                let f = t.wrapping_sub(r);
                if !(1..=12).contains(&f) {
                    return None;
                }
                let mut needs: Vec<String> = Vec::new();
                if !has(&self.ranks, r) {
                    let xyz = if self.lone.contains(&r) { "a second" } else { "two" };
                    needs.push(format!("{xyz} Rank {r} Xyz"));
                }
                if !has(&self.levels, f) {
                    needs.push(format!("a Level {f} Fusion"));
                }
                Some(Split {
                    n: t + r,
                    rank: r,
                    level: f,
                    paid: needs.is_empty(),
                    needs: (!needs.is_empty()).then(|| format!("needs {}", needs.join(" and "))),
                })
            })
            .collect()
    }

    /// `pairs(n)`: the pairs whose total is `n`, a Rank and a Level.
    #[must_use]
    pub fn pairs(&self, n: i32) -> Vec<(i32, i32)> {
        sorted(&self.ranks).into_iter().map(|r| (r, made_by(n, r))).filter(|(_, f)| has(&self.levels, *f)).collect()
    }

    /// `solve(n, t)`: the one pair that makes `n` and clears a Level or Rank `t`.
    #[must_use]
    pub fn solve(&self, n: i32, t: i32) -> Option<(i32, i32)> {
        let (r, f) = solution(n, t);
        (has(&self.ranks, r) && has(&self.levels, f)).then_some((r, f))
    }

    /// `totals`: the smallest and largest totals the Extra Deck can answer.
    #[must_use]
    pub fn totals(&self) -> Option<(i32, i32)> {
        let (ranks, levels) = (sorted(&self.ranks), sorted(&self.levels));
        Some((total(*levels.first()?, *ranks.first()?), total(*levels.last()?, *ranks.last()?)))
    }
}

/// `Lookups.cannons(c, from, to)`: a row a total, a column a Rank, a cell the Level that makes it and what it clears.
#[must_use]
pub(crate) fn cannons(c: &Cannons, from: Option<i32>, to: Option<i32>) -> Option<LookupTable> {
    let (first, last) = c.totals()?;
    let (lo, hi) = (first.max(from.unwrap_or(first)), last.min(to.unwrap_or(last)));
    if lo > hi {
        return None;
    }
    let ranks = sorted(&c.ranks);
    let cell = |n: i32, r: i32| {
        let f = made_by(n, r);
        if has(&c.levels, f) {
            Cell { main: f.to_string(), under: format!("clears {}", f.wrapping_add(r)) }
        } else {
            Cell::default()
        }
    };
    let mut key: Vec<Key> =
        ranks.iter().map(|r| Key { head: format!("Rank {r}"), cards: behind(&c.ranks, *r).to_vec() }).collect();
    key.extend(
        sorted(&c.levels).into_iter().map(|l| Key { head: format!("Level {l}"), cards: behind(&c.levels, l).to_vec() }),
    );
    Some(LookupTable {
        rows_label: "Cards".to_string(),
        cols_label: "The Fusion's Level, by the Rank of the two Xyz".to_string(),
        row_heads: (lo..=hi).map(|n| n.to_string()).collect(),
        col_heads: ranks.iter().map(|r| format!("Rank {r}")).collect(),
        cells: (lo..=hi).map(|n| ranks.iter().map(|r| cell(n, *r)).collect()).collect(),
        key,
        note: concat!(
            "Find the cards in both hands and on the field in the first column, then read across: each Level is a Fusion to banish ",
            "with the two Xyz of its column's Rank. Under it, the Level or Rank of a face-up monster of theirs the pair can then clear. ",
            "A row that says no pair is a total this Extra Deck cannot make: the Cannons cannot resolve at it. A blank under a Rank in a ",
            "row with pairs means this Extra Deck has no Fusion of the Level that Rank would need there."
        )
        .to_string(),
        none: "No pair makes it.".to_string(),
        under: concat!(
            "Under each Level, \u{201c}clears\u{201d} gives the Level or Rank a face-up monster of theirs must have for that pair to ",
            "banish their whole field as well."
        )
        .to_string(),
    })
}

fn told(words: String, math: String) -> Frame {
    Frame { words, math, you: None, them: None, cards: Vec::new(), lit: Vec::new() }
}

/// `Lookups.cannonsFrames(c, pos, target, stats, equation)`: the method walked through one board, or none when the Extra
/// Deck has no pair for the board's total.
#[must_use]
pub fn cannons_frames(
    cannons: &Cannons,
    pos: &Position,
    target: &str,
    stats: Stats,
    equation: &str,
) -> Option<Vec<Frame>> {
    let (you, them) = (&pos.you, &pos.them);
    let n = in_all(pos);
    let pairs = cannons.pairs(n);
    let first = *pairs.first()?;
    let mut frames = vec![
        Frame {
            you: Some(you.clone()),
            them: Some(them.clone()),
            ..told(format!("The board as it stands, as [[{CARD_NAME}]] resolves."), String::new())
        },
        told(
            format!(
                "Count every card in both hands and on the field: their hand {}, their field {}, your hand {}, your field {}.",
                them.hand,
                them.field(),
                you.hand,
                you.field()
            ),
            format!("N = {} + {} + {} + {} = {n}", them.hand, them.field(), you.hand, you.field()),
        ),
    ];
    let by = if kotlin::is_blank(equation) { "Each".to_string() } else { format!("By [[#{equation}]], each") };
    let named: Vec<String> =
        pairs.iter().map(|(r, f)| format!("the two Rank {r} Xyz with a Level {f} Fusion")).collect();
    let sums: Vec<String> = pairs.iter().map(|(r, f)| format!("{f} + 2 \u{d7} {r} = {n}")).collect();
    frames.push(told(
        format!(
            "{by} pair's Fusion Level and twice its Rank make the total. Read row {n} of the table: {}.",
            named.join(", or ")
        ),
        format!("F + 2R = N\n{}", sums.join("\n")),
    ));
    let t = if kotlin::is_blank(target) { None } else { stats(target) };
    let word = if t.as_ref().is_some_and(CardStats::xyz) { "Rank" } else { "Level" };
    let level = t.and_then(|t| t.level);
    let solved = level.and_then(|l| cannons.solve(n, l));
    if let Some(l) = level {
        frames.push(match solved {
            Some((r, f)) => told(
                format!(
                    "Their [[{target}]] is {word} {l}. To clear their field as well, the pair's Rank and Level must also add to {l}: two equations, so one answer."
                ),
                format!("R = N - T = {n} - {l} = {r}\nF = 2T - N = {} - {n} = {f}", l.wrapping_mul(2)),
            ),
            None => told(
                format!(
                    "Their [[{target}]] is {word} {l}, and no pair in row {n} adds to {l}: the Cannons resolves, but cannot clear their field this time."
                ),
                format!("R = N - T = {n} - {l} = {},  F = 2T - N = {}", solution(n, l).0, solution(n, l).1),
            ),
        });
    }
    let (r, f) = solved.unwrap_or(first);
    let mut banished: Vec<String> = behind(&cannons.ranks, r)
        .iter()
        .flat_map(|(name, k)| std::iter::repeat_n(name.clone(), usize::try_from(*k).unwrap_or(0)))
        .take(2)
        .collect();
    banished.extend(behind(&cannons.levels, f).first().map(|(name, _)| name.clone()));
    frames.push(Frame {
        cards: banished.clone(),
        lit: banished,
        ..told(
            format!("Banish the two Rank {r} Xyz and the Level {f} Fusion from the Extra Deck."),
            format!("{f} + {r} + {r} = {n}"),
        )
    });
    if let (Some(_), Some(l)) = (solved, level) {
        let mut mine = you.clone();
        // `spells - CARD_NAME`: the first of them alone.
        if let Some(at) = mine.spells.iter().position(|s| s == CARD_NAME) {
            mine.spells.remove(at);
        }
        let mut theirs = them.clone();
        theirs.monsters.clear();
        theirs.spells.clear();
        frames.push(Frame {
            you: Some(mine),
            them: Some(theirs),
            ..told(
                format!(
                    "Return one Rank {r} Xyz and the Level {f} Fusion to the Extra Deck: their Rank and Level make {l}, the {word} of [[{target}]]. Every card they control is banished."
                ),
                format!("{f} + {r} = {l}"),
            )
        });
    }
    Some(frames)
}

/// `Lookups.Route`: a way to a card, revealing one in hand and choosing one from the Deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// The card revealed.
    pub reveal: String,
    /// The card chosen.
    pub bridge: String,
}

/// `Lookups.shared(a, b)`: how many of Type, Attribute, Level, ATK and DEF two monsters share.
#[must_use]
pub fn shared(a: &CardStats, b: &CardStats) -> i32 {
    let same = [
        a.race.is_some() && a.race == b.race,
        a.attribute.is_some() && a.attribute == b.attribute && a.attribute.as_deref() != Some("UNKNOWN"),
        a.level.is_some() && a.level == b.level,
        a.atk.is_some() && a.atk == b.atk,
        a.def.is_some() && a.def == b.def,
    ];
    same.iter().map(|x| i32::from(*x)).sum()
}

/// `Lookups.smallWorld(main, stats, targets)`: every way to each target from a monster in hand through one in the Deck,
/// copies counted.
#[must_use]
pub fn small_world(main: &[String], stats: Stats, targets: &[String]) -> Vec<(String, Vec<Route>)> {
    let copies = guide_facts::counted(main);
    let monsters: Vec<(&String, CardStats)> =
        copies.iter().filter_map(|(n, _)| stats(n).filter(CardStats::is_monster).map(|s| (n, s))).collect();
    let left = |name: &str, used: &[&str]| {
        let held = copies.iter().find(|(n, _)| n == name).map_or(0, |(_, k)| *k);
        held - used.iter().map(|u| i32::from(*u == name)).sum::<i32>()
    };
    targets
        .iter()
        .map(|target| {
            let Some((_, t)) = monsters.iter().find(|(n, _)| *n == target) else { return (target.clone(), Vec::new()) };
            let mut routes = Vec::new();
            for (reveal, r) in &monsters {
                for (bridge, b) in &monsters {
                    if bridge != reveal
                        && shared(r, b) == 1
                        && shared(b, t) == 1
                        && left(bridge, &[reveal]) > 0
                        && left(target, &[reveal, bridge]) > 0
                    {
                        routes.push(Route { reveal: (*reveal).clone(), bridge: (*bridge).clone() });
                    }
                }
            }
            (target.clone(), routes)
        })
        .collect()
}
