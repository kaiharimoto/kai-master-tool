//! Once a day, after a sync, what Ai made of a deck that is long deleted goes ([`left_behind`], B1828). After a sync, for then it is known
//! whether the deck came back.

use std::time::UNIX_EPOCH;

use neue_core::sync::left_behind;
use neue_core::sync::synced_deck;
use neue_profile::DataRoot;

use super::memory;
use super::shelf::Shelf;
use crate::shell::App;
use crate::tools;
use crate::webs::Webs;

/// What of the decks long deleted still lies here, taken away. Whatever is in doubt stays.
pub(super) fn clear(app: &App, now: i64) {
    let Some(root) = &app.folder else { return };
    let (Some(agreed), Ok(shelf)) = (memory::last_synced(root), Shelf::read(root)) else { return };
    for id in left_behind::decks(&agreed.items, now) {
        let waits = shelf.items().iter().any(|(path, _)| synced_deck::id_of(path) == Some(id));
        if waits || stands(app, id) {
            continue;
        }
        tools::forget_of_deck(root, id, |file| left_behind::is_ais(file) && lay(root, file, now));
    }
}

/// Whether the deck `id` is anything here still: in the library, or that cannot be told, on the builder, in a web, or being copied.
fn stands(app: &App, id: &str) -> bool {
    let webs = app.held::<Webs>().map(Webs::library);
    !tools::is_gone(app, id)
        || app.builder.deck_id.as_deref() == Some(id)
        || crate::library::is_copied(app, id)
        || webs.is_none_or(|all| all.webs.iter().any(|web| web.entries.iter().any(|entry| entry.deck_id == id)))
}

/// Whether the file has lain as it is for as long too.
fn lay(root: &DataRoot, file: &str, now: i64) -> bool {
    let at = root.stamp(file).ok().and_then(|(_, at)| at.duration_since(UNIX_EPOCH).ok());
    at.and_then(|at| i64::try_from(at.as_millis()).ok()).is_some_and(|at| left_behind::long_ago(at, now))
}
