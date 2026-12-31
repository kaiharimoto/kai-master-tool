//! The Mac's update script run for real by `sh`, with the Mac's own programs stood in for: what is waited for (`docs/rust/BUGS.md`, B806).
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use neue_core::update::mac_install::{self, Check};

/// Each stands on the path before the system's own. `sync`, `mv` and `rm` say what they were asked before they do it.
const STAND_INS: [(&str, &str); 9] = [
    (
        "hdiutil",
        "[ \"$1\" = attach ] && mkdir -p \"$6/New.app\" && echo new >\"$6/New.app/is\"; [ \"$1\" = detach ] && rm -rf \"$2/New.app\"; exit 0",
    ),
    ("ditto", "cp -R \"$1\" \"$2\""),
    ("open", "echo open >>\"$SAID\""),
    ("xattr", "exit 0"),
    ("pkill", "exit 0"),
    ("sleep", "exit 0"),
    ("sync", "echo sync >>\"$SAID\""),
    ("mv", "echo \"mv ${1##*/} ${2##*/}\" >>\"$SAID\"; exec /bin/mv \"$@\""),
    ("rm", "for last; do :; done; [ -e \"$last\" ] && echo \"rm ${last##*/}\" >>\"$SAID\"; exec /bin/rm \"$@\""),
];

/// What was done, in order, and what the app under its name is afterwards.
fn run(dir: &Path, check: Option<&Check>) -> (Vec<String>, String) {
    run_with(dir, check, &[])
}

/// The same with `other` programs in place of those that stand in.
fn run_with(dir: &Path, check: Option<&Check>, other: &[(&str, &str)]) -> (Vec<String>, String) {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).expect("a folder");
    for (name, does) in STAND_INS.iter().chain(other) {
        let at = bin.join(name);
        fs::write(&at, format!("#!/bin/sh\n{does}\n")).expect("written");
        fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).expect("runs");
    }
    let app = dir.join("Neue.app");
    fs::create_dir_all(&app).expect("a folder");
    fs::write(app.join("is"), "old\n").expect("written");
    let said = dir.join("said");
    let at = |name: &str| dir.join(name).to_string_lossy().into_owned();
    let script = mac_install::script("made-up.dmg", &at("Neue.app"), 987_654_321, &at("out.log"), check, None);
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let ended = Command::new("sh").args(["-c", &script]).env("PATH", path).env("SAID", &said).status().expect("sh");
    assert!(ended.success(), "{}", fs::read_to_string(at("out.log")).unwrap_or_default());
    let said = fs::read_to_string(said).expect("something was done");
    // The mount's own folder has another name each time.
    let ours = |line: &&str| line.contains("Neue.app") || *line == "sync" || !other.is_empty() && *line == "open";
    let ours = said.lines().filter(ours).map(str::to_string).collect();
    (ours, fs::read_to_string(app.join("is")).expect("an app under its name"))
}

/// The person's own Update of an image that does not open, or whose app cannot be copied: the app that was there opens again.
#[test]
fn an_update_that_fails_opens_the_app_that_was_there() {
    for (at, fails) in [("hdiutil", "exit 1"), ("ditto", "mkdir -p \"$2\"; exit 1")] {
        let dir = tempfile::tempdir().expect("a folder");
        let (said, is) = run_with(dir.path(), None, &[(at, fails)]);
        assert_eq!((said.last().map(String::as_str), is.as_str()), (Some("open"), "old\n"), "{at}: {said:?}");
        assert!(!said.iter().any(|line| line.starts_with("mv ")), "{at}: {said:?}");
        assert!(!dir.path().join("Neue.app.new").exists(), "{at}: nothing half made is left");
    }
}

#[test]
fn the_new_app_is_on_the_disk_before_the_old_one_goes() {
    let dir = tempfile::tempdir().expect("a folder");
    let (said, is) = run(dir.path(), None);
    let swap = ["sync", "mv Neue.app Neue.app.old", "mv Neue.app.new Neue.app", "sync"];
    assert_eq!(
        (said, is.as_str()),
        ([&swap[..], &["rm Neue.app.old"]].concat().iter().map(|s| (*s).to_string()).collect(), "new\n")
    );

    // One that never says it is alive goes back the same way.
    let dir = tempfile::tempdir().expect("a folder");
    let word = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    let check = Check {
        alive: word("alive.json"),
        version: "2.0.1".to_string(),
        from: "2.0.0".to_string(),
        report: word("update.log"),
        seconds: 10,
        server: false,
    };
    let (said, is) = run(dir.path(), Some(&check));
    let back = ["mv Neue.app Neue.app.failed", "mv Neue.app.old Neue.app", "sync", "rm Neue.app.failed"];
    assert_eq!((said, is.as_str()), ([swap, back].concat().iter().map(|s| (*s).to_string()).collect(), "old\n"));
}
