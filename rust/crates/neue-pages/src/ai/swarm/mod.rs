//! Heavy Swarm on screen (`ai/swarm`): the card a campaign is started from and the advisor's journal. What a campaign does is
//! `neue-ai`'s, asked through [`super::crews`]; what it has written is read from its files.

pub mod campaigns;
pub mod journal;
pub mod start;

use neue_profile::DataRoot;

use crate::shell::App;

/// The deck called `id` was deleted, here or on another device: Heavy Swarm studies it no more (B1302). `kept` where what is kept
/// for it goes with it, which goes again once what was at work there has ended.
pub(crate) fn deck_gone(app: &mut App, id: &str, kept: Option<DataRoot>) {
    let id = id.to_string();
    super::crews::swarms(app, move |swarm| {
        swarm.deck_gone(&id);
        if let Some(root) = kept {
            crate::tools::forget_deck(&root, &id);
        }
        None
    });
}
