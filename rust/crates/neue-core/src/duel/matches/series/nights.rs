//! Whether a night made Ai play better: the app's own search plays the person's deck with the checked lines its playbook held
//! before, and with those it holds now, on the same hands against the web's field. No model is asked.
//!
//! - **What is compared is what the search can read**: the lines a run proved ([`Knowledge`]). A principle or a decision changes
//!   nothing here, so a night of those alone has nothing to play ([`Asks::Same`]), and that is said, never called a gain.
//! - **The deals are declared before the first** and judged once, when all are played ([`judged`]). A run put aside
//!   goes on where it was, unless anything it is made of has changed.
//! - **No night plays the hands of another**: what it lost is what Ai may study next, and an exam sat again is no exam.
//! - **What did not show is not thrown away.** Most changes are too small for one night's deals. Only better or worse moves what the
//!   next night is held against; after a "not shown" it stays, and the next is weighed with all that came since.
//! - **Three answers** ([`Answer`]): better or worse only where the whole 95 % range is on that side of even, else not shown.
//!
//! A game of it is a [`SeriesGame`] in this file alone, `ai/brain/<deck>/nights.json`, which stays on this device and goes with the
//! deck. It is no duel's record, so nothing counts it as anybody's own.

use std::rc::Rc;

use crate::duel::Thrown;
use crate::duel::search::playbook_order::LineHint;
use crate::everywhere::{exp, ln};
use crate::kotlinx::{self, Config, Map};
use crate::kotlinx_class;
use crate::model::deck::Deck;

use super::match_series::{self, Lines, Rig, SeriesDeck, SeriesGame, Stopped};
use super::player_series::{Makes, Opponent, shared_out};

/// Seeds a night plays, each from both openers.
const SEEDS: i32 = 24;
/// Nights kept, the newest.
pub const KEPT: usize = 60;
/// Lost games named of one opponent and turn.
const NAMED: usize = 3;
/// What is left on either side of a 95 % range.
const TAIL: f64 = 0.025;

kotlinx_class! {
    /// A line a run proved, as the search reads it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct NightLine {
        /// Its entry in the playbook.
        "id" => pub id: String,
        /// Its title, for whoever reads what changed.
        "title" => pub title: String = String::new(),
        /// The cards the hand must hold.
        "needs" => pub needs: Vec<i32>,
        /// The cards its steps play, in order.
        "cards" => pub cards: Vec<i32>,
    }
}

kotlinx_class! {
    /// What the search can read of a deck's playbook, at a moment.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Knowledge {
        /// The version of the deck its lines were proved on.
        "print" => pub print: String,
        /// When it was taken.
        "at" => pub at: i64,
        /// `lines`.
        "lines" => pub lines: Vec<NightLine> = Vec::new(),
    }
}

kotlinx_class! {
    /// A deck of the field as a night plays it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct NightOpponent {
        /// Its deck's id.
        "deck" => pub deck: String,
        /// `name`.
        "name" => pub name: String,
        /// Its cards and its siding, by which another version of it is told.
        "print" => pub print: String,
    }
}

kotlinx_class! {
    /// A deal: the same hands for both, and each one's best of three once both have played it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct NightDeal {
        /// Its opponent's place in the field.
        "opponent" => pub opponent: i32,
        /// `seed`.
        "seed" => pub seed: i64,
        /// Who goes first in game one: 0 is the deck's own seat.
        "opener" => pub opener: i32,
        /// The games of what was known before.
        "before" => pub before: Vec<SeriesGame> = Vec::new(),
        /// The games of what is known now.
        "after" => pub after: Vec<SeriesGame> = Vec::new(),
    }
}

impl NightDeal {
    /// Whether both have played it.
    fn played(&self) -> bool {
        !self.before.is_empty() && !self.after.is_empty()
    }
}

kotlinx_class! {
    /// A night's run: declared whole before the first deal, and kept after each.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct UnderWay {
        /// When it was declared, which is its id.
        "at" => pub at: i64,
        /// What was known before.
        "before" => pub before: Knowledge,
        /// What is known now.
        "after" => pub after: Knowledge,
        /// The search that plays every seat of it.
        "search" => pub search: String,
        /// `field`.
        "field" => pub field: Vec<NightOpponent>,
        /// Every deal of it.
        "deals" => pub deals: Vec<NightDeal>,
    }
}

impl UnderWay {
    /// How many deals both have played, of how many.
    #[must_use]
    pub fn done(&self) -> (usize, usize) {
        (self.deals.iter().filter(|d| d.played()).count(), self.deals.len())
    }

    /// Whether a run put aside goes on: only where all it is made of is as it was.
    fn goes_on(&self, now: &Knowledge, search: &str, field: &[NightOpponent]) -> bool {
        self.after.print == now.print && alike(&self.after, now) && self.search == search && self.field == field
    }
}

kotlinx_class! {
    /// Where what is known now lost: an opponent and a turn, for whoever chooses what to study next.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct NightLoss {
        /// The opponent's deck.
        "deck" => pub deck: String,
        /// `name`.
        "name" => pub name: String,
        /// Whether the deck went first.
        "first" => pub first: bool,
        /// Games lost.
        "lost" => pub lost: i32,
        /// Games played.
        "of" => pub of: i32,
        /// Deals of these that what was known before won, and what is known now lost.
        "turned" => pub turned: i32 = 0,
        /// Some of the games, by which each can be dealt again.
        "games" => pub games: Vec<LostGame> = Vec::new(),
    }
}

kotlinx_class! {
    /// A game lost: its deal, and which game of it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LostGame {
        /// `seed`.
        "seed" => pub seed: i64,
        /// `opener`.
        "opener" => pub opener: i32,
        /// One, two or three.
        "game" => pub game: i32,
        /// The turn it ended in.
        "turns" => pub turns: i32,
    }
}

kotlinx_class! {
    /// A night judged.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Night {
        /// When its run was declared, which is its id.
        "at" => pub at: i64,
        /// When its last deal was played.
        "ended" => pub ended: i64,
        /// The version of the deck.
        "print" => pub print: String,
        /// The search that played it.
        "search" => pub search: String,
        /// Its answer, by its word ([`Answer`]).
        "answer" => pub answer: String,
        /// Deals that what is known now did better on.
        "ahead" => pub ahead: i32,
        /// Deals it did worse on.
        "behind" => pub behind: i32,
        /// Deals that ended alike.
        "even" => pub even: i32,
        /// Of the deals that did not end alike, the least share it is ahead in: the 95 % range's lower end.
        "low" => pub low: f64,
        /// And the greatest.
        "high" => pub high: f64,
        /// When what it was held against was known: a night of some while ago, where none since has shown anything.
        "since" => pub since: i64 = 0,
        /// Matches won with what was known before.
        "wonBefore" => pub won_before: i32,
        /// And with what is known now.
        "wonAfter" => pub won_after: i32,
        /// The lines that came, by title.
        "came" => pub came: Vec<String> = Vec::new(),
        /// The lines that went.
        "went" => pub went: Vec<String> = Vec::new(),
        /// The names of the decks it played.
        "field" => pub field: Vec<String> = Vec::new(),
        /// Where it lost, the most first.
        "losses" => pub losses: Vec<NightLoss> = Vec::new(),
    }
}

kotlinx_class! {
    /// A deck's nights.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Nights {
        /// `deck`.
        "deck" => pub deck: String,
        /// What the next night is held against: what was known as one last was better or worse, or as the deck last changed.
        "base" => pub base: Option<Knowledge> = None,
        /// What was weighed since and did not show: not weighed again by itself.
        "weighed" => pub weighed: Option<Knowledge> = None,
        /// Lines proved on an earlier version of the deck. Proved again on this one they are no news.
        "former" => pub former: Vec<NightLine> = Vec::new(),
        /// How many runs were ever declared, by which no two play the same hands.
        "declared" => pub declared: i32 = 0,
        /// The run put aside or playing.
        "running" => pub running: Option<UnderWay> = None,
        /// The nights judged, by their id.
        "nights" => pub nights: Map<String, Night> = Map::default(),
    }
}

kotlinx_class! {
    /// Whether this device plays nights at all, as the person last said: a file of its own, which no other device reads.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Switch {
        /// `on`.
        "on" => pub on: bool = true,
    }
}

/// Where the switch is kept.
pub const SWITCH: &str = "brain/nights.json";

impl Switch {
    /// The switch of a stored file, on where there is none; none where there is one that does not read, and then nothing is
    /// played: it may say no.
    #[must_use]
    pub fn read(text: Option<&str>) -> Option<Switch> {
        text.map_or(Some(Switch { on: true }), |text| kotlinx::decode(text, &JSON).ok())
    }

    /// The file's text.
    ///
    /// # Panics
    ///
    /// Never: it is a word.
    #[must_use]
    pub fn write(&self) -> String {
        kotlinx::encode(self, &JSON).expect("a switch writes")
    }
}

/// What a night came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The whole range is ahead of even.
    Better,
    /// The whole range is behind it.
    Worse,
    /// Neither: an answer, and never a gain.
    NotShown,
}

impl Answer {
    /// Its stored word.
    const fn word(self) -> &'static str {
        match self {
            Answer::Better => "better",
            Answer::Worse => "worse",
            Answer::NotShown => "notShown",
        }
    }

    /// The answer of a stored word; one of a later build's is not shown to be anything.
    #[must_use]
    pub fn of(word: &str) -> Answer {
        [Answer::Better, Answer::Worse].into_iter().find(|a| a.word() == word).unwrap_or(Answer::NotShown)
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// The deck's file under Ai's folder: this device's alone, and gone with the deck.
#[must_use]
pub fn path(deck: &str) -> String {
    format!("{}/nights.json", crate::ai::brain::sleep::sleep::dir(deck))
}

/// A stored file; none where it does not read, and then it is left as it is.
#[must_use]
pub fn read(text: &str) -> Option<Nights> {
    kotlinx::decode(text, &JSON).ok()
}

/// The file's text.
///
/// # Panics
///
/// Never: each number in it is one JSON can write.
#[must_use]
pub fn write(n: &Nights) -> String {
    kotlinx::encode(n, &JSON).expect("a deck's nights write")
}

/// A line as the search is handed it.
fn hints(known: &Knowledge) -> Vec<LineHint> {
    known.lines.iter().map(|l| LineHint { needs: l.needs.clone(), cards: l.cards.clone(), sure: true }).collect()
}

/// What of a line the search reads.
fn read_as(line: &NightLine) -> (&[i32], &[i32]) {
    (&line.needs, &line.cards)
}

fn holds(lines: &[NightLine], line: &NightLine) -> bool {
    lines.iter().any(|l| read_as(l) == read_as(line))
}

/// What the search reads of all of it, in an order of its own.
fn all_read(of: &Knowledge) -> Vec<(&[i32], &[i32])> {
    let mut all: Vec<_> = of.lines.iter().map(read_as).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// Whether the search reads the same of both: in whatever order they stand, and whatever they are called.
fn alike(a: &Knowledge, b: &Knowledge) -> bool {
    all_read(a) == all_read(b)
}

/// What there is to play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asks {
    /// Nothing is known of before: what is known now is what the next night is held against.
    First,
    /// The deck is another since. Its lines were proved on the last one, so a night of it would weigh the edit.
    Changed,
    /// The search reads what it read before, whatever else the playbook gained.
    Same,
    /// A night to play.
    Night,
}

/// Whether what is known `now` is to be played against what `was`.
#[must_use]
pub fn asks(was: Option<&Knowledge>, now: &Knowledge) -> Asks {
    match was {
        None => Asks::First,
        Some(was) if was.print != now.print => Asks::Changed,
        Some(was) if alike(was, now) => Asks::Same,
        Some(_) => Asks::Night,
    }
}

impl Nights {
    /// What is known now taken in: at the first look, and of another version of the deck, it becomes what the next night is held
    /// against, and a run put aside that it no longer belongs to is let go of. Whether there is a night to play.
    pub fn takes(&mut self, now: &Knowledge) -> Asks {
        let mut asked = asks(self.base.as_ref(), now);
        if matches!(asked, Asks::First | Asks::Changed) {
            let was = self.base.replace(now.clone()).map(|base| base.lines).unwrap_or_default();
            for line in was {
                if !holds(&self.former, &line) {
                    self.former.push(line);
                }
            }
            self.weighed = None;
        }
        if let Some(base) = &mut self.base {
            // An edit takes every line's proof with it, and they come back one by one: known all along.
            for line in &now.lines {
                if holds(&self.former, line) && !holds(&base.lines, line) {
                    base.lines.push(line.clone());
                }
            }
            if asked == Asks::Night && (alike(base, now) || self.weighed.as_ref().is_some_and(|k| alike(k, now))) {
                asked = Asks::Same;
            }
        }
        if asked != Asks::Night {
            self.running = None;
        }
        asked
    }

    /// The run to play: the one put aside where it still holds, or one declared now. None where there is nothing to play it
    /// against.
    pub fn declares(
        &mut self,
        now: &Knowledge,
        search: &str,
        field: &[Opponent],
        prints: &[String],
    ) -> Option<&mut UnderWay> {
        let before = self.base.clone()?;
        if field.is_empty() || field.len() != prints.len() {
            return None;
        }
        let theirs: Vec<NightOpponent> = field
            .iter()
            .zip(prints)
            .map(|(o, print)| NightOpponent {
                deck: o.deck.id.clone(),
                name: o.deck.name.clone(),
                print: print.clone(),
            })
            .collect();
        if !self.running.as_ref().is_some_and(|r| r.before == before && r.goes_on(now, search, &theirs)) {
            self.declared = self.declared.wrapping_add(1);
            self.running = Some(UnderWay {
                at: now.at,
                before,
                after: now.clone(),
                search: search.to_string(),
                field: theirs,
                deals: declared(field, self.declared),
            });
        }
        self.running.as_mut()
    }

    /// The run judged and put with the others, once its last deal is played. Better or worse, what it was held for is what the next one
    /// is held against; not shown, the next is held against the same. None while a deal is left.
    pub fn judges(&mut self, now: i64) -> Option<Night> {
        let night = judged(self.running.as_ref()?, now)?;
        let run = self.running.take()?;
        let held = Some(run.after);
        if night.says() == Answer::NotShown {
            self.weighed = held;
        } else {
            (self.base, self.weighed) = (held, None);
            // What it weighed is settled: a line it was judged without is news if it comes back.
            self.former.retain(|line| !holds(&run.before.lines, line));
        }
        self.nights.0.push((night.at.to_string(), night.clone()));
        let old = self.nights.0.len().saturating_sub(KEPT);
        self.nights.0.drain(..old);
        Some(night)
    }

    /// The last night judged.
    #[must_use]
    pub fn last(&self) -> Option<&Night> {
        self.nights.0.iter().map(|(_, n)| n).max_by_key(|n| n.at)
    }
}

/// The deals of the `nth` run ever declared for a deck: seeds shared out by the field's shares, none of them another run's.
fn declared(field: &[Opponent], nth: i32) -> Vec<NightDeal> {
    let night = match_series::mix(match_series::SEED, 1_000_000 + i64::from(nth));
    let counts = shared_out(field, SEEDS);
    let each = (0_i32..).zip(counts).flat_map(|(opponent, n)| {
        let base = match_series::mix(night, i64::from(opponent));
        let deal = move |(seed, opener)| NightDeal { opponent, seed, opener, before: Vec::new(), after: Vec::new() };
        match_series::seeds(n, base).into_iter().map(deal)
    });
    each.collect()
}

/// What plays: the deck's own seat, which reads the lines it is handed, and the field's.
pub struct Seats<'a> {
    /// The deck's.
    pub own: &'a Makes<'a>,
    /// The field's, which reads none.
    pub field: &'a Makes<'a>,
}

/// The run's next deal played by both, each handed its own lines and the same hands. Whether one was: none is left, or it was
/// `stopped` in the middle, and then nothing of that deal is kept.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn plays(
    run: &mut UnderWay,
    mine: &SeriesDeck,
    field: &[Opponent],
    rig: &Rig<'_>,
    seats: &Seats<'_>,
    stopped: &Stopped,
) -> Result<bool, Thrown> {
    let (before, after) = (hints(&run.before), hints(&run.after));
    let Some(deal) = run.deals.iter_mut().find(|d| !d.played()) else { return Ok(false) };
    let Some(them) = usize::try_from(deal.opponent).ok().and_then(|i| field.get(i)) else { return Ok(false) };
    let one = |lines: Vec<LineHint>| {
        let handed: Lines = Rc::new(move |seat| if seat == 0 { lines.clone() } else { Vec::new() });
        let mut seated =
            |seat: i32, against: &Deck| if seat == 0 { (seats.own)(against) } else { (seats.field)(against) };
        let decks = [mine, &them.deck];
        match_series::play_until(decks, (deal.seed, deal.opener), rig, &mut seated, Some(&handed), stopped)
    };
    let Some(was) = one(before)? else { return Ok(false) };
    let Some(is) = one(after)? else { return Ok(false) };
    (deal.before, deal.after) = (was.games, is.games);
    Ok(true)
}

/// A match won, drawn or lost by the deck's own seat.
fn points(games: &[SeriesGame]) -> i32 {
    match match_series::winner(games) {
        Some(0) => 2,
        None => 1,
        Some(_) => 0,
    }
}

/// The chance of `k` or more out of `n` at a chance of `p` each.
fn at_least(k: i32, n: i32, p: f64) -> f64 {
    if k <= 0 {
        return 1.0;
    }
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    let (mut ways, mut sum) = (0.0_f64, 0.0_f64);
    for i in 1..=n {
        ways += ln(f64::from(n - i + 1)) - ln(f64::from(i));
        if i >= k {
            sum += exp(ways + f64::from(i) * ln(p) + f64::from(n - i) * ln(1.0 - p));
        }
    }
    sum.clamp(0.0, 1.0)
}

/// The exact 95 % range of a share of which `k` of `n` were seen (Clopper and Pearson's), for any `n`, were they each on their own. The
/// two deals of a seed are not quite: they lean the same way more often than not, so a night's is a little narrower than it
/// says. All of it where there are none.
#[must_use]
pub fn range(k: i32, n: i32) -> (f64, f64) {
    // Where the chance rises through what is asked, by halves.
    let meets = |k: i32, wanted: f64| {
        let (mut low, mut high) = (0.0_f64, 1.0_f64);
        for _ in 0..50 {
            let middle = f64::midpoint(low, high);
            if at_least(k, n, middle) < wanted { low = middle } else { high = middle }
        }
        f64::midpoint(low, high)
    };
    let low = if k <= 0 || n <= 0 { 0.0 } else { meets(k, TAIL) };
    let high = if k >= n || n <= 0 { 1.0 } else { meets(k + 1, 1.0 - TAIL) };
    (low, high)
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// The titles of the lines in `a` that the search does not read in `b`.
fn only(a: &Knowledge, b: &Knowledge) -> Vec<String> {
    a.lines.iter().filter(|l| !holds(&b.lines, l)).map(|l| l.title.clone()).collect()
}

fn losses(run: &UnderWay) -> Vec<NightLoss> {
    let mut out: Vec<NightLoss> = Vec::new();
    for deal in &run.deals {
        let Some(them) = usize::try_from(deal.opponent).ok().and_then(|i| run.field.get(i)) else { continue };
        let turned = i32::from(points(&deal.after) == 0 && points(&deal.before) == 2);
        for (game, g) in (1_i32..).zip(&deal.after) {
            let first = g.first == 0;
            let at = out.iter().position(|l| l.deck == them.deck && l.first == first).unwrap_or_else(|| {
                let (deck, name) = (them.deck.clone(), them.name.clone());
                out.push(NightLoss { deck, name, first, lost: 0, of: 0, turned: 0, games: Vec::new() });
                out.len() - 1
            });
            let loss = &mut out[at];
            loss.of += 1;
            if g.winner == Some(1) {
                loss.lost += 1;
                if loss.games.len() < NAMED {
                    loss.games.push(LostGame { seed: deal.seed, opener: deal.opener, game, turns: g.turns });
                }
            }
            // Counted once a deal, by who opened it.
            if game == 1 {
                loss.turned += turned;
            }
        }
    }
    out.retain(|l| l.lost > 0);
    out.sort_by(|a, b| b.lost.cmp(&a.lost).then_with(|| b.turned.cmp(&a.turned)));
    out
}

/// A run's answer; none while a deal of it is left to play.
#[must_use]
pub fn judged(run: &UnderWay, now: i64) -> Option<Night> {
    if run.deals.is_empty() || !run.deals.iter().all(NightDeal::played) {
        return None;
    }
    let of = |order: std::cmp::Ordering| {
        count(run.deals.iter().filter(|d| points(&d.after).cmp(&points(&d.before)) == order).count())
    };
    let (ahead, behind) = (of(std::cmp::Ordering::Greater), of(std::cmp::Ordering::Less));
    let (low, high) = range(ahead, ahead + behind);
    let answer = if low > 0.5 {
        Answer::Better
    } else if high < 0.5 {
        Answer::Worse
    } else {
        Answer::NotShown
    };
    let won =
        |games: fn(&NightDeal) -> &[SeriesGame]| count(run.deals.iter().filter(|d| points(games(d)) == 2).count());
    Some(Night {
        at: run.at,
        ended: now,
        print: run.after.print.clone(),
        search: run.search.clone(),
        answer: answer.word().to_string(),
        ahead,
        behind,
        even: of(std::cmp::Ordering::Equal),
        low,
        high,
        since: run.before.at,
        won_before: won(|d| &d.before),
        won_after: won(|d| &d.after),
        came: only(&run.after, &run.before),
        went: only(&run.before, &run.after),
        field: run.field.iter().map(|o| o.name.clone()).collect(),
        losses: losses(run),
    })
}

/// A share in whole hundredths, for a sentence.
fn hundredths(share: f64) -> i32 {
    crate::ai::double_to_int((share * 100.0).round_ties_even())
}

impl Night {
    /// `answer`.
    #[must_use]
    pub fn says(&self) -> Answer {
        Answer::of(&self.answer)
    }

    /// The answer in a sentence or two, its count and its range with it, and since when it is measured, as `day` says a moment.
    #[must_use]
    pub fn words(&self, day: &dyn Fn(i64) -> String) -> String {
        let deals = self.ahead + self.behind + self.even;
        let decided = self.ahead + self.behind;
        let lead = match self.says() {
            Answer::Better => "Better",
            Answer::Worse => "Worse",
            Answer::NotShown => "Not shown",
        };
        let counted = format!(
            "{lead}: over the same {deals} deals, with what Ai knows now the deck did better on {}, worse on {} and alike on {} than \
             with what it knew on {}.",
            self.ahead,
            self.behind,
            self.even,
            day(self.since)
        );
        let (low, high) = (hundredths(self.low), hundredths(self.high));
        let ranged = if decided == 0 {
            " No deal ended otherwise than before.".to_string()
        } else {
            let share = hundredths(f64::from(self.ahead) / f64::from(decided));
            format!(" Where they differed it was ahead in {share} % (95 % range {low} to {high} %).")
        };
        let none = if self.says() == Answer::NotShown {
            " That is no gain and no loss: a small one does not show in so few deals, so the next night is held against the same day."
        } else {
            ""
        };
        format!("{counted}{ranged}{none}")
    }
}
