//! A `java.util.HashMap<String, V>` whose order reaches a file: a device's manifest and its state list their items in the
//! order Java's table gives them, and a store's listing is read in it. Entries may be taken out, and a table made from
//! another begins at that one's size.
//!
//! Past eight keys in one bucket Java makes a tree, whose order this does not copy: the file then lists the same items in
//! another order, which every reader takes alike.

use std::collections::HashMap;

use crate::kotlin::java_hash_map::bucket;

/// `java.util.HashMap<String, V>`.
#[derive(Debug, Clone)]
pub struct HashOrdered<V> {
    /// Each value with when its key came.
    held: HashMap<String, (u64, V)>,
    came: u64,
    capacity: usize,
}

impl<V> Default for HashOrdered<V> {
    fn default() -> Self {
        Self { held: HashMap::new(), came: 0, capacity: 16 }
    }
}

impl<V> HashOrdered<V> {
    /// `HashMap(map)`: the entries of `map` in its order.
    #[must_use]
    pub fn of(entries: Vec<(String, V)>) -> Self {
        let mut out = Self::default();
        if !entries.is_empty() {
            out.capacity = 2;
        }
        for (key, value) in entries {
            out.put(key, value);
        }
        out
    }

    /// `get(key)`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&V> {
        self.held.get(key).map(|(_, v)| v)
    }

    /// `put(key, value)`: a key held keeps its place.
    pub fn put(&mut self, key: String, value: V) {
        if let Some(held) = self.held.get_mut(&key) {
            held.1 = value;
            return;
        }
        self.held.insert(key, (self.came, value));
        self.came += 1;
        while self.held.len() > self.capacity * 3 / 4 {
            self.capacity *= 2;
        }
    }

    /// `remove(key)`: the table keeps its size.
    pub fn remove(&mut self, key: &str) {
        self.held.remove(key);
    }

    /// The entries in Java's order.
    #[must_use]
    pub fn entries(&self) -> Vec<(&str, &V)> {
        let mut all: Vec<(usize, u64, &str, &V)> =
            self.held.iter().map(|(k, (came, v))| (bucket(k.as_str(), self.capacity), *came, k.as_str(), v)).collect();
        all.sort_by_key(|(at, came, ..)| (*at, *came));
        all.into_iter().map(|(_, _, k, v)| (k, v)).collect()
    }
}
