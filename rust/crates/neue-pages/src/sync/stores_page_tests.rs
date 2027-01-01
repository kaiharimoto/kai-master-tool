//! `docs/release/STORES.md`: what the app keeps where, whether a sync takes it and whether a backup has it. The list is
//! `neue-store/tests/stores.txt`; what is said beside it is asked of the app: a backup is made, and the sync's own rule is asked.
//! `NEUE_ANSWERS_WRITE=1` writes the page.

use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::PathBuf;

use neue_profile::DataRoot;
use neue_store::{backup, files};

use super::items;

/// Stands for whatever a `*` is: a card's number, which is a name for a deck and a conversation too.
const ANY: &str = "900000001";
/// What is not a file by itself in a sync or a backup, and what of it they take.
const PARTS: [(&str, &str, &str); 2] = [
    ("kai_master_tool.db", "decks, webs, Prep and settings", "decks, webs, Prep and settings"),
    ("guide-art/*.zip", "with its guide", "no"),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The paths a row gives: a name with no folder of its own lies beside the first.
fn places(paths: &str) -> Vec<String> {
    let first = paths.split(", ").next().unwrap_or_default();
    let beside = first.rsplit_once('/').map_or_else(String::new, |(folder, _)| format!("{folder}/"));
    let all = paths.split(", ").map(|place| place.split(" (").next().unwrap_or_default().trim_ascii());
    all.filter(|place| *place != "..." && !place.contains(' ') && !place.starts_with("LaunchAgents"))
        .map(
            |place| {
                if place.trim_end_matches('/').contains('/') { place.to_string() } else { format!("{beside}{place}") }
            },
        )
        .collect()
}

/// Whether `file` lies where `place` says.
fn lies_at(place: &str, file: &str) -> bool {
    let named = |pattern: &str, name: &str| match pattern.split_once('*') {
        None => pattern == name,
        Some((before, after)) => name.starts_with(before) && name.ends_with(after),
    };
    let (folder, place) = place.strip_suffix('/').map_or((false, place), |folder| (true, folder));
    let (place, file): (Vec<&str>, Vec<&str>) = (place.split('/').collect(), file.split('/').collect());
    (if folder { file.len() > place.len() } else { file.len() == place.len() })
        && place.iter().zip(&file).all(|(pattern, name)| named(pattern, name))
}

/// Files of a store: one of each kind the app knows there, or else one by a made-up name.
fn files_of(paths: &str) -> Vec<String> {
    let mut out = BTreeSet::new();
    for place in places(paths) {
        let known: Vec<String> =
            files::kinds().map(|kind| kind.replace('*', ANY)).filter(|file| lies_at(&place, file)).collect();
        if known.is_empty() {
            out.insert(format!("{}{}", place.replace('*', ANY), if place.ends_with('/') { "made-up.txt" } else { "" }));
        }
        out.extend(known);
    }
    out.into_iter().collect()
}

/// `yes`, `no`, or that it is some of them.
fn how(files: &[String], taken: impl Fn(&str) -> bool) -> &'static str {
    match files.iter().filter(|file| taken(file)).count() {
        0 => "no",
        n if n == files.len() => "yes",
        _ => "in part",
    }
}

fn page(list: &str) -> String {
    let rows: Vec<Vec<&str>> = list
        .lines()
        .filter(|line| !line.starts_with('#') && line.contains(" | "))
        .map(|line| line.split(" | ").map(str::trim_ascii).collect())
        .collect();
    let dir = tempfile::tempdir().expect("a folder");
    let data = DataRoot::open_at(dir.path()).expect("a folder");
    let library = neue_store::open(&data).expect("a library");
    let all: Vec<Vec<String>> = rows.iter().map(|row| files_of(row[0])).collect();
    for file in all.iter().flatten().filter(|file| !file.starts_with("kai_master_tool")) {
        let at = dir.path().join(file);
        std::fs::create_dir_all(at.parent().expect("a folder")).expect("made");
        std::fs::write(at, b"{}").expect("written");
    }
    let made = backup::Made { version: "0", reason: "By hand", device: "Made up", at: 1 };
    let zip = backup::write(&library, &data, &made).expect("a backup");
    let zip = zip::ZipArchive::new(Cursor::new(zip)).expect("it opens");
    let held: BTreeSet<String> = zip.file_names().map(|name| name.expect("a name").into_owned()).collect();

    let mut out = String::from(
        "# Every store the app keeps\n\n\
         Written by a test from `rust/crates/neue-store/tests/stores.txt`, and held to it: **do not edit it by hand**. After a change to the list:\n\
         `NEUE_ANSWERS_WRITE=1 cargo test -p neue-pages --lib stores_page`.\n\n\
         A path is under the app's data folder, and `*` is a deck's, a conversation's or another thing's own id. *Synced* is whether the person's other\n\
         devices have it, *Backup* whether a `.nmtbackup` holds it: a backup was made and the sync's own rule asked. *In part* is that it goes by the file:\n\
         what is a device's own stays there. A key or a token is in neither.\n",
    );
    let groups = [
        ("opened", "What the app keeps"),
        ("format", "Read where it is met, and written by nothing here yet"),
        ("rebuilt", "Made again when it is missing"),
        ("device", "A device's own workings"),
        ("none", "The Kotlin app's, which this one leaves as it is and does not read"),
    ];
    for (state, title) in groups {
        out += &format!(
            "\n## {title}\n\n| Path | What it holds | Synced | Backup | Opened in |\n| --- | --- | --- | --- | --- |\n"
        );
        for (row, files) in rows.iter().zip(&all).filter(|(row, _)| row[2] == state) {
            let parts = PARTS.iter().find(|(path, ..)| *path == row[0]);
            let (synced, backed) = parts.map_or_else(
                || (how(files, items::goes), how(files, |file| held.contains(file))),
                |(_, synced, backed)| (*synced, *backed),
            );
            let opened =
                row.get(3).and_then(|proof| proof.split(" :: ").next()).map_or_else(String::new, |f| format!("`{f}`"));
            out += &format!(
                "| `{}` | {} | {synced} | {backed} | {opened} |\n",
                row[0],
                row[1].replace("(Rust alone) ", "")
            );
        }
    }
    out
}

#[test]
fn the_stores_page_says_what_the_app_does() {
    let list = std::fs::read_to_string(root().join("rust/crates/neue-store/tests/stores.txt")).expect("the list");
    let (at, now) = (root().join("docs/release/STORES.md"), page(&list));
    if std::env::var_os("NEUE_ANSWERS_WRITE").is_some() {
        std::fs::write(&at, &now).expect("written");
        return;
    }
    let kept = std::fs::read_to_string(&at).expect("the page").replace("\r\n", "\n");
    let first = kept.lines().zip(now.lines()).find(|(kept, now)| kept != now);
    assert!(kept == now, "docs/release/STORES.md is stale: NEUE_ANSWERS_WRITE=1 writes it. {first:#?}");
}
