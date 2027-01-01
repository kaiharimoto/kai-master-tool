//! A match between two people's apps, as the host holds it (B176): which game ended how, who is ready for the next and with what, and
//! what is dealt then. The score, who chooses and what may be sided are the Lounge's own rules ([`lounge_match`]).
//!
//! - **A game's result is fixed as it ends.** Only a take-back the other agreed to changes it, and that undoes both readies.
//! - **Being ready is a state.** It names its game, so what comes late counts for none, and saying it ten times is saying it once.
//! - **What is sided is told to nobody**: the other learns that a seat is ready, and nothing else. Nor is who goes first said before
//!   the game is dealt.
//! - **A game is dealt with its copies numbered anew.** A copy's number goes by its place in the list it was dealt from, and one seen in
//!   the last game would tell what was sided before it.
//!
//! An app of before says nothing of any of this: then the host is ready for both, and the decks are as they were brought.

use crate::ai::web::one_line;
use crate::duel::lounge::lounge_match::{self, MatchScore};
use crate::duel::rules::DuelRandom;
use crate::kotlinx::{self, Config};
use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::stored::generated::TestGame;

use super::duel_host;
use super::duel_wire::{Next, Played};

const JSON: Config = Config { ignore_unknown_keys: true, coerce_input_values: true, ..Config::DEFAULT };

/// The games a match is the best of.
const GAMES: i32 = 3;
/// How often a seat may be ready no longer between two games: each time the other is told. Being ready is always heard.
const CHANGES: i32 = 30;
/// The most games of a match a host is believed to say were played, draws among them.
const MOST: i32 = 99;

/// How a game ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ended {
    /// Its winner; none for a draw.
    pub winner: Option<i32>,
    /// Who went first.
    pub first: i32,
}

/// A game to deal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deal {
    /// Its number in its match, from 1.
    pub game: i32,
    /// Each seat's Main and Extra Deck, in an order of chance's.
    pub decks: [(Vec<i32>, Vec<i32>); 2],
    /// Who goes first; none for a match's first game, which is rolled for.
    pub first: Option<i32>,
}

/// What a seat said of the next game.
#[derive(Debug, Clone, Default)]
struct Said {
    /// The deck it is ready with; none while it is not.
    deck: Option<Deck>,
    first: Option<bool>,
    changes: i32,
}

/// The match at a host's table.
#[derive(Debug, Clone)]
pub struct NetMatch {
    brought: [Deck; 2],
    /// The guest's app knows of matches.
    plays: bool,
    /// As it stood when the game on the table was dealt.
    before: MatchScore,
    ended: Option<Ended>,
    said: [Said; 2],
}

fn place(seat: i32) -> Option<usize> {
    usize::try_from(seat).ok().filter(|i| *i < 2)
}

fn codes(ids: &[CardId], seed: i64) -> Vec<i32> {
    DuelRandom::riffle(ids, seed).iter().map(|id| id.0).collect()
}

kotlinx_class! {
    /// A deck as it was brought to a table, by its codes.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Brought {
        /// Its Main Deck.
        "main" => pub main: Vec<i32> = Vec::new(),
        /// Its Extra Deck.
        "extra" => pub extra: Vec<i32> = Vec::new(),
        /// Its Side Deck.
        "side" => pub side: Vec<i32> = Vec::new(),
    }
}

impl Brought {
    /// `deck`, by its codes.
    #[must_use]
    pub fn of(deck: &Deck) -> Self {
        let codes = |ids: &[CardId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
        Self { main: codes(&deck.main), extra: codes(&deck.extra), side: codes(&deck.side) }
    }

    /// The deck of these codes.
    #[must_use]
    pub fn deck(&self) -> Deck {
        let ids = |of: &[i32]| of.iter().map(|c| CardId(*c)).collect::<Vec<_>>();
        Deck { main: ids(&self.main), extra: ids(&self.extra), side: ids(&self.side) }
    }
}

kotlinx_class! {
    /// A host's table while a guest sits at it, as it is kept in a file of its own on this device alone, for an app that ends in the middle of
    /// a duel (B1341): the same port, secret and token let the same guest back to the same seat. The duel itself is in its own file.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OpenTable {
        /// The duel's id: of another it says nothing.
        "duel" => pub duel: String,
        /// The port it was open on.
        "port" => pub port: i32,
        /// The secret of its code.
        "secret" => pub secret: i32,
        /// The guest's token.
        "token" => pub token: String,
        /// What waits for the guest.
        "windows" => pub windows: String = String::new(),
        /// Which of the games dealt at the table it is, from 1.
        "game" => pub game: i32 = 1,
        /// The host's deck as it was brought.
        "host" => pub host: Brought,
        /// The guest's.
        "guest" => pub guest: Brought,
        /// The guest's app knows of matches.
        "plays" => pub plays: bool = false,
        /// How the match stood as this game was dealt.
        "before" => pub before: MatchScore,
    }
}

kotlinx_class! {
    /// A match at one table, played by one person for both seats, as it is kept in a file of its own on this device alone, for an app that ends
    /// before the match does (B1708). The duel on the table is in its own file.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OwnTable {
        /// The duel's id: of another it says nothing.
        "duel" => pub duel: String,
        /// How the match stood as this game was dealt.
        "before" => pub before: MatchScore,
        /// The first seat's deck as it was brought.
        "one" => pub one: Brought,
        /// The second's.
        "two" => pub two: Brought,
        /// The first seat's as it was last sided; none where it never was.
        "oneSided" => pub one_sided: Option<Brought> = None,
        /// The second's.
        "twoSided" => pub two_sided: Option<Brought> = None,
    }
}

/// `t` as its file has it.
#[must_use]
pub fn write_own(t: &OwnTable) -> String {
    kotlinx::encode(t, &JSON).unwrap_or_default()
}

/// The match a file has; none for what is no match, or is over.
#[must_use]
pub fn read_own(text: &str) -> Option<OwnTable> {
    let read = kotlinx::decode::<OwnTable>(text, &JSON).ok()?;
    let score = believed(&MatchScore { sided: vec![false, false], ..read.before.clone() })?;
    (!read.duel.is_empty() && !score.over()).then_some(read)
}

/// `t` as its file has it.
#[must_use]
pub fn write_table(t: &OpenTable) -> String {
    kotlinx::encode(t, &JSON).unwrap_or_default()
}

/// The table a file has; none for what is no table.
#[must_use]
pub fn read_table(text: &str) -> Option<OpenTable> {
    let read = kotlinx::decode::<OpenTable>(text, &JSON).ok()?;
    let sound = !read.token.is_empty() && read.game > 0;
    sound.then_some(read).filter(|t| believed(&MatchScore { sided: vec![false, false], ..t.before.clone() }).is_some())
}

/// Why a deck may not be played as it is sided, or none. One as it was brought always may, whatever a table let in with it.
#[must_use]
pub fn check(brought: &Deck, sided: &Deck, is_extra: &dyn Fn(CardId) -> Option<bool>) -> Option<String> {
    let parts = |of: &Deck| {
        [&of.main, &of.extra, &of.side].map(|ids| {
            let mut ids = ids.clone();
            ids.sort_unstable();
            ids
        })
    };
    if parts(brought) == parts(sided) { None } else { lounge_match::check(brought, sided, is_extra) }
}

impl NetMatch {
    /// A table's match as its first game is dealt, each deck as it was brought. `plays` whether the guest's app can say that it is ready.
    #[must_use]
    pub fn new(brought: [Deck; 2], plays: bool) -> Self {
        Self { brought, plays, before: lounge_match::start(GAMES), ended: None, said: Default::default() }
    }

    /// The match as its table was kept, with the game that lay on it: nobody is ready, and how that game stands is the table's to say.
    #[must_use]
    pub fn again(kept: &OpenTable) -> Self {
        let brought = [kept.host.deck(), kept.guest.deck()];
        Self { brought, plays: kept.plays, before: kept.before.clone(), ended: None, said: Default::default() }
    }

    /// The match at one table as it was kept, with the game that lay on it.
    #[must_use]
    pub fn of_its_own(kept: &OwnTable) -> Self {
        let brought = [kept.one.deck(), kept.two.deck()];
        Self { brought, plays: true, before: kept.before.clone(), ended: None, said: Default::default() }
    }

    /// Both decks as they were brought, and the score as the game on the table was dealt: what a table is kept with.
    #[must_use]
    pub fn kept(&self) -> ([Brought; 2], MatchScore) {
        (self.brought.each_ref().map(Brought::of), self.before.clone())
    }

    /// Whether both apps know of matches: else nobody sides, and the host is ready for both.
    #[must_use]
    pub fn plays(&self) -> bool {
        self.plays
    }

    /// The game on the table is over. Said again it is nothing: whatever is done to the table after it, that is how it ended.
    pub fn ends(&mut self, how: Ended) {
        self.ended.get_or_insert(how);
    }

    /// A move was taken back, as the other agreed: the game is over as the table says now, or is not. Nobody is ready any more.
    pub fn taken_back(&mut self, how: Option<Ended>) {
        self.ended = how;
        self.nobody_ready();
    }

    fn nobody_ready(&mut self) {
        self.said = Default::default();
    }

    /// The match with the game on the table counted once it is over.
    fn counted(&self) -> MatchScore {
        let Some(Ended { winner, first }) = self.ended else { return self.before.clone() };
        let after = lounge_match::after(&self.before, winner, first);
        // One that cannot say it leaves the choice to the host.
        let chooser = if self.plays { after.chooser } else { after.chooser.map(|_| 0) };
        MatchScore { chooser, ..after }
    }

    /// How it stands, for the line by the names and for the guest: none before the first game has ended. Who goes first is not in it.
    #[must_use]
    pub fn score(&self) -> Option<MatchScore> {
        let counted = self.counted();
        let sided = vec![self.ready(0), self.ended.is_some() && (self.ready(1) || !self.plays)];
        (counted.games > 0).then_some(MatchScore { sided, first: None, ..counted })
    }

    /// Whether a seat is ready for the next game.
    #[must_use]
    pub fn ready(&self, seat: i32) -> bool {
        place(seat).is_some_and(|i| self.said[i].deck.is_some())
    }

    /// The game a table that has ended waits to deal, by its number in its match: 1 once the last match is over.
    #[must_use]
    pub fn waits_for(&self) -> Option<i32> {
        self.ended?;
        let counted = self.counted();
        Some(if counted.over() { 1 } else { counted.game() })
    }

    /// Whether what the host's app keeps of this table's duels is not to be looked at yet: it holds the other player's whole deck, and
    /// they are still to play it.
    #[must_use]
    pub fn hides(&self) -> bool {
        !self.counted().over()
    }

    /// What a seat says of the next game. Whether that is another thing for the other to be told; what is not of the game waited for, or
    /// comes too often, is passed by.
    ///
    /// # Errors
    ///
    /// Why a deck is not the one brought, for that seat alone.
    pub fn next(&mut self, seat: i32, says: &Next, is_extra: &dyn Fn(CardId) -> Option<bool>) -> Result<bool, String> {
        let Some(i) = place(seat).filter(|_| self.waits_for() == Some(says.game)) else { return Ok(false) };
        let was = self.said[i].deck.is_some();
        if was && !says.ready && self.said[i].changes >= CHANGES {
            return Err(
                "You have changed your mind often enough: you are ready with the deck as you said it last".into()
            );
        }
        // One refused changes nothing, and may be dealt before another is said.
        let still = |why: String| {
            if was { format!("{why}. You are ready as before, with the deck as it was then") } else { why }
        };
        let deck = if !says.ready {
            None
        } else if says.game == 1 || !self.plays {
            // A new match is played with what was brought, and so is every game with somebody who cannot side.
            Some(self.brought[i].clone())
        } else {
            if let Some(why) = duel_host::too_large(says.main.len(), says.extra.len(), says.side.len()) {
                return Err(still(why));
            }
            let ids = |of: &[i32]| of.iter().map(|c| CardId(*c)).collect::<Vec<_>>();
            let sided = Deck { main: ids(&says.main), extra: ids(&says.extra), side: ids(&says.side) };
            if let Some(why) = check(&self.brought[i], &sided, is_extra) {
                return Err(still(why));
            }
            Some(sided)
        };
        let is = deck.is_some();
        let said = &mut self.said[i];
        (said.deck, said.first) = (deck, says.first.filter(|_| says.ready));
        said.changes += i32::from(was && !is);
        Ok(was != is)
    }

    /// The next game, once both are ready and the other player is `there`; from then on it is the one on the table.
    ///
    /// `seed` is a chance of its own: never the duel's, nor anything worked out from it. A guest is shown its own copies' numbers, whose
    /// order comes of this one.
    pub fn deals(&mut self, there: bool, seed: i64) -> Option<Deal> {
        let game = self.waits_for().filter(|_| there)?;
        let [Some(host), guest] = [&self.said[0].deck, &self.said[1].deck] else { return None };
        let guest = if self.plays { guest.as_ref()? } else { &self.brought[1] };
        let of = |deck: &Deck, n: i64| {
            let own = seed.wrapping_add(n);
            (codes(&deck.main, own), codes(&deck.extra, own.wrapping_add(1)))
        };
        let decks = [of(host, 0), of(guest, 2)];
        let counted = self.counted();
        let fresh = counted.over();
        let chosen = counted.chooser.filter(|_| !fresh).map(|chooser| {
            let first = place(chooser).and_then(|i| self.said[i].first).unwrap_or(true);
            if first { chooser } else { 1 - chooser }
        });
        self.before =
            if fresh { lounge_match::start(GAMES) } else { MatchScore { siding: false, chooser: None, ..counted } };
        (self.ended, self.said) = (None, Default::default());
        Some(Deal { game, decks, first: chosen })
    }
}

/// The score a host says, as far as it can be one: two seats, no more games won than a match has, and nothing of who goes first. None for
/// what no match comes to.
#[must_use]
pub fn believed(said: &MatchScore) -> Option<MatchScore> {
    let [one, two] = said.wins[..] else { return None };
    let won = |n: i32| (0..=lounge_match::need(GAMES)).contains(&n);
    let sound = said.best_of == GAMES
        && won(one)
        && won(two)
        && one.min(two) < lounge_match::need(GAMES)
        && (one + two..=MOST).contains(&said.games)
        && said.sided.len() == 2
        && said.chooser.is_none_or(|c| place(c).is_some());
    sound.then(|| MatchScore { first: None, ..said.clone() })
}

/// How a game of a table of two devices is named among those of practice, before what tells it from the others.
const LOGGED: &str = "g-net-";

/// The name a game dealt here has on Prep.
#[must_use]
pub fn logged(now: i64, deal: u32) -> String {
    format!("{LOGGED}{now}-{deal}")
}

/// Games of practice as Ai and its scripts may read them: whom one was against, or what they played, is the other player's own word
/// where the game came over the network. It stands in quotation marks there, one line, as any words from outside.
#[must_use]
pub fn as_told(mut games: Vec<TestGame>) -> Vec<TestGame> {
    for g in games.iter_mut().filter(|g| g.id.starts_with(LOGGED)) {
        g.opponent_name = one_line::quoted(&g.opponent_name, duel_host::MAX_NAME);
    }
    games
}

/// A name another device sent, as this one shows and keeps it: one line, with nothing in it that cannot be seen.
#[must_use]
pub fn plain(name: &str) -> String {
    one_line::flat(name, duel_host::MAX_NAME)
}

/// The deck the other player says they played, as one plain line; none for a name with nothing in it.
#[must_use]
pub fn named(says: &Played) -> Option<String> {
    let name = plain(&says.name);
    (!name.is_empty()).then_some(name)
}
