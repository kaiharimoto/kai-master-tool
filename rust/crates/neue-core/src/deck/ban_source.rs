//! `core/deck/BanSource.kt`: where a copy limit comes from.

use crate::model::card::{BanStatus, Card, Format};

/// `BanSource`: a card's status on some list, read on whichever thread searches the pool.
pub trait BanSource: Send + Sync {
    /// The card's status.
    fn status_of(&self, card: &Card) -> BanStatus;

    /// The list's name for the words; none for the pool's own.
    fn label(&self) -> Option<&str> {
        None
    }
}

/// `BanSource.current`: the pool's status in a region.
pub struct Current(pub Format);

impl BanSource for Current {
    fn status_of(&self, card: &Card) -> BanStatus {
        card.ban_status(self.0)
    }
}

/// `BanSource.NONE`: no list, three of anything.
pub struct NoList;

impl BanSource for NoList {
    fn status_of(&self, _: &Card) -> BanStatus {
        BanStatus::Unlimited
    }
}
