//! `java.util.HashMap` as Kotlin's `HashMap` iterates it, for the maps whose order reaches an answer: by bucket, a
//! bucket's keys in the order they came, the table doubling past three quarters full. A sum over its values is
//! Kotlin's sum only in that order.
//!
//! **The copy's bound.** A bucket of a table of 64 or more that reaches nine keys is made a tree in Java, and a tree's
//! keys no longer iterate in the order they came. The copy panics there rather than answer in another order. Below 64,
//! Java grows the table instead, and so does the copy.

/// A key with Java's `hashCode()`.
pub trait JavaHash: Copy + PartialEq {
    /// `hashCode()`.
    fn java_hash(self) -> i32;
}

impl JavaHash for i64 {
    fn java_hash(self) -> i32 {
        // `Long.hashCode`: the two halves folded, cut to 32 bits.
        let folded = self ^ (self.cast_unsigned() >> 32).cast_signed();
        u32::try_from(folded & 0xffff_ffff).expect("32 bits").cast_signed()
    }
}

impl JavaHash for i32 {
    fn java_hash(self) -> i32 {
        self
    }
}

impl JavaHash for &str {
    fn java_hash(self) -> i32 {
        // `String.hashCode`, over the text's UTF-16 units.
        self.encode_utf16().fold(0, |h: i32, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
    }
}

/// `java.util.HashMap<K, V>`.
#[derive(Debug, Clone)]
pub struct JavaHashMap<K: JavaHash, V> {
    buckets: Vec<Vec<(K, V)>>,
    size: usize,
    threshold: usize,
}

fn spread(h: i32) -> u32 {
    let u = h.cast_unsigned();
    u ^ (u >> 16)
}

/// The bucket of a table of `capacity`, a power of two, that a key falls in.
pub(crate) fn bucket<K: JavaHash>(key: K, capacity: usize) -> usize {
    usize::try_from(spread(key.java_hash())).expect("32 bits") & (capacity - 1)
}

/// A `HashMap<String, V>`'s entries in the order Java gives them back, from the order its keys first came, none taken out since.
/// It panics on no keys, however many share a bucket, whose own order past eight it does not copy.
pub(crate) fn in_java_order<V>(entries: Vec<(String, V)>) -> Vec<(String, V)> {
    by_bucket(entries, |key, capacity| bucket(key.as_str(), capacity))
}

/// [`in_java_order`] of a `HashMap<Int, V>`.
pub(crate) fn ints_in_java_order<V>(entries: Vec<(i32, V)>) -> Vec<(i32, V)> {
    by_bucket(entries, |key, capacity| bucket(*key, capacity))
}

fn by_bucket<K, V>(mut entries: Vec<(K, V)>, at: impl Fn(&K, usize) -> usize) -> Vec<(K, V)> {
    let mut capacity = 16;
    while entries.len() > capacity / 4 * 3 {
        capacity *= 2;
    }
    entries.sort_by_key(|(key, _)| at(key, capacity));
    entries
}

/// `HashMap.tableSizeFor`: the power of two at or above `n`, at least 1.
fn table_size_for(n: usize) -> usize {
    n.max(1).next_power_of_two()
}

impl<K: JavaHash, V> JavaHashMap<K, V> {
    /// `HashMap()`: a table of 16 at the first key.
    #[must_use]
    pub fn new() -> Self {
        Self { buckets: Vec::new(), size: 0, threshold: 16 }
    }

    /// `HashMap(initialCapacity)`: a table of the power of two at or above it at the first key.
    #[must_use]
    pub fn with_capacity(initial: usize) -> Self {
        Self { buckets: Vec::new(), size: 0, threshold: table_size_for(initial) }
    }

    fn slot(key: K, capacity: usize) -> usize {
        bucket(key, capacity)
    }

    fn grow(&mut self) {
        let capacity = if self.buckets.is_empty() { self.threshold } else { self.buckets.len() * 2 };
        let old = std::mem::take(&mut self.buckets);
        self.buckets = (0..capacity).map(|_| Vec::new()).collect();
        for (k, v) in old.into_iter().flatten() {
            let at = Self::slot(k, capacity);
            self.buckets[at].push((k, v));
        }
        // `(int) (capacity * 0.75f)`, which doubling the threshold keeps from 16 on.
        self.threshold = capacity * 3 / 4;
    }

    /// `get(key)`.
    #[must_use]
    pub fn get(&self, key: K) -> Option<&V> {
        if self.buckets.is_empty() {
            return None;
        }
        let at = Self::slot(key, self.buckets.len());
        self.buckets[at].iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    /// `put(key, value)`: a key held has its value replaced in place.
    ///
    /// # Panics
    ///
    /// A bucket Java would make a tree, past the copy's bound.
    pub fn put(&mut self, key: K, value: V) {
        if self.buckets.is_empty() {
            self.grow();
        }
        let at = Self::slot(key, self.buckets.len());
        if let Some(e) = self.buckets[at].iter_mut().find(|(k, _)| *k == key) {
            e.1 = value;
            return;
        }
        let before = self.buckets[at].len();
        self.buckets[at].push((key, value));
        if before >= 8 {
            assert!(
                self.buckets.len() < 64,
                "a bucket of nine keys in a table of {}: Java makes it a tree",
                self.buckets.len()
            );
            self.grow();
        }
        self.size += 1;
        if self.size > self.threshold {
            self.grow();
        }
    }

    /// The entries in Java's order.
    pub fn iter(&self) -> impl Iterator<Item = &(K, V)> {
        self.buckets.iter().flatten()
    }

    /// `size`.
    #[must_use]
    pub fn len(&self) -> usize {
        self.size
    }

    /// `isEmpty()`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }
}

impl<K: JavaHash, V> Default for JavaHashMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}
