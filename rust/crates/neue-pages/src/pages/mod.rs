//! The pages, each in a file of its own under this folder: **the one list**. A page not brought over yet is an
//! [`unported::Unported`], which says so. To add one, write it in its own file, name the file here and put it in its line
//! of [`all`]; nothing else in the window changes.

mod board;
pub(crate) mod builder;
mod decks;
pub mod duel;
mod effects;
mod format;
pub(crate) mod mapper;
mod prep;
pub(crate) mod rows;
mod settings;
mod sheet;
pub(crate) use settings::SyncStep;
mod shootout;
mod siding;
mod unported;
pub mod world;

use crate::shell::{Page, PageId};
pub use mapper::{save_puzzle, show_compare, show_line, show_ratios};
pub use shootout::{choose_substitute, list_hands, offer_write_up};
pub(crate) use siding::side_choice;
pub use siding::{choose_side, new_opponent};
use unported::Unported;

/// Every page, in the index's order.
pub fn all() -> Vec<Box<dyn Page>> {
    vec![
        Box::new(builder::Builder::default()),
        //
        Box::new(decks::Decks),
        //
        Box::<siding::Siding>::default(),
        //
        Box::<format::Format>::default(),
        //
        Box::<prep::Prep>::default(),
        //
        Box::new(Unported(PageId::Present)),
        //
        Box::<duel::Duel>::default(),
        //
        Box::<world::World>::default(),
        //
        Box::<shootout::Shootout>::default(),
        //
        Box::<mapper::Mapper>::default(),
        //
        Box::<settings::Settings>::default(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_listed_once_in_the_index_s_order() {
        let listed: Vec<PageId> = all().iter().map(|page| page.id()).collect();
        assert_eq!(listed, PageId::ALL);
    }
}
