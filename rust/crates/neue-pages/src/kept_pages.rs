//! The pages that keep files of their own read them again when others were put in their place, by a sync or a restore
//! (`SyncCenter.reload`, `BackupCenter.restore`). One that went on with what it had read before would write that over what came.
//!
//! **A page that keeps files that travel joins [`read_again`].** What is read each time it is asked for needs no place here:
//! a deck's versions, a playbook, the written effects.

use crate::ai::ladder;
use crate::mapper::puzzles;
use crate::pages::duel::duels::Duels;
use crate::pages::duel::store::Files;
use crate::present::holder;
use crate::reader::shelf;
use crate::shell::App;
use crate::world::Worlds;
use crate::{effects, first_look, mapper, nights, present, shootout, tray};

/// Where the files came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum From {
    /// Another device, by a sync. The duel in play does not travel.
    Sync,
    /// A backup, which brings that too.
    Backup,
}

/// The folders `came` names read again by the pages open on them.
pub(crate) fn read_again(app: &mut App, came: impl Fn(&str) -> bool, from: From) {
    if came("duel") {
        first_look::again::<Files>(app);
    }
    if came("duel") && app.held::<Duels>().is_some() {
        app.with(|duels: &mut Duels, app| match from {
            From::Sync => duels.read_again(app),
            From::Backup => duels.reload(app),
        });
    }
    if came("duel") {
        ladder::read_again(app);
        puzzles::read_again(app);
        effects::combos_came(app);
    }
    if came("effects") {
        effects::read_again(app);
        mapper::read_again(app);
    }
    if came("present") {
        present::holder::came(app);
    }
    if came("world") {
        crate::world::reading::again(app);
        if app.held::<Worlds>().is_some() {
            app.with(|worlds: &mut Worlds, app| worlds.reload(app));
        }
    }
    if came("ai") || came("guides") {
        shelf::came(app);
        tray::read_again(app);
        nights::read_again(app);
    }
    if came("shootout") {
        shootout::read_again(app);
    }
    if came("present") {
        holder::came(app);
    }
}
