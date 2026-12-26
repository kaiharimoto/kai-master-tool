//! `core/ai/meta/FieldShares.kt`: each list's weight in the field ([`budget`]), how often a strategy tops apart from how
//! well ([`presence`]), its trend between two windows ([`trend`]) and the range of a difference of two rates
//! ([`newcombe`]).
//!
//! Parity lanes: `ai-proposals`, `field-strategies` and `field-words`.

use crate::ai::count;
use crate::ai::meta::field_builder::{self, Cards, FieldCluster, Weigh};
use crate::everywhere::pow;
use crate::kotlin;
use crate::prep::test_stats::Rate;
use crate::remote::tournament_decks::{TournamentDeck, placement_weight, size_weight};

/// `FieldShares.HALF_LIFE_DAYS`: a list's weight halves every this many days.
const HALF_LIFE_DAYS: i32 = 30;

/// `FieldShares.eventOf`: one event, its name and day, or its age when the day is unknown.
fn event_of(d: &TournamentDeck) -> String {
    let day = d.day.clone().unwrap_or_else(|| format!("~{}", d.days_ago));
    format!("{}|{day}", kotlin::lowercase(kotlin::trim(&d.event)))
}

/// `FieldShares.weigher(decks, BUDGET)` at its defaults: [`budget_at`], each list as old as it says it is.
pub fn budget(decks: &[TournamentDeck]) -> impl Fn(&TournamentDeck) -> f64 + use<> {
    budget_at(decks, HALF_LIFE_DAYS, &|d| d.days_ago)
}

/// `FieldShares.weigher(decks, BUDGET, halfLife, age)`: each event one budget by its size, shared among the lists it
/// published by placement, and a list's weight halved every `half_life` days of its `age`. A list not weighed keeps its
/// result's weight.
pub fn budget_at(
    decks: &[TournamentDeck],
    half_life: i32,
    age: &dyn Fn(&TournamentDeck) -> i32,
) -> impl Fn(&TournamentDeck) -> f64 + use<> {
    let mut events: Vec<(String, Vec<&TournamentDeck>)> = Vec::new();
    for d in decks {
        let event = event_of(d);
        match events.iter_mut().find(|(e, _)| *e == event) {
            Some((_, lists)) => lists.push(d),
            None => events.push((event, vec![d])),
        }
    }
    // The last of two lists with one number stands, as a map's put does.
    let mut weights: Vec<(i32, f64)> = Vec::new();
    for (_, lists) in events {
        let size = size_weight(lists.iter().find_map(|d| d.players));
        let sum = lists.iter().map(|d| placement_weight(&d.placement)).sum::<f64>();
        let sum = if sum > 0.0 { sum } else { 1.0 };
        for d in lists {
            let decay = pow(0.5, f64::from(age(d).max(0)) / f64::from(half_life.max(1)));
            let weight = size * placement_weight(&d.placement) / sum * decay;
            weights.retain(|(number, _)| *number != d.number);
            weights.push((d.number, weight));
        }
    }
    move |d| weights.iter().find(|(number, _)| *number == d.number).map_or_else(|| d.weight(), |(_, w)| *w)
}

/// `FieldShares.newcombe(x1, n1, x2, n2, z)`: Newcombe's method 10, the difference p2 − p1 of two independent
/// proportions, each by its Wilson limits.
#[must_use]
pub fn newcombe(x1: i32, n1: i32, x2: i32, n2: i32, z: f64) -> (f64, f64) {
    if n1 == 0 || n2 == 0 {
        return (-1.0, 1.0);
    }
    let (one, two) = (Rate { wins: x1, games: n1 }, Rate { wins: x2, games: n2 });
    let (p1, p2) = (one.pct(), two.pct());
    let ((l1, u1), (l2, u2)) = (one.wilson(z), two.wilson(z));
    let d = p2 - p1;
    let low = d - ((p2 - l2) * (p2 - l2) + (u1 - p1) * (u1 - p1)).sqrt();
    let high = d + ((u2 - p2) * (u2 - p2) + (p1 - l1) * (p1 - l1)).sqrt();
    (low.clamp(-1.0, 1.0), high.clamp(-1.0, 1.0))
}

/// `FieldShares.Weighting.words`: how each list is weighed, in words.
pub const RESULTS_WORDS: &str = "each list by its placement and its event's size, as before";
/// The same of [`budget`].
pub const BUDGET_WORDS: &str =
    "each event one budget by its size, shared among its lists by placement; newer results count more";

/// `FieldShares.Presence`: a strategy's share of the weighted results and its share of the lists, each list one.
#[derive(Debug, Clone, PartialEq)]
pub struct Presence {
    /// The strategy.
    pub name: String,
    /// Of the weighted results, 0 to 1.
    pub share: f64,
    /// Of the lists, 0 to 1.
    pub presence: f64,
    /// How many lists.
    pub lists: usize,
}

impl Presence {
    /// `conversion`: how much more it tops than it shows up.
    #[must_use]
    pub fn conversion(&self) -> f64 {
        if self.presence > 0.0 { self.share / self.presence } else { 0.0 }
    }
}

/// A sum as Kotlin's `sumOf`, from nought.
fn sum<'a>(decks: impl IntoIterator<Item = &'a TournamentDeck>, weigh: Weigh) -> f64 {
    decks.into_iter().fold(0.0, |a, d| a + weigh(d))
}

/// `FieldShares.presence(clusters, weigh)`.
#[must_use]
pub fn presence(clusters: &[FieldCluster], weigh: Weigh) -> Vec<Presence> {
    let all = || clusters.iter().flat_map(|c| &c.decks);
    let total = sum(all(), weigh);
    if total.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return Vec::new();
    }
    let lists = count(all().count());
    let one = |c: &FieldCluster| Presence {
        name: c.name.clone(),
        share: sum(&c.decks, weigh) / total,
        presence: count(c.decks.len()) / lists,
        lists: c.decks.len(),
    };
    clusters.iter().map(one).collect()
}

/// `FieldShares.shares(clusters, weigh)`: each cluster's share in whole percent, the last of two with one name.
#[must_use]
pub fn shares(clusters: &[FieldCluster], weigh: Weigh) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = Vec::new();
    for p in presence(clusters, weigh) {
        let share = crate::ai::double_to_int((p.share * 100.0).round_ties_even());
        match out.iter_mut().find(|(name, _)| *name == p.name) {
            Some((_, had)) => *had = share,
            None => out.push((p.name, share)),
        }
    }
    out
}

/// `FieldShares.TrendRow`: one strategy's lists in the older window and the newer, and how many lists each window had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrendRow {
    /// The strategy.
    pub name: String,
    /// Its lists in the older window,
    pub before: i32,
    /// of this many.
    pub before_of: i32,
    /// Its lists in the newer,
    pub after: i32,
    /// of this many.
    pub after_of: i32,
}

impl TrendRow {
    /// `was`: its presence in the older window.
    #[must_use]
    pub fn was(&self) -> f64 {
        Rate { wins: self.before, games: self.before_of }.pct()
    }

    /// `now`: in the newer.
    #[must_use]
    pub fn now(&self) -> f64 {
        Rate { wins: self.after, games: self.after_of }.pct()
    }

    /// `change`, in points.
    #[must_use]
    pub fn moved_by(&self) -> f64 {
        100.0 * (self.now() - self.was())
    }

    /// `range`: the change's 95 % range, in points.
    #[must_use]
    pub fn range(&self) -> (f64, f64) {
        let (low, high) = newcombe(self.before, self.before_of, self.after, self.after_of, 1.96);
        (100.0 * low, 100.0 * high)
    }

    /// `moved`: whether the range leaves nought.
    #[must_use]
    pub fn moved(&self) -> bool {
        let (low, high) = self.range();
        low > 0.0 || high < 0.0
    }
}

/// `FieldShares.Trend`: the trend between two windows, and the banlist days that fall between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trend {
    /// Each strategy, the most present now first.
    pub rows: Vec<TrendRow>,
    /// The banlists' days, marked and never explained.
    pub banlists: Vec<String>,
}

/// `FieldShares.trend(older, newer, cards, top, banlistDays)`: both windows clustered together, so a strategy is the same
/// one in both.
#[must_use]
pub fn trend(
    older: &[TournamentDeck],
    newer: &[TournamentDeck],
    cards: Cards,
    top: usize,
    banlist_days: &[String],
) -> Trend {
    let whole = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let clusters = field_builder::build(&[older, newer].concat(), top, cards, &TournamentDeck::weight);
    let row = |c: &FieldCluster| {
        let of = |window: &[TournamentDeck]| {
            whole(c.decks.iter().filter(|d| window.iter().any(|w| w.number == d.number)).count())
        };
        TrendRow {
            name: c.name.clone(),
            before: of(older),
            before_of: whole(older.len()),
            after: of(newer),
            after_of: whole(newer.len()),
        }
    };
    let mut rows: Vec<TrendRow> = clusters.iter().map(row).collect();
    rows.sort_by(|a, b| b.now().total_cmp(&a.now()));
    let last =
        |window: &[TournamentDeck]| window.iter().filter_map(|d| d.day.clone()).max_by(|a, b| kotlin::compare(a, b));
    let mut banlists = Vec::new();
    if let (Some(from), Some(to)) = (last(older), last(newer)) {
        let between = |day: &&String| kotlin::compare(day, &from).is_gt() && kotlin::compare(day, &to).is_le();
        banlists = banlist_days.iter().filter(between).cloned().collect();
        banlists.sort_by(|a, b| kotlin::compare(a, b));
    }
    Trend { rows, banlists }
}
