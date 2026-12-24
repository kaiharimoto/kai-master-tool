//! `PrivateFoldersTest`'s parts that start no program, transcribed by name. Every key here is made up.

use std::fs;
use std::path::Path;

use neue_ai::private_folders::{self, TurnFile};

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
    let file = private_folders::secrets_file(data.path(), "credentials.json");
    assert_eq!(fs::read_to_string(file).expect("kept"), r#"{"connection:c1":"new"}"#);
    assert!(!data.path().join("ai/credentials.json").exists());
    // Android's sealed file moves the same way, bytes untouched.
    let sealed = [1, 2, 3, 0, 255];
    fs::write(data.path().join("ai/credentials.bin"), sealed).expect("written");
    assert_eq!(fs::read(private_folders::secrets_file(data.path(), "credentials.bin")).expect("moved"), sealed);
    assert!(!data.path().join("ai/credentials.bin").exists());
    // No keys at all: nothing is made but the folder.
    let fresh = self::data();
    let file = private_folders::secrets_file(fresh.path(), "credentials.json");
    assert!(!file.exists() && fresh.path().join("secrets").is_dir());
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
    private_folders::write_private(&data.path().join("secrets/.credentials.tmp"), b"made-up").expect("written");
    assert_eq!(fs::read_to_string(data.path().join("decks/one.ydk")).expect("there"), "kept");
    assert!(!data.path().join("cli-run/away").exists());
}

/// A link that leads nowhere, in the keys' new place, is not taken for an empty place: the keys stay where they were, read.
#[cfg(unix)]
#[test]
fn keys_are_not_moved_through_a_link_that_leads_nowhere() {
    let data = data();
    let old = data.path().join("ai/credentials.json");
    put(&old, "{\"a\":\"made-up\"}");
    fs::create_dir_all(data.path().join("secrets")).expect("made");
    let now = data.path().join("secrets/credentials.json");
    std::os::unix::fs::symlink(data.path().join("nowhere"), &now).expect("a link");
    assert_eq!(private_folders::secrets_file(data.path(), "credentials.json"), old);
    assert!(old.is_file() && !data.path().join("nowhere").exists());
}
