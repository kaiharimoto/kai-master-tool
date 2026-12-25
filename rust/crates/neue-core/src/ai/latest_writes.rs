//! `core/ai/LatestWrites.kt`: saves that land in order, the latest of each key last: one worker writes, one save at a time,
//! and an older value waiting behind a newer one of its key is dropped. Kotlin's runs its own job; here the host is the
//! worker: it asks for the [`LatestWrites::take_next`] save, writes it, says it is [`LatestWrites::written`], and asks again.
//!
//! Parity lane: `ai-writes`.

/// `LatestWrites`.
#[derive(Debug, Clone)]
pub struct LatestWrites<K, V> {
    waiting: Vec<(K, V)>,
    writing: Option<(K, V)>,
}

impl<K, V> Default for LatestWrites<K, V> {
    fn default() -> Self {
        Self { waiting: Vec::new(), writing: None }
    }
}

impl<K: PartialEq + Clone, V: Clone> LatestWrites<K, V> {
    /// `put(key, value)`: saves it after whatever is being written now. Whether the worker is to be started.
    pub fn put(&mut self, key: K, value: V) -> bool {
        let idle = self.settled();
        self.drop_key(&key);
        self.waiting.push((key, value));
        idle
    }

    /// `has(key)`: whether its newest value may not be on disk yet; then [`Self::pending`] is the truth, not the file.
    #[must_use]
    pub fn has(&self, key: &K) -> bool {
        self.pending(key).is_some()
    }

    /// `pending(key)`: its newest value that may not be on disk yet.
    #[must_use]
    pub fn pending(&self, key: &K) -> Option<&V> {
        self.waiting.iter().chain(&self.writing).find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// `drop(key)`: forgets what waits under it; a write already under way still finishes.
    pub fn drop_key(&mut self, key: &K) {
        self.waiting.retain(|(k, _)| k != key);
    }

    /// `dropAll()`.
    pub fn drop_all(&mut self) {
        self.waiting.clear();
    }

    /// The next save to write, the one that has waited longest; none when nothing waits or one is being written.
    pub fn take_next(&mut self) -> Option<(K, V)> {
        if self.writing.is_some() || self.waiting.is_empty() {
            return None;
        }
        self.writing = Some(self.waiting.remove(0));
        self.writing.clone()
    }

    /// The save under way is over, written or failed.
    pub fn written(&mut self) {
        self.writing = None;
    }

    /// Whether everything put so far is written, which Kotlin's `settle()` waits for.
    #[must_use]
    pub fn settled(&self) -> bool {
        self.waiting.is_empty() && self.writing.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_save_at_a_time_and_the_newest_of_a_key_last() {
        let mut w = LatestWrites::default();
        assert!(w.put("deck", 1), "the first save starts the worker");
        assert_eq!(w.take_next(), Some(("deck", 1)));
        assert!(!w.put("deck", 2), "a save put while one is being written starts no second worker");
        assert!(!w.put("deck", 3));
        assert_eq!(w.take_next(), None, "nothing is handed out while one is being written");
        assert_eq!(w.pending(&"deck"), Some(&3), "the newest is what counts, not the one being written");
        w.written();
        assert_eq!(w.take_next(), Some(("deck", 3)), "the one between is dropped");
        w.written();
        assert!(w.settled());
    }
}
