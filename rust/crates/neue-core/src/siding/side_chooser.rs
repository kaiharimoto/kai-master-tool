//! `core/siding/SideChooser.kt`: a Side Deck and plans chosen for the field from evidence alone: what a card is worth
//! against each opponent, from the games logged and from Shootout's judged hands. A card nothing rates is never chosen, and
//! an opponent nothing rates is said.
//!
//! Parity lane: `side-chooser`.

use crate::kotlin;
use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::prep::matchup_ledger;
use crate::prep::prep_model::{DRAW, WIN};
use crate::prep::test_stats::Rate;
use crate::shootout::bench::shootout_results::ShootoutResults;
use crate::stored::generated::TestGame;

use super::deck_siding::{SidePlan, counted};
use super::legal_after::legal_after;

/// `SideWorth.SHOOTOUT`: read off judged hands.
pub const SHOOTOUT: &str = "shootout";
/// `SideWorth.SHOOTOUT_G1`: what a Main Deck card is worth before siding.
pub const SHOOTOUT_G1: &str = "shootout-g1";
/// `SideWorth.GAMES`: read off the games logged.
pub const GAMES: &str = "games";
/// `SideWorth.MIN_GAMES`: the games with a card in the opening hand before they rate it.
pub const MIN_GAMES: usize = 4;
/// `SideChooser.SIZE`: a Side Deck's size.
pub const SIZE: i32 = 15;
/// `SideChooser.PLAN_MAX`: the most copies one plan brings in.
pub const PLAN_MAX: i32 = 6;

/// `SideWorth`: a card's worth against one opponent in points of win chance, with its 95 % range.
#[derive(Debug, Clone, PartialEq)]
pub struct SideWorth {
    /// The card.
    pub card: i32,
    /// The opponent's id.
    pub opponent: String,
    /// The points.
    pub points: f64,
    /// The range's low end.
    pub low: f64,
    /// Its high end.
    pub high: f64,
    /// Where the number comes from.
    pub source: String,
    /// The trials or games behind it.
    pub n: i32,
    /// The turn it was read on; none for both.
    pub first: Option<bool>,
}

/// `SideWorth.fromShootout(results, opponent)`: a card's worth a copy in the sided hands, and in game one's, where some hand
/// has shown it.
#[must_use]
pub fn from_shootout(results: &ShootoutResults, opponent: &str) -> Vec<SideWorth> {
    let mut out = Vec::new();
    for r in &results.cards {
        for (s, cell) in r.cells.iter().filter(|(s, cell)| !s.alone() && cell.trials > 0) {
            let (low, high) = cell.estimate.range95();
            out.push(SideWorth {
                card: r.card,
                opponent: opponent.to_string(),
                points: cell.estimate.value,
                low,
                high,
                source: if s.sided() { SHOOTOUT } else { SHOOTOUT_G1 }.to_string(),
                n: size(cell.trials),
                first: Some(s.going_first()),
            });
        }
    }
    out
}

fn size(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

fn distinct(cards: impl Iterator<Item = i32>) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    cards.for_each(|c| {
        if !out.contains(&c) {
            out.push(c);
        }
    });
    out
}

/// `SideWorth.fromGames`: the games against `opponent` with each card in the opening hand, against those without it.
pub fn from_games(games: &[TestGame], opponent: &str, canonical: impl Fn(i32) -> i32) -> Vec<SideWorth> {
    let decided: Vec<(&TestGame, Vec<i32>)> = games
        .iter()
        .filter(|g| g.opponent == opponent && g.result != DRAW)
        .filter_map(|g| g.opening.as_ref().map(|o| (g, o.iter().map(|c| canonical(*c)).collect())))
        .collect();
    let rate = |list: &[&TestGame]| Rate {
        wins: size(list.iter().filter(|g| g.result == WIN).count()),
        games: size(list.len()),
    };
    distinct(decided.iter().flat_map(|(_, o)| o.iter().copied()))
        .into_iter()
        .filter_map(|card| {
            let (with, without): (Vec<_>, Vec<_>) = decided.iter().partition(|(_, o)| o.contains(&card));
            let with: Vec<&TestGame> = with.into_iter().map(|(g, _)| *g).collect();
            let without: Vec<&TestGame> = without.into_iter().map(|(g, _)| *g).collect();
            if with.len() < MIN_GAMES {
                return None;
            }
            let d = matchup_ledger::difference(rate(&without), rate(&with))?;
            Some(SideWorth {
                card,
                opponent: opponent.to_string(),
                points: d.points,
                low: d.low,
                high: d.high,
                source: GAMES.to_string(),
                n: size(with.len()),
                first: None,
            })
        })
        .collect()
}

/// `SideChooser.Opponent`: an opponent of the field and its share, in any scale.
#[derive(Debug, Clone, PartialEq)]
pub struct Opponent {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its share.
    pub share: f64,
}

/// `SideChooser.Choice`: a card chosen, its copies, the numbers behind it and what it is worth to the field.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// The card.
    pub card: i32,
    /// Its copies.
    pub copies: i32,
    /// The numbers it was chosen on.
    pub worth: Vec<SideWorth>,
    /// Kept from the Side Deck as it was.
    pub kept: bool,
    /// Each opponent's worth times the copies its plan brings, by share.
    pub value: f64,
}

/// `SideChooser.Plan`: one opponent's plan, the same going first and second.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The opponent's id.
    pub opponent: String,
    /// Its name.
    pub name: String,
    /// Going first.
    pub first: SidePlan,
    /// Going second.
    pub second: SidePlan,
    /// Why.
    pub why: String,
}

/// `SideChooser.Suggestion`.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    /// The Side Deck.
    pub side: Vec<Choice>,
    /// The plans.
    pub plans: Vec<Plan>,
    /// Opponents nothing rates a card against.
    pub unrated: Vec<String>,
    /// The plans that leave a deck that is not legal, in words.
    pub problems: Vec<String>,
}

impl Suggestion {
    /// `cards`: the Side Deck, a card a copy.
    #[must_use]
    pub fn cards(&self) -> Vec<CardId> {
        cards_of(&self.side)
    }
}

fn copies(card: i32, n: i32) -> impl Iterator<Item = i32> {
    std::iter::repeat_n(card, usize::try_from(n).unwrap_or(0))
}

fn cards_of(side: &[Choice]) -> Vec<CardId> {
    side.iter().flat_map(|c| copies(c.card, c.copies).map(CardId)).collect()
}

/// The reading with the most behind it, Shootout's of two alike, the first of two the same.
fn best<'a>(list: impl Iterator<Item = &'a SideWorth>) -> Option<&'a SideWorth> {
    let weight = |w: &SideWorth| (w.n, w.source == SHOOTOUT);
    list.fold(None, |best, w| if best.is_some_and(|b| weight(b) >= weight(w)) { best } else { Some(w) })
}

/// What one opponent's evidence asks for: the cards brought in with their copies, and the copies out for them.
struct Wanted<'a> {
    id: &'a str,
    ins: Vec<(i32, i32)>,
    outs: Vec<i32>,
}

/// What a deck is chosen a Side Deck from.
struct Field<'a, A: Fn(i32) -> i32> {
    /// The copies in the Main and Extra Decks.
    in_deck: Vec<(i32, i32)>,
    main: Vec<i32>,
    pool: Vec<i32>,
    worth: &'a [SideWorth],
    allowed: A,
}

impl<A: Fn(i32) -> i32> Field<'_, A> {
    fn held(&self, card: i32) -> i32 {
        self.in_deck.iter().find(|(c, _)| *c == card).map_or(0, |(_, n)| *n)
    }

    fn room(&self, card: i32) -> i32 {
        (self.allowed)(card) - self.held(card)
    }

    /// None when nothing rates a card against the opponent.
    fn wanted<'b>(&self, id: &'b str) -> Option<Wanted<'b>> {
        let mine: Vec<&SideWorth> = self.worth.iter().filter(|w| w.opponent == id).collect();
        if mine.is_empty() {
            return None;
        }
        let of = |card: i32| mine.iter().copied().filter(move |w| w.card == card);
        let mut ins: Vec<&SideWorth> = self
            .pool
            .iter()
            .filter_map(|c| best(of(*c).filter(|w| w.source != SHOOTOUT_G1)).filter(|w| w.points > 0.0))
            .collect();
        ins.sort_by(|a, b| b.points.total_cmp(&a.points).then(b.low.total_cmp(&a.low)));
        let mut weak: Vec<&SideWorth> =
            self.main.iter().filter_map(|c| best(of(*c)).filter(|w| w.points < 0.0)).collect();
        weak.sort_by(|a, b| a.points.total_cmp(&b.points));
        let mut outs: Vec<i32> = weak.iter().flat_map(|w| copies(w.card, self.held(w.card))).collect();
        let mut left = PLAN_MAX.min(size(outs.len()));
        let mut brought = Vec::new();
        for w in ins {
            let n = left.min(self.room(w.card));
            if n > 0 {
                brought.push((w.card, n));
                left -= n;
            }
        }
        let count: i32 = brought.iter().map(|(_, n)| n).sum();
        outs.truncate(usize::try_from(count).unwrap_or(0));
        Some(Wanted { id, ins: brought, outs })
    }
}

fn counts(cards: impl Iterator<Item = i32>) -> Vec<(i32, i32)> {
    let cards: Vec<CardId> = cards.map(CardId).collect();
    counted(&cards).into_iter().map(|(c, n)| (c.0, size(n))).collect()
}

/// The fifteen: the most copies any plan brings of each card, the field's most valuable first.
fn fifteen(wants: &[Wanted], opponents: &[Opponent], worth: &[SideWorth]) -> Vec<Choice> {
    let total = Some(opponents.iter().map(|o| o.share).fold(0.0, |a, b| a + b)).filter(|t| *t > 0.0).unwrap_or(1.0);
    let mut most: Vec<(i32, i32)> = Vec::new();
    for (card, n) in wants.iter().flat_map(|w| w.ins.iter().copied()) {
        match most.iter_mut().find(|(c, _)| *c == card) {
            Some(e) => e.1 = e.1.max(n),
            None => most.push((card, n)),
        }
    }
    let brings = |id: &str, card: i32| {
        let ins = wants.iter().find(|w| w.id == id).map(|w| w.ins.as_slice()).unwrap_or_default();
        ins.iter().find(|(c, _)| *c == card).map_or(0, |(_, n)| *n)
    };
    let mut choices: Vec<Choice> = most
        .into_iter()
        .map(|(card, n)| {
            let rated: Vec<SideWorth> =
                worth.iter().filter(|w| w.card == card && w.source != SHOOTOUT_G1).cloned().collect();
            let value = opponents.iter().fold(0.0, |sum, o| {
                let points = best(rated.iter().filter(|w| w.opponent == o.id)).map_or(0.0, |w| w.points);
                sum + (o.share / total) * (f64::from(brings(&o.id, card)) * points)
            });
            Choice { card, copies: n, worth: rated, kept: false, value }
        })
        .collect();
    choices.sort_by(|a, b| b.value.total_cmp(&a.value).then(a.card.cmp(&b.card)));
    let mut room = SIZE;
    choices.retain_mut(|c| {
        c.copies = c.copies.min(room);
        room -= c.copies;
        c.copies > 0
    });
    choices
}

/// `SideChooser.choose`: the Side Deck and plans for `deck` against `opponents`, from `worth`. `allowed` is a card's copies
/// under the list in force.
pub fn choose(
    deck: &Deck,
    opponents: &[Opponent],
    worth: &[SideWorth],
    candidates: &[i32],
    allowed: impl Fn(i32) -> i32,
    is_extra: impl Fn(CardId) -> bool,
    canonical: impl Fn(i32) -> i32,
) -> Suggestion {
    let mut field = Field {
        in_deck: counts(deck.main.iter().chain(&deck.extra).map(|id| canonical(id.0))),
        main: distinct(deck.main.iter().map(|id| canonical(id.0))),
        pool: distinct(candidates.iter().map(|c| canonical(*c))),
        worth,
        allowed,
    };
    let pool = std::mem::take(&mut field.pool);
    field.pool = pool.into_iter().filter(|c| field.room(*c) > 0).collect();
    let (mut wants, mut unrated) = (Vec::new(), Vec::new());
    for o in opponents {
        match field.wanted(&o.id) {
            Some(w) => wants.push(w),
            None => unrated.push(o.id.clone()),
        }
    }
    let mut side = fifteen(&wants, opponents, worth);
    // Room left keeps the current Side Deck's cards, as they are.
    let mut room = SIZE - side.iter().map(|c| c.copies).sum::<i32>();
    let mut kept = counts(deck.side.iter().map(|id| canonical(id.0)));
    kept.sort_by_key(|(c, _)| *c);
    for (card, n) in kept {
        let at = side.iter().position(|c| c.card == card);
        let have = at.map_or(0, |at| side[at].copies);
        let add = (n - have).min(room).min(field.room(card) - have);
        if add <= 0 {
            continue;
        }
        match at {
            Some(at) => side[at].copies += add,
            None => side.push(Choice { card, copies: add, worth: Vec::new(), kept: true, value: 0.0 }),
        }
        room -= add;
    }
    let sided = Deck { side: cards_of(&side), ..deck.clone() };
    let held = |card: i32| side.iter().find(|c| c.card == card).map_or(0, |c| c.copies);
    let (mut plans, mut problems) = (Vec::new(), Vec::new());
    for o in opponents {
        let Some(w) = wants.iter().find(|w| w.id == o.id) else { continue };
        let ins: Vec<CardId> = w.ins.iter().flat_map(|(c, n)| copies(*c, (*n).min(held(*c))).map(CardId)).collect();
        let out: Vec<CardId> = w.outs.iter().take(ins.len()).copied().map(CardId).collect();
        let plan = SidePlan { into: ins.into_iter().take(out.len()).collect(), out, ..SidePlan::default() };
        if let Some(words) = legal_after(&sided, &plan, |id| Some(is_extra(id))) {
            problems.push(format!("Against {}: {words}", o.name));
        }
        let why = if plan.sided() {
            "In for what Shootout and your games rate low against them."
        } else {
            "Nothing rated low enough to take out."
        };
        plans.push(Plan {
            opponent: o.id.clone(),
            name: o.name.clone(),
            first: plan.clone(),
            second: plan,
            why: why.to_string(),
        });
    }
    Suggestion { side, plans, unrated, problems }
}

/// `SideChooser.pts`: a number of points as people read it.
#[must_use]
pub fn pts(x: f64) -> String {
    match kotlin::round_to_long(x) {
        n if n > 0 => format!("+{n}"),
        n if n < 0 => format!("−{}", -n),
        _ => "0".to_string(),
    }
}

/// What a choice was rated against each opponent, as `words` and the dialog say it: the opponent and its fullest reading.
#[must_use]
pub fn readings(choice: &Choice) -> Vec<&SideWorth> {
    let mut out: Vec<&SideWorth> = Vec::new();
    for w in &choice.worth {
        match out.iter_mut().find(|k| k.opponent == w.opponent) {
            Some(k) => {
                if w.n > k.n {
                    *k = w;
                }
            }
            None => out.push(w),
        }
    }
    out
}

/// `SideChooser.words`: the suggestion in words.
pub fn words(s: &Suggestion, name: impl Fn(i32) -> String, opponent: impl Fn(&str) -> String) -> String {
    if s.side.is_empty() && !s.plans.iter().any(|p| p.first.sided()) {
        return "Nothing rates a card for the field yet: judge hands against each opponent in Shootout, or play games on \
                the Duel page, and the side deck follows the evidence."
            .to_string();
    }
    let mut out = vec![format!("A Side Deck of {}:", s.side.iter().map(|c| c.copies).sum::<i32>())];
    for c in &s.side {
        let mut line = format!("- {}× {}", c.copies, name(c.card));
        if c.kept {
            line.push_str(" (kept from your Side Deck)");
        }
        for w in readings(c) {
            let behind = if w.source == GAMES { "games" } else { "judged hands" };
            let who = opponent(&w.opponent);
            let (points, low, high) = (pts(w.points), pts(w.low), pts(w.high));
            line = format!("{line}; {who} {points} ({low} to {high}) over {} {behind}", w.n);
        }
        out.push(line);
    }
    let cards = |ids: &[CardId]| {
        counted(ids).into_iter().map(|(id, n)| format!("{n}× {}", name(id.0))).collect::<Vec<_>>().join(", ")
    };
    for p in &s.plans {
        let plan = if p.first.sided() {
            format!("out {}; in {}.", cards(&p.first.out), cards(&p.first.into))
        } else {
            p.why.clone()
        };
        out.push(format!("Against {}: {plan}", p.name));
    }
    if !s.unrated.is_empty() {
        let who = s.unrated.iter().map(|o| opponent(o)).collect::<Vec<_>>().join(", ");
        out.push(format!("Nothing rates a card against {who}: their plans are yours to write."));
    }
    out.extend(s.problems.iter().cloned());
    out.push(
        "Numbers are points of win chance with their 95 % ranges; a range across zero is not a verdict. Play the plans \
         out (simulated matches) before keeping them."
            .to_string(),
    );
    out.join("\n")
}
