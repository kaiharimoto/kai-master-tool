//! A device's list cut off as it was written (B1161), as a `WebDAV` server or an Android folder that writes in place keeps it: the
//! device it is of writes it anew, and every other waits for that and says so.

use super::*;
use neue_core::kotlinx::Map;
use neue_core::sync::sync::{Manifest, decode, encode};
use neue_core::sync::sync_engine::ManifestCache;

/// Where the list of `device` lies.
fn at(pair: &Pair, device: &Device) -> std::path::PathBuf {
    let id = memory::on_disk(&device.root).expect("agreed").device;
    pair.folder.path().join("NeueMasterTool/devices").join(format!("{id}.json"))
}

fn list(at: &Path) -> Manifest {
    decode(&std::fs::read_to_string(at).expect("a list")).expect("whole")
}

/// Each way the list may be left: cut anywhere, and cut so that it still reads as something.
fn cuts(whole: &[u8]) -> Vec<Vec<u8>> {
    let lengths = [0, 1, whole.len() / 4, whole.len() / 2, whole.len() - 1];
    let mut cuts: Vec<Vec<u8>> = lengths.into_iter().map(|n| whole[..n].to_vec()).collect();
    let list: Manifest = decode(std::str::from_utf8(whole).expect("words")).expect("whole");
    let some = Map(list.items.0.iter().take(1).cloned().collect());
    cuts.extend([b"{}".to_vec(), format!("{{\"device\":\"{}\"}}", list.device).into_bytes()]);
    cuts.push(encode(&Manifest { items: some, ..list }).expect("words").into_bytes());
    cuts
}

#[test]
fn a_device_whose_own_list_was_cut_off_writes_it_anew_as_the_device_it_was() {
    for n in 0..8 {
        let pair = Pair::new();
        for (id, name) in [("a", "Moss"), ("b", "Reed"), ("c", "Fern"), ("e", "Sedge")] {
            pair.desk.deck(id, name, &[1]);
        }
        pair.settle();
        let own = at(&pair, &pair.desk);
        let (before, whole) = (list(&own), std::fs::read(&own).expect("read"));
        // Meanwhile one is deleted on each device, one changed, and one made.
        pair.phone.drop_deck("b");
        pair.sync(&pair.phone);
        pair.desk.deck("a", "Moss, later", &[1, 2]);
        pair.desk.deck("d", "Rush", &[1]);
        pair.desk.drop_deck("e");
        std::fs::write(&own, &cuts(&whole)[n]).expect("cut");
        pair.sync(&pair.desk);
        assert_eq!(pair.desk.decks(), ["Fern", "Moss, later", "Rush"], "cut {n}");
        assert_eq!(at(&pair, &pair.desk), own, "cut {n}: it is the device it was");
        let (was, is) = (before.items.0.iter().find(|(p, _)| p == "decks/c.json"), list(&own));
        assert_eq!(
            was,
            is.items.0.iter().find(|(p, _)| p == "decks/c.json"),
            "cut {n}: what nobody touched is no edit"
        );
        pair.settle();
        assert_eq!(pair.phone.decks(), ["Fern", "Moss, later", "Rush"], "cut {n}");
    }
}

#[test]
fn another_devices_list_that_was_cut_off_stops_a_sync_until_that_device_syncs() {
    for n in 0..4 {
        let pair = Pair::new();
        pair.desk.deck("a", "Moss", &[1]);
        pair.settle();
        let own = at(&pair, &pair.phone);
        let whole = std::fs::read(&own).expect("read");
        std::fs::write(&own, &cuts(&whole)[n]).expect("cut");
        pair.desk.deck("b", "Reed", &[1]);
        for _ in 0..5 {
            let why = pair.desk.sync(&pair.place()).expect_err("it is not whole").to_string();
            assert!(why.contains(&*own.file_name().expect("a name").to_string_lossy()), "{why}");
            assert_eq!(why.contains("the list of \u{201c}Phone\u{201d}"), n > 1, "{why}");
        }
        pair.sync(&pair.phone);
        pair.settle();
        assert_eq!(pair.phone.decks(), ["Moss", "Reed"]);
    }
}

/// B1163: Drive may name a new list's mark, and hand out the one before it.
#[test]
fn an_older_copy_of_a_list_is_not_kept_under_the_new_ones_mark() {
    let of = |at: i64| decode::<Manifest>(&format!(r#"{{"device":"d1desk","at":{at}}}"#)).expect("a list");
    let mut known = ManifestCache::default();
    known.put("d1desk.json", Some("s1"), of(1));
    known.put("d1desk.json", Some("s2"), of(1));
    assert_eq!(known.get("d1desk.json", Some("s2")), None, "it is asked for again");
    known.put("d1desk.json", Some("s2"), of(2));
    assert_eq!(known.get("d1desk.json", Some("s2")), Some(&of(2)));
}

#[test]
fn a_later_versions_list_of_its_own_is_never_written_over() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    let own = at(&pair, &pair.desk);
    for later in [r#"{"format":2,"device":"x","items":[]}"#, r#"{"format":2,"device":"x","items":{}}"#] {
        std::fs::write(&own, later).expect("written");
        assert!(pair.desk.sync(&pair.place()).is_err());
        assert_eq!(std::fs::read_to_string(&own).expect("read"), later);
    }
}

#[test]
fn two_devices_whose_lists_are_both_cut_off_are_not_kept_waiting_for_each_other() {
    for turned in [false, true] {
        let pair = Pair::new();
        pair.desk.deck("a", "Moss", &[1]);
        pair.settle();
        let (first, second) = if turned { (&pair.phone, &pair.desk) } else { (&pair.desk, &pair.phone) };
        for device in [first, second] {
            let own = at(&pair, device);
            let whole = std::fs::read(&own).expect("read");
            std::fs::write(&own, &whole[..whole.len() / 2]).expect("cut");
        }
        pair.desk.deck("b", "Reed", &[1]);
        assert!(first.sync(&pair.place()).is_err(), "the other's is not whole");
        let _ = list(&at(&pair, first));
        pair.sync(second);
        pair.settle();
        assert_eq!(pair.phone.decks(), ["Moss", "Reed"]);
    }
}

/// `device` synced as the app does it, with what it knew of the lists before.
fn knowing(pair: &Pair, device: &Device, known: &mut ManifestCache) -> Result<SyncReport, SyncError> {
    let who = Who {
        switched: false,
        name: device.name,
        root: &device.root,
        version: "1",
        clock: Rc::new(now),
        books: &BookLock::default(),
        meanwhile: &crate::meanwhile::Meanwhile::default(),
    };
    run_once(&pair.place(), "here", &who, device, Some(known)).0
}

/// Every file of the place.
fn files(pair: &Pair) -> BTreeMap<std::path::PathBuf, Vec<u8>> {
    let folders = ["NeueMasterTool/devices", "NeueMasterTool/blobs"].map(|folder| pair.folder.path().join(folder));
    let files = folders.iter().flat_map(|folder| std::fs::read_dir(folder).expect("there").flatten());
    files.map(|file| (file.path(), std::fs::read(file.path()).expect("read"))).collect()
}

/// As from a server's backup: its lists are whole, and older than what was agreed.
#[test]
fn a_place_put_back_to_an_earlier_day_fills_itself_again() {
    for phone_too in [true, false] {
        let pair = Pair::new();
        let mut known = ManifestCache::default();
        pair.desk.deck("a", "Moss", &[1]);
        pair.settle();
        knowing(&pair, &pair.desk, &mut known).expect("synced");
        let before = files(&pair);
        pair.desk.deck("a", "Moss, later", &[1, 2]);
        pair.desk.deck("b", "Reed", &[2]);
        knowing(&pair, &pair.desk, &mut known).expect("synced");
        if phone_too {
            pair.sync(&pair.phone);
        }
        for path in files(&pair).keys() {
            std::fs::remove_file(path).expect("gone");
        }
        for (path, bytes) in &before {
            std::fs::write(path, bytes).expect("put back");
        }
        let third = Device::new("Tablet");
        for _ in 0..4 {
            knowing(&pair, &pair.desk, &mut known).expect("the desk goes on");
            pair.sync(&pair.phone);
            pair.sync(&third);
        }
        for device in [&pair.desk, &pair.phone, &third] {
            assert_eq!(device.decks(), ["Moss, later", "Reed"], "{}", device.name);
        }
    }
}

/// One look that did not read is not enough: an answer may have been cut short on its way.
#[test]
fn the_list_is_written_anew_at_the_second_look() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    let own = at(&pair, &pair.desk);
    let whole = std::fs::read(&own).expect("read");
    let mut known = ManifestCache::default();
    std::fs::write(&own, &whole[..9]).expect("cut");
    let why = knowing(&pair, &pair.desk, &mut known).expect_err("not yet").to_string();
    assert!(why.contains("read again at the next sync"), "{why}");
    assert_eq!(std::fs::read(&own).expect("read"), &whole[..9]);
    knowing(&pair, &pair.desk, &mut known).expect("synced");
    let _ = list(&own);
    pair.settle();
}

/// Where nothing was agreed here (a library lost), the half that is left is not written over with nothing.
#[test]
fn a_device_that_agreed_nothing_leaves_the_half_till_it_has_something_to_say() {
    let pair = Pair::new();
    pair.desk.deck("a", "Moss", &[1]);
    pair.settle();
    let halves = [&pair.desk, &pair.phone].map(|device| at(&pair, device));
    let half = std::fs::read(&halves[0]).map(|whole| whole[..whole.len() / 2].to_vec()).expect("read");
    for list in &halves {
        std::fs::write(list, &half).expect("cut");
    }
    pair.desk.lose_the_library();
    assert!(pair.desk.sync(&pair.place()).is_err(), "the phone's does not read");
    assert_eq!(std::fs::read(&halves[0]).expect("read"), half);
    // Its own it writes anew all the same, and the desk goes on by that.
    assert!(pair.phone.sync(&pair.place()).is_err(), "the desk's does not read");
    pair.settle();
    assert_eq!(pair.desk.decks(), ["Moss"]);
}
