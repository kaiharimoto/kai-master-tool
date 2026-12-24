//! A desk handed over in the middle of its syncing (`docs/release/DATA.md`): the Kotlin app wrote it with one of every store and
//! synced it with a tablet; this app syncs it with the same place, changes what a person would, and syncs again. Then the Kotlin
//! app syncs its tablet, and the desk with itself put back (`SyncedStoresTest`). `tools/rewrite/stores.sh --sync` runs the three.
//!
//! **Until the switch this app refuses such a place** (`own_place.rs`), which is held first. What comes after is the sync as the
//! switch is to have it, and two things are the switch's to do: the wall taken away, and Kotlin's own agreement taken over with
//! the library it was made for. Without the second the desk would come back as another device, meet the place afresh, and what
//! was deleted on it since its last sync would be there again.
//!
//! `NEUE_STORES_SYNC` names the folder all of it is in; without it there is nothing to do.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::super::items::Items;
use super::super::{agreed, memory};
use super::*;

/// The Kotlin app's database, by its own name.
const KOTLIN: &str = "kai_master_tool.db";

fn copy(from: &Path, to: &Path, (was, name): (&str, &str)) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("a folder").map(|entry| entry.expect("a file")) {
        let own = entry.file_name().into_string().expect("a name");
        let at = to.join(if own == was { name } else { &own });
        if entry.path().is_dir() {
            copy(&entry.path(), &at, (was, name));
        } else {
            std::fs::copy(entry.path(), at).expect("copied");
        }
    }
}

fn files(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for path in std::fs::read_dir(folder).expect("a folder").map(|entry| entry.expect("a file").path()) {
        if path.is_dir() {
            out.extend(files(&path));
        } else {
            out.insert(path.clone(), std::fs::read(path).expect("read"));
        }
    }
    out
}

/// A sync past the wall, from `state`.
fn past(desk: &Device, place: &FolderPlace, at: &str, state: &neue_core::sync::sync::SyncState) -> SyncReport {
    let who = Who { name: desk.name, root: &desk.root, version: &desk.version, clock: Rc::new(now) };
    let items = Items::new(desk, who.root, who.version, Rc::clone(&who.clock)).expect("read");
    let mark = desk.mark().expect("a mark");
    agreed(place, (at, &mark, state), &who, desk, None, &items).expect("synced")
}

fn counted(r: &SyncReport) -> [bool; 5] {
    [r.sent, r.received, r.merged, r.conflicts, r.copies].map(|n| n > 0)
}

#[test]
fn a_desk_the_kotlin_app_synced_goes_on_syncing() {
    let Some(at) = std::env::var_os("NEUE_STORES_SYNC").filter(|at| !at.is_empty()).map(PathBuf::from) else { return };
    let real = SystemTime::now().duration_since(UNIX_EPOCH).expect("a time").as_millis();
    NOW.with(|now| now.set(i64::try_from(real).expect("a time")));
    let dir = tempfile::tempdir().expect("a folder");
    let own = dir.path().join("data");
    let root = DataRoot::open_at(&own).expect("a data folder");
    copy(&at.join("desk"), &own, (KOTLIN, neue_store::FILE));
    let desk = Device {
        name: "Desk",
        app: RefCell::new(app(&root)),
        dir,
        root,
        version: "2.0.0".into(),
        meanwhile: None.into(),
    };
    let kept = desk.app.borrow().settings().sync.clone();
    let folder = at.join("place");
    assert_eq!(kept.folder.as_deref(), folder.to_str(), "where the Kotlin app synced");
    let place = FolderPlace::new(&folder);

    // The wall: refused, and not a byte there is another.
    let was = files(&folder);
    assert!(desk.sync(&place).is_err_and(|why| why.to_string().contains("must not touch it")));
    assert!(files(&folder) == was, "the place was touched");

    // The agreement Kotlin kept, which speaks of this place.
    let where_ = format!("folder:{}", folder.display());
    assert_eq!(desk.read("sync/place.txt").as_deref(), Some(where_.as_str()));
    let state = memory::on_disk(&desk.root).expect("Kotlin's agreement reads");
    assert!(state.device.starts_with('d') && state.items.0.len() > 40, "{} {}", state.device, state.items.0.len());
    let first = past(&desk, &place, &where_, &state);
    assert_eq!(counted(&first), [true, true, false, false, false], "{first:?}");
    // All it sends is the desk's letter to the phone paired with it (`ai/mail/desk/feed.json`).
    let sent = memory::on_disk(&desk.root).expect("what was agreed").items.0;
    let sent: Vec<&str> = sent
        .iter()
        .filter(|(path, v)| {
            !state.items.0.iter().any(|(own, was)| own == path && was.hash == v.hash) && v.device == state.device
        })
        .map(|(path, _)| path.as_str())
        .collect();
    assert_eq!((first.sent, sent), (1, vec!["ai/mail/desk/feed.json"]));
    assert_eq!(first.devices, ["Tablet"]);
    copy(&folder, &at.join("place-first"), ("", ""));
    assert!(desk.read("ai/decks/another.md").is_some_and(|words| words.contains("Written on the tablet.")));
    assert!(desk.decks().contains(&"Made on the tablet".to_string()));

    // A card more, a deck deleted, a line in what the tablet wrote.
    {
        let app = desk.app.borrow();
        let library = app.library.as_ref().expect("a library");
        let mut stored =
            decks::all(library).expect("read").into_iter().find(|d| d.entry.id == "example-lanterns").expect("it");
        stored.entry.deck.side.push(CardId(900_000_036));
        decks::save(
            library,
            &stored.entry.id,
            &stored.entry.name,
            &stored.entry.deck,
            stored.extended.as_ref(),
            "",
            now(),
        )
        .expect("saved");
    }
    desk.drop_deck("example-kites");
    let words = desk.read("ai/decks/another.md").expect("there");
    desk.write("ai/decks/another.md", &format!("{words}- [2026-12-02] Written by the Rust app.\n"));
    let state = memory::on_disk(&desk.root).expect("what was agreed");
    let second = past(&desk, &place, &where_, &state);
    assert_eq!((second.sent, counted(&second)), (3, [true, false, false, false, false]), "{second:?}");
    let state = memory::on_disk(&desk.root).expect("what was agreed");
    assert!(past(&desk, &place, &where_, &state).nothing());

    // Closed, and left under the names the switched app keeps.
    drop(desk.app.replace(App::new(builder(), Faces::new())));
    copy(&own, &at.join("new"), (neue_store::FILE, KOTLIN));
}
