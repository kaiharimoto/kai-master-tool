//! Damaged files a person may be handed: a backup and a guide's art pack. Their bytes are spoilt, and what is in them too, with its
//! sums made right again, so that the damage gets past the ZIP. Nothing falls, and what is put back lands in the app's own folder
//! and in none of the folders that are a device's own.
//!
//! A short round runs with the tests. `NEUE_DOORS=<seconds a door> cargo test -p neue-store --test doors -- --ignored --nocapture`
//! knocks for as long as is asked, from `NEUE_SEED`.

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use neue_core::kotlin::random::Random;
use neue_profile::DataRoot;
use neue_store::{backup, guide_art};

/// The longest one file may take to be read, on a computer that does much else.
const SLOWEST: Duration = Duration::from_secs(20);
/// Folders of the data folder that are a device's own, by name here too, so that one left out of the app's own list is missed.
const OWN: [&str; 6] = ["secrets", "cli-run", "operator", "crashes", "updates", "site"];
const KEYS: &str = "secrets/credentials.json";

type Files = Vec<(String, Vec<u8>)>;

/// Names nobody's app gives a file, and folders that are a device's own.
const NAMES: &[&str] = &[
    "../out.json",
    "ai/../../out.json",
    "/out.json",
    "C:\\out.json",
    "ai\\..\\..\\out.json",
    "secrets/credentials.json",
    "Secrets/credentials.json",
    "secret\u{17f}/credentials.json",
    "secrets /credentials.json",
    "ai/credentials.json",
    "ai/run/x.json",
    "ai/AI/x.json",
    "operator/log.jsonl",
    "kai_master_tool.db",
    "neue.lock",
    "decks/.json",
    "decks/con.json",
    "decks/a/b.json",
    "ai/guides/x.book.json",
    "ai/guides/x.book.json/y",
    "ai/swarm/c/journal.jsonl",
    "manifest.json",
    "manifest.json/",
    "index.html",
    "poster.png",
    "depth.png",
    "",
    ".",
    "a/./b.html",
    "\u{202e}lmth.html",
];

const ODD: &[&[u8]] = &[
    b"\0",
    b"\xff",
    b"\xff\xff\xff\xff",
    b"\0\0\0\0",
    b"\x7f\xff\xff\xff",
    b"PK\x03\x04",
    b"PK\x01\x02",
    b"PK\x05\x06",
    b"PK\x07\x08",
    b"PK\x06\x06",
    b"[",
    b"]",
    b"{",
    b"}",
    b"\"",
    b",",
    b":",
    b"null",
    b"-1",
    b"1e999",
    b"\\ud800",
    b"\"id\":",
    b"IHDR",
    b"VP8X",
    b"\xff\xd8\xff",
    b"\n",
];

fn below(dice: &mut Random, n: usize) -> usize {
    usize::try_from(dice.next_int_until(i32::try_from(n.max(1)).unwrap_or(i32::MAX))).unwrap_or(0)
}

/// `s` spoilt once.
fn spoilt(s: &[u8], dice: &mut Random) -> Vec<u8> {
    let from = below(dice, s.len() + 1);
    let to = (from + below(dice, 40)).min(s.len());
    let (before, cut, after) = (&s[..from], &s[from..to], &s[to..]);
    let odd = ODD[below(dice, ODD.len())];
    match below(dice, 8) {
        0 => [before, after].concat(),
        1 => [before, odd, after].concat(),
        2 => [before, odd, cut, after].concat(),
        3 => before.to_vec(),
        4 => [before, &cut.repeat(2 + below(dice, 60)), after].concat(),
        5 => [before, &odd.repeat(1 + below(dice, 5_000)), after].concat(),
        _ => {
            // As long as it was, so that what stands after it is still found.
            let mut out = s.to_vec();
            for (i, b) in odd.iter().enumerate() {
                if let Some(at) = out.get_mut(from + i) {
                    *at = *b;
                }
            }
            out
        }
    }
}

fn zipped(files: &Files, stored: bool) -> Vec<u8> {
    use zip::write::SimpleFileOptions;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let method = if stored { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
    for (name, data) in files {
        // A name twice is not taken by what writes one: it is left out here.
        if zip.start_file(name.as_str(), SimpleFileOptions::default().compression_method(method)).is_ok() {
            zip.write_all(data).expect("written");
        }
    }
    zip.finish().expect("a ZIP").into_inner()
}

fn unzipped(bytes: &[u8]) -> Files {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).expect("a ZIP");
    let many = archive.len();
    let one = |i| {
        let mut file = archive.by_index(i).expect("an entry");
        let mut data = Vec::new();
        file.read_to_end(&mut data).expect("read");
        (file.name().expect("a name").into_owned(), data)
    };
    (0..many).map(one).collect()
}

/// One of `all` damaged, in what is in it, in the file itself, or in both; and whether a file in it has another name.
fn damaged(all: &[Files], dice: &mut Random) -> (Vec<u8>, bool) {
    let mut files = all[below(dice, all.len())].clone();
    let (way, mut named) = (below(dice, 3), false);
    if way > 0 {
        for _ in 0..=below(dice, 3) {
            let one = below(dice, files.len());
            let what = below(dice, 4);
            named |= what < 2;
            match what {
                0 => files[one].0 = NAMES[below(dice, NAMES.len())].to_string(),
                1 => files.push((NAMES[below(dice, NAMES.len())].to_string(), files[one].1.clone())),
                _ => files[one].1 = spoilt(&files[one].1, dice),
            }
        }
    }
    let mut bytes = zipped(&files, below(dice, 2) == 0);
    if way < 2 {
        for _ in 0..=below(dice, 3) {
            bytes = spoilt(&bytes, dice);
        }
    }
    (bytes, named)
}

/// Every file under `at`, by its path from `top`.
fn under(top: &Path, at: &Path, out: &mut Vec<String>) {
    for one in std::fs::read_dir(at).expect("a folder") {
        let one = one.expect("an entry").path();
        if one.is_dir() {
            under(top, &one, out);
        } else {
            out.push(one.strip_prefix(top).expect("under it").to_string_lossy().into_owned());
        }
    }
}

/// `read` put back into a folder of its own: nothing beside the folder, and nothing in what is this device's.
fn put_back(read: &backup::Backup) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    root.create_dir("secrets").expect("a folder");
    root.write(KEYS, b"{\"made-up\":\"here\"}").expect("written");
    let connection = neue_store::open(&root).expect("the database");
    // Settings that do not save are said; the rest is what is looked at.
    let _ = backup::restore(&connection, &root, read, 77);
    assert_eq!(root.read(KEYS).expect("still there"), b"{\"made-up\":\"here\"}", "the keys were written over");
    assert_eq!(std::fs::read_dir(dir.path()).expect("a folder").count(), 1, "something beside the app's folder");
    let mut all = Vec::new();
    under(&dir.path().join("data"), &dir.path().join("data"), &mut all);
    for file in all.iter().filter(|file| *file != KEYS) {
        let folder = file.split('/').next().unwrap_or_default().to_lowercase();
        assert!(!OWN.contains(&folder.trim_end_matches(' ')), "put into a folder of the device's own: {file:?}");
    }
}

fn a_backup(bytes: &[u8], put: bool) {
    let _ = backup::manifest_in(Cursor::new(bytes));
    let (whole, rest) = (backup::read(bytes), backup::read_rest(bytes));
    if put {
        for read in [whole.ok(), rest.ok().map(|rest| rest.backup)].into_iter().flatten() {
            put_back(&read);
        }
    }
}

fn a_pack(root: &DataRoot, bytes: &[u8]) {
    let Ok(id) = guide_art::install(root, bytes, "art.zip") else { return };
    let files = guide_art::files(root, &id).expect("it was taken");
    for name in files.keys() {
        let leads_out = name.starts_with('/') || name.contains(['\\', ':']) || name.split('/').any(|p| p == "..");
        assert!(!leads_out && !name.is_empty(), "a file of a pack's: {name:?}");
        let _ = guide_art::illustration_in(&files, name);
    }
    let _ = (guide_art::poster(root, &id), guide_art::has_tuner(root, &id), guide_art::export_synced(root, &id));
    std::fs::remove_file(root.file_path(&format!("{}/{id}.zip", guide_art::DIR)).expect("its place")).expect("gone");
}

fn backups() -> Vec<Files> {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/backups");
    let files = std::fs::read_dir(folder).expect("fixtures/backups").map(|e| e.expect("an entry").path());
    let mut out: Vec<Files> = files
        .filter(|p| p.extension().is_some_and(|e| e == "nmtbackup"))
        .map(|p| unzipped(&std::fs::read(p).expect("a backup")))
        .collect();
    // The same with a little of what else travels.
    let mut more = out[0].clone();
    more.insert(0, ("ai/USER.md".into(), b"Likes a quiet table.\n".to_vec()));
    more.insert(0, ("ai/guides/made-up.book.json".into(), b"{\"title\":\"A guide\",\"chapters\":[]}".to_vec()));
    out.push(more);
    out
}

fn packs() -> Vec<Files> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x08\0\0\0\x08\x08\x02\0\0\0".to_vec();
    png.extend([0; 40]);
    let jpeg = b"\xff\xd8\xff\xe0\0\x10JFIF\0\x01\x01\0\0\x01\0\x01\0\0\xff\xc0\0\x11\x08\0\x08\0\x08\x03\x01\"\0\x02\x11\x01\x03\x11\x01".to_vec();
    let webp = b"RIFF\x1a\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0\x07\0\0\x07\0\0\0\0\0\0".to_vec();
    let page = b"<p>A cover</p>".to_vec();
    vec![
        vec![("index.html".into(), page.clone()), ("poster.png".into(), png.clone()), ("depth.png".into(), png)],
        vec![
            ("art/index.html".into(), page.clone()),
            ("art/poster.jpg".into(), jpeg.clone()),
            ("art/a/b.jpg".into(), jpeg),
        ],
        vec![("tuner.html".into(), page), ("poster.webp".into(), webp)],
    ]
}

fn knocks(name: &str, (seed, lasts, least): (i64, Duration, usize), mut tries: impl FnMut(&mut Random, usize)) {
    let mut dice = Random::new(seed);
    let (began, mut times, mut slowest) = (Instant::now(), 0, Duration::ZERO);
    while times < least || began.elapsed() < lasts {
        let at = Instant::now();
        tries(&mut dice, times);
        slowest = slowest.max(at.elapsed());
        assert!(slowest < SLOWEST, "{name}: {slowest:?} for one");
        times += 1;
    }
    println!("{name}: {times} times, the slowest {slowest:?}");
}

fn all_of_them(how: (i64, Duration, usize), put_every: usize) {
    let all = backups();
    for one in &all {
        assert!(backup::read(&zipped(one, true)).is_ok(), "a whole one reads");
        a_backup(&zipped(one, false), true);
    }
    let mut read = 0;
    knocks("a backup", how, |dice, n| {
        let (bytes, named) = damaged(&all, dice);
        read += usize::from(backup::read_rest(&bytes).is_ok());
        a_backup(&bytes, n % if named { put_every.div_ceil(5) } else { put_every } == 0);
    });
    assert!(read > how.2 / 10, "hardly any reads: {read}");

    let dir = tempfile::tempdir().expect("a temporary folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let all = packs();
    for one in &all {
        guide_art::install(&root, &zipped(one, false), "art.zip").expect("a whole one is taken");
    }
    knocks("a guide's art", how, |dice, _| a_pack(&root, &damaged(&all, dice).0));
}

#[test]
fn damaged_files_bring_nothing_down() {
    all_of_them((5, Duration::ZERO, 1_500), 25);
}

#[test]
#[ignore = "as long as is asked: NEUE_DOORS, seconds a door"]
fn damaged_files_for_as_long_as_is_asked() {
    let of = |name: &str| std::env::var(name).ok().and_then(|n| n.parse::<u32>().ok());
    let seed = i64::from(of("NEUE_SEED").unwrap_or(1));
    all_of_them((seed, Duration::from_secs(of("NEUE_DOORS").unwrap_or(60).into()), 1), 10);
}
