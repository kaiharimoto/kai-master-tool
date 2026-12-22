//! The order a `MutableStateFlow`'s waiters are told of a change in. kotlinx keeps its collectors in an array of slots,
//! hands a new one the next free slot after the last it handed out, and wakes them in the array's order: so who hears first
//! depends on every wait that came before, also those that ended at once. What the crew's engine does at one moment goes by
//! it, and nothing else does.

/// `AbstractSharedFlow.slots`: who waits, by slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Slots<T> {
    slots: Vec<Option<T>>,
    next: usize,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self { slots: Vec::new(), next: 0 }
    }
}

impl<T: Clone + PartialEq> Slots<T> {
    /// `allocateSlot`: two slots at first, twice as many whenever all are taken.
    pub(crate) fn join(&mut self, who: T) {
        let size = self.slots.len();
        if size == 0 {
            self.slots.resize(2, None);
        } else if self.slots.iter().all(Option::is_some) {
            self.slots.resize(size * 2, None);
        }
        while self.slots[self.next].is_some() {
            self.next = (self.next + 1) % self.slots.len();
        }
        self.slots[self.next] = Some(who);
        self.next = (self.next + 1) % self.slots.len();
    }

    /// `freeSlot`.
    pub(crate) fn leave(&mut self, who: &T) {
        for slot in &mut self.slots {
            if slot.as_ref() == Some(who) {
                *slot = None;
                // `nextIndex = 0` once nobody is left.
                break;
            }
        }
        if self.slots.iter().all(Option::is_none) {
            self.next = 0;
        }
    }

    /// Who waits, in the order they hear.
    pub(crate) fn all(&self) -> Vec<T> {
        self.slots.iter().flatten().cloned().collect()
    }
}
