//! `PrivateFoldersTest`'s parts that start no program, transcribed by name, and what a key's file must stand up to beside
//! them. Every key here is made up.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::thread;

use neue_ai::private_folders::{self, TurnFile};
use neue_ai::secret_store::{KeysError, Plain, Seal, SecretStore};

fn data() -> tempfile::TempDir {
    tempfile::tempdir().expect("a folder")
}

fn put(at: &Path, text: &str) {
    fs::create_dir_all(at.parent().expect("a folder")).expect("made");
    fs::write(at, text).expect("written");
}

#[cfg(unix)]
fn mode(at: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(at).expect("there").permissions().mode() & 0o777
}

/// `aPre1099KeysFileIsMovedOutOfAisFolderAndRead`.
#[test]
fn a_keys_file_of_an_older_build_is_moved_out_of_ais_folder_and_read() {
    let data = data();
    let old = data.path().join("ai/credentials.json");
    let written = r#"{"connection:c1":"made-up-old","video:gemini":"made-up-g"}"#;
    put(&old, written);
    put(&data.path().join("ai/MEMORY.md"), "memory");
    put(&data.path().join("ai/.credentials.tmp"), "half");

    let file = private_folders::secrets_file(data.path(), "credentials.json");
    assert_eq!(file, data.path().join("secrets/credentials.json"));
    assert!(!old.exists() && !data.path().join("ai/.credentials.tmp").exists());
    assert_eq!(fs::read_to_string(&file).expect("moved"), written);
    assert_eq!(fs::read_to_string(data.path().join("ai/MEMORY.md")).expect("left"), "memory");

    let store = SecretStore::desk(data.path());
    assert_eq!(store.get("connection:c1").as_deref(), Some("made-up-old"));
    assert_eq!(store.get("video:gemini").as_deref(), Some("made-up-g"));
    store.put("connection:c2", "made-up-new").expect("kept");
    assert_eq!(SecretStore::desk(data.path()).get("connection:c2").as_deref(), Some("made-up-new"));
    // The bytes Kotlin would write, so that either app reads the other's.
    let all = r#"{"connection:c1":"made-up-old","video:gemini":"made-up-g","connection:c2":"made-up-new"}"#;
    assert_eq!(fs::read_to_string(&file).expect("written"), all);
    assert!(!data.path().join("secrets/.credentials.tmp").exists() && !old.exists());
    #[cfg(unix)]
    assert_eq!((mode(&file), mode(&data.path().join("secrets"))), (0o600, 0o700));
}

/// `aLeftoverOldFileNeverWinsAndNeverStays`.
#[test]
fn a_leftover_old_file_never_wins_and_never_stays() {
    let data = data();
    put(&data.path().join("secrets/credentials.json"), r#"{"connection:c1":"new"}"#);
    put(&data.path().join("ai/credentials.json"), r#"{"connection:c1":"stale"}"#);
    assert_eq!(SecretStore::desk(data.path()).get("connection:c1").as_deref(), Some("new"));
    assert!(!data.path().join("ai/credentials.json").exists());
    // Android's sealed file moves the same way, bytes untouched.
    let sealed = [1, 2, 3, 0, 255];
    fs::write(data.path().join("ai/credentials.bin"), sealed).expect("written");
    assert_eq!(fs::read(private_folders::secrets_file(data.path(), "credentials.bin")).expect("moved"), sealed);
    assert!(!data.path().join("ai/credentials.bin").exists());
    // No keys at all: nothing is made but the folder.
    let fresh = self::data();
    let store = SecretStore::desk(fresh.path());
    assert_eq!(store.get("x"), None);
    assert!(!fresh.path().join("secrets/credentials.json").exists());
}

/// `theClisFolderIsEmptyAndOutsideAisAndTheKeys`.
#[test]
fn the_command_line_apps_folder_is_empty_and_outside_ais_and_the_keys() {
    let data = data();
    put(&data.path().join("ai/run/mcp.json"), "Bearer old");
    put(&data.path().join("ai/run/system.md"), "instructions");
    put(&data.path().join("cli-run/mcp-crashed.json"), "Bearer dead");
    put(&data.path().join("cli-run/deep/er"), "x");
    let run = private_folders::prepare_cli_run(data.path()).expect("made");
    assert_eq!(run, data.path().join("cli-run"));
    assert!(!data.path().join("ai/run").exists());
    assert_eq!(fs::read_dir(&run).expect("there").count(), 0);
    let file = TurnFile::new(&run, "mcp", "json", "Bearer t").expect("written");
    let other = TurnFile::new(&run, "mcp", "json", "Bearer u").expect("written");
    let at = file.path().to_path_buf();
    assert_ne!(at, other.path());
    assert_eq!(fs::read_to_string(&at).expect("there"), "Bearer t");
    #[cfg(unix)]
    assert_eq!((mode(&run), mode(&at)), (0o700, 0o600));
    drop(file);
    assert!(!at.exists() && other.path().exists());
}

/// What a crash leaves as a link is deleted, and never what the link leads to.
#[cfg(unix)]
#[test]
fn a_link_left_behind_takes_nothing_with_it() {
    let data = data();
    put(&data.path().join("decks/one.ydk"), "kept");
    fs::create_dir_all(data.path().join("cli-run")).expect("made");
    fs::create_dir_all(data.path().join("secrets")).expect("made");
    std::os::unix::fs::symlink(data.path().join("decks"), data.path().join("cli-run/away")).expect("a link");
    std::os::unix::fs::symlink(data.path().join("decks/one.ydk"), data.path().join("secrets/.credentials.tmp"))
        .expect("a link");
    private_folders::prepare_cli_run(data.path()).expect("made");
    SecretStore::desk(data.path()).put("a", "made-up").expect("kept");
    assert_eq!(fs::read_to_string(data.path().join("decks/one.ydk")).expect("there"), "kept");
    assert!(!data.path().join("cli-run/away").exists());
}

/// A file that is there and does not read is a failure, never an empty store, and nothing is written over it.
#[test]
fn a_store_that_does_not_read_is_left_as_it_is_and_never_quoted() {
    let data = data();
    let file = data.path().join("secrets/credentials.json");
    for broken in
        [r#"{"connection:c1":"made-up-key"#, "[\"made-up-key\"]", "\"made-up-key\"", "\u{feff}{}", "made-up-key"]
    {
        put(&file, broken);
        let store = SecretStore::desk(data.path());
        let said = [store.read().err(), store.put("a", "b").err(), store.remove("connection:c1").err()];
        assert_eq!(said, [Some(KeysError::Broken), Some(KeysError::Broken), Some(KeysError::Broken)], "{broken}");
        assert_eq!(fs::read_to_string(&file).expect("there"), broken);
        assert_eq!((store.get("connection:c1"), store.values()), (None, Vec::new()));
        assert!(!format!("{} {store:?} {:?}", KeysError::Broken, said).contains("made-up-key"));
    }
    // A folder in its place is not a missing file.
    fs::remove_file(&file).expect("gone");
    fs::create_dir(&file).expect("made");
    let store = SecretStore::at(file.clone(), Box::new(Plain));
    assert!(matches!(store.put("a", "b"), Err(KeysError::Unreadable(_))));
    assert!(file.is_dir());
    fs::remove_dir(&file).expect("gone");
    // A blank one is empty, as Kotlin has it; what is no word is no key.
    put(&file, " \n");
    assert_eq!(SecretStore::desk(data.path()).read(), Ok(std::collections::BTreeMap::new()));
    put(&file, r#"{"a":null,"b":7,"c":[1],"d":{"e":"f"},"g":"h"}"#);
    let store = SecretStore::desk(data.path());
    assert_eq!(store.values(), ["7", "h"]);
    store.remove("b").expect("kept");
    store.remove("nobody").expect("kept");
    assert_eq!(fs::read_to_string(&file).expect("there"), r#"{"g":"h"}"#);
}

/// Bytes turned round, and refused when they do not end as they were sealed: what a Keystore does, without one.
struct Turned(u8);

impl Seal for Turned {
    fn seal(&self, plain: &[u8]) -> Option<Vec<u8>> {
        Some(plain.iter().map(|b| b ^ self.0).chain([self.0]).collect())
    }

    fn open(&self, kept: &[u8]) -> Option<Vec<u8>> {
        let (mark, sealed) = kept.split_last()?;
        (*mark == self.0).then(|| sealed.iter().map(|b| b ^ self.0).collect())
    }
}

/// A sealed store another device wrote is not opened, and not written over: Kotlin takes it for an empty one.
#[test]
fn a_store_sealed_elsewhere_is_left_as_it_is() {
    let data = data();
    let ours = SecretStore::sealed(data.path(), Box::new(Turned(7)));
    ours.put("a", "made-up-key").expect("kept");
    let file = data.path().join("secrets/credentials.bin");
    let kept = fs::read(&file).expect("there");
    assert!(!String::from_utf8_lossy(&kept).contains("made-up-key"));
    assert_eq!(ours.get("a").as_deref(), Some("made-up-key"));
    let theirs = SecretStore::sealed(data.path(), Box::new(Turned(9)));
    assert_eq!((theirs.get("a"), theirs.put("b", "c")), (None, Err(KeysError::Sealed)));
    assert_eq!(fs::read(&file).expect("there"), kept);
}

/// Keys put from several threads at once are all kept.
#[test]
fn keys_put_at_once_are_all_kept() {
    let data = data();
    let store = Arc::new(SecretStore::desk(data.path()));
    let all: Vec<_> = (0..8)
        .map(|t| {
            let store = store.clone();
            thread::spawn(move || (0..10).for_each(|i| store.put(&format!("k{t}-{i}"), "made-up").expect("kept")))
        })
        .collect();
    for t in all {
        t.join().expect("done");
    }
    assert_eq!(store.values().len(), 80);
}
