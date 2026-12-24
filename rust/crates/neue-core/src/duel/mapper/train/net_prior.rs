//! `core/duel/mapper/train/NetPrior.kt`: the trained network as the order a map tries its moves in. It is asked for an order
//! and nothing else: the moves it is given come back every one, once. It reads a position as the trainer did. The network
//! itself is an interface ([`PriorNet`]).
//!
//! Parity lanes: `train-prior`, `train-loop`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::super::map_search::MovePrior;
use super::super::training_export::{self, DECK_ZONE, MapperVocab};
use crate::duel::effects::fx_engine::FxMove;
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::table_key::TableKey;
use crate::duel::search::regret::jcompare;

/// `NetPosition`: one position as the network reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetPosition {
    /// `[card, zone, owner, face, pos]` rows.
    pub tokens: Vec<[i32; 5]>,
    /// `[kind, card, effect, zone]` rows, the moves it scores.
    pub moves: Vec<[i32; 4]>,
    /// Moves made so far in the line.
    pub step: i32,
}

/// `NetBatch`: positions padded to the longest, row by row; a padding row is zeros and its mask false.
#[derive(Debug, Clone, PartialEq)]
pub struct NetBatch {
    /// Positions.
    pub size: usize,
    /// Token rows a position.
    pub token_count: usize,
    /// Move rows a position.
    pub move_count: usize,
    /// `size × token_count × 5`.
    pub tokens: Vec<i64>,
    /// `size × token_count`.
    pub token_mask: Vec<bool>,
    /// `size`.
    pub step: Vec<f32>,
    /// `size × move_count × 4`.
    pub moves: Vec<i64>,
    /// `size × move_count`.
    pub move_mask: Vec<bool>,
}

/// `NetOut`: what the network said of a batch.
#[derive(Debug, Clone, PartialEq)]
pub struct NetOut {
    /// `size × move_count`.
    pub policy: Vec<f32>,
    /// `size × heads`.
    pub value: Vec<f32>,
}

/// `PriorNet`: a trained network.
pub trait PriorNet {
    /// Its place on the ladder.
    fn version(&self) -> i32;
    /// The vocabulary it was trained on.
    fn vocab_hash(&self) -> &str;
    /// Its value heads, in the order it gives them.
    fn heads(&self) -> &[String];
    /// Each head's mean over its training.
    fn head_mean(&self) -> &[f64];
    /// Runs it.
    fn run(&self, batch: &NetBatch) -> NetOut;
    /// Lets go of what it holds: it is not run again.
    fn close(&self) {}
}

/// The same network again, for a thread of its own: a graph is one thread's.
pub type Copies = Arc<dyn Fn() -> Rc<dyn PriorNet> + Send + Sync>;

/// `NetInput.MAX_TOKENS`.
pub const MAX_TOKENS: usize = 128;
/// `NetInput.MAX_MOVES`.
pub const MAX_MOVES: usize = 64;

/// `NetInput.cut(tokens)`: as the trainer cuts them, the Deck's cards the first to go.
#[must_use]
pub fn cut(tokens: Vec<[i32; 5]>) -> Vec<[i32; 5]> {
    if tokens.len() <= MAX_TOKENS {
        return tokens;
    }
    let (deck, mut out): (Vec<_>, Vec<_>) = tokens.into_iter().partition(|t| t[1] == DECK_ZONE);
    out.extend(deck);
    out.truncate(MAX_TOKENS);
    out
}

/// `NetInput.encode(t, seat, step, moves, vocab)`.
#[must_use]
pub fn encode(t: &FxTable, seat: i32, step: i32, moves: &[FxMove], vocab: &MapperVocab) -> NetPosition {
    NetPosition {
        tokens: cut(training_export::tokens(t, seat, vocab)),
        moves: moves.iter().take(MAX_MOVES).map(|m| training_export::move_row(t, m, vocab)).collect(),
        step,
    }
}

/// `NetInput.batch(positions)`.
#[must_use]
pub fn batch(positions: &[NetPosition]) -> NetBatch {
    let token_count = positions.iter().map(|p| p.tokens.len()).max().unwrap_or(0).max(1);
    let move_count = positions.iter().map(|p| p.moves.len()).max().unwrap_or(0).max(1);
    let mut out = NetBatch {
        size: positions.len(),
        token_count,
        move_count,
        tokens: Vec::new(),
        token_mask: Vec::new(),
        step: Vec::new(),
        moves: Vec::new(),
        move_mask: Vec::new(),
    };
    for p in positions {
        for j in 0..token_count {
            let row = p.tokens.get(j);
            out.tokens.extend(row.copied().unwrap_or_default().map(i64::from));
            out.token_mask.push(row.is_some());
        }
        for j in 0..move_count {
            let row = p.moves.get(j);
            out.moves.extend(row.copied().unwrap_or_default().map(i64::from));
            out.move_mask.push(row.is_some());
        }
        // `Int.toFloat()`: the nearest, which a step's text gives.
        out.step.push(p.step.to_string().parse().unwrap_or(0.0));
    }
    out
}

struct Slot {
    key: (i64, i64, i32, i32),
    moves: Vec<FxMove>,
    order: Vec<usize>,
}

/// `NetPrior.SLOTS`: the tables whose order is kept.
pub const SLOTS: usize = 4096;

/// `NetPrior`: a network ordering a map's moves.
pub struct NetPrior {
    net: Rc<dyn PriorNet>,
    vocab: Rc<MapperVocab>,
    cache: RefCell<Vec<Option<Slot>>>,
}

impl NetPrior {
    /// `NetPrior(net, vocab, slots)`.
    ///
    /// # Errors
    ///
    /// The network was trained on another vocabulary, where Kotlin's `require` throws.
    pub fn new(net: Rc<dyn PriorNet>, vocab: Rc<MapperVocab>, slots: usize) -> Result<Self, String> {
        let hash = vocab.hash();
        if net.vocab_hash() != hash {
            return Err(format!(
                "network {} was trained on vocabulary {}, not {hash}",
                net.version(),
                net.vocab_hash()
            ));
        }
        Ok(Self { net, vocab, cache: RefCell::new((0..slots.max(1)).map(|_| None).collect()) })
    }
}

/// `NetPrior.fingerprint(net)`: the `prior` a record of a map it ordered names.
#[must_use]
pub fn fingerprint(net: &dyn PriorNet) -> String {
    format!("net-{}-{}", net.version(), net.vocab_hash())
}

/// `NetPrior.rank(policy, count)`: the scored moves by their logit, the highest first, a tie by their place; then the rest.
#[must_use]
pub fn rank(policy: &[f32], count: usize) -> Vec<usize> {
    let scored = count.min(MAX_MOVES).min(policy.len());
    let of = |i: usize| if policy[i].is_nan() { f64::NEG_INFINITY } else { f64::from(policy[i]) };
    let mut out: Vec<usize> = (0..scored).collect();
    out.sort_by(|a, b| jcompare(of(*b), of(*a)));
    out.extend(scored..count);
    out
}

/// `NetPrior.refusal(net, vocabHash, heads)`: why a network may not order this run's maps.
#[must_use]
pub fn refusal(net: &dyn PriorNet, vocab_hash: &str, heads: &[String]) -> Option<String> {
    let version = net.version();
    if net.vocab_hash() != vocab_hash {
        return Some(format!(
            "Network {version} was trained on another version of the deck's cards (vocabulary {}, now {vocab_hash}): the next round trains one on the deck as it is.",
            net.vocab_hash()
        ));
    }
    (net.heads() != heads)
        .then(|| format!("Network {version} predicts {}, not {}.", net.heads().join(", "), heads.join(", ")))
}

impl MovePrior for NetPrior {
    fn order(&self, t: &FxTable, seat: i32, moves: &[FxMove], step: i32) -> Vec<FxMove> {
        if moves.len() < 2 {
            return moves.to_vec();
        }
        let table = TableKey::new(t, false).key();
        let key = (table.a, table.b, seat, step);
        let mixed = table.a ^ table.b.wrapping_mul(31) ^ i64::from(seat).wrapping_shl(20) ^ i64::from(step);
        let size = i64::try_from(self.cache.borrow().len()).unwrap_or(1);
        let at = usize::try_from(mixed.rem_euclid(size)).unwrap_or(0);
        let ordered = |order: &[usize]| order.iter().map(|i| moves[*i].clone()).collect();
        if let Some(s) = self.cache.borrow()[at].as_ref().filter(|s| s.key == key && s.moves == moves) {
            return ordered(&s.order);
        }
        let out = self.net.run(&batch(&[encode(t, seat, step, moves, &self.vocab)]));
        let order = rank(&out.policy, moves.len());
        let answer = ordered(&order);
        self.cache.borrow_mut()[at] = Some(Slot { key, moves: moves.to_vec(), order });
        answer
    }

    fn at(self: Rc<Self>, _: &FxTable, _: i32) -> Rc<dyn MovePrior> {
        self
    }
}
