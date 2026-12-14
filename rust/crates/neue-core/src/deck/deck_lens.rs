//! `core/deck/DeckLens.kt`: the ways a deck is read.

/// `Lens`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lens {
    /// The plain deck.
    Deck,
    /// The person's own groups.
    Roles,
    /// By archetype.
    Archetype,
    /// By card type.
    Type,
    /// By copies.
    Copies,
    /// By legality.
    Legality,
}

impl Lens {
    /// Every lens, in Kotlin's order.
    pub(crate) const ENTRIES: [Self; 6] =
        [Self::Deck, Self::Roles, Self::Archetype, Self::Type, Self::Copies, Self::Legality];

    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Deck => "DECK",
            Self::Roles => "ROLES",
            Self::Archetype => "ARCHETYPE",
            Self::Type => "TYPE",
            Self::Copies => "COPIES",
            Self::Legality => "LEGALITY",
        }
    }
}
