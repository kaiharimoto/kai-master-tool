//! A guide's own artwork, carried beside it (`GuideSyncFiles.syncArt`): the pack a book's home names is a blob of the place,
//! called by its own hash there as it is here, so no path of anyone's is ever told or taken. It is no item of its own: an older
//! app would take one it cannot keep for deleted. What cannot be sent or fetched now is tried again with the next sync, and
//! never stops the words.

use std::collections::{BTreeSet, HashSet};

use neue_core::ai::report::book::guide_book;
use neue_core::sync::hash_order::HashOrdered;
use neue_core::sync::sha256;
use neue_core::sync::sync::{BLOBS, SyncStore, Version};
use neue_profile::DataRoot;
use neue_store::guide_art;

/// `GuideArtTransfers`: how many packs went, came, and could do neither. One that is on both sides is none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Art {
    /// Sent to the place.
    pub sent: usize,
    /// Fetched from it.
    pub received: usize,
    /// Neither, for now.
    pub failed: usize,
}

impl Art {
    /// The same after another sync: what went and came is added up, and what waits is what waits now.
    pub fn and(self, next: Art) -> Art {
        Art { sent: self.sent + next.sent, received: self.received + next.received, failed: next.failed }
    }
}

/// The pack the agreed guide at `at` is drawn with, read from the very bytes that were agreed; none where it names none, or was
/// written again since: the next sync looks at it as it is then.
fn named(root: &DataRoot, at: &str, agreed: &str) -> Option<String> {
    let bytes = root.read(at).ok().filter(|bytes| sha256::hex(bytes) == agreed)?;
    let home = guide_book::read(Some(&String::from_utf8_lossy(&bytes)))?.home;
    let own = home.enabled && home.artwork == "custom" && !home.asset_id.is_empty() && home.problem().is_none();
    own.then_some(home.asset_id)
}

/// The packs of the `agreed` guides sent where the place has none, and fetched where this device has none. `at` is where an item
/// that is a guide's book is kept in `root`; `known` is what the place holds, where the sync listed it already.
pub fn carry(
    root: &DataRoot,
    place: &dyn SyncStore,
    agreed: &HashOrdered<Version>,
    known: Option<&HashSet<String>>,
    at: impl Fn(&str) -> Option<String>,
) -> Art {
    let books = agreed.entries().into_iter().filter(|(path, _)| path.ends_with(".book.json"));
    let ids: BTreeSet<String> = books.filter_map(|(path, v)| named(root, &at(path)?, v.content()?)).collect();
    let mut out = Art::default();
    if ids.is_empty() {
        return out;
    }
    let listed;
    let there = if let Some(known) = known {
        known
    } else {
        let Ok(names) = place.list(BLOBS) else { return Art { failed: ids.len(), ..out } };
        listed = names.into_iter().collect();
        &listed
    };
    let lengths = place.lengths(BLOBS).unwrap_or_default();
    for id in &ids {
        let blob = format!("{BLOBS}/{id}");
        let here = guide_art::export(root, id).ok().and_then(|bytes| i64::try_from(bytes.len()).ok());
        // One that stands there short was cut off as it was sent: who has it whole sends it again.
        let short = here.is_some_and(|here| lengths.get(id).is_some_and(|there| *there != here));
        let done = if there.contains(id) && !short {
            if here.is_some() {
                continue;
            }
            let came = place.read(&blob).ok().flatten();
            came.is_some_and(|bytes| guide_art::install_synced(root, id, &bytes).is_ok()).then_some(&mut out.received)
        } else {
            let bytes = guide_art::export_synced(root, id).ok();
            bytes.is_some_and(|bytes| place.write(&blob, &bytes).is_ok()).then_some(&mut out.sent)
        };
        match done {
            Some(count) => *count += 1,
            None => out.failed += 1,
        }
    }
    out
}
