//! What the diagnostics file holds, and the zip of it (`:neue`'s `platform/Diagnostics.kt`, `DiagnosticBundle`): the one list of
//! files a person is asked to send when something goes wrong. Each is one the app wrote to be read by somebody else: its log
//! and the one before it, a crash it caught, the crash journal and two weeks of Ai's runs. **Never** a deck, a conversation, a
//! note or a key, and never one of this computer's folders: they are taken out of every file on its way in.

use std::io::{Cursor, Write as _};
use std::path::PathBuf;

use neue_core::ai::trace::run_trace;
use neue_core::ai::withheld;
use neue_core::crash::crash_entry::crash_journal;
use neue_core::files::key_scrub;
use neue_core::files::path_scrub::PathScrub;
use neue_core::kotlin;
use neue_profile::DataRoot;

/// The page of what this is, first in the zip.
const ABOUT: &str = "about.txt";

/// The files under `root` that go in, by the name each takes in the zip and its place.
#[must_use]
pub fn files(root: &DataRoot) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = ["logs/neue.log", "logs/neue.1.log", "crash.txt", "last-crash.txt"]
        .into_iter()
        .filter(|place| root.size(place).is_ok())
        .map(|place| (place.to_string(), place.to_string()))
        .collect();
    let mut folder = |from: &str, to: &str, goes: fn(&str) -> bool| {
        // Only what stands in the folder itself, and never what a link there points to.
        let within = |place: &String| place.strip_prefix(from)?.strip_prefix('/').map(str::to_string);
        let mut names: Vec<String> = root.files(from).unwrap_or_default().iter().filter_map(within).collect();
        names.retain(|name| !name.contains('/') && goes(name));
        names.sort_by(|a, b| kotlin::compare(a, b));
        out.extend(names.into_iter().map(|name| (format!("{to}/{name}"), format!("{from}/{name}"))));
    };
    folder(crash_journal::FOLDER, "crashes", |name| {
        crash_journal::is_entry(name) || (name.starts_with("hs_err") && ends(name, ".log"))
    });
    folder(&traces(), "traces", |name| ends(name, ".jsonl"));
    out
}

fn ends(name: &str, kind: &str) -> bool {
    name.as_bytes().ends_with(kind.as_bytes())
}

/// The folder Ai's runs are written in.
fn traces() -> String {
    format!("ai/{}", run_trace::FOLDER)
}

/// Every run of Ai's kept, as the page of what this is counts them.
#[must_use]
pub fn runs(root: &DataRoot) -> Vec<run_trace::RunTrace> {
    let places = files(root).into_iter().map(|(_, place)| place).filter(|place| place.starts_with(&traces()));
    let text = |place: String| root.read(&place).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    places.filter_map(|place| text(place).ok()).flat_map(|text| run_trace::read(&text)).collect()
}

/// The zip: `about`, then [`files`], each read as text with what reads as a key ([`key_scrub`]), `scrub`'s folders and every
/// address taken out, and before them every key the app keeps (`secrets`), whatever it looks like. One that cannot be read is
/// left out.
///
/// # Errors
///
/// The zip does not write, in words.
pub fn zip(root: &DataRoot, about: &str, scrub: &PathScrub, secrets: &[String]) -> Result<Vec<u8>, String> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, text: &str| {
        zip.start_file(name, options).map_err(|why| why.to_string())?;
        zip.write_all(scrub.scrub(&key_scrub::scrub(&withhold(text, secrets))).as_bytes())
            .map_err(|why| why.to_string())
    };
    add(ABOUT, about)?;
    for (name, place) in files(root) {
        if let Ok(bytes) = root.read(&place) {
            add(&name, &String::from_utf8_lossy(&bytes))?;
        }
    }
    zip.finish().map(Cursor::into_inner).map_err(|why| why.to_string())
}

/// How much of a text the keys are looked for in at a time, in bytes: looking takes some twenty times as much memory.
const BLOCK: usize = 256 * 1024;

/// `text` less each of `secrets` ([`withheld::keys`]), whole lines at a time: no line the app writes is parted from the next
/// inside a key.
fn withhold(text: &str, secrets: &[String]) -> String {
    if secrets.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    let mut to = 0;
    for line in text.split_inclusive('\n') {
        if to > from && to + line.len() - from > BLOCK {
            out.push_str(&withheld::keys(&text[from..to], secrets));
            from = to;
        }
        to += line.len();
    }
    out.push_str(&withheld::keys(&text[from..], secrets));
    out
}

/// This computer's folders, taken out of what somebody else is to read (`scrubFor`): the preview's own, the temporary one, home
/// and the one the app runs in, each as written and as the system resolves it.
#[must_use]
pub fn scrub(root: &DataRoot) -> PathScrub {
    let named = |name: &str| std::env::var(name).unwrap_or_default();
    let text = |path: PathBuf| path.to_string_lossy().into_owned();
    let work = std::env::current_dir().map(text).unwrap_or_default();
    scrub_of(&root.describe(), &text(std::env::temp_dir()), &[named("HOME"), named("USERPROFILE")], &work)
}

/// The same for folders given.
#[must_use]
pub fn scrub_of(data: &str, temp: &str, homes: &[String], work: &str) -> PathScrub {
    let homes = homes.iter().map(|home| (home.as_str(), "<home>"));
    let mut folders: Vec<(String, String)> = Vec::new();
    for (path, put) in [(data, "<data>"), (temp, "<temp>")].into_iter().chain(homes).chain([(work, "<work>")]) {
        if kotlin::is_blank(path) {
            continue;
        }
        folders.push((path.to_string(), put.to_string()));
        if let Ok(real) = std::fs::canonicalize(path) {
            // Windows resolves a path to its long form, which nobody writes.
            let real = real.to_string_lossy();
            folders.push((real.strip_prefix(r"\\?\").unwrap_or(&real).to_string(), put.to_string()));
        }
    }
    PathScrub::new(&folders)
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    fn root() -> (tempfile::TempDir, DataRoot) {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("the preview's folder");
        (dir, root)
    }

    fn put(root: &DataRoot, place: &str, text: &str) {
        if let Some((folder, _)) = place.rsplit_once('/') {
            root.create_dir(folder).expect("a folder");
        }
        root.write(place, text.as_bytes()).expect("written");
    }

    /// The zip's names in order, and everything in it.
    fn read(zip: Vec<u8>) -> (Vec<String>, String) {
        let mut zip = zip::ZipArchive::new(Cursor::new(zip)).expect("a zip");
        let (mut names, mut all) = (Vec::new(), String::new());
        for at in 0..zip.len() {
            let mut one = zip.by_index(at).expect("an entry");
            names.push(one.name().expect("a name").into_owned());
            one.read_to_string(&mut all).expect("words");
        }
        (names, all)
    }

    /// `DiagnosticBundleTest.itHoldsTheLogsTheCrashAndTheTracesAndNothingElse`.
    #[test]
    fn it_holds_the_logs_the_crash_and_the_traces_and_nothing_else() {
        let (_dir, root) = root();
        assert_eq!(read(zip(&root, "about", &scrub(&root), &[]).expect("a zip")).0, ["about.txt"], "an empty folder");
        put(&root, "logs/neue.log", "started \u{b7} memory 200 MB\n");
        put(&root, "logs/neue.1.log", "older");
        put(&root, "logs/other.log", "never");
        put(&root, "crash.txt", "panic: boom");
        put(&root, "last-crash.txt", "the phone's");
        put(&root, "crashes/20261204-010203.json", r#"{"kind":"caught","headline":"journal-boom"}"#);
        put(&root, "crashes/20261203-010203.json", "earlier");
        put(&root, "crashes/hs_err_pid42.log", "# Problematic frame: native-boom");
        put(&root, "crashes/other.txt", "never");
        put(&root, "crashes/notes.log", "never");
        put(&root, "crashes/hs_err_notes.txt", "never");
        put(&root, "ai/traces/2026-10-11.jsonl", "{}\n");
        // What must never go: a conversation, Ai's memory, a key, a deck, a puzzle, a replay, a half-written trace.
        put(&root, "ai/sessions/s1.json", r#"{"turns":[{"text":"my secret plan"}]}"#);
        put(&root, "ai/MEMORY.md", "The person sides 3 of something secret");
        put(&root, "ai/credentials.json", "secret");
        put(&root, "secrets/key", "secret");
        put(&root, "duel/puzzles/p1.json", "secret");
        put(&root, "duel/replays/r1.json", "secret");
        put(&root, "ai/traces/.2026-10-11.jsonl.tmp", "secret");
        put(&root, "ai/traces/deeper/2026-10-11.jsonl", "secret");
        put(&root, "neue.db", "secret");
        put(&root, "open/desk1234.json", r#"{"name":"secret"}"#);
        let (names, all) = read(zip(&root, "Neue test", &scrub(&root), &[]).expect("a zip"));
        assert_eq!(
            names,
            [
                "about.txt",
                "logs/neue.log",
                "logs/neue.1.log",
                "crash.txt",
                "last-crash.txt",
                "crashes/20261203-010203.json",
                "crashes/20261204-010203.json",
                "crashes/hs_err_pid42.log",
                "traces/2026-10-11.jsonl"
            ]
        );
        assert!(all.starts_with("Neue test"), "{all}");
        for said in ["200 MB", "panic: boom", "journal-boom", "native-boom"] {
            assert!(all.contains(said), "{said}: {all}");
        }
        assert!(!all.contains("secret") && !all.contains("never"), "{all}");
    }

    /// What a run before this one wrote may hold a key it did not leave out.
    #[test]
    fn what_reads_as_a_key_never_goes_in_the_file() {
        let (_dir, root) = root();
        put(&root, "logs/neue.log", "asked with api_key=madeup0123456789abcdef and went on\n");
        put(&root, "crash.txt", "panic: Authorization: Bearer madeup0123456789abcdef\n");
        let (_, all) = read(zip(&root, "about", &scrub(&root), &[]).expect("a zip"));
        assert!(all.contains("and went on") && all.contains("panic: "), "{all}");
        assert!(!all.contains("madeup0123456789"), "{all}");
    }

    /// A key the app keeps goes nowhere, though it looks like none and stands past the first block of a long log; and one inside
    /// another kept as JSON.
    #[test]
    fn a_key_the_app_keeps_is_withheld_whatever_it_looks_like() {
        let (_dir, root) = root();
        let filler = "a line of the app's own log\n".repeat(20_000);
        put(
            &root,
            "logs/neue.log",
            &format!("{filler}the lantern said moth-harbour-plum and went on\n{filler}the end"),
        );
        put(&root, "ai/traces/2026-10-11.jsonl", "{\"failure\":\"refused reeds\\u002dunder\\u002dthe-winter-ice\"}\n");
        let secrets = ["moth-harbour-plum".to_string(), r#"{"refresh":"reeds-under-the-winter-ice"}"#.to_string()];
        let (_, all) = read(zip(&root, "with moth-harbour-plum", &scrub(&root), &secrets).expect("a zip"));
        assert!(all.starts_with(&format!("with {}", withheld::KEY)), "{}", &all[..60]);
        assert!(all.contains(&format!("the lantern said {} and went on\n", withheld::KEY)));
        assert!(!all.contains("harbour") && !all.contains("under"), "a key was left");
        assert_eq!(all.matches("a line of the app's own log\n").count(), 40_000, "and nothing else is gone");
        assert!(all.contains("the end"));
    }

    /// `DiagnosticBundleTest.theFoldersOfThisComputerNeverGoInTheFile`.
    #[test]
    fn the_folders_of_this_computer_never_go_in_the_file() {
        let (_dir, root) = root();
        let (data, home) = (root.describe(), "/srv/ada.example");
        put(
            &root,
            "logs/neue.log",
            &format!(
                "started\na report goes to {home}/apps/neue, else /var/spool/made-up/x\nfailed in the background \u{b7} the art \
                 library \u{b7} {data}/art/1.jpg: no space\nstudy stumbled: could not open https://site.example/@ada/masterclass\n"
            ),
        );
        put(
            &root,
            "crash.txt",
            &format!("panic: boom\n\tat {}", format!("{home}/Desktop/deck.ydk").replace('/', "\\")),
        );
        let scrub = scrub_of(&data, "/var/spool/made-up", &[home.to_string(), String::new()], "/opt/run/here");
        let (_, all) = read(zip(&root, &format!("in {home}/x and /opt/run/here/y"), &scrub, &[]).expect("a zip"));
        assert!(!all.contains(&data) && !all.contains("ada") && !all.contains("masterclass"), "{all}");
        for said in [
            "in <home>/x and <work>/y",
            "goes to <home>/apps/neue, else <temp>/x",
            "<data>/art/1.jpg: no space",
            "at <home>\\Desktop\\deck.ydk",
            "https://site.example/\u{2026}",
            "boom",
        ] {
            assert!(all.contains(said), "{said}: {all}");
        }
    }

    /// A folder somebody reaches by a link has two names, and either may be in a file.
    #[cfg(unix)]
    #[test]
    fn a_folder_is_taken_out_by_its_own_name_and_by_the_one_the_system_gives_it() {
        let (dir, _root) = root();
        let (real, link) = (dir.path().join("ottoline"), dir.path().join("linked"));
        std::fs::create_dir(&real).expect("a folder");
        std::os::unix::fs::symlink(&real, &link).expect("a link");
        let scrub = scrub_of("", " ", &[link.to_string_lossy().into_owned()], "");
        let real = std::fs::canonicalize(&real).expect("there");
        let said = scrub.scrub(&format!("{}/a and {}/b", link.display(), real.display()));
        assert_eq!(said, "<home>/a and <home>/b");
    }
}
