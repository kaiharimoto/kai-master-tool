//! `core/shootout/model/Decks.kt`: the decks a model's hands are dealt from, per stratum ([`Decks`]), and hands dealt
//! from them as a real shuffle would, kept for reading the model back out ([`Pool`]).
//!
//! Parity lane: `shootout-hands`.

use crate::kotlin::random::Random;
use crate::shootout::Thrown;

use super::hand::{DeckList, Hand};
use super::trial::Stratum;

/// `Decks`: yours as built or after your siding plan, and theirs likewise, per stratum. The deck alone has no
/// opponent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Decks {
    own: [Option<DeckList>; 6],
    theirs: [Option<DeckList>; 6],
}

impl Decks {
    /// `Decks(own, theirs)`: each stratum's decks; a stratum named twice keeps the last.
    pub fn new(own: &[(Stratum, DeckList)], theirs: &[(Stratum, DeckList)]) -> Self {
        let mut decks = Self::default();
        for (stratum, deck) in own {
            decks.own[stratum.ordinal()] = Some(deck.clone());
        }
        for (stratum, deck) in theirs {
            decks.theirs[stratum.ordinal()] = Some(deck.clone());
        }
        decks
    }

    /// `own`: your deck in `stratum`. Kotlin's `error` where there is none.
    pub fn own(&self, stratum: Stratum) -> Result<&DeckList, Thrown> {
        self.own[stratum.ordinal()].as_ref().ok_or_else(|| Thrown::state(format!("no deck for {}", stratum.name())))
    }

    /// `theirs`: their deck in `stratum`, or none for the deck alone.
    pub fn theirs(&self, stratum: Stratum) -> Option<&DeckList> {
        self.theirs[stratum.ordinal()].as_ref()
    }

    /// `deal`: a hand and the opponent's, dealt as a real shuffle would in `stratum`: yours first, from one random.
    pub fn deal(&self, stratum: Stratum, random: &mut Random) -> Result<(Hand, Option<Hand>), Thrown> {
        let own = self.own(stratum)?.draw(size(stratum.hand_size()), random)?;
        let theirs = match self.theirs(stratum) {
            Some(deck) => Some(deck.draw(size(stratum.opponent_hand_size()), random)?),
            None => None,
        };
        Ok((own, theirs))
    }

    /// `alone`: the deck on its own, first and second.
    pub fn alone(deck: &DeckList) -> Self {
        Self::new(&[(Stratum::AloneFirst, deck.clone()), (Stratum::AloneSecond, deck.clone())], &[])
    }

    /// `matchup`: game one both ways, and sided both ways when both plans are given.
    pub fn matchup(
        deck: &DeckList,
        theirs: &DeckList,
        sided: Option<&DeckList>,
        theirs_sided: Option<&DeckList>,
    ) -> Self {
        let mut own = vec![(Stratum::G1First, deck.clone()), (Stratum::G1Second, deck.clone())];
        let mut opp = vec![(Stratum::G1First, theirs.clone()), (Stratum::G1Second, theirs.clone())];
        if let (Some(sided), Some(theirs_sided)) = (sided, theirs_sided) {
            own.push((Stratum::SidedFirst, sided.clone()));
            own.push((Stratum::SidedSecond, sided.clone()));
            opp.push((Stratum::SidedFirst, theirs_sided.clone()));
            opp.push((Stratum::SidedSecond, theirs_sided.clone()));
        }
        Self::new(&own, &opp)
    }
}

fn size(n: usize) -> i32 {
    i32::try_from(n).expect("five or six")
}

/// `Pool`: hands dealt as a real shuffle would, kept for reading the model back out. Seeded, so a report is the same
/// twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pool {
    /// The stratum they were dealt in.
    pub stratum: Stratum,
    /// Your hands.
    pub hands: Vec<Hand>,
    /// The opponent's, one a hand, or none for the deck alone.
    pub opponents: Vec<Option<Hand>>,
}

impl Pool {
    /// `size`.
    pub fn size(&self) -> usize {
        self.hands.len()
    }

    /// `deal`: `size` hands in `stratum` from `Random(seed)`, one random for them all.
    pub fn deal(decks: &Decks, stratum: Stratum, size: usize, seed: i64) -> Result<Self, Thrown> {
        let mut random = Random::new(seed);
        let mut hands = Vec::with_capacity(size);
        let mut opponents = Vec::with_capacity(size);
        for _ in 0..size {
            let (hand, opponent) = decks.deal(stratum, &mut random)?;
            hands.push(hand);
            opponents.push(opponent);
        }
        Ok(Self { stratum, hands, opponents })
    }
}
