//! `core/prep/TestStats.kt`: what the test games log says, each matchup's game rates split by turn and siding, and what
//! those rates are worth as matches against the field.

use super::policy::ROUND_MINUTES;
use super::prep_model::{FIRST, REASON_BRICK, SECOND};
use super::{hundred, pct, unit};
use crate::everywhere::{exp, ln};
use crate::kotlin::{self, double_to_string};
use crate::layout::double_to_int;
use crate::shootout::{double, double_of};
use crate::stored::generated::{TestGame, WebEntry};

/// `Rate`: wins out of the decided games.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rate {
    /// Won.
    pub wins: i32,
    /// Decided.
    pub games: i32,
}

impl Rate {
    /// `NONE`.
    pub const NONE: Self = Self { wins: 0, games: 0 };

    /// `Rate(wins, games)`.
    #[must_use]
    pub const fn new(wins: i32, games: i32) -> Self {
        Self { wins, games }
    }

    /// `pct`: 0 with no games.
    #[must_use]
    pub fn pct(self) -> f64 {
        if self.games == 0 { 0.0 } else { double(self.wins) / double(self.games) }
    }

    /// `wilson(z)`: where the true rate probably lies; 0 to 1 with no games.
    #[must_use]
    pub fn wilson(self, z: f64) -> (f64, f64) {
        if self.games == 0 {
            return (0.0, 1.0);
        }
        let n = double(self.games);
        let p = self.pct();
        let z2 = z * z;
        let centre = p + z2 / (2.0 * n);
        let spread = z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt();
        let denominator = 1.0 + z2 / n;
        (unit((centre - spread) / denominator), unit((centre + spread) / denominator))
    }

    /// `+`.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self { wins: self.wins + other.wins, games: self.games + other.games }
    }

    /// The decided games among `games` that `wanted` keeps.
    pub(crate) fn of<'g>(games: impl IntoIterator<Item = &'g TestGame>, wanted: impl Fn(&TestGame) -> bool) -> Self {
        games
            .into_iter()
            .filter(|g| g.decided() && wanted(g))
            .fold(Self::NONE, |r, g| r.plus(Self::new(i32::from(g.won()), 1)))
    }
}

/// `Row`: one opponent's line in the matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Its key: a web deck's id, or its typed name.
    pub opponent: String,
    /// Its name as last logged.
    pub name: String,
    /// Going first.
    pub first: Rate,
    /// Going second.
    pub second: Rate,
    /// Game 1.
    pub pre_side: Rate,
    /// Games 2 and 3.
    pub post_side: Rate,
    /// Every game.
    pub all: Rate,
    /// The timed games' mean length.
    pub avg_minutes: Option<f64>,
    /// Game 1 going first.
    pub pre_first: Rate,
    /// Game 1 going second.
    pub pre_second: Rate,
    /// Sided, going first.
    pub post_first: Rate,
    /// Sided, going second.
    pub post_second: Rate,
}

/// `groupBy`: the groups in the order their keys first came.
pub(crate) fn grouped<'g, K: PartialEq>(
    games: impl IntoIterator<Item = &'g TestGame>,
    key: impl Fn(&'g TestGame) -> K,
) -> Vec<(K, Vec<&'g TestGame>)> {
    let mut out: Vec<(K, Vec<&TestGame>)> = Vec::new();
    for g in games {
        let k = key(g);
        match out.iter_mut().find(|(seen, _)| *seen == k) {
            Some((_, list)) => list.push(g),
            None => out.push((k, vec![g])),
        }
    }
    out
}

/// The opponent's name in the latest of `games` (the first of equals), its key when that is blank.
pub(crate) fn last_name(games: &[&TestGame], opponent: &str) -> String {
    let mut latest: Option<&TestGame> = None;
    for g in games {
        if latest.is_none_or(|l| g.at > l.at) {
            latest = Some(g);
        }
    }
    latest.map(|g| g.opponent_name.as_str()).filter(|n| !kotlin::is_blank(n)).unwrap_or(opponent).to_string()
}

/// `matrix(games, deckId)`: every opponent played, the most-played first.
#[must_use]
pub fn matrix(games: &[TestGame], deck_id: Option<&str>) -> Vec<Row> {
    let mine = games.iter().filter(|g| deck_id.is_none() || g.deck_id.as_deref() == deck_id);
    let mut rows: Vec<Row> = grouped(mine, |g| g.opponent.as_str())
        .into_iter()
        .map(|(opponent, list)| {
            let rate = |wanted: &dyn Fn(&TestGame) -> bool| Rate::of(list.iter().copied(), wanted);
            let timed: Vec<i32> = list.iter().filter_map(|g| g.minutes).collect();
            Row {
                opponent: opponent.to_string(),
                name: last_name(&list, opponent),
                first: rate(&|g| g.turn == FIRST),
                second: rate(&|g| g.turn == SECOND),
                pre_side: rate(&|g| !g.post_side()),
                post_side: rate(&TestGame::post_side),
                all: rate(&|_| true),
                avg_minutes: (!timed.is_empty())
                    .then(|| timed.iter().fold(0.0, |sum, m| sum + double(*m)) / double_of(timed.len())),
                pre_first: rate(&|g| !g.post_side() && g.turn == FIRST),
                pre_second: rate(&|g| !g.post_side() && g.turn == SECOND),
                post_first: rate(&|g| g.post_side() && g.turn == FIRST),
                post_second: rate(&|g| g.post_side() && g.turn == SECOND),
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.all
            .games
            .cmp(&a.all.games)
            .then_with(|| kotlin::compare(&kotlin::lowercase(&a.name), &kotlin::lowercase(&b.name)))
    });
    rows
}

/// The four rates a match is walked with, in the order `TestStats` returns them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rates {
    /// Game 1 going first.
    pub g1_first: f64,
    /// Game 1 going second.
    pub g1_second: f64,
    /// Sided, going first.
    pub sided_first: f64,
    /// Sided, going second.
    pub sided_second: f64,
}

impl Rates {
    /// `matchWin(pFirst, pSecond)`'s rates: game 1's and the sided games' alike.
    #[must_use]
    pub fn alike(first: f64, second: f64) -> Self {
        Self { g1_first: first, g1_second: second, sided_first: first, sided_second: second }
    }

    /// In order.
    #[must_use]
    pub fn array(self) -> [f64; 4] {
        [self.g1_first, self.g1_second, self.sided_first, self.sided_second]
    }

    /// From [`Self::array`]'s order.
    #[must_use]
    pub fn from_array(r: [f64; 4]) -> Self {
        Self { g1_first: r[0], g1_second: r[1], sided_first: r[2], sided_second: r[3] }
    }
}

/// `matchWin(…, firstChoice)`: the chance of a best of three, Game 1's turn a coin flip and the loser choosing after.
#[must_use]
pub fn match_win(r: Rates, first_choice: bool) -> f64 {
    match_win_timed(r, 3, first_choice)
}

/// `matchWinTimed(…, fits, firstChoice)`: a match not decided after `fits` games is lost (§V.B).
#[must_use]
pub fn match_win_timed(r: Rates, fits: i32, first_choice: bool) -> f64 {
    let (after_loss, after_win) =
        if first_choice { (r.sided_first, r.sided_second) } else { (r.sided_second, r.sided_first) };
    let walk = Walk { after_loss, after_win, fits };
    0.5 * walk.from(0, 0, r.g1_first) + 0.5 * walk.from(0, 0, r.g1_second)
}

struct Walk {
    after_loss: f64,
    after_win: f64,
    fits: i32,
}

impl Walk {
    /// The chance of the match from `won` and `lost`, the next game at `p`.
    fn from(&self, won: i32, lost: i32, p: f64) -> f64 {
        if won == 2 {
            1.0
        } else if lost == 2 || won + lost >= self.fits {
            0.0
        } else {
            p * self.from(won + 1, lost, self.after_win) + (1.0 - p) * self.from(won, lost + 1, self.after_loss)
        }
    }
}

/// `gamesThatFit(avgMinutes, roundMinutes)`: three when the length is not known.
#[must_use]
pub fn games_that_fit(avg_minutes: Option<f64>, round_minutes: i32) -> i32 {
    match avg_minutes {
        Some(avg) if avg > 0.0 => double_to_int(double(round_minutes) / avg).clamp(0, 3),
        _ => 3,
    }
}

/// `Other`: the rest of the room, at a match win the person sets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Other {
    /// Its share, in percent.
    pub share: i32,
    /// The match win against it.
    pub match_win: f64,
}

/// The prior a rate is pulled toward, and by how many games' worth: `prior` and `priorWeight`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prior {
    /// Toward.
    pub rate: f64,
    /// Games' worth.
    pub weight: i32,
}

impl Default for Prior {
    fn default() -> Self {
        Self { rate: 0.5, weight: 4 }
    }
}

/// `expected(rows, shares, prior, priorWeight, other, timed)`: the match win to expect against a field.
#[must_use]
pub fn expected(rows: &[Row], shares: &[(String, i32)], prior: Prior, other: Option<Other>, timed: bool) -> f64 {
    let rest = other.filter(|o| o.share > 0);
    let total = shares
        .iter()
        .filter(|(_, share)| *share > 0)
        .fold(rest.map_or(0, |o| o.share), |sum, (_, share)| sum.wrapping_add(*share));
    if total == 0 {
        return match_win(Rates::alike(prior.rate, prior.rate), true);
    }
    let field = shares.iter().filter(|(_, share)| *share > 0).fold(0.0, |sum, (opponent, share)| {
        sum + double(*share) / double(total) * match_against(row_of(rows, opponent), prior, timed)
    });
    field + rest.map_or(0.0, |o| double(o.share) / double(total) * o.match_win)
}

/// `associateBy { it.opponent }`'s row: the last with that key.
pub(crate) fn row_of<'r>(rows: &'r [Row], opponent: &str) -> Option<&'r Row> {
    rows.iter().rev().find(|r| r.opponent == opponent)
}

/// `matchAgainst(row, prior, priorWeight, timed)`: best of three against one opponent, its rates smoothed.
#[must_use]
pub fn match_against(row: Option<&Row>, prior: Prior, timed: bool) -> f64 {
    let fits = if timed { games_that_fit(row.and_then(|r| r.avg_minutes), ROUND_MINUTES) } else { 3 };
    match_win_timed(smoothed(row, prior), fits, true)
}

/// `TurnCall`: the chance that going second wins more Game 1s, over `games` games.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TurnCall {
    /// That chance.
    pub second_better: f64,
    /// Games behind it.
    pub games: i32,
}

impl TurnCall {
    /// `choice(sure)`: go first (true), go second (false), or none between.
    #[must_use]
    pub fn choice(self, sure: f64) -> Option<bool> {
        if self.second_better >= sure {
            Some(false)
        } else if self.second_better <= 1.0 - sure {
            Some(true)
        } else {
            None
        }
    }
}

/// `choice`'s default certainty.
pub const SURE: f64 = 0.8;

/// `turnCall(row, grid)`: from the two Beta posteriors on a grid (200 cells by default).
#[must_use]
pub fn turn_call(row: Option<&Row>, grid: i32) -> TurnCall {
    let pick =
        |split: Option<Rate>, pooled: Option<Rate>| split.filter(|r| r.games > 0).or(pooled).unwrap_or(Rate::NONE);
    let f = pick(row.map(|r| r.pre_first), row.map(|r| r.first));
    let s = pick(row.map(|r| r.pre_second), row.map(|r| r.second));
    let mut below = 0.0;
    let mut p = 0.0;
    for (df, ds) in beta_cells(f, grid).into_iter().zip(beta_cells(s, grid)) {
        // Going second in this cell beats every first below it, and ties half.
        p += ds * (below + df / 2.0);
        below += df;
    }
    TurnCall { second_better: p, games: f.games + s.games }
}

/// A Beta(wins + 2, losses + 2) density on the midpoints of `grid` cells, summing to 1.
pub(crate) fn beta_cells(r: Rate, grid: i32) -> Vec<f64> {
    let a = double(r.wins) + 2.0;
    let b = double(r.games - r.wins) + 2.0;
    let logs: Vec<f64> = (0..grid)
        .map(|i| {
            let x = (double(i) + 0.5) / double(grid);
            (a - 1.0) * ln(x) + (b - 1.0) * ln(1.0 - x)
        })
        .collect();
    let top = logs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let w: Vec<f64> = logs.iter().map(|l| exp(l - top)).collect();
    let sum = w.iter().fold(0.0, |s, x| s + x);
    w.iter().map(|x| x / sum).collect()
}

/// `smoothed(row, prior, priorWeight)`: each split leaning on the other of its turn, itself pulled toward the prior; a
/// turn with games in neither reads its pooled rate.
#[must_use]
pub fn smoothed(row: Option<&Row>, prior: Prior) -> Rates {
    let turn = |pre: Option<Rate>, post: Option<Rate>, pooled: Option<Rate>| {
        if pre.map_or(0, |r| r.games) == 0 && post.map_or(0, |r| r.games) == 0 {
            let p = smooth(pooled, prior);
            return (p, p);
        }
        let toward = |r: Option<Rate>, rate: f64| smooth(r, Prior { rate, ..prior });
        (toward(pre, smooth(post, prior)), toward(post, smooth(pre, prior)))
    };
    let (g1_first, sided_first) = turn(row.map(|r| r.pre_first), row.map(|r| r.post_first), row.map(|r| r.first));
    let (g1_second, sided_second) = turn(row.map(|r| r.pre_second), row.map(|r| r.post_second), row.map(|r| r.second));
    Rates { g1_first, g1_second, sided_first, sided_second }
}

/// `rates(row, rate)`: each by `rate`, a split with no games by its turn's pooled rate.
pub fn rates(row: Option<&Row>, rate: impl Fn(Option<Rate>) -> f64) -> Rates {
    let split = |r: Option<Rate>, pooled: Option<Rate>| rate(if r.map_or(0, |r| r.games) > 0 { r } else { pooled });
    let (first, second) = (row.map(|r| r.first), row.map(|r| r.second));
    Rates {
        g1_first: split(row.map(|r| r.pre_first), first),
        g1_second: split(row.map(|r| r.pre_second), second),
        sided_first: split(row.map(|r| r.post_first), first),
        sided_second: split(row.map(|r| r.post_second), second),
    }
}

/// `smooth(r, prior, priorWeight)`: pulled toward the prior by its games' worth.
#[must_use]
pub fn smooth(r: Option<Rate>, prior: Prior) -> f64 {
    let r = r.unwrap_or(Rate::NONE);
    let pseudo = prior.weight.max(0);
    if r.games + pseudo == 0 {
        prior.rate
    } else {
        (double(r.wins) + prior.rate * double(pseudo)) / double(r.games + pseudo)
    }
}

/// `field(entries)`: every deck of the web with a share, the person's own among them (the mirror).
#[must_use]
pub fn field(entries: &[WebEntry]) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = Vec::new();
    for e in entries {
        let Some(share) = e.share.filter(|s| *s > 0) else { continue };
        match out.iter_mut().find(|(id, _)| *id == e.deck_id) {
            Some((_, kept)) => *kept = share,
            None => out.push((e.deck_id.clone(), share)),
        }
    }
    out
}

fn folded(name: &str) -> String {
    kotlin::lowercase(kotlin::trim(name))
}

/// `mirrored(games, mine, names)`: the games logged against `mine` by one of its names, under its id.
#[must_use]
pub fn mirrored(games: &[TestGame], mine: Option<&str>, names: &[&str]) -> Vec<TestGame> {
    let known: Vec<String> = names.iter().map(|n| folded(n)).filter(|n| !n.is_empty()).collect();
    let Some(mine) = mine else { return games.to_vec() };
    games
        .iter()
        .map(|g| {
            if g.opponent != mine && known.contains(&folded(&g.opponent)) {
                TestGame { opponent: mine.to_string(), ..g.clone() }
            } else {
                g.clone()
            }
        })
        .collect()
}

/// `timeRisk(rows, roundMinutes)`: the opponents three games against whom would not fit in a round.
#[must_use]
pub fn time_risk(rows: &[Row], round_minutes: i32) -> Vec<&str> {
    rows.iter()
        .filter(|r| r.avg_minutes.is_some_and(|m| m * 3.0 > double(round_minutes)))
        .map(|r| r.opponent.as_str())
        .collect()
}

/// `CardRate`: the games a card opened in, and those it was named as deciding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardRate {
    /// The passcode.
    pub card: i32,
    /// Opened.
    pub opened: Rate,
    /// Decided.
    pub decided: Rate,
}

impl CardRate {
    /// `games`.
    #[must_use]
    pub fn games(self) -> i32 {
        self.opened.games + self.decided.games
    }
}

/// `byCard(games)`: each card that opened or decided a decided game, the most games first.
#[must_use]
pub fn by_card(games: &[TestGame]) -> Vec<CardRate> {
    let mut out: Vec<CardRate> = Vec::new();
    let mut count = |cards: &[i32], one: Rate, opened: bool| {
        for (at, card) in cards.iter().enumerate() {
            if cards[..at].contains(card) {
                continue;
            }
            let at = out.iter().position(|r| r.card == *card).unwrap_or_else(|| {
                out.push(CardRate { card: *card, opened: Rate::NONE, decided: Rate::NONE });
                out.len() - 1
            });
            let side = if opened { &mut out[at].opened } else { &mut out[at].decided };
            *side = side.plus(one);
        }
    };
    for g in games.iter().filter(|g| g.decided()) {
        let one = Rate::new(i32::from(g.won()), 1);
        count(g.opening.as_deref().unwrap_or_default(), one, true);
        count(&g.key_cards, one, false);
    }
    out.sort_by(|a, b| b.games().cmp(&a.games()).then(a.card.cmp(&b.card)));
    out
}

/// `Bricks`: the games lost to a brick against what the deck's odds give.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bricks {
    /// Logged as a brick.
    pub bricked: i32,
    /// Decided games.
    pub games: i32,
    /// The bricks the turns played would give.
    pub expected: f64,
    /// The chance of as many by chance alone.
    pub p_at_least: f64,
}

impl Bricks {
    /// `tooMany`: beyond chance at 5 %.
    #[must_use]
    pub fn too_many(self) -> bool {
        double(self.bricked) > self.expected && self.p_at_least < 0.05
    }
}

/// `bricks(games, noStarterFirst, noStarterSecond)`: none with no decided game.
#[must_use]
pub fn bricks(games: &[TestGame], no_starter_first: f64, no_starter_second: f64) -> Option<Bricks> {
    let played: Vec<&TestGame> = games.iter().filter(|g| g.decided()).collect();
    if played.is_empty() {
        return None;
    }
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let bricked = count(played.iter().filter(|g| g.reason.as_deref() == Some(REASON_BRICK)).count());
    let games = count(played.len());
    let sum =
        played.iter().fold(0.0, |sum, g| sum + if g.turn == FIRST { no_starter_first } else { no_starter_second });
    let p = sum / double(games);
    Some(Bricks { bricked, games, expected: p * double(games), p_at_least: binomial_at_least(bricked, games, unit(p)) })
}

/// `binomialAtLeast(k, n, p)`: summed in logs.
#[must_use]
pub fn binomial_at_least(k: i32, n: i32, p: f64) -> f64 {
    if k <= 0 {
        return 1.0;
    }
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    let mut log_c = 0.0;
    let mut sum = 0.0;
    for i in 0..=n {
        if i > 0 {
            log_c += ln(double(n - i + 1)) - ln(double(i));
        }
        if i >= k {
            sum += exp(log_c + double(i) * ln(p) + double(n - i) * ln(1.0 - p));
        }
    }
    unit(sum)
}

/// `brickWords(b)`.
#[must_use]
pub fn brick_words(b: Bricks) -> String {
    let games = double(b.games);
    let head = format!(
        "{} of {} games bricked ({}); the deck's odds give {} ({})",
        b.bricked,
        b.games,
        pct(double(b.bricked) / games),
        double_to_string((b.expected * 10.0).round_ties_even() / 10.0),
        pct(b.expected / games)
    );
    let p = if b.p_at_least < 0.01 {
        "p < 0.01".to_string()
    } else {
        format!("p = {}", double_to_string(double(hundred(b.p_at_least)) / 100.0))
    };
    if b.too_many() {
        format!("{head} — more than chance would give ({p}): the deck, or the hands kept")
    } else if double(b.bricked) > b.expected {
        format!("{head} — within what chance gives")
    } else {
        format!("{head} — no more than the odds")
    }
}
