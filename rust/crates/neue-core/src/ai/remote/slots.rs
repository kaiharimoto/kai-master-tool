//! `core/ai/remote/Slots.kt`: a listener's connections at once. A newcomer takes the place of the oldest that has not proved
//! itself, so those that never finish a handshake cannot hold the door shut against a pinned phone.
//!
//! Parity lane: `remote-door`.

/// `Slots.Admit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admit<T> {
    /// `In`: let in, and the unproved connection it took the place of, to close.
    In(Option<T>),
    /// `Refused`.
    Refused,
}

/// `Slots`.
#[derive(Debug, Clone)]
pub struct Slots<T> {
    most: usize,
    per_source: usize,
    unproved: Vec<T>,
    proved: Vec<T>,
    sources: Vec<(T, String)>,
}

impl<T: Clone + PartialEq> Slots<T> {
    /// `Slots(most, perSource)`.
    #[must_use]
    pub fn new(most: usize, per_source: usize) -> Self {
        Self { most, per_source, unproved: Vec::new(), proved: Vec::new(), sources: Vec::new() }
    }

    /// `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.unproved.len() + self.proved.len()
    }

    fn source_of(&self, c: &T) -> Option<&str> {
        self.sources.iter().find(|(x, _)| x == c).map(|(_, s)| s.as_str())
    }

    /// `admit(c, source)`: refused while its source holds its most unproved places, or every place holds a proved phone.
    pub fn admit(&mut self, c: T, source: &str) -> Admit<T> {
        let waiting = self.unproved.iter().filter(|x| self.source_of(x) == Some(source)).count();
        if waiting >= self.per_source {
            return Admit::Refused;
        }
        let evicted = if self.size() < self.most {
            None
        } else if self.unproved.is_empty() {
            return Admit::Refused;
        } else {
            let oldest = self.unproved.remove(0);
            self.sources.retain(|(x, _)| *x != oldest);
            Some(oldest)
        };
        self.sources.retain(|(x, _)| *x != c);
        self.sources.push((c.clone(), source.to_string()));
        self.unproved.push(c);
        Admit::In(evicted)
    }

    fn take(from: &mut Vec<T>, c: &T) -> Option<T> {
        from.iter().position(|x| x == c).map(|i| from.remove(i))
    }

    /// `proved(c)`: its handshake ended on a pinned certificate: no newcomer takes its place now.
    pub fn prove(&mut self, c: &T) {
        if let Some(c) = Self::take(&mut self.unproved, c)
            && !self.proved.contains(&c)
        {
            self.proved.push(c);
        }
    }

    /// `isProved(c)`.
    #[must_use]
    pub fn is_proved(&self, c: &T) -> bool {
        self.proved.contains(c)
    }

    /// `ended(c)`.
    pub fn ended(&mut self, c: &T) {
        Self::take(&mut self.unproved, c);
        Self::take(&mut self.proved, c);
        self.sources.retain(|(x, _)| x != c);
    }
}
