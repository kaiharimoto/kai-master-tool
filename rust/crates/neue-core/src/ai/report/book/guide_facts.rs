//! `core/ai/report/book/GuideFacts.kt`: the numbers a reader's guide draws, worked out rather than written. Ai writes
//! the words; the arithmetic is the app's, exact, in whole hands.
//!
//! Parity lane: `guide-facts`.

use super::guide_book::{Cells, GuideBook};
use crate::ai::long_to_double;
use crate::ai::report::reader_guide::{self, ReaderGuide};
use crate::hand;
use crate::kotlin::{self, random::Random};
use crate::layout::double_to_int;

/// A row of the printed deck: its name, and its cards, a name a copy.
pub type Row = (String, Vec<String>);

/// `Block.Cells.hasGuideLayout`: whether the block asks for the overview or explains its groups.
#[must_use]
pub fn has_guide_layout(cells: &Cells) -> bool {
    cells.overview || !cells.captions.0.is_empty()
}

/// `Block.Cells.caption(name)`: the sentence under a role or a zone, trimmed.
#[must_use]
pub fn caption(cells: &Cells, name: &str) -> String {
    cells.captions.0.iter().find(|(k, _)| k == name).map(|(_, v)| kotlin::trim(v).to_string()).unwrap_or_default()
}

/// `Block.Cells.deckRows(…)`: the rows this block shows, the live deck's when it is laid out from it.
#[must_use]
pub fn deck_rows(
    cells: &Cells,
    book: &GuideBook,
    copies: &dyn Fn(&str) -> i32,
    extra: Option<&[String]>,
    side: Option<&[String]>,
    main: Option<&[String]>,
) -> Vec<Row> {
    guide_deck_rows(book, copies, extra, side, main.filter(|_| cells.layout == "fitted" || has_guide_layout(cells)))
}

/// `guideOverviewColumns(mainSize)`.
#[must_use]
pub fn guide_overview_columns(main_size: i32) -> i32 {
    if main_size <= 40 { 10 } else { 12 }
}

/// `guideOverviewBands(rows, extra, side)`: the main deck in one band, then the zones the deck has.
#[must_use]
pub fn guide_overview_bands(rows: &[Row], extra: Option<&[String]>, side: Option<&[String]>) -> Vec<Row> {
    let zones = [extra, side].iter().filter(|z| z.is_some_and(|c| !c.is_empty())).count();
    let at = rows.len().saturating_sub(zones);
    let main: Vec<String> = rows[..at].iter().flat_map(|(_, cards)| cards.iter().cloned()).collect();
    let mut out = Vec::new();
    if !main.is_empty() {
        out.push(("Main Deck".to_string(), main));
    }
    out.extend(rows[at..].iter().cloned());
    out
}

/// `guideGroupColumns(count, compact)`: the widest filled rectangle, else as many as the group has.
#[must_use]
pub fn guide_group_columns(count: i32, compact: bool) -> i32 {
    let (most, least) = if compact { (6, 4) } else { (15, 8) };
    (least..=most).rev().find(|n| count % n == 0).unwrap_or_else(|| count.clamp(least, most))
}

/// Cards of one name beside the first copy of it.
fn together(cards: &[String]) -> Vec<String> {
    counted(cards)
        .into_iter()
        .flat_map(|(name, n)| std::iter::repeat_n(name, usize::try_from(n).unwrap_or(0)))
        .collect()
}

/// `guideDeckRows(…)`: the same printed rows for every reader: the roles in their order when they cover the live deck
/// exactly, otherwise the deck as it is.
#[must_use]
pub(crate) fn guide_deck_rows(
    book: &GuideBook,
    copies: &dyn Fn(&str) -> i32,
    extra: Option<&[String]>,
    side: Option<&[String]>,
    fitted_main: Option<&[String]>,
) -> Vec<Row> {
    let roles: Vec<Row> = book
        .roles
        .iter()
        .map(|role| {
            let cards = role.cards.iter().flat_map(|rc| {
                let live = copies(&rc.card);
                let n = if live > 0 { live } else { rc.copies.max(1) };
                std::iter::repeat_n(rc.card.clone(), usize::try_from(n).unwrap_or(0))
            });
            (role.name.clone(), cards.collect())
        })
        .collect();
    let same_counts = |fitted: &[String]| {
        let all: Vec<String> = roles.iter().flat_map(|(_, cards)| cards.iter().cloned()).collect();
        let (a, b) = (counted(&all), counted(fitted));
        a.len() == b.len() && a.iter().all(|x| b.contains(x))
    };
    let mut rows = match fitted_main {
        Some(fitted) if !same_counts(fitted) => vec![("Main Deck".to_string(), fitted.to_vec())],
        _ => roles,
    };
    rows.extend(extra.map(|c| ("Extra Deck".to_string(), together(c))));
    rows.extend(side.map(|c| ("Side Deck".to_string(), together(c))));
    rows.retain(|(_, cards)| !cards.is_empty());
    rows
}

/// `GuideFacts.Fill`: how a role's cells are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    /// Solid ink.
    Solid,
    /// Hatched.
    Hatch,
    /// Outlined.
    Outline,
    /// Crossed.
    Cross,
    /// Dotted.
    Dot,
}

impl Fill {
    /// Every fill, in its declared order.
    pub(crate) const ENTRIES: [Self; 5] = [Self::Solid, Self::Hatch, Self::Outline, Self::Cross, Self::Dot];

    /// The enum's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Solid => "SOLID",
            Self::Hatch => "HATCH",
            Self::Outline => "OUTLINE",
            Self::Cross => "CROSS",
            Self::Dot => "DOT",
        }
    }
}

/// `GuideFacts.Role`: a role's count and how its cells are drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleCount {
    /// Its name.
    pub name: String,
    /// How many cards of the deck it holds.
    pub count: i32,
    /// How its cells are drawn.
    pub fill: Fill,
}

/// `GuideFacts.Verdict`: what a sample hand does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// It starts.
    Starts,
    /// It works going second only.
    Second,
    /// It does nothing.
    Brick,
}

impl Verdict {
    /// Every verdict, in its declared order.
    pub(crate) const ENTRIES: [Self; 3] = [Self::Starts, Self::Second, Self::Brick];

    /// `label`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Starts => "Starts",
            Self::Second => "Going second only",
            Self::Brick => "Brick",
        }
    }
}

/// `GuideFacts.Hand`: a sample opening hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleHand {
    /// Its cards, by role.
    pub cards: Vec<String>,
    /// What it does.
    pub verdict: Verdict,
    /// The first starter dealt in it.
    pub starter: Option<String>,
}

/// `GuideFacts.Side`: a side plan as signed counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideCount {
    /// The matchup.
    pub matchup: String,
    /// What comes in, each card once with how many.
    pub ins: Vec<(String, i32)>,
    /// What goes out.
    pub outs: Vec<(String, i32)>,
}

impl SideCount {
    /// `moved`: how many cards come in.
    #[must_use]
    pub fn moved(&self) -> i32 {
        self.ins.iter().map(|(_, n)| n).sum()
    }
}

/// `GuideFacts`.
#[derive(Debug, Clone, PartialEq)]
pub struct GuideFacts {
    /// The deck's cards.
    pub deck_size: i32,
    /// Its roles, "Other" last when a card is in none.
    pub roles: Vec<RoleCount>,
    /// The deck as role indexes, one a copy, in role order.
    pub cells: Vec<i32>,
    /// The chance to open at least one starter with five cards.
    pub start_first: f64,
    /// The same with six.
    pub start_second: f64,
    /// The chance of a five-card hand with no starter.
    pub brick: f64,
    /// Sample opening hands, one of each kind there is.
    pub hands: Vec<SampleHand>,
    /// The side plans.
    pub sides: Vec<SideCount>,
}

/// The seed `GuideFacts.of` deals its sample hands from.
pub const SEED: i64 = 711_878;

fn int(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// `GuideFacts.of(guide, seed)`.
#[must_use]
pub fn of_guide(guide: &ReaderGuide, seed: i64) -> GuideFacts {
    of(&guide.roles, None, &guide.siding, seed)
}

/// `GuideFacts.of(roles, deck, sides, seed)`: the facts of a deck known by its roles, or of `deck` read through them.
#[must_use]
pub fn of(
    roles: &[reader_guide::Role],
    deck: Option<&[String]>,
    sides: &[reader_guide::Side],
    seed: i64,
) -> GuideFacts {
    let none = int(roles.len());
    let mut role_of: Vec<(String, i32)> = Vec::new();
    for (i, r) in roles.iter().enumerate() {
        for c in &r.cards {
            let key = kotlin::lowercase(&c.card);
            if !role_of.iter().any(|(k, _)| *k == key) {
                role_of.push((key, int(i)));
            }
        }
    }
    let cards: Vec<(i32, String)> = match deck {
        Some(deck) => {
            let mut all: Vec<(i32, String)> = deck
                .iter()
                .map(|name| {
                    let key = kotlin::lowercase(name);
                    (role_of.iter().find(|(k, _)| *k == key).map_or(none, |(_, i)| *i), name.clone())
                })
                .collect();
            all.sort_by_key(|(i, _)| *i);
            all
        }
        None => roles
            .iter()
            .enumerate()
            .flat_map(|(i, r)| {
                r.cards.iter().flat_map(move |c| {
                    std::iter::repeat_n((int(i), c.card.clone()), usize::try_from(c.copies.max(1)).unwrap_or(1))
                })
            })
            .collect(),
    };
    let count = |i: i32| int(cards.iter().filter(|(at, _)| *at == i).count());
    let mut role_facts: Vec<RoleCount> = roles
        .iter()
        .enumerate()
        .map(|(i, r)| RoleCount { name: r.name.clone(), count: count(int(i)), fill: Fill::ENTRIES[i.min(4)] })
        .collect();
    let other = count(none);
    if other > 0 {
        role_facts.push(RoleCount { name: "Other".to_string(), count: other, fill: Fill::Dot });
    }
    let size = int(cards.len());
    let starters = role_facts.first().map_or(0, |r| r.count);
    let second = roles.iter().position(|r| kotlin::contains_ignore_case(&r.name, "second")).map(int);
    GuideFacts {
        deck_size: size,
        roles: role_facts,
        cells: cards.iter().map(|(i, _)| *i).collect(),
        start_first: at_least_one(starters, size, 5),
        start_second: at_least_one(starters, size, 6),
        brick: 1.0 - at_least_one(starters, size, 5),
        hands: sample_hands(&cards, second, seed),
        sides: sides
            .iter()
            .map(|s| SideCount { matchup: s.matchup.clone(), ins: counted(&s.side_in), outs: counted(&s.side_out) })
            .collect(),
    }
}

/// Up to four hundred hands dealt from one seed, the first of each verdict kept.
fn sample_hands(cards: &[(i32, String)], second: Option<i32>, seed: i64) -> Vec<SampleHand> {
    let mut random = Random::new(seed);
    let mut found: Vec<SampleHand> = Vec::new();
    if cards.len() < 5 {
        return found;
    }
    for _ in 0..400 {
        if found.len() == Verdict::ENTRIES.len() {
            break;
        }
        let mut hand: Vec<(i32, String)> = random.shuffled(cards).into_iter().take(5).collect();
        let starter = hand.iter().find(|(i, _)| *i == 0).map(|(_, name)| name.clone());
        let verdict = if starter.is_some() {
            Verdict::Starts
        } else if second.is_some_and(|s| hand.iter().any(|(i, _)| *i == s)) {
            Verdict::Second
        } else {
            Verdict::Brick
        };
        if !found.iter().any(|h| h.verdict == verdict) {
            hand.sort_by_key(|(i, _)| *i);
            found.push(SampleHand { cards: hand.into_iter().map(|(_, name)| name).collect(), verdict, starter });
        }
    }
    Verdict::ENTRIES.iter().filter_map(|v| found.iter().find(|h| h.verdict == *v).cloned()).collect()
}

/// `GuideFacts.odds(cards, deck, hand)`.
#[must_use]
pub fn odds(cards: i32, deck: i32, hand: i32) -> f64 {
    at_least_one(cards, deck, hand)
}

/// `GuideFacts.atLeastOne(copies, deck, hand)`: the chance that `hand` cards of `deck` hold at least one of `copies`.
#[must_use]
pub fn at_least_one(copies: i32, deck: i32, hand: i32) -> f64 {
    if deck <= 0 || copies <= 0 {
        return 0.0;
    }
    if hand >= deck {
        return 1.0;
    }
    1.0 - hand::binomial(deck - copies, hand) / hand::binomial(deck, hand)
}

/// `GuideFacts.percent(p)`: "74%", a half rounded to the even whole as `kotlin.math.round` does.
#[must_use]
pub fn percent(p: f64) -> String {
    format!("{}%", double_to_int((p * 100.0).round_ties_even()))
}

/// `GuideFacts.counted(names)`: each name once, with how many times it was listed, first appearance first.
#[must_use]
pub(crate) fn counted(names: &[String]) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = Vec::new();
    for name in names {
        match out.iter_mut().find(|(k, _)| k == name) {
            Some((_, n)) => *n += 1,
            None => out.push((name.clone(), 1)),
        }
    }
    out
}

/// `GuideFacts.theirTurn(line)`: how many of a line's steps happen on the opponent's turn, by its phases.
#[must_use]
pub fn their_turn(line: &reader_guide::Line) -> i32 {
    int(line.steps.iter().filter(|s| kotlin::equals_ignore_case(&crate::ai::take(&s.phase, 5), "Their")).count())
}

// ---- the textbook's numbers ------------------------------------------------------------------------------------------

/// `GuideFacts.Counted`: a chance as whole hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counted {
    /// The hands that do.
    pub favourable: i64,
    /// Every hand.
    pub total: i64,
}

impl Counted {
    /// `p`: the share.
    #[must_use]
    pub fn p(self) -> f64 {
        if self.total <= 0 { 0.0 } else { long_to_double(self.favourable) / long_to_double(self.total) }
    }
}

/// `GuideFacts.Need`: a group of `size` cards a hand must show at least `at_least` of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Need {
    /// The group's cards.
    pub size: i32,
    /// The least the hand must show.
    pub at_least: i32,
}

/// `GuideFacts.choose(n, k)`: C(n, k) exactly, a `Long`'s wrapping kept.
#[must_use]
pub fn choose(n: i32, k: i32) -> i64 {
    if k < 0 || n < 0 || k > n {
        return 0;
    }
    let kk = k.min(n - k);
    (1..=kk).fold(1_i64, |r, i| r.wrapping_mul(i64::from(n - kk + i)) / i64::from(i))
}

/// The hands with exactly `k` of `copies`.
fn ways(k: i32, copies: i32, deck: i32, hand: i32) -> i64 {
    choose(copies, k).wrapping_mul(choose(deck - copies, hand - k))
}

/// `GuideFacts.exactly(k, copies, deck, hand)`.
#[must_use]
pub fn exactly(k: i32, copies: i32, deck: i32, hand: i32) -> Counted {
    Counted { favourable: ways(k, copies, deck, hand), total: choose(deck, hand) }
}

/// `GuideFacts.atLeast(k, copies, deck, hand)`.
#[must_use]
pub fn at_least(k: i32, copies: i32, deck: i32, hand: i32) -> Counted {
    let favourable = (k.max(0)..=copies.min(hand)).fold(0_i64, |sum, j| sum.wrapping_add(ways(j, copies, deck, hand)));
    Counted { favourable, total: choose(deck, hand) }
}

/// `GuideFacts.none(copies, deck, hand)`: the hands drawn only from the rest.
#[must_use]
pub fn none(copies: i32, deck: i32, hand: i32) -> Counted {
    Counted { favourable: choose(deck - copies, hand), total: choose(deck, hand) }
}

/// `GuideFacts.distribution(copies, deck, hand)`: exactly 0, 1, 2 … of `copies`.
#[must_use]
pub fn distribution(copies: i32, deck: i32, hand: i32) -> Vec<Counted> {
    (0..=copies.min(hand)).map(|k| exactly(k, copies, deck, hand)).collect()
}

/// `GuideFacts.both(a, b, deck, hand)`: at least one of each of two groups with no card in common.
#[must_use]
pub fn both(a: i32, b: i32, deck: i32, hand: i32) -> Counted {
    let total = choose(deck, hand);
    let favourable = total
        .wrapping_sub(choose(deck - a, hand))
        .wrapping_sub(choose(deck - b, hand))
        .wrapping_add(choose(deck - a - b, hand));
    Counted { favourable, total }
}

/// `GuideFacts.all(needs, deck, hand)`: every one of `needs` at once, for groups with no card in common.
#[must_use]
pub fn all(needs: &[Need], deck: i32, hand: i32) -> Counted {
    fn visit(needs: &[Need], rest: i32, left: i32, ways: i64) -> i64 {
        let Some((n, others)) = needs.split_first() else { return ways.wrapping_mul(choose(rest, left)) };
        (n.at_least.max(0)..=n.size.min(left))
            .fold(0_i64, |sum, k| sum.wrapping_add(visit(others, rest, left - k, ways.wrapping_mul(choose(n.size, k)))))
    }
    let total = choose(deck, hand);
    let rest = deck - needs.iter().map(|n| n.size).sum::<i32>();
    if rest < 0 {
        return Counted { favourable: 0, total };
    }
    Counted { favourable: visit(needs, rest, hand, 1), total }
}

/// `GuideFacts.sensitivity(copies, deck, hand)`: at least one with a copy fewer, as many, and one more.
#[must_use]
pub fn sensitivity(copies: i32, deck: i32, hand: i32) -> Vec<(i32, Counted)> {
    [copies - 1, copies, copies + 1]
        .into_iter()
        .filter(|n| (0..=deck).contains(n))
        .map(|n| (n, at_least(1, n, deck, hand)))
        .collect()
}

/// `GuideFacts.byHand(copies, deck, from, to)`: at least one of `copies` by cards seen.
#[must_use]
pub fn by_hand(copies: i32, deck: i32, from: i32, to: i32) -> Vec<(i32, Counted)> {
    (from..=to.min(deck)).map(|hand| (hand, at_least(1, copies, deck, hand))).collect()
}

/// `GuideFacts.count(n)`: "98,280", a count with its thousands marked.
#[must_use]
pub fn count(n: i64) -> String {
    let digits: Vec<char> = n.unsigned_abs().to_string().chars().collect();
    let mut out = String::new();
    if n < 0 {
        out.push('-');
    }
    for (i, d) in digits.iter().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*d);
    }
    out
}

/// `GuideFacts.decimal(p, places)`: "0.1494", a share to so many decimals, a half to the even one.
#[must_use]
pub fn decimal(p: f64, places: usize) -> String {
    let scale = (0..places).fold(1_i64, |s, _| s * 10);
    let v = crate::ai::double_to_long((p * long_to_double(scale)).round_ties_even());
    format!("{}.{:0>places$}", v / scale, (v % scale).to_string())
}

/// `GuideFacts.WorkStep`: a line of working in the formula language and a line of words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkStep {
    /// The working.
    pub math: String,
    /// The words.
    pub words: String,
}

/// `GuideFacts.Worked`: a derivation, its result, and what the result stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkedOut {
    /// Its steps.
    pub steps: Vec<WorkStep>,
    /// Its result.
    pub value: String,
    /// What it stands for.
    pub words: String,
}

/// What `GuideFacts.worked` is asked beside its kind and the group: the deck, the hand and the second group.
#[derive(Debug, Clone, Default)]
pub struct Asked<'a> {
    /// The group's name.
    pub name: &'a str,
    /// Its cards.
    pub copies: i32,
    /// The deck's cards.
    pub deck: i32,
    /// The hand's.
    pub hand: i32,
    /// For "exactly" and "at-least", how many.
    pub k: i32,
    /// For "both", the second group's cards.
    pub other: i32,
    /// Its name.
    pub other_name: &'a str,
    /// One of the group, in words; its name's singular when none is given.
    pub one: Option<&'a str>,
}

fn step(math: String, words: String) -> WorkStep {
    WorkStep { math, words }
}

/// `GuideFacts.worked(kind, …)`: a derivation the app writes whole, or none when it cannot be made.
#[must_use]
pub fn worked(kind: &str, a: &Asked) -> Option<WorkedOut> {
    let (copies, deck, hand, lower) = (a.copies, a.deck, a.hand, a.name);
    if deck <= 0 || copies < 0 || hand < 1 || hand > deck || copies > deck {
        return None;
    }
    let hand_words = cards_words(hand);
    let every = choose(deck, hand);
    let rest = deck - copies;
    let mut steps = vec![
        step(
            format!("D = {deck},  c = {copies}"),
            format!("The deck has {deck} cards, {copies} of them {lower}; the other {rest} are the rest."),
        ),
        step(
            format!("binom({deck}, {hand}) = {}", count(every)),
            format!("Every {hand_words} hand there is: the ways to choose {hand} of {deck} cards."),
        ),
    ];
    match kind {
        "at-least-one" | "none" => {
            let no = none(copies, deck, hand);
            steps.push(step(
                format!("binom({rest}, {hand}) = {}", count(no.favourable)),
                format!("The hands made only of the {rest} other cards: no {lower} at all."),
            ));
            steps.push(step(
                format!("frac({}, {}) = {}", count(no.favourable), count(every), decimal(no.p(), 4)),
                "The share of hands with none.".to_string(),
            ));
            if kind == "none" {
                let words = format!("of {hand_words} hands hold no {lower}.");
                return Some(WorkedOut { steps, value: percent(no.p()), words });
            }
            let yes = 1.0 - no.p();
            steps.push(step(
                format!("1 - {} = {}", decimal(no.p(), 4), decimal(yes, 4)),
                "Every other hand holds at least one.".to_string(),
            ));
            let one = a.one.map_or_else(|| singular(lower), ToString::to_string);
            let words = format!("of {hand_words} hands hold at least one {one}.");
            Some(WorkedOut { steps, value: percent(yes), words })
        }
        "exactly" | "at-least" => counted_out(kind, a, rest, every, steps),
        "both" => both_out(a, every, steps),
        _ => None,
    }
}

/// `worked`'s "exactly" and "at-least": the hands with each count, added together.
fn counted_out(kind: &str, a: &Asked, rest: i32, every: i64, mut steps: Vec<WorkStep>) -> Option<WorkedOut> {
    let (copies, hand, k) = (a.copies, a.hand, a.k);
    let top = copies.min(hand);
    if k < 0 || k > top {
        return None;
    }
    let last = if kind == "exactly" { k } else { top };
    let mut terms = Vec::new();
    for j in k..=last {
        let w = choose(copies, j).wrapping_mul(choose(rest, hand - j));
        steps.push(step(
            format!(
                "binom({copies}, {j}) \u{d7} binom({rest}, {}) = {} \u{d7} {} = {}",
                hand - j,
                count(choose(copies, j)),
                count(choose(rest, hand - j)),
                count(w)
            ),
            format!("Hands with exactly {j} of the {copies} and {} of the rest.", hand - j),
        ));
        terms.push(w);
    }
    let fav = terms.iter().fold(0_i64, |sum, w| sum.wrapping_add(*w));
    if terms.len() > 1 {
        let sum = terms.iter().map(|w| count(*w)).collect::<Vec<_>>().join(" + ");
        steps.push(step(format!("{sum} = {}", count(fav)), format!("Added together: every hand with at least {k}.")));
    }
    let p = long_to_double(fav) / long_to_double(every);
    steps.push(step(
        format!("frac({}, {}) = {}", count(fav), count(every), decimal(p, 4)),
        "Their share of every hand.".to_string(),
    ));
    let how = if kind == "exactly" { "exactly" } else { "at least" };
    let words = format!("of {} hands hold {how} {k}.", cards_words(hand));
    Some(WorkedOut { steps, value: percent(p), words })
}

/// `worked`'s "both": every hand, less those missing either, those missing both added back once.
fn both_out(a: &Asked, every: i64, mut steps: Vec<WorkStep>) -> Option<WorkedOut> {
    let (copies, other, deck, hand) = (a.copies, a.other, a.deck, a.hand);
    let (lower, o) = (a.name, a.other_name);
    if other <= 0 || copies + other > deck {
        return None;
    }
    let no_a = choose(deck - copies, hand);
    let no_b = choose(deck - other, hand);
    let neither = choose(deck - copies - other, hand);
    steps[0] = step(
        format!("D = {deck},  a = {copies},  b = {other}"),
        format!("The deck has {deck} cards: {copies} {lower} and {other} {o}, none of them both."),
    );
    steps.push(step(format!("binom({}, {hand}) = {}", deck - copies, count(no_a)), format!("Hands with no {lower}.")));
    steps.push(step(format!("binom({}, {hand}) = {}", deck - other, count(no_b)), format!("Hands with no {o}.")));
    steps.push(step(
        format!("binom({}, {hand}) = {}", deck - copies - other, count(neither)),
        "Hands with neither: counted in both of the last two, so added back once.".to_string(),
    ));
    let fav = every.wrapping_sub(no_a).wrapping_sub(no_b).wrapping_add(neither);
    steps.push(step(
        format!("{} - {} - {} + {} = {}", count(every), count(no_a), count(no_b), count(neither), count(fav)),
        "Every hand, less those missing either, is the hands with both.".to_string(),
    ));
    let p = long_to_double(fav) / long_to_double(every);
    steps.push(step(
        format!("frac({}, {}) = {}", count(fav), count(every), decimal(p, 4)),
        "Their share of every hand.".to_string(),
    ));
    let words = format!("of {} hands hold at least one of each.", cards_words(hand));
    Some(WorkedOut { steps, value: percent(p), words })
}

fn cards_words(hand: i32) -> String {
    match hand {
        5 => "five-card".to_string(),
        6 => "six-card".to_string(),
        7 => "seven-card".to_string(),
        8 => "eight-card".to_string(),
        n => format!("{n}-card"),
    }
}

/// `GuideFacts.singular(name)`: "starters" as "starter"; a name already singular stays.
#[must_use]
pub fn singular(name: &str) -> String {
    if let Some(stem) = name.strip_suffix("ies") {
        format!("{stem}y")
    } else if name.ends_with("ss") {
        name.to_string()
    } else {
        name.strip_suffix('s').unwrap_or(name).to_string()
    }
}
