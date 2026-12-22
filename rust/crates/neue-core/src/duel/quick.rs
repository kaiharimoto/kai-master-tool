//! A quick hash for the engine's and the search's own look-ups: cards by uid or passcode, tables by their key.
//!
//! Rust's own `HashMap` hashes with a keyed `SipHash`, which guards a map whose keys an attacker chooses. These maps'
//! keys are the app's own small numbers, asked for many times a move, so they are mixed by one multiplication each.
//! No order is ever read from a map keyed this way: where Kotlin's hash order reaches an answer the port copies it by
//! name (`kotlin::java_hash_map`, `hash_map_order`).

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// A map only looked up and counted, never walked.
pub(crate) type QuickMap<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;

/// A set only asked and counted, never walked.
pub(crate) type QuickSet<K> = HashSet<K, BuildHasherDefault<Quick>>;

/// An odd number with its bits well spread: 2^64 over the golden ratio.
const SPREAD: u64 = 0x9e37_79b9_7f4a_7c15;

/// The words written so far, each mixed in by one multiplication.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Quick(u64);

impl Quick {
    fn mix(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(SPREAD);
    }
}

impl Hasher for Quick {
    /// The high bits of a product are its best mixed; a table reads the low ones too.
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0_u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.mix(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, n: u8) {
        self.mix(u64::from(n));
    }

    fn write_u32(&mut self, n: u32) {
        self.mix(u64::from(n));
    }

    fn write_u64(&mut self, n: u64) {
        self.mix(n);
    }

    fn write_usize(&mut self, n: usize) {
        self.mix(u64::try_from(n).expect("a word"));
    }

    fn write_i32(&mut self, n: i32) {
        self.mix(u64::from(n.cast_unsigned()));
    }

    fn write_i64(&mut self, n: i64) {
        self.mix(n.cast_unsigned());
    }
}
