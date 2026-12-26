//! The walks run on an emulator alone. They install over the app, give it every permission, type in it and change the system's settings, so
//! a person's own phone is refused before anything is done to it. Played against a made-up `adb` that writes down what it was asked.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// What `adb` reaches: its name, and what it says of itself.
struct Reached {
    name: &'static str,
    kernel: &'static str,
    boot: &'static str,
}

const PHONE: Reached = Reached { name: "MADEUP0001", kernel: "", boot: "" };

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").canonicalize().expect("the repository")
}

/// `words` run with a made-up `adb` first on the path: how it ended, and what it asked of `adb`, a line each.
fn played(case: &str, reached: &Reached, words: &[&str]) -> (Output, String) {
    let folder = std::env::temp_dir().join(format!("neue-walks-{}-{case}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let (adb, asked) = (folder.join("adb"), folder.join("asked"));
    let Reached { name, kernel, boot } = reached;
    let says = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\ncase \"$*\" in\n  get-serialno) echo '{name}' ;;\n  *ro.kernel.qemu) echo '{kernel}' ;;\n  \
         *ro.boot.qemu) echo '{boot}' ;;\nesac\n",
        asked.display()
    );
    std::fs::write(&adb, says).expect("adb");
    std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).expect("adb runs");
    let path = format!("{}:{}", folder.display(), std::env::var("PATH").expect("a path"));
    let ended = Command::new(words[0])
        .args(&words[1..])
        .current_dir(&folder)
        .env("PATH", path)
        .env("NEUE_THROWAWAY", "1")
        .output()
        .expect("it ran");
    let heard = std::fs::read_to_string(&asked).unwrap_or_default();
    std::fs::remove_dir_all(&folder).expect("the folder goes");
    (ended, heard)
}

#[test]
fn only_an_emulator_by_name_and_by_its_own_word_is_let_through() {
    let guard = repository().join("tools/android/emulator-only.sh");
    let cases = [
        ("phone", PHONE, false),
        ("phone-that-says-so", Reached { name: "MADEUP0001", kernel: "1", boot: "1" }, false),
        ("named-so", Reached { name: "emulator-5554", kernel: "", boot: "0" }, false),
        // Nothing there, or two at once, for which adb gives no name.
        ("nothing", Reached { name: "", kernel: "", boot: "" }, false),
        ("over-the-network", Reached { name: "192.0.2.1:5555", kernel: "1", boot: "" }, false),
        ("android-8", Reached { name: "emulator-5554", kernel: "1", boot: "" }, true),
        ("android-16", Reached { name: "emulator-5554", kernel: "", boot: "1" }, true),
    ];
    for (case, reached, through) in cases {
        let (ended, _) = played(case, &reached, &["bash", guard.to_str().expect("a path")]);
        assert_eq!(ended.status.success(), through, "{case}");
        assert_eq!(String::from_utf8_lossy(&ended.stderr).contains("Refused: "), !through, "{case} says why");
    }
}

#[test]
fn every_walk_refuses_a_persons_phone_before_it_does_anything() {
    let at = |path: &str| repository().join(path).to_str().expect("a path").to_owned();
    let (day, versions) = (at("rust/crates/neue-android/day.py"), at("rust/crates/neue-android/versions.py"));
    let (walk, kotlins) = (at("rust/crates/neue-android/walk.sh"), at("tools/android/walk.sh"));
    let (update, rotation) = (at("tools/android/rehearse-update.sh"), at("tools/android/rehearse-rotation.sh"));
    let (switch, keeps) = (at("tools/rewrite/switch-android.sh"), at("tools/rewrite/switch-android-keeps.sh"));
    let (start, over) = (at("tools/release/start.sh"), at("tools/rewrite/update-walk-android.py"));
    let crash = at("tools/android/crash-keeps.sh");
    let trial = at("rust/trials/android/walk.sh");
    let walks: [(&str, Vec<&str>); 12] = [
        ("day", vec!["python3", "-B", &day, "--apk", "made-up.apk", "out"]),
        ("versions", vec!["python3", "-B", &versions, "--apk", "made-up.apk", "out", "--kotlin", "made-up.apk"]),
        ("walk", vec!["bash", &walk, "made-up.apk", "out"]),
        ("kotlins", vec!["bash", &kotlins]),
        ("update", vec!["bash", &update, ".", "1.0.0", "today"]),
        ("rotation", vec!["bash", &rotation, "."]),
        ("switch", vec!["bash", &switch, "a.apk", "b.apk", "said"]),
        ("keeps", vec!["bash", &keeps, "a.apk", "b.apk", "said", "pictures"]),
        ("start", vec!["bash", &start, "android", "1.0.0", "a.apk"]),
        ("crash", vec!["bash", &crash, "a.apk", "out"]),
        ("trial", vec!["bash", &trial, "a.apk", "out"]),
        ("over", vec!["python3", "-B", &over, "--old", "a.apk", "--new", "b.apk"]),
    ];
    for (case, words) in walks {
        let (ended, asked) = played(case, &PHONE, &words);
        assert!(!ended.status.success(), "{case} went on");
        assert!(String::from_utf8_lossy(&ended.stderr).contains("Refused: "), "{case} says why");
        // Three wait for a device to be there first, which does nothing to it.
        let asked = asked.trim_start_matches("wait-for-device\n");
        assert_eq!(asked, "get-serialno\n", "{case} asked more of a person's phone than its name");
    }
}
