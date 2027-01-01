//! The walks run on an emulator alone. They install over the app, give it every permission, type in it and change the system's settings, so
//! a person's own phone is refused before anything is done to it. Played against a made-up `adb` that writes down what it was asked.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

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
        let named = if through { "emulator-5554\n" } else { "" };
        assert_eq!(String::from_utf8_lossy(&ended.stdout), named, "{case}: the name to hold to");
    }
}

/// Every script that walks an Android device, as it is begun, by its short name.
fn walks() -> Vec<(&'static str, Vec<String>)> {
    let at = |path: &str| repository().join(path).to_str().expect("a path").to_owned();
    let (day, versions) = (at("rust/crates/neue-android/day.py"), at("rust/crates/neue-android/versions.py"));
    let (walk, kotlins) = (at("rust/crates/neue-android/walk.sh"), at("tools/android/walk.sh"));
    let (update, rotation) = (at("tools/android/rehearse-update.sh"), at("tools/android/rehearse-rotation.sh"));
    let (switch, keeps) = (at("tools/rewrite/switch-android.sh"), at("tools/rewrite/switch-android-keeps.sh"));
    let folder = at("tools/rewrite/switch-folder.py");
    let (start, over) = (at("tools/release/start.sh"), at("tools/rewrite/update-walk-android.py"));
    let crash = at("tools/android/crash-keeps.sh");
    let talks = at("rust/crates/neue-android/talks.py");
    let takes = at("rust/crates/neue-android/takes.py");
    let approves = at("rust/crates/neue-android/approves.py");
    let night = at("rust/crates/neue-android/night.py");
    let full = at("rust/crates/neue-android/full.py");
    let trial = at("rust/trials/android/walk.sh");
    let own = at("tools/release/update-on-android.py");
    let (six, made_up) = (at("tools/rewrite/day_six.py"), at("tools/android"));
    let walks: [(&str, Vec<&str>); 20] = [
        ("day", vec!["python3", "-B", &day, "--apk", "made-up.apk", "out"]),
        ("versions", vec!["python3", "-B", &versions, "--apk", "made-up.apk", "out", "--kotlin", "made-up.apk"]),
        ("walk", vec!["bash", &walk, "made-up.apk", "out"]),
        ("kotlins", vec!["bash", &kotlins]),
        ("update", vec!["bash", &update, ".", "1.0.0", "today"]),
        ("rotation", vec!["bash", &rotation, "."]),
        ("switch", vec!["bash", &switch, "a.apk", "b.apk", "said"]),
        ("keeps", vec!["bash", &keeps, "a.apk", "b.apk", "said", "pictures"]),
        ("folder", vec!["python3", "-B", &folder, "after", "out"]),
        ("start", vec!["bash", &start, "android", "1.0.0", "a.apk"]),
        ("crash", vec!["bash", &crash, "a.apk", "out"]),
        ("talks", vec!["python3", "-B", &talks, "--apk", "made-up.apk", "out"]),
        ("approves", vec!["python3", "-B", &approves, "--apk", "made-up.apk", "--desk", "made-up", "out"]),
        ("takes", vec!["python3", "-B", &takes, "--apk", "made-up.apk", "out"]),
        ("night", vec!["python3", "-B", &night, "--apk", "made-up.apk", "out"]),
        ("full", vec!["python3", "-B", &full, "--apk", "made-up.apk", "out"]),
        ("trial", vec!["bash", &trial, "a.apk", "out"]),
        ("six", vec!["python3", "-B", &six, "out", "--kotlin", "a.apk", "--rust", "b.apk", "--home", &made_up]),
        ("over", vec!["python3", "-B", &over, "--old", "a.apk", "--new", "b.apk"]),
        ("own", vec!["python3", "-B", &own, "out", "--old", "a.apk", "--new", "b.apk", "--other", "c.apk"]),
    ];
    walks.into_iter().map(|(case, words)| (case, words.into_iter().map(str::to_owned).collect())).collect()
}

#[test]
fn every_walk_refuses_a_persons_phone_before_it_does_anything() {
    for (case, words) in walks() {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let (ended, asked) = played(case, &PHONE, &words);
        assert!(!ended.status.success(), "{case} went on");
        assert!(String::from_utf8_lossy(&ended.stderr).contains("Refused: "), "{case} says why");
        // Three wait for a device to be there first, which does nothing to it.
        let asked = asked.trim_start_matches("wait-for-device\n");
        assert_eq!(asked, "get-serialno\n", "{case} asked more of a person's phone than its name");
    }
}

/// An `adb` as it is when the emulator ends under a walk with a phone beside it: the first command that does anything is the emulator's
/// last, and what follows goes to the phone, but where the emulator is asked for by its name.
const ENDS: &str = r#"#!/bin/sh
here=$(dirname "$0")
if [ -e "$here/gone" ]; then
  if [ -n "$ANDROID_SERIAL" ]; then echo "error: device '$ANDROID_SERIAL' not found" >&2; exit 1; fi
  echo "$*" >> "$here/phone"; exit 0
fi
case "$*" in
  get-serialno) echo emulator-5554 ;;
  wait-for-device) ;;
  *ro.kernel.qemu) echo 1 ;;
  *) echo "$*" >> "$here/emulator"; : > "$here/gone" ;;
esac
"#;

#[test]
fn a_walk_whose_emulator_ends_goes_on_with_no_other_device() {
    let all: Vec<_> = walks()
        .into_iter()
        .map(|(case, words)| {
            std::thread::spawn(move || {
                let folder = std::env::temp_dir().join(format!("neue-walks-{}-ends-{case}", std::process::id()));
                std::fs::create_dir_all(&folder).expect("a folder");
                let adb = folder.join("adb");
                std::fs::write(&adb, ENDS).expect("adb");
                std::fs::set_permissions(&adb, std::fs::Permissions::from_mode(0o755)).expect("adb runs");
                let path = format!("{}:{}", folder.display(), std::env::var("PATH").expect("a path"));
                let quiet = || std::process::Stdio::null();
                let mut ran = Command::new(&words[0])
                    .args(&words[1..])
                    .current_dir(&folder)
                    .env("PATH", path)
                    .env("NEUE_THROWAWAY", "1")
                    .env_remove("ANDROID_SERIAL")
                    .stdin(quiet())
                    .stdout(quiet())
                    .stderr(quiet())
                    .process_group(0)
                    .spawn()
                    .expect("it ran");
                // Some go on asking for minutes; what they ask in the first moments says to whom.
                std::thread::sleep(Duration::from_secs(6));
                let _ = Command::new("kill").args(["-9", "--", &format!("-{}", ran.id())]).stderr(quiet()).status();
                let _ = ran.wait();
                let asked = |of: &str| std::fs::read_to_string(folder.join(of)).unwrap_or_default();
                let (emulator, phone) = (asked("emulator"), asked("phone"));
                let _ = std::fs::remove_dir_all(&folder);
                (case, emulator, phone)
            })
        })
        .collect();
    let mut begun = 0;
    for one in all {
        let (case, emulator, phone) = one.join().expect("it was played");
        begun += usize::from(!emulator.is_empty());
        assert_eq!(phone, "", "{case} went on with a person's phone");
    }
    // One stops at an APK that is none, and one at a Gradle that is not there.
    assert!(begun >= 9, "only {begun} of the walks got as far as a first command");
}

/// Whoever opens the Kotlin app, or this one in its place, on an emulator and keeps pictures: a public repository keeps them, and with
/// a network the app fetches every real card before it is looked at.
#[test]
fn a_walk_that_keeps_pictures_of_the_app_itself_takes_the_network_away_first() {
    let read = |path: &str| std::fs::read_to_string(repository().join(path)).expect("the walk");
    let walks = [
        ("tools/rewrite/switch-android-keeps.sh", "am start"),
        ("tools/android/crash-keeps.sh", "\nopened;"),
        ("tools/rewrite/day_six.py", "phone.front()\n        phone.wait(25)"),
    ];
    for (path, opens) in walks {
        let text = read(path);
        let (shut, opened) = (text.find("no-network.sh"), text.find(opens));
        assert!(opened.is_some(), "{path} opens the app some other way now");
        assert!(shut.is_some_and(|shut| Some(shut) < opened), "{path} opens the app with the network on");
    }
    // Two open it late, after what needs the network, and by one way in alone.
    for path in ["rust/crates/neue-android/versions.py", "rust/crates/neue-android/talks.py"] {
        let text = read(path);
        let (all, shut) = (text.matches("self.beside").count(), text.matches("without_a_network(self.beside)").count());
        assert!(shut == 1 && all == shut, "{path} opens the Kotlin app {all} times, {shut} of them without a network");
    }
    // These fetch an update from a made-up GitHub on the emulator itself, and have the cards' own places shut instead.
    let fetches = ["tools/android/rehearse-update.sh", "tools/release/update-on-android.py"];
    for (path, host) in fetches.iter().flat_map(|path| neue_net::HOSTS.map(|host| (path, host))) {
        let text = read(path);
        let named = [format!(" {host} "), format!("\"{host}\"")];
        let shut = |line: &str| line.starts_with("SHUT") && named.iter().any(|name| line.contains(name));
        assert!(text.lines().any(shut), "{path}: {host} is not shut");
    }
}

/// The emulator is alone only where Android says so itself.
#[test]
fn an_emulator_with_a_network_is_not_walked() {
    let folder = std::env::temp_dir().join(format!("neue-walks-{}-alone", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let path = format!("{}:{}", folder.display(), std::env::var("PATH").expect("a path"));
    for (says, alone) in [("Active default network: none", true), ("Active default network: 101", false), ("", false)] {
        let (adb, sleep) = (folder.join("adb"), folder.join("sleep"));
        std::fs::write(&adb, format!("#!/bin/sh\ncase \"$*\" in *connectivity*) echo '{says}' ;; esac\n"))
            .expect("adb");
        std::fs::write(&sleep, "#!/bin/sh\n").expect("sleep");
        for program in [adb, sleep] {
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("it runs");
        }
        let helper = repository().join("tools/android/no-network.sh");
        let ended = Command::new("bash")
            .arg(helper)
            .env("PATH", &path)
            .env("ANDROID_SERIAL", "emulator-5554")
            .output()
            .expect("it ran");
        assert_eq!(ended.status.success(), alone, "{says:?}");
    }
    std::fs::remove_dir_all(&folder).expect("the folder goes");
}
