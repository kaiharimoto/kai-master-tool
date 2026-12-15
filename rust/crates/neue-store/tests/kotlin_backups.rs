//! Every backup the Kotlin app made that `fixtures/backups/` keeps restores into the preview, as its expectations say
//! (§3's third condition, `docs/rust/R2.md`). One is added for each version whose backup changes; none is ever removed.

use std::fs;
use std::path::{Path, PathBuf};

use neue_core::json::{self, Element};
use neue_core::model::card::CardId;
use neue_profile::DataRoot;
use neue_store::{backup, decks, prefs};
use serde_json::Value;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/backups")
}

fn ids(v: &Value) -> Vec<CardId> {
    v.as_array()
        .expect("a list")
        .iter()
        .map(|n| CardId(i32::try_from(n.as_i64().expect("a passcode")).expect("small")))
        .collect()
}

fn restored_as_expected(file: &Path, expect: &Value) {
    let bytes = fs::read(file).expect("the backup");
    let read = backup::read(&bytes).unwrap_or_else(|e| panic!("{}: {e:?}", file.display()));
    let m = &expect["manifest"];
    assert_eq!(i64::from(read.manifest.format), m["format"].as_i64().expect("format"));
    assert_eq!(read.manifest.version, m["version"].as_str().expect("version"));
    assert_eq!(read.manifest.reason, m["reason"].as_str().expect("reason"));
    assert_eq!(i64::from(read.manifest.decks), m["decks"].as_i64().expect("decks"));
    assert_eq!(i64::from(read.manifest.files), m["files"].as_i64().expect("files"));

    let dir = tempfile::tempdir().expect("a temporary folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let connection = neue_store::open(&root).expect("the database");
    let done = backup::restore(&connection, &root, &read, 77).expect("restored");
    assert!(done.left.is_empty(), "{}: left {:?}", file.display(), done.left);

    let decks_expected = expect["decks"].as_array().expect("decks");
    assert_eq!(done.decks, decks_expected.len());
    for d in decks_expected {
        let id = d["id"].as_str().expect("an id");
        let back = decks::by_id(&connection, id).expect("asked").unwrap_or_else(|| panic!("{id} came back"));
        assert_eq!(back.entry.name, d["name"].as_str().expect("a name"));
        assert_eq!(back.entry.deck.main, ids(&d["main"]), "{id}");
        assert_eq!(back.entry.deck.extra, ids(&d["extra"]), "{id}");
        assert_eq!(back.entry.deck.side, ids(&d["side"]), "{id}");
        assert_eq!(back.entry.notes, d["notes"].as_str().expect("notes"));
        let payload = back.extended.map(|o| json::to_text(&Element::Object(o)));
        let wanted = (!d["extended"].is_null())
            .then(|| json::to_text(&json::parse_strict(&d["extended"].to_string()).expect("the expected payload")));
        assert_eq!(
            payload.map(|t| json::parse_strict(&t).expect("JSON")),
            wanted.map(|t| json::parse_strict(&t).expect("JSON")),
            "{id}'s payload"
        );
    }

    let settings = prefs::neue_ui(&connection).expect("read").value;
    let s = &expect["settings"];
    assert_eq!(settings.foil, s["foil"].as_str().expect("foil"));
    assert_eq!(neue_core::kotlin::float_to_string(settings.scale), s["scale"].as_str().expect("scale"));
    assert_eq!(settings.ai.name, s["aiName"].as_str().expect("Ai's name"));

    let files = expect["files"].as_object().expect("files");
    assert_eq!(done.files, files.len());
    for (name, text) in files {
        assert_eq!(
            root.read(name).unwrap_or_else(|e| panic!("{name}: {e:?}")),
            text.as_str().expect("text").as_bytes(),
            "{name}"
        );
    }
}

#[test]
fn every_backup_the_kotlin_app_made_restores_as_it_was() {
    let mut restored = 0;
    let mut entries: Vec<PathBuf> =
        fs::read_dir(fixtures()).expect("fixtures/backups").map(|e| e.expect("an entry").path()).collect();
    entries.sort();
    for file in entries.iter().filter(|p| p.extension().is_some_and(|e| e == "nmtbackup")) {
        let expect_file = file.with_extension("json");
        let expect: Value =
            serde_json::from_str(&fs::read_to_string(&expect_file).expect("its expectations")).expect("JSON");
        restored_as_expected(file, &expect);
        restored += 1;
    }
    assert!(restored >= 1, "no backup was restored from {}", fixtures().display());
}

/// The case of `stored-docs` that holds `neue.ui` as `version` wrote it, and what Kotlin read from it.
fn old_neue_ui(version: &str) -> (String, serde_json::Map<String, Value>) {
    let lane = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/parity/stored-docs.json");
    let lane: Value = serde_json::from_str(&fs::read_to_string(lane).expect("the stored-docs lane")).expect("JSON");
    let name = format!("neue.ui as {version} wrote it");
    let case = lane["cases"].as_array().expect("cases").iter().find(|c| c["name"] == name.as_str()).expect("the case");
    assert_eq!(case["expect"]["failed"], false, "{name}");
    let text = case["input"]["text"].as_str().expect("its text").to_owned();
    (text, case["expect"]["changed"].as_object().expect("what changed").clone())
}

/// A backup as the first writer that shipped made it (neue-v1.0.69 to neue-v1.0.79: `BackupCenter.write` then held
/// only decks, the four settings documents, Ai's folder, custom art and the manifest; `Backups.kt` is the same file
/// since). The newest Kotlin backup is cut to those entries, and its `neue.ui` is the oldest shape near that version
/// the lanes keep, so what is checked is Kotlin's own reading of that shape.
#[test]
fn a_backup_as_the_first_shipped_writer_made_it_restores() {
    let file = fixtures().join("kotlin-2026-12-15.nmtbackup");
    let newest = backup::read(&fs::read(file).expect("the backup")).expect("a backup");
    let (neue_ui, changed) = old_neue_ui("1.0.71");
    let first: [&str; 3] = ["decks/", "ai/", "custom-art/"];
    let mut out = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
        let deflated = zip::write::SimpleFileOptions::default();
        for (name, bytes) in newest.entries() {
            let kept = if name == "prefs/neue.ui.json" {
                Some(neue_ui.as_bytes().to_vec())
            } else if name == "manifest.json" {
                let mut m: Value = serde_json::from_slice(bytes).expect("the manifest");
                m["version"] = Value::from("1.0.71");
                Some(serde_json::to_vec(&m).expect("JSON"))
            } else if name.starts_with("prefs/") || first.iter().any(|f| name.starts_with(f)) {
                Some(bytes.to_vec())
            } else {
                None
            };
            if let Some(bytes) = kept {
                zip.start_file(name, deflated).expect("an entry");
                std::io::Write::write_all(&mut zip, &bytes).expect("written");
            }
        }
        zip.finish().expect("closed");
    }
    let old = backup::read(&out).expect("the old shape reads");
    assert_eq!(old.manifest.version, "1.0.71");

    let dir = tempfile::tempdir().expect("a temporary folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let connection = neue_store::open(&root).expect("the database");
    let done = backup::restore(&connection, &root, &old, 77).expect("restored");
    assert!(done.left.is_empty(), "left {:?}", done.left);
    assert_eq!(done.decks, 2);
    assert_eq!(done.files, 1, "Ai's one file; the folders added later are not in it");
    assert!(root.read("duel/replays/rs-r1.json").is_err(), "nothing the old writer did not write appears");

    let stored = prefs::neue_ui(&connection).expect("read").value;
    let text = neue_core::kotlinx::encode(&stored, &neue_core::backup::CONFIG).expect("encoded");
    let stored: Value = serde_json::from_str(&text).expect("JSON");
    assert!(!changed.is_empty(), "the old shape changes something");
    for (path, wanted) in &changed {
        let got = path.split('.').fold(&stored, |v, key| &v[key]);
        let wanted: Value = serde_json::from_str(wanted.as_str().expect("JSON text")).expect("JSON");
        assert_eq!(got, &wanted, "{path} as Kotlin read it from 1.0.71's shape");
    }
}
