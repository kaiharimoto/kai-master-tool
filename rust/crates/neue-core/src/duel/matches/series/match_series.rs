//! `core/duel/match/series/MatchSeries.kt`: one simulated best of three. The first to go first is given, the loser goes
//! first after; each deck sides before games two and three for the turn it plays; a seat knows the other deck as it was
//! registered, never as it was sided.
//!
//! Parity lane: `match-series`.

use std::rc::Rc;

use crate::duel::Thrown;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::log::{DuelGame, DuelHeader};
use crate::duel::mapper::compare::version_compare::DeckChange;
use crate::duel::record::duel_results::Engine;
use crate::duel::search::playbook_order::LineHint;
use crate::duel::search::seat_door::DoorPlayer;
use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::siding::deck_siding::{SidePlan, post_side};

use super::super::ai_match::{AiMatch, Cut, Player};
use super::super::match_referee::MatchRules;
use super::super::match_table::{self, MatchSeat, MatchTable, Reaches};

/// `SeriesDeck`: a deck and how it sides, going first and second.
#[derive(Debug, Clone, Default)]
pub struct SeriesDeck {
    /// `id`.
    pub id: String,
    /// `name`.
    pub name: String,
    /// `deck`.
    pub deck: Deck,
    /// `first`.
    pub first: SidePlan,
    /// `second`.
    pub second: SidePlan,
}

impl SeriesDeck {
    /// `plan(goesFirst)`.
    #[must_use]
    pub fn plan(&self, goes_first: bool) -> &SidePlan {
        if goes_first { &self.first } else { &self.second }
    }
}

kotlinx_class! {
    /// `SeriesGame`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SeriesGame {
        /// `first`: who went first.
        "first" => pub first: i32,
        /// `winner`.
        "winner" => pub winner: Option<i32> = None,
        /// `how`.
        "how" => pub how: String = String::new(),
        /// `turns`.
        "turns" => pub turns: i32 = 0,
    }
}

kotlinx_class! {
    /// `SeriesMatch`: a best of three on a seed.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SeriesMatch {
        /// `seed`.
        "seed" => pub seed: i64,
        /// `opener`: who went first in game one.
        "opener" => pub opener: i32,
        /// `games`.
        "games" => pub games: Vec<SeriesGame> = Vec::new(),
        /// `winner`.
        "winner" => pub winner: Option<i32> = None,
    }
}

/// `BEST_OF`.
pub const BEST_OF: usize = 3;
/// The games a match takes at most: two players who draw again and again would never be done.
pub const MOST: usize = 7;
/// `TURNS`: a game's turns at most.
pub const TURNS: i32 = 10;
/// `SEED`.
pub const SEED: i64 = 1_000_003;

/// `seeds(pairs, base)`: each seed twice, each side going first once.
#[must_use]
pub fn seeds(pairs: i32, base: i64) -> Vec<(i64, i32)> {
    (0..i64::from(pairs)).map(|i| mix(base, i)).flat_map(|s| [(s, 0), (s, 1)]).collect()
}

/// `gameSeed(seed, game)`.
#[must_use]
pub fn game_seed(seed: i64, game: i32) -> i64 {
    mix(seed, i64::from(1_000_i32.wrapping_add(game)))
}

/// `nextFirst(last)`: the loser goes first; after a draw somebody is chosen by chance again, the same for every match of this seed.
#[must_use]
pub fn next_first(games: &[SeriesGame], seed: i64) -> i32 {
    let Some(last) = games.last() else { return 0 };
    let chance = || i32::from((game_seed(seed, i32::try_from(games.len()).unwrap_or(0)) >> 32) & 1 == 1);
    last.winner.map_or_else(chance, |w| 1_i32.wrapping_sub(w))
}

fn wins(games: &[SeriesGame], seat: i32) -> usize {
    games.iter().filter(|g| g.winner == Some(seat)).count()
}

/// `winner(games)`: whoever has won two; none for a match that is not over, or one that reached [`MOST`] games without that.
///
/// A match is won by two wins alone, by the tournament policy's 2.5, and a drawn game is played past. Three games were the end here,
/// and one win beside two draws was a match won (B1819).
#[must_use]
pub fn winner(games: &[SeriesGame]) -> Option<i32> {
    [0, 1].into_iter().find(|seat| wins(games, *seat) > BEST_OF / 2)
}

/// `over(games)`.
#[must_use]
pub fn over(games: &[SeriesGame]) -> bool {
    games.len() >= MOST || winner(games).is_some()
}

/// `decksFor(d, game, goesFirst, isExtra)`: the deck as it is played in this game.
#[must_use]
pub fn deck_for(d: &SeriesDeck, game: usize, goes_first: bool, is_extra: &dyn Fn(CardId) -> bool) -> Deck {
    if game == 1 { d.deck.clone() } else { post_side(&d.deck, d.plan(goes_first), is_extra) }
}

/// `known(registered, game, isExtra)`: what the other seat may know of a deck: its lists as registered, and after game
/// one any card of its Side Deck among them.
#[must_use]
pub fn known(registered: &Deck, game: usize, is_extra: &dyn Fn(CardId) -> bool) -> Deck {
    let mut deck = registered.clone();
    let side = std::mem::take(&mut deck.side);
    if game != 1 {
        for card in side {
            if is_extra(card) { &mut deck.extra } else { &mut deck.main }.push(card);
        }
    }
    deck
}

/// A seat's own playbook lines, by seat.
pub type Lines = Rc<dyn Fn(i32) -> Vec<LineHint>>;
/// Makes a seat's player, told the other deck as registered.
pub type Players<'a> = dyn FnMut(i32, &Deck) -> Box<dyn DoorPlayer> + 'a;

/// What a match is played with, whatever its decks.
pub struct Rig<'a> {
    /// `kit`.
    pub kit: &'a GoldfishKit,
    /// `isExtra`.
    pub is_extra: &'a dyn Fn(CardId) -> bool,
    /// `turns`.
    pub turns: i32,
}

/// `play(a, b, seed, opener, kit, players, isExtra, turns, lines)`: one best of three.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn play(
    decks: [&SeriesDeck; 2],
    (seed, opener): (i64, i32),
    rig: &Rig<'_>,
    players: &mut Players<'_>,
    lines: Option<&Lines>,
) -> Result<SeriesMatch, Thrown> {
    let never: Stopped = Rc::new(|| false);
    let played = play_until(decks, (seed, opener), rig, players, lines, &never)?;
    Ok(played.expect("nothing stops it"))
}

/// Whether a match is to stop.
pub type Stopped = Rc<dyn Fn() -> bool>;

/// [`play`], stopped between two cues as soon as `stopped` says so; none then, as a match cut short is no match.
///
/// # Errors
///
/// As [`play`]'s.
pub fn play_until(
    decks: [&SeriesDeck; 2],
    (seed, opener): (i64, i32),
    rig: &Rig<'_>,
    players: &mut Players<'_>,
    lines: Option<&Lines>,
    stopped: &Stopped,
) -> Result<Option<SeriesMatch>, Thrown> {
    let mut games: Vec<SeriesGame> = Vec::new();
    let mut first = opener;
    while !over(&games) {
        let n = games.len() + 1;
        let codes = |ids: &[CardId]| ids.iter().map(|c| c.0).collect::<Vec<i32>>();
        let seats: Vec<MatchSeat> = (0_i32..)
            .zip(decks)
            .enumerate()
            .map(|(i, (seat, d))| {
                let list = deck_for(d, n, seat == first, rig.is_extra);
                MatchSeat {
                    name: match_table::place_name(i),
                    deck_id: Some(d.id.clone()),
                    deck_name: d.name.clone(),
                    main: codes(&list.main),
                    extra: codes(&list.extra),
                    connection: "Series".to_string(),
                    ..MatchSeat::default()
                }
            })
            .collect();
        let game = i32::try_from(n).expect("a few games");
        let id = format!("series-{seed}-{opener}-{n}");
        let header =
            DuelHeader { opening_roll: false, first, ..match_table::header(&id, game_seed(seed, game), &seats, 0) };
        let rules = MatchRules::of_the_app_s_own(rig.turns);
        let mut reaches = Reaches::default();
        if let Some(lines) = lines.cloned() {
            reaches.lines = Box::new(move |seat| lines(seat));
        }
        let catalog = Rc::new(rig.kit.catalog.clone());
        let table = MatchTable::new(DuelGame::start(&header, 0)?, catalog, rules, reaches);
        let mut player = |seat: i32, against: &SeriesDeck| players(seat, &known(&against.deck, n, rig.is_extra));
        let seated = [player(0, decks[1]), player(1, decks[0])];
        let engines = seated
            .iter()
            .map(|p| Engine { connection: "Series".to_string(), model: p.engine(), no_brain: false })
            .collect();
        let quiet = Rc::new(std::cell::RefCell::new(|_: &str| {}));
        let seated = seated.into_iter().map(Player::Door).collect();
        let mut m = AiMatch::new(table, seated, engines, quiet, Some(rig.kit.clone()));
        let asked = stopped.clone();
        m.cut = Box::new(move || asked().then_some(Cut::Stopped));
        let end = m.run()?.and_then(|end| end.result);
        if stopped() {
            return Ok(None);
        }
        let g = SeriesGame {
            first,
            winner: end.as_ref().and_then(|r| r.winner),
            how: end.as_ref().map(|r| r.how.clone()).unwrap_or_default(),
            turns: end.as_ref().map_or(m.table.state().turn, |r| r.turns),
        };
        games.push(g);
        first = next_first(&games, seed);
    }
    let winner = winner(&games);
    Ok(Some(SeriesMatch { seed, opener, games, winner }))
}

/// `changed(deck, change, isExtra, canonical)`: the deck with a change made to it; none where it does not hold the
/// copies taken out.
#[must_use]
pub fn changed(
    deck: &Deck,
    change: &DeckChange,
    is_extra: &dyn Fn(CardId) -> bool,
    canonical: &dyn Fn(i32) -> i32,
) -> Option<Deck> {
    let mut out = deck.clone();
    for _ in 0..change.copies {
        if let Some(code) = change.out {
            let at = |list: &[CardId]| list.iter().position(|c| canonical(c.0) == canonical(code));
            if let Some(i) = at(&out.main) {
                out.main.remove(i);
            } else {
                let i = at(&out.extra)?;
                out.extra.remove(i);
            }
        }
    }
    for _ in 0..change.copies {
        if let Some(code) = change.into {
            let card = CardId(code);
            if is_extra(card) { &mut out.extra } else { &mut out.main }.push(card);
        }
    }
    Some(out)
}

/// `mix(a, b)`: one number of two, as `SplitMix64` mixes.
#[must_use]
pub(crate) fn mix(a: i64, b: i64) -> i64 {
    let shift = |z: i64, by: u32| z ^ (z.cast_unsigned() >> by).cast_signed();
    let z = a.wrapping_add(b.wrapping_mul(-7_046_029_254_386_353_131));
    let z = shift(z, 30).wrapping_mul(-4_658_895_280_553_007_687);
    let z = shift(z, 27).wrapping_mul(-7_723_592_293_110_705_685);
    shift(z, 31)
}
