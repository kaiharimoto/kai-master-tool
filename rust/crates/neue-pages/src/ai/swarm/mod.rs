//! Heavy Swarm on screen (`ai/swarm`): the card a campaign is started from and the advisor's journal. What a campaign does is
//! `neue-ai`'s, asked through [`super::crews`]; what it has written is read from its files.

pub mod amount;
pub mod campaigns;
pub mod journal;
pub mod start;

use neue_profile::DataRoot;

use super::crews::Wish;
use crate::shell::App;

/// The deck called `id` was deleted, here or on another device: Heavy Swarm studies it no more (`swarmLoses`, B1320). `kept`
/// where what is kept for it goes with it, which goes again once what was at work there has ended.
pub(crate) fn deck_gone(app: &mut App, id: &str, kept: Option<DataRoot>) {
    let id = id.to_string();
    let window = super::crews::window(app);
    super::crews::swarms(app, move |swarm| {
        swarm.deck_gone(&id);
        if let Some((root, window)) = kept.zip(window) {
            // By now the deck may be there again, from a backup or another device, and its files with it.
            window.make(Wish::Does(Box::new(move |app| {
                if crate::tools::is_gone(app, &id) {
                    crate::tools::forget_deck(&root, &id);
                }
            })));
        }
        None
    });
}
