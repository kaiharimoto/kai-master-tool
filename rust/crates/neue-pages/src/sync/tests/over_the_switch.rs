//! A desk handed over in the middle of its syncing (`docs/release/DATA.md`): the Kotlin app wrote it with one of every store and
//! synced it with a tablet; this app syncs it with the same place, changes what a person would, and syncs again. Then the Kotlin
//! app syncs its tablet, and the desk with itself put back (`SyncedStoresTest`). `tools/rewrite/stores.sh --sync` runs the three.
//!
//! **Until the switch this app refuses such a place** (`own_place.rs`), which is held first. What comes after is the sync as the
//! switch is to have it: the wall not asked ([`neue_profile::DataRoot::taken`]), and Kotlin's own agreement taken over with the library
//! it was made for. Without the second the desk would come back as another device, meet the place afresh, and what was deleted
//! on it since its last sync would be there again.
//!
//! `NEUE_STORES_SYNC` names the folder all of it is in; without it there is nothing to do.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::sync::sha256;

use super::super::memory;
use super::*;

/// The Kotlin app's database, by its own name.
const KOTLIN: &str = "kai_master_tool.db";

pub(super) fn copy(from: &Path, to: &Path, (was, name): (&str, &str)) {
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

/// A sync as the app itself makes it.
fn past(desk: &Device, place: &FolderPlace, at: &str) -> SyncReport {
    let who = Who {
        switched: true,
        name: desk.name,
        root: &desk.root,
        version: &desk.version,
        clock: Rc::new(now),
        books: &BookLock::default(),
        meanwhile: &crate::meanwhile::Meanwhile::default(),
    };
    run_once(place, at, &who, desk, None).0.expect("synced")
}

fn takes_over(desk: &Device) -> bool {
    memory::take_over(&desk.root, desk.app.borrow().library.as_ref().expect("a library")).expect("read")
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
        windows: false,
        folds: false,
        name: "Desk",
        app: RefCell::new(app(&root)),
        dir,
        root,
        version: "2.0.0".into(),
        switched: false,
        looks: Cell::default(),
        meanwhile: None.into(),
        unmarkable: false.into(),
        marked_alone: false.into(),
        talks: RefCell::default(),
        marked_talks_alone: Cell::new(false),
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
    // The switch's first start finds it marked as this library's, and has nothing to take.
    assert!(desk.read("sync/library.txt").is_some() && !takes_over(&desk));
    // The desk's letter to the phone paired with it. Kotlin writes it when it comes to it: before that desk's last sync, which took it
    // along then, or after.
    let letter = "ai/mail/desk/feed.json";
    let words = desk.read(letter).expect("Kotlin wrote the letter");
    let waits = !state.items.0.iter().any(|(path, was)| path == letter && was.hash == sha256::hex(words.as_bytes()));
    let first = past(&desk, &place, &where_);
    assert_eq!(counted(&first), [waits, true, false, false, false], "{first:?}");
    // It is all that this app sends, and only where it had not gone.
    let sent = memory::on_disk(&desk.root).expect("what was agreed").items.0;
    let sent: Vec<&str> = sent
        .iter()
        .filter(|(path, v)| {
            !state.items.0.iter().any(|(own, was)| own == path && was.hash == v.hash) && v.device == state.device
        })
        .map(|(path, _)| path.as_str())
        .collect();
    assert_eq!((first.sent, sent.len()), (i32::from(waits), usize::from(waits)), "{sent:?}");
    assert!(sent.iter().all(|path| *path == letter), "{sent:?}");
    assert_eq!(first.devices, ["Tablet"]);
    copy(&folder, &at.join("place-first"), ("", ""));
    assert!(desk.read("ai/decks/another.md").is_some_and(|words| words.contains("Written on the tablet.")));
    assert!(desk.decks().contains(&"Made on the tablet".to_string()));

    // A card more, a deck deleted, a line in what the tablet wrote.
    {
        let app = desk.app.borrow();
        let library = app.library.as_deref().expect("a library");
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
    let second = past(&desk, &place, &where_);
    assert_eq!((second.sent, counted(&second)), (3, [true, false, false, false, false]), "{second:?}");
    assert!(past(&desk, &place, &where_).nothing());

    // Closed, and left under the names the switched app keeps.
    drop(desk.app.replace(App::new(builder(), Faces::new())));
    copy(&own, &at.join("new"), (neue_store::FILE, KOTLIN));
}

/// Two devices of the Kotlin app that agreed on two decks, one of them handed over since: its library is there, its agreement
/// is, and nothing of it is this app's yet.
fn handed_over() -> Pair {
    let mut pair = Pair::new();
    (pair.desk.switched, pair.phone.switched) = (true, true);
    pair.desk.deck("a", "Moss", &[1]);
    pair.desk.deck("b", "Reed", &[2]);
    pair.settle();
    pair.desk.root.remove_file("sync/library.txt").expect("gone");
    let app = pair.desk.app.borrow();
    app.library
        .as_deref()
        .expect("a library")
        .execute("DELETE FROM preferenceEntity WHERE prefKey = ?1", [memory::ROW])
        .expect("gone");
    drop(app);
    assert!(
        memory::on_disk(&pair.desk.root).is_some_and(|state| state.device.starts_with('d')),
        "named as Kotlin names one"
    );
    pair
}

/// How many devices the place knows.
fn devices(pair: &Pair) -> usize {
    use neue_core::sync::sync::DEVICES;
    pair.place().list(DEVICES).expect("the devices").len()
}

#[test]
fn a_deck_deleted_before_the_switch_stays_deleted_after_it() {
    let pair = handed_over();
    pair.desk.drop_deck("a");
    assert!(takes_over(&pair.desk));
    pair.settle();
    assert_eq!((pair.phone.decks(), devices(&pair)), (vec!["Reed".to_string()], 2));

    // What it is for: with the agreement left lying, the deck comes back and the device is another.
    let pair = handed_over();
    pair.desk.drop_deck("a");
    pair.settle();
    assert_eq!(pair.desk.decks(), ["Moss", "Reed"]);
}

/// Where Kotlin would not hold to it either, or this app met the place afresh on purpose, it is left.
#[test]
fn an_agreement_that_does_not_hold_is_not_taken_over() {
    let row = |desk: &Device| {
        neue_store::prefs::get(desk.app.borrow().library.as_ref().expect("one"), memory::ROW).expect("read")
    };
    let leaves = |what: &str, made: &dyn Fn(&Device)| {
        let pair = handed_over();
        made(&pair.desk);
        let was = row(&pair.desk);
        assert!(!takes_over(&pair.desk), "{what}");
        assert_eq!((row(&pair.desk), pair.desk.read("sync/library.txt")), (was, None), "{what}");
    };
    leaves("a sync cut short before its place was written", &|d| d.write("sync/place.txt", ""));
    leaves("no place", &|d| d.root.remove_file("sync/place.txt").expect("gone"));
    leaves("no agreement", &|d| d.root.remove_file("sync/state.json").expect("gone"));
    leaves("one that does not read", &|d| d.write("sync/state.json", "{"));
    leaves("the preview's own", &|d| {
        let state = d.read("sync/state.json").expect("there");
        let id = memory::on_disk(&d.root).expect("read").device;
        d.write("sync/state.json", &state.replacen(&id, "rs-made-up", 1));
    });
    let damaged = "kai_master_tool.db.damaged-20261223-180000";
    leaves("a library set aside since", &|d| d.root.write(damaged, b"damaged").expect("there"));
    leaves("a document set aside since", &|d| d.write("backups/unread/neue.webs-1.json", "{"));
    leaves("another set aside since", &|d| {
        d.root.write(damaged, b"damaged").expect("there");
        d.write("backups/unread/neue.webs-1.json", "{");
        d.write("sync/aside.txt", damaged);
    });
    leaves("a library met afresh on purpose", &|d| {
        super::super::meet_afresh(d.app.borrow().library.as_ref().expect("a library")).expect("met");
    });

    // One it knows of is no reason, nor what stands beside it.
    let pair = handed_over();
    pair.desk.root.write(damaged, b"damaged").expect("there");
    pair.desk.root.write(&format!("{damaged}-wal"), b"").expect("there");
    pair.desk.root.write(&format!("{damaged}.told"), b"").expect("there");
    pair.desk.write("backups/unread/told.txt", "neue.webs-1.json");
    pair.desk.write("sync/aside.txt", &format!("another\n{damaged}"));
    assert!(takes_over(&pair.desk));
}

/// Ended between its two writes, it is done again; Kotlin used in between, and its newer agreement holds; put back to an older
/// library with the agreement of its own time, that one is taken over, whatever mark was left lying.
#[test]
fn it_is_taken_over_as_often_as_a_kotlin_app_was_there() {
    let pair = handed_over();
    memory::mark(pair.desk.app.borrow().library.as_ref().expect("a library")).expect("marked");
    assert!(takes_over(&pair.desk));
    pair.settle();

    // Kotlin again on the same library: it writes its agreement, and knows nothing of the mark.
    let files = ["sync/state.json", "sync/place.txt"].map(|at| (at, pair.desk.read(at).expect("there")));
    pair.desk.deck("c", "Sedge", &[3]);
    pair.settle();
    assert!(!takes_over(&pair.desk), "it holds as it is");
    pair.desk.drop_deck("c");
    pair.settle();
    assert_eq!((pair.phone.decks(), devices(&pair)), (vec!["Moss".to_string(), "Reed".to_string()], 2));

    // The way back: the library of then with the agreement of then, neither with a mark (`adopt::put_back`).
    let app = pair.desk.app.borrow();
    let library = app.library.as_deref().expect("a library");
    library.execute("DELETE FROM preferenceEntity WHERE prefKey = ?1", [memory::ROW]).expect("gone");
    drop(app);
    for (at, text) in &files {
        pair.desk.write(at, text);
    }
    pair.desk.root.remove_file("sync/library.txt").expect("gone");
    pair.desk.drop_deck("b");
    assert!(takes_over(&pair.desk));
    pair.settle();
    assert_eq!((pair.phone.decks(), devices(&pair)), (vec!["Moss".to_string()], 2));
}

/// A Kotlin app that marks its library too (B183) hands over an agreement with its mark, by the same row and the same file: it goes on
/// as it is, and where the library or a document of it was lost since, nothing is deleted on another device.
#[test]
fn a_mark_the_kotlin_app_left_is_gone_by() {
    let marked = || {
        let mut pair = Pair::new();
        (pair.desk.switched, pair.phone.switched) = (true, true);
        pair.desk.deck("a", "Moss", &[1]);
        pair.desk.deck("b", "Reed", &[2]);
        pair.settle();
        pair
    };
    let pair = marked();
    pair.desk.drop_deck("a");
    assert!(!takes_over(&pair.desk), "there is nothing to take");
    pair.settle();
    assert_eq!((pair.phone.decks(), devices(&pair)), (vec!["Reed".to_string()], 2));

    // Its library gone before this app's first start.
    let pair = marked();
    pair.desk.lose_the_library();
    assert!(!takes_over(&pair.desk));
    pair.settle();
    assert_eq!(
        (pair.phone.decks(), pair.desk.decks(), devices(&pair)),
        (pair.desk.decks(), vec!["Moss".into(), "Reed".into()], 2)
    );

    // The webs set aside by the Kotlin app, which leaves the mark: only the names of what it set aside tell.
    let pair = marked();
    let web = br#"{"id":"w","name":"Made up","updatedAtEpochMs":5}"#;
    let web =
        sync::decode::<neue_core::stored::generated::DeckWeb>(std::str::from_utf8(web).expect("words")).expect("a web");
    pair.desk.app.borrow_mut().with(|webs: &mut Webs, app| webs.adopt(app, web));
    pair.settle();
    let webs = |device: &Device| device.app.borrow_mut().with(|webs: &mut Webs, _| webs.library().webs.len());
    assert_eq!((webs(&pair.desk), webs(&pair.phone)), (1, 1));
    let gone = |app: &App| {
        neue_store::prefs::upsert(app.library.as_deref().expect("a library"), "neue.webs", r#"{"webs":[]}"#)
            .expect("written");
    };
    gone(&pair.desk.app.borrow());
    pair.desk.write("backups/unread/neue.webs-0123456789ab.json", "{");
    pair.desk.restart();
    assert_eq!(webs(&pair.desk), 0);
    assert!(!takes_over(&pair.desk));
    pair.settle();
    assert_eq!((webs(&pair.desk), webs(&pair.phone)), (1, 1), "none is deleted there, and it is back here");
    // From then on it is known, and does not hold sync up again.
    pair.desk.drop_deck("a");
    pair.settle();
    assert_eq!(pair.phone.decks(), ["Reed"]);
}
