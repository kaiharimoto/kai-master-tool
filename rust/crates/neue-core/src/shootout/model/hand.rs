//! `core/shootout/model/Hand.kt`: a hand as copies per card ([`Hand`]), over one deck's cards numbered from 0, and a
//! deck likewise ([`DeckList`]), dealt as a real shuffle would.
//!
//! Parity lane: `shootout-hands`.

use crate::kotlin::random::Random;
use crate::shootout::{Thrown, double};

/// `Hand`: copies per card. Two hands with the same copies and the same draw are the same hand.
///
/// A hand of six (the player going second's, five dealt and one drawn for the turn) may name its draw: the card drawn
/// for the turn, one of the copies counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hand {
    counts: Vec<i32>,
    draw: Option<usize>,
    size: i32,
    cards: Vec<usize>,
}

impl Hand {
    /// `NONE`: no draw named.
    pub const NONE: i32 = -1;

    /// `OPENING`: cards in an opening hand; a sixth is the turn's draw.
    pub const OPENING: i32 = 5;

    /// `Hand(counts, draw)`: Kotlin requires no negative count, and a draw that is [`Hand::NONE`] or a card held.
    pub fn new(counts: &[i32], draw: i32) -> Result<Self, Thrown> {
        if !counts.iter().all(|c| *c >= 0) {
            return Err(Thrown::argument("a hand cannot hold a negative number of copies"));
        }
        let named = usize::try_from(draw).ok().filter(|d| *d < counts.len() && counts[*d] > 0);
        if draw != Self::NONE && named.is_none() {
            return Err(Thrown::argument(format!("the draw {draw} is not in the hand")));
        }
        Ok(Self::made(counts.to_vec(), named))
    }

    fn made(counts: Vec<i32>, draw: Option<usize>) -> Self {
        let size = counts.iter().fold(0_i32, |sum, c| sum.wrapping_add(*c));
        let cards = (0..counts.len()).filter(|c| counts[*c] > 0).collect();
        Self { counts, draw, size, cards }
    }

    /// `draw`: the card drawn for the turn, if one is named.
    pub fn draw(&self) -> Option<usize> {
        self.draw
    }

    /// `draw` as Kotlin's `Int`: [`Hand::NONE`] for none.
    pub fn draw_int(&self) -> i32 {
        self.draw.map_or(Self::NONE, |d| i32::try_from(d).expect("a card of an Int array"))
    }

    /// `universe`: how many different cards the deck's numbering has, held or not.
    pub fn universe(&self) -> usize {
        self.counts.len()
    }

    /// `size`: how many cards are in the hand, the draw too.
    pub fn size(&self) -> i32 {
        self.size
    }

    /// `cards`: the cards held, each once, in ascending order.
    pub fn cards(&self) -> &[usize] {
        &self.cards
    }

    /// `get(card)`: copies of `card` held, the draw too.
    pub fn get(&self, card: usize) -> i32 {
        self.counts[card]
    }

    /// `has`.
    pub fn has(&self, card: usize) -> bool {
        self.counts[card] > 0
    }

    /// `opened`: copies of `card` in the opening hand, held less the draw.
    pub fn opened(&self, card: usize) -> i32 {
        self.counts[card] - i32::from(Some(card) == self.draw)
    }

    /// `swap`: one copy of `out` given up for one of `into`. An opened copy is given up while there is one, so the draw
    /// stays; when `out` is held only as the draw, `into` is the draw instead. Kotlin requires a copy of `out`.
    pub fn swap(&self, out: usize, into: usize) -> Result<Self, Thrown> {
        if self.counts[out] <= 0 {
            return Err(Thrown::argument(format!("the hand holds no copy of card {out} to give up")));
        }
        let mut c = self.counts.clone();
        c[out] -= 1;
        c[into] = c[into].wrapping_add(1);
        let draw = if Some(out) == self.draw && self.opened(out) == 0 { Some(into) } else { self.draw };
        Ok(Self::made(c, draw))
    }

    /// `swapDraw`: the draw given up for `into`. Kotlin requires a draw.
    pub fn swap_draw(&self, into: usize) -> Result<Self, Thrown> {
        let Some(draw) = self.draw else { return Err(Thrown::argument("the hand has no draw to give up")) };
        let mut c = self.counts.clone();
        c[draw] -= 1;
        c[into] = c[into].wrapping_add(1);
        Ok(Self::made(c, Some(into)))
    }

    /// `withDraw`: the same copies with `card` named as the draw ([`Hand::NONE`] for none).
    pub fn with_draw(&self, card: i32) -> Result<Self, Thrown> {
        Self::new(&self.counts, card)
    }

    /// `toCounts`: the copies, as a fresh array.
    pub fn to_counts(&self) -> Vec<i32> {
        self.counts.clone()
    }

    /// `hashCode`: `31 * counts.contentHashCode() + draw`, wrapping as an `Int`.
    pub fn hash_code(&self) -> i32 {
        let content = self.counts.iter().fold(1_i32, |h, c| h.wrapping_mul(31).wrapping_add(*c));
        content.wrapping_mul(31).wrapping_add(self.draw_int())
    }

    /// `toString`: `Hand(0, 2×2; draw 2)`.
    pub fn to_text(&self) -> String {
        let cards: Vec<String> = self
            .cards
            .iter()
            .map(|c| if self.counts[*c] == 1 { format!("{c}") } else { format!("{c}\u{d7}{}", self.counts[*c]) })
            .collect();
        let end = match self.draw {
            None => ")".to_string(),
            Some(d) => format!("; draw {d})"),
        };
        format!("Hand({}{end}", cards.join(", "))
    }

    /// `of`: a hand over `universe` cards holding one copy per mention in `cards`. Kotlin throws for a card past the
    /// numbering.
    pub fn of(universe: usize, cards: &[usize]) -> Result<Self, Thrown> {
        let mut c = vec![0_i32; universe];
        for card in cards {
            let slot = c.get_mut(*card).ok_or_else(|| Thrown::index(format!("card {card} of {universe}")))?;
            *slot = slot.wrapping_add(1);
        }
        Self::new(&c, Self::NONE)
    }
}

/// `DeckList`: a deck as copies per card, over the same numbering as its hands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckList {
    copies: Vec<i32>,
    size: i32,
}

impl DeckList {
    /// `DeckList(copies)`.
    pub fn new(copies: &[i32]) -> Self {
        let size = copies.iter().fold(0_i32, |sum, c| sum.wrapping_add(*c));
        Self { copies: copies.to_vec(), size }
    }

    /// `universe`.
    pub fn universe(&self) -> usize {
        self.copies.len()
    }

    /// `size`: how many cards are in the deck.
    pub fn size(&self) -> i32 {
        self.size
    }

    /// `get(card)`: copies of `card` in the deck.
    pub fn get(&self, card: usize) -> i32 {
        self.copies[card]
    }

    /// `draw`: an opening hand of `n` dealt as a real shuffle would. Past [`Hand::OPENING`] the last card dealt is the
    /// turn's draw. Kotlin requires `n` from 0 to the deck's size.
    pub fn draw(&self, n: i32, random: &mut Random) -> Result<Hand, Thrown> {
        if !(0..=self.size).contains(&n) {
            return Err(Thrown::argument(format!("cannot deal {n} from a deck of {}", self.size)));
        }
        let mut pile: Vec<usize> = Vec::new();
        for (c, copies) in self.copies.iter().enumerate() {
            for _ in 0..*copies {
                pile.push(c);
            }
        }
        let mut hand = vec![0_i32; self.universe()];
        let count = usize::try_from(n).expect("checked above");
        for i in 0..count {
            let left = self.size - i32::try_from(i).expect("below the size");
            let j = i + usize::try_from(random.next_int_until(left)).expect("at least 0");
            pile.swap(i, j);
            hand[pile[i]] += 1;
        }
        let draw = if n > Hand::OPENING { i32::try_from(pile[count - 1]).expect("a card") } else { Hand::NONE };
        Hand::new(&hand, draw)
    }

    /// `drawnShare`: the chance each card is the turn's draw, any copy of the deck alike.
    pub fn drawn_share(&self) -> Vec<f64> {
        self.copies.iter().map(|c| if self.size == 0 { 0.0 } else { double(*c) / double(self.size) }).collect()
    }

    /// `rest`: the cards still in the deck once `hand` is dealt.
    pub fn rest(&self, hand: &Hand) -> Vec<i32> {
        (0..self.universe()).map(|it| (self.copies[it] - hand.get(it)).max(0)).collect()
    }

    /// `drawShare`: the exact chance each card is in an opening hand of `n` (hypergeometric).
    pub fn draw_share(&self, n: i32) -> Vec<f64> {
        self.copies.iter().map(|c| 1.0 - self.none_of(*c, n)).collect()
    }

    /// `bothShare`: the chance an `n`-card hand holds both `a` and `b`.
    pub fn both_share(&self, a: usize, b: usize, n: i32) -> f64 {
        1.0 - self.none_of(self.copies[a], n) - self.none_of(self.copies[b], n)
            + self.none_of(self.copies[a] + self.copies[b], n)
    }

    /// `noneOf`: P(none of `k` copies in `n` cards dealt from the deck).
    fn none_of(&self, k: i32, n: i32) -> f64 {
        if k == 0 {
            return 1.0;
        }
        if n > self.size - k {
            return 0.0;
        }
        let mut p = 1.0;
        for i in 0..n {
            p *= double(self.size - k - i) / double(self.size - i);
        }
        p
    }
}
