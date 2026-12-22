//! What outlives a page (`NeueHolders`): the builder's deck and hands, the cards' pictures, and what one page keeps for
//! another to read.

use std::any::{Any, TypeId};
use std::collections::HashMap;

use super::page::PageId;
use crate::builder::BuilderState;
use crate::desk::Desk;
use crate::faces::Faces;

/// Something pages share that the window knows nothing of (`NeueHolders`' `by lazy`): the webs, an event, a duel. It is made
/// the first time a page asks for it, and lives as long as the app.
pub trait Held: Any {
    /// Made, from the app as it stands.
    fn make(app: &App) -> Self
    where
        Self: Sized;
}

/// The app as every page sees it. Drawing reads it; a page's hands change it.
pub struct App {
    /// The deck being built and the card pool.
    pub builder: BuilderState,
    /// The pointer, what it is doing to a card, and the card opened large.
    pub desk: Desk,
    /// The cards' pictures.
    pub faces: Faces,
    /// What pages share, by its type.
    held: HashMap<TypeId, Box<dyn Any>>,
    /// The page asked for, and what it is asked to open.
    going: Option<(PageId, Option<String>)>,
}

impl App {
    /// The app opened on a builder and its cards' pictures.
    pub fn new(builder: BuilderState, faces: Faces) -> Self {
        App { builder, desk: Desk::new(), faces, held: HashMap::new(), going: None }
    }

    /// What pages share of type `T`, with the app beside it, made now if no page asked for it before.
    pub fn with<T: Held, R>(&mut self, change: impl FnOnce(&mut T, &mut App) -> R) -> R {
        // Out of the shelf while it is changed, so the app beside it is whole.
        let kept = self.held.remove(&TypeId::of::<T>()).and_then(|kept| kept.downcast::<T>().ok());
        let mut kept = kept.unwrap_or_else(|| Box::new(T::make(self)));
        let out = change(&mut kept, self);
        self.held.insert(TypeId::of::<T>(), kept);
        out
    }

    /// What pages share of type `T`, to be read; none until a page has asked for it with [`App::with`].
    pub fn held<T: Held>(&self) -> Option<&T> {
        self.held.get(&TypeId::of::<T>())?.downcast_ref()
    }

    /// Turn to `page` once what is being done is done, `about` what it should open (`neue.go`).
    pub fn go(&mut self, page: PageId, about: Option<String>) {
        self.going = Some((page, about));
    }

    /// The page asked for since this was last asked.
    pub(super) fn take_going(&mut self) -> Option<(PageId, Option<String>)> {
        self.going.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;

    struct Tally(usize);

    impl Held for Tally {
        fn make(app: &App) -> Self {
            Tally(app.builder.name.len())
        }
    }

    #[test]
    fn what_pages_share_is_made_once_and_kept() {
        let builder = BuilderState::new(Vec::new(), Deck::default(), "abc", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        assert!(app.held::<Tally>().is_none(), "nothing asked for it yet");
        app.with(|tally: &mut Tally, app| {
            tally.0 += 1;
            app.builder.name.push('d');
        });
        assert_eq!(app.held::<Tally>().map(|t| t.0), Some(4));
        assert_eq!(app.with(|tally: &mut Tally, _| tally.0), 4, "made once");
    }
}
