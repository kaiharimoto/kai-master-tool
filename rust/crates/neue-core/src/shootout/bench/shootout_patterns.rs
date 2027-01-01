//! `core/shootout/bench/ShootoutPatterns.kt`: which kinds of opening hand win, and what each siding plan does on the
//! hands it leaves, both read off the same fit as every card's number.

use super::deck_bench::Bench;
use super::shootout_results::{holm, p_value};
use super::shootout_run::ShootoutRun;
use super::shootout_words;
use crate::ai::take;
use crate::hand;
use crate::kotlin;
use crate::shootout::model::decks::{Decks, Pool};
use crate::shootout::model::hand::{DeckList, Hand};
use crate::shootout::model::hand_rates::{HandRates, Rate};
use crate::shootout::model::ratings::Estimate;
use crate::shootout::model::trial::Stratum;
use crate::shootout::store::shootout_log::StoredTrial;
use crate::shootout::{Thrown, double, whole};

/// `PatternFamily`: how a pattern sorts a hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternFamily {
    /// By what kind of hand it is.
    Kind,
    /// By how many of one role it opens.
    Role,
    /// By which roles it opens.
    Mix,
    /// By a classifier's class.
    Class,
}

impl PatternFamily {
    /// `name`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Kind => "KIND",
            Self::Role => "ROLE",
            Self::Mix => "MIX",
            Self::Class => "CLASS",
        }
    }
}

/// `HandPattern`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandPattern {
    /// Stable within a bench.
    pub key: String,
    /// Its family.
    pub family: PatternFamily,
    /// As the screen says it.
    pub words: String,
}

/// `PatternCell`: a pattern's numbers in one stratum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PatternCell {
    /// The win rate over its hands.
    pub rate: Estimate,
    /// That less the stratum's.
    pub lift: Estimate,
    /// How often the opening five of a real hand are one.
    pub share: f64,
    /// The kept hands showing one.
    pub trials: usize,
}

/// `PatternRow`.
#[derive(Debug, Clone, PartialEq)]
pub struct PatternRow {
    /// The pattern.
    pub pattern: HandPattern,
    /// Its numbers where it is common enough, and not nearly every hand.
    pub cells: Vec<(Stratum, PatternCell)>,
    /// How often the opening five of a real hand are one, in every stratum read.
    pub shares: Vec<(Stratum, f64)>,
}

impl PatternRow {
    /// `cells[stratum]`.
    #[must_use]
    pub fn cell(&self, stratum: Stratum) -> Option<&PatternCell> {
        self.cells.iter().find(|(s, _)| *s == stratum).map(|(_, c)| c)
    }
}

/// `PlanResult`: a siding plan's worth in one sided stratum, none where the plan changes no Main Deck card.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanResult {
    /// The stratum.
    pub stratum: Stratum,
    /// Your plan's hands less game one's deck, against their sided deck.
    pub yours: Option<Estimate>,
    /// Against their sided deck less against game one's, yours sided.
    pub theirs: Option<Estimate>,
    /// What your plan moves.
    pub your_cards: Vec<i32>,
    /// What theirs moves.
    pub their_cards: Vec<i32>,
    /// The kept hands behind yours.
    pub your_trials: usize,
    /// Behind theirs.
    pub their_trials: usize,
}

const KIND: &str = "kind";
const ROLE: &str = "role";
const MIX: &str = "mix";
const CLASS: &str = "cls";

/// `PatternSorter`: sorts hands into patterns for one bench, `classes` a classifier's, each opening five to a class.
pub struct PatternSorter<'b, 'c> {
    bench: &'b Bench<'c>,
    classes: &'b [(String, String)],
    starter: Vec<bool>,
    interaction: Vec<bool>,
}

impl<'b, 'c> PatternSorter<'b, 'c> {
    /// `PatternSorter(bench, classes)`.
    #[must_use]
    pub fn new(bench: &'b Bench<'c>, classes: &'b [(String, String)]) -> Self {
        Self {
            bench,
            classes,
            starter: bench.own.iter().map(|c| bench.kinds.starters.contains(c)).collect(),
            interaction: bench.theirs.iter().map(|c| bench.kinds.interaction.contains(c)).collect(),
        }
    }

    /// `roleful`: the deck's groups make more than one role.
    #[must_use]
    pub fn roleful(&self) -> bool {
        self.bench.role_names.len() > 1
    }

    /// `keys(hand, opp)`: by the opening five, against theirs (their sixth on your turn never counts).
    #[must_use]
    pub fn keys(&self, hand: &Hand, opponent: Option<&Hand>) -> Vec<String> {
        let holds = opponent.map(|o| o.cards().iter().any(|c| o.opened(*c) > 0 && self.interaction[*c]));
        self.keys_with(hand, if self.bench.alone() { None } else { holds })
    }

    /// `keysWith(hand, interaction)`.
    #[must_use]
    pub fn keys_with(&self, hand: &Hand, interaction: Option<bool>) -> Vec<String> {
        let mut counts = vec![0; self.bench.role_names.len()];
        let mut starts = false;
        for c in hand.cards().iter().filter(|c| hand.opened(**c) > 0) {
            counts[self.bench.role(*c)] += hand.opened(*c);
            starts |= self.starter[*c];
        }
        let mut out = vec![kind_key(starts, interaction)];
        if self.roleful() {
            out.extend(counts.iter().enumerate().map(|(r, n)| role_key(r, *n)));
            let held: Vec<usize> = (0..counts.len()).filter(|r| counts[*r] > 0).collect();
            out.push(mix_key(&held));
        }
        if !self.classes.is_empty() {
            let key = hand_key(self.bench, hand);
            out.extend(self.classes.iter().find(|(k, _)| *k == key).map(|(_, class)| class_key(class)));
        }
        out
    }

    /// `keysOf(t)`: every pattern a kept trial shows, either hand of a comparison's.
    #[must_use]
    pub fn keys_of(&self, t: &StoredTrial) -> Vec<String> {
        let interaction = self.bench.kind_of_trial(t).filter(|_| !self.bench.alone()).and_then(|k| k.interaction);
        let mut out: Vec<String> = Vec::new();
        for hand in t.dealt().into_iter().filter_map(|(ids, sixth)| self.bench.hand(ids, sixth)) {
            for key in self.keys_with(&hand, interaction) {
                if !out.contains(&key) {
                    out.push(key);
                }
            }
        }
        out
    }

    /// `matches(t, key, stratum)`.
    #[must_use]
    pub fn matches(&self, t: &StoredTrial, key: &str, stratum: Stratum) -> bool {
        t.stratum == stratum.name() && self.keys_of(t).iter().any(|k| k == key)
    }

    /// `pattern(key)`: its words; none for no key of this bench's.
    #[must_use]
    pub fn pattern(&self, key: &str) -> Option<HandPattern> {
        let mut parts = key.split(':');
        let family = parts.next()?;
        let first = parts.next()?;
        let role = |r: &str| {
            let at = usize::try_from(kotlin::to_int_or_null(r)?).ok()?;
            self.bench.role_names.get(at)
        };
        let (family, words) = match family {
            KIND => {
                let mut bits = first.split('·');
                let starts = bits.next() == Some("starter");
                let interaction = match bits.next() {
                    Some("interaction") => Some(true),
                    Some("clear") => Some(false),
                    _ => None,
                };
                (PatternFamily::Kind, kind_words(starts, interaction))
            }
            ROLE => {
                kotlin::to_int_or_null(first)?;
                let count = match kotlin::to_int_or_null(parts.next()?)? {
                    0 => "none",
                    1 => "one",
                    _ => "two or more",
                };
                (PatternFamily::Role, format!("{}: {count}", role(first)?))
            }
            CLASS if !kotlin::is_blank(first) => (PatternFamily::Class, format!("Ai's code: {first}")),
            MIX => {
                let names: Vec<&str> = first.split(',').filter_map(role).map(String::as_str).collect();
                (PatternFamily::Mix, names.join(" + "))
            }
            _ => return None,
        };
        Some(HandPattern { key: key.to_string(), family, words })
    }

    /// How often the opening five of a deal in `stratum` are `key`, exactly; none for a classifier's class, which only dealt hands tell, and where
    /// five cannot be dealt. What is rated is the five, and the card drawn for the turn apart, so this is of the five too (B1799).
    fn share(&self, key: &str, stratum: Stratum) -> Option<f64> {
        let decks = &self.bench.decks;
        let own = decks.own(stratum).ok()?;
        let held = |is: &dyn Fn(usize) -> bool| (0..own.universe()).filter(|c| is(*c)).map(|c| own.get(c)).sum::<i32>();
        let (family, rest) = key.split_once(':')?;
        match family {
            KIND => {
                let none = no_copy(held(&|c| self.starter[c]), own.size())?;
                let starts = if rest.starts_with("starter") { 1.0 - none } else { none };
                let Some((_, theirs)) = rest.split_once('·') else { return Some(starts) };
                let deck = decks.theirs(stratum)?;
                let stops = (0..deck.universe()).filter(|c| self.interaction[*c]).map(|c| deck.get(c)).sum();
                let clear = no_copy(stops, deck.size())?;
                Some(starts * if theirs == "interaction" { 1.0 - clear } else { clear })
            }
            ROLE => {
                let (role, count) = rest.split_once(':')?;
                let role = usize::try_from(kotlin::to_int_or_null(role)?).ok()?;
                let of = held(&|c| self.bench.role(c) == role);
                let exactly = |n: i32| {
                    let all = hand::binomial(own.size(), Hand::OPENING);
                    (all > 0.0)
                        .then(|| hand::binomial(of, n) * hand::binomial(own.size() - of, Hand::OPENING - n) / all)
                };
                let (none, one) = (exactly(0)?, exactly(1)?);
                Some(match count {
                    "0" => none,
                    "1" => one,
                    _ => 1.0 - none - one,
                })
            }
            MIX => {
                let roles: Vec<usize> =
                    rest.split(',').filter_map(|r| usize::try_from(kotlin::to_int_or_null(r)?).ok()).collect();
                let sizes: Vec<i32> = roles.iter().map(|r| held(&|c| self.bench.role(c) == *r)).collect();
                // Every one of them and no other: the fives of these roles alone, less those that want one of them, and so on.
                let mut sum = 0.0;
                for some in 0_u32..1 << sizes.len() {
                    let in_it = |i: &usize| some >> i & 1 == 1;
                    let cards: i32 = (0..sizes.len()).filter(in_it).map(|i| sizes[i]).sum();
                    let apart = (0..sizes.len()).filter(|i| !in_it(i)).count() % 2 == 1;
                    let ways = hand::binomial(cards, Hand::OPENING);
                    sum += if apart { -ways } else { ways };
                }
                let all = hand::binomial(own.size(), Hand::OPENING);
                (all > 0.0).then(|| (sum / all).max(0.0))
            }
            _ => None,
        }
    }

    /// `kinds()`: a starter first, interaction from them after none.
    #[must_use]
    pub fn kinds(&self) -> Vec<String> {
        let last: &[Option<bool>] = if self.bench.alone() { &[None] } else { &[Some(false), Some(true)] };
        [true, false].iter().flat_map(|starts| last.iter().map(|i| kind_key(*starts, *i))).collect()
    }

    /// `roleCounts()`: the groups' order, none to two or more.
    #[must_use]
    pub fn role_counts(&self) -> Vec<String> {
        if !self.roleful() {
            return Vec::new();
        }
        (0..self.bench.role_names.len()).flat_map(|r| (0..=2).map(move |n| role_key(r, n))).collect()
    }

    /// `classKeys()`: in the order of the classes' names.
    #[must_use]
    pub fn class_keys(&self) -> Vec<String> {
        let mut names: Vec<&str> = Vec::new();
        for (_, class) in self.classes {
            if !names.contains(&class.as_str()) {
                names.push(class);
            }
        }
        names.sort_by(|a, b| kotlin::compare(a, b));
        names.into_iter().map(class_key).collect()
    }
}

/// The chance that an opening five has none of `of` cards of a deck of `size`.
fn no_copy(of: i32, size: i32) -> Option<f64> {
    let all = hand::binomial(size, Hand::OPENING);
    (all > 0.0).then(|| hand::binomial(size - of, Hand::OPENING) / all)
}

/// `classKey(name)`: cut clean of the key's separators.
fn class_key(name: &str) -> String {
    format!("{CLASS}:{}", take(kotlin::trim(&name.replace(':', " ")), 40))
}

/// `handKey(bench, hand)`: an opening five as a classifier is shown it, never the turn's draw.
#[must_use]
pub fn hand_key(bench: &Bench<'_>, hand: &Hand) -> String {
    let mut ids: Vec<i32> = Vec::new();
    for c in hand.cards() {
        ids.extend((0..hand.opened(*c)).map(|_| bench.own[*c]));
    }
    ids.sort_unstable();
    ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}

fn kind_key(starts: bool, interaction: Option<bool>) -> String {
    let end = match interaction {
        Some(true) => "·interaction",
        Some(false) => "·clear",
        None => "",
    };
    format!("{KIND}:{}{end}", if starts { "starter" } else { "none" })
}

fn role_key(role: usize, count: i32) -> String {
    format!("{ROLE}:{role}:{}", count.min(2))
}

fn mix_key(roles: &[usize]) -> String {
    let each: Vec<String> = roles.iter().map(ToString::to_string).collect();
    format!("{MIX}:{}", each.join(","))
}

fn kind_words(starts: bool, interaction: Option<bool>) -> String {
    let end = match interaction {
        Some(true) => ", interaction from them",
        Some(false) => ", no interaction from them",
        None => "",
    };
    format!("{}{end}", if starts { "With a starter" } else { "No starter" })
}

/// `ShootoutPatterns.POOL`: hands dealt a stratum.
pub const POOL: usize = 4000;
/// `MIN_SHARE`: a pattern rarer than this, or commoner than all but this, has no cell.
pub const MIN_SHARE: f64 = 0.03;
/// `MIXES`: at most this many mixes of roles.
pub const MIXES: usize = 6;
/// `MIN_LIFT`: a smaller lift, in points, is never called however sure.
pub const MIN_LIFT: f64 = 3.0;

const SEED: i64 = 0x5A4D2;

fn seed(stratum: Stratum) -> i64 {
    SEED + i64::try_from(stratum.ordinal()).expect("six strata")
}

/// `handsToClassify(run, trials)`: every opening five the patterns read, with its passcodes, in the order first dealt.
pub fn hands_to_classify(run: &ShootoutRun<'_, '_>, trials: &[StoredTrial]) -> Result<Vec<(String, Vec<i32>)>, Thrown> {
    let bench = run.bench;
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    let mut put = |hand: &Hand| {
        let key = hand_key(bench, hand);
        if seen.insert(key.clone()) {
            let ids = key.split(',').filter_map(kotlin::to_int_or_null).collect();
            out.push((key, ids));
        }
    };
    for stratum in &bench.strata {
        Pool::deal(&bench.decks, *stratum, POOL, seed(*stratum))?.hands.iter().for_each(&mut put);
    }
    for t in trials {
        t.dealt().into_iter().filter_map(|(ids, sixth)| bench.hand(ids, sixth)).for_each(|h| put(&h));
    }
    Ok(out)
}

/// `read(run, trials, classes)`: patterns and plans.
pub fn read(
    run: &ShootoutRun<'_, '_>,
    trials: &[StoredTrial],
    classes: &[(String, String)],
) -> Result<(Vec<PatternRow>, Vec<PlanResult>), Thrown> {
    let bench = run.bench;
    let sorter = PatternSorter::new(bench, classes);
    let rates = HandRates::new(&bench.spec);
    let mut by_stratum: Vec<(Stratum, Vec<(String, Rate)>)> = Vec::new();
    for stratum in &bench.strata {
        let pool = Pool::deal(&bench.decks, *stratum, POOL, seed(*stratum))?;
        let by = rates.sorted(&run.fit().theta, *stratum, &pool, &|h, o| sorter.keys(h, o))?;
        by_stratum.push((*stratum, by));
    }
    let shown: Vec<(&str, Vec<String>)> = trials.iter().map(|t| (t.stratum.as_str(), sorter.keys_of(t))).collect();
    Ok((rows(run, &sorter, &by_stratum, &shown), plans(run, &rates, trials)?))
}

fn rate_of<'r>(rates: &'r [(String, Rate)], key: &str) -> Option<&'r Rate> {
    rates.iter().find(|(k, _)| k == key).map(|(_, r)| r)
}

/// The rate over every hand of a pool.
fn all_of(rates: &[(String, Rate)]) -> &Rate {
    rate_of(rates, HandRates::ALL).expect("a pool of hands")
}

fn rows(
    run: &ShootoutRun<'_, '_>,
    sorter: &PatternSorter<'_, '_>,
    by_stratum: &[(Stratum, Vec<(String, Rate)>)],
    shown: &[(&str, Vec<String>)],
) -> Vec<PatternRow> {
    let share = |rates: &[(String, Rate)], key: &str| {
        let all = all_of(rates).hands;
        if all == 0 { 0.0 } else { double(rate_of(rates, key).map_or(0, |r| r.hands)) / double(all) }
    };
    let mut mixes: Vec<(String, f64)> = Vec::new();
    for key in by_stratum.iter().flat_map(|(_, rates)| rates).map(|(k, _)| k) {
        if key.starts_with("mix:")
            && !mixes.iter().any(|(k, _)| k == key)
            && by_stratum.iter().any(|(_, rates)| share(rates, key) >= MIN_SHARE)
        {
            mixes.push((key.clone(), by_stratum.iter().fold(0.0, |sum, (_, rates)| sum + share(rates, key))));
        }
    }
    mixes.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut keys = sorter.kinds();
    keys.extend(sorter.role_counts());
    keys.extend(mixes.into_iter().take(MIXES).map(|(k, _)| k));
    keys.extend(sorter.class_keys());
    let mut out = Vec::new();
    for key in keys {
        let Some(pattern) = sorter.pattern(&key) else { continue };
        let mut cells = Vec::new();
        for (stratum, rates) in by_stratum {
            let Some(rate) = rate_of(rates, &key) else { continue };
            let share = share(rates, &key);
            // Nearly every hand, like nearly none, says nothing the situation's own rate does not.
            if !(MIN_SHARE..=1.0 - MIN_SHARE).contains(&share) {
                continue;
            }
            let lift = HandRates::difference(rate, all_of(rates), run.fit(), true);
            let trials = shown.iter().filter(|(s, keys)| *s == stratum.name() && keys.contains(&key)).count();
            let share = sorter.share(&key, *stratum).unwrap_or(share);
            cells.push((*stratum, PatternCell { rate: rate.estimate(run.fit()), lift, share, trials }));
        }
        if !cells.is_empty() {
            let exact = |(s, rates): &(Stratum, Vec<(String, Rate)>)| {
                (*s, sorter.share(&key, *s).unwrap_or_else(|| share(rates, &key)))
            };
            let shares = by_stratum.iter().map(exact).collect();
            out.push(PatternRow { pattern, cells, shares });
        }
    }
    out
}

fn plans(run: &ShootoutRun<'_, '_>, rates: &HandRates<'_>, trials: &[StoredTrial]) -> Result<Vec<PlanResult>, Thrown> {
    let bench = run.bench;
    let fit = run.fit();
    let canonical = |c: i32| bench.canonical(c);
    let mut out = Vec::new();
    for stratum in bench.strata.iter().copied().filter(|s| s.sided()) {
        let game1 = if stratum.going_first() { Stratum::G1First } else { Stratum::G1Second };
        let (own_sided, own_game1) = (bench.decks.own(stratum)?, bench.decks.own(game1)?);
        let (their_sided, their_game1) = (bench.decks.theirs(stratum), bench.decks.theirs(game1));
        let rate = |own: &DeckList, theirs: Option<&DeckList>| {
            let theirs: Vec<(Stratum, DeckList)> = theirs.map(|d| (stratum, d.clone())).into_iter().collect();
            let decks = Decks::new(&[(stratum, own.clone())], &theirs);
            let pool = Pool::deal(&decks, stratum, POOL, seed(stratum) + 17)?;
            rates.all(&fit.theta, stratum, &pool)
        };
        let sided = rate(own_sided, their_sided)?;
        let your_cards = moved(own_game1, own_sided, &bench.own);
        let their_cards = match (their_game1, their_sided) {
            (Some(before), Some(after)) => moved(before, after, &bench.theirs),
            _ => Vec::new(),
        };
        let mut yours = None;
        if !your_cards.is_empty() {
            yours = Some(HandRates::difference(&sided, &rate(own_game1, their_sided)?, fit, false));
        }
        let mut theirs = None;
        if !their_cards.is_empty() {
            theirs = Some(HandRates::difference(&sided, &rate(own_sided, their_game1)?, fit, false));
        }
        let behind = |cards: &[i32], of_theirs: bool| {
            trials.iter().filter(|t| plan_shows(t, stratum, cards, of_theirs, &canonical)).count()
        };
        out.push(PlanResult {
            stratum,
            yours,
            theirs,
            your_trials: behind(&your_cards, false),
            their_trials: behind(&their_cards, true),
            your_cards,
            their_cards,
        });
    }
    Ok(out)
}

/// `moved`: the cards whose copies differ between two decks over one numbering.
fn moved(a: &DeckList, b: &DeckList, numbering: &[i32]) -> Vec<i32> {
    numbering.iter().enumerate().filter(|(i, _)| a.get(*i) != b.get(*i)).map(|(_, id)| *id).collect()
}

/// `planShows(t, stratum, cards, theirs, canon)`: a kept trial stands behind a plan's number, dealt that turn in either
/// game, its hand (or the opponent's) holding a card the plan moves.
#[must_use]
pub fn plan_shows(t: &StoredTrial, stratum: Stratum, cards: &[i32], theirs: bool, canon: &dyn Fn(i32) -> i32) -> bool {
    let Some(turn) = Stratum::ENTRIES.into_iter().find(|s| s.name() == t.stratum) else { return false };
    if turn.alone() || turn.going_first() != stratum.going_first() || cards.is_empty() {
        return false;
    }
    let held = if theirs { vec![t.opponent.as_deref().unwrap_or_default()] } else { t.hands() };
    held.into_iter().flatten().any(|c| cards.contains(&canon(*c)))
}

/// `called(rows, alpha)`: the patterns the hands have called, by key and stratum: lifts clear of zero with Holm over
/// every cell, and at least [`MIN_LIFT`] points.
#[must_use]
pub fn called(rows: &[PatternRow], alpha: f64) -> Vec<(String, Stratum)> {
    let tests: Vec<(&str, Stratum, Estimate)> =
        rows.iter().flat_map(|r| r.cells.iter().map(|(s, c)| (r.pattern.key.as_str(), *s, c.lift))).collect();
    let p: Vec<f64> = tests.iter().map(|(_, _, lift)| p_value(lift)).collect();
    holm(&p, alpha)
        .into_iter()
        .zip(tests)
        .filter(|(kept, (_, _, lift))| *kept && lift.value.abs() >= MIN_LIFT)
        .map(|(_, (key, stratum, _))| (key.to_string(), stratum))
        .collect()
}

/// A rate with its range, "64% (95 %: 55 to 73)".
pub(crate) fn rate_words(e: &Estimate) -> String {
    let (low, high) = e.range95();
    format!("{}% (95 %: {} to {})", whole(e.value), whole(low), whole(high))
}

/// `PatternWords.cell(pattern, c, alone)`.
#[must_use]
pub fn cell_words(pattern: &HandPattern, c: &PatternCell, alone: bool) -> String {
    format!(
        "{}: {}, {}; {} of hands by their first five cards",
        pattern.words,
        rate_words(&c.rate),
        lift_words(c, alone),
        shootout_words::percent(c.share)
    )
}

/// `PatternWords.lift(c, alone)`: how a pattern stands against its stratum.
#[must_use]
pub fn lift_words(c: &PatternCell, alone: bool) -> String {
    let by = whole(c.lift.value).abs();
    let base = whole(c.rate.value - c.lift.value);
    let of = if alone { "the deck's" } else { "the matchup's" };
    let points = if by == 1 { "1 point".to_string() } else { format!("{by} points") };
    if by == 0 {
        format!("level with {of} {base}%")
    } else if c.lift.value > 0.0 {
        format!("{points} over {of} {base}%")
    } else {
        format!("{points} under {of} {base}%")
    }
}

/// `PatternWords.headline(rows, stratum, called, alone)`: the called patterns that win most and least.
#[must_use]
pub fn headline(rows: &[PatternRow], stratum: Stratum, called: &[(String, Stratum)], alone: bool) -> Option<String> {
    let mut best: Option<(&HandPattern, &PatternCell)> = None;
    let mut worst: Option<(&HandPattern, &PatternCell)> = None;
    for r in rows {
        let Some(c) = r.cell(stratum) else { continue };
        if !called.iter().any(|(k, s)| *k == r.pattern.key && *s == stratum) {
            continue;
        }
        let lift = c.lift.value;
        if lift > 0.0 && best.is_none_or(|(_, b)| lift > b.lift.value) {
            best = Some((&r.pattern, c));
        }
        if lift < 0.0 && worst.is_none_or(|(_, w)| lift < w.lift.value) {
            worst = Some((&r.pattern, c));
        }
    }
    let said = |what: &str, (p, c): (&HandPattern, &PatternCell)| {
        format!("{what}: {}, {}%, {}", p.words, whole(c.rate.value), lift_words(c, alone))
    };
    let parts: Vec<String> =
        best.map(|b| said("wins most", b)).into_iter().chain(worst.map(|w| said("wins least", w))).collect();
    (!parts.is_empty()).then(|| format!("{} — {}.", shootout_words::stratum(stratum), parts.join("; ")))
}

/// `PatternWords.plan(p, opponent)`: a plan's two numbers, a sentence each.
#[must_use]
pub fn plan_words(p: &PlanResult, opponent: &str) -> Vec<String> {
    let place = shootout_words::place(p.stratum);
    let turn = place.strip_prefix("after siding, ").unwrap_or(place);
    let yours = p.yours.map(|e| {
        let range = shootout_words::range(&e);
        format!("Your plan {turn}: {range} on the hands it leaves you, against keeping game one's deck")
    });
    let theirs = p.theirs.map(|e| {
        let range = shootout_words::range(&e);
        format!("{opponent}'s plan, you {turn}: {range} on your win rate, against their game one's deck")
    });
    yours.into_iter().chain(theirs).collect()
}

/// `PatternWords.describe(rows, plans, strata, alone, opponent)`: everything in words, for Ai.
#[must_use]
pub fn describe(
    rows: &[PatternRow],
    plans: &[PlanResult],
    strata: &[Stratum],
    alone: bool,
    opponent: Option<&str>,
) -> String {
    let called = called(rows, super::shootout_results::CALL_ALPHA);
    let mut out: Vec<String> = strata.iter().filter_map(|s| headline(rows, *s, &called, alone)).collect();
    if let Some(opponent) = opponent {
        out.extend(plans.iter().flat_map(|p| plan_words(p, opponent)));
    }
    let lines: Vec<String> = out.into_iter().map(|line| format!("- {line}")).collect();
    kotlin::trim(&lines.join("\n")).to_string()
}
