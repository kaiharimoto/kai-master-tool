//! Each system's entries, written into made-up folders with a record kept in place of the system's own programs.

use std::sync::{Arc, Mutex};

use tempfile::TempDir;

use super::*;
use crate::versions;
use neue_operator::desk::kept_name;

/// What was run, and what the programs named in `refuse` answer.
#[derive(Clone, Default)]
struct Asked {
    ran: Arc<Mutex<Vec<String>>>,
    refuse: Arc<Mutex<Vec<&'static str>>>,
}

impl Asked {
    fn ran(&self) -> Vec<String> {
        std::mem::take(&mut self.ran.lock().expect("the record"))
    }
}

struct Place {
    dir: TempDir,
    asked: Asked,
}

impl Place {
    fn new() -> Self {
        Place { dir: TempDir::new().expect("a folder"), asked: Asked::default() }
    }

    fn at(&self, os: Os, exe: &str) -> Launches {
        let (asked, home) = (self.asked.clone(), self.dir.path().join("home"));
        let runs = move |program: &str, args: &[&str]| {
            let line = format!("{program} {}", args.join(" "));
            let refused = asked.refuse.lock().expect("the list").iter().any(|word| line.contains(word));
            asked.ran.lock().expect("the record").push(line);
            if refused { Err(format!("{program} said: no")) } else { Ok(" 501\n".to_string()) }
        };
        // The preview's folder takes no installer by the app's own name.
        let opens = if edition::SWITCHED { DataRoot::open_taken_at } else { DataRoot::open_at };
        let data = self.dir.path().join("data");
        std::fs::create_dir_all(&data).expect("a folder");
        let root = opens(&data).expect("the data folder");
        let config = Some(home.join(".config"));
        let begun = Arc::clone(&self.asked.ran);
        let begins = move |script: &Path| {
            begun.lock().expect("the record").push(format!("begun {}", script.file_name().unwrap().display()));
            Ok(())
        };
        Launches {
            os,
            is: edition::PREVIEW,
            exe: Some(exe.into()),
            built: false,
            home: Some(home),
            config,
            root,
            runs: Box::new(runs),
            begins: Box::new(begins),
            claim: Box::leak(Box::default()),
        }
    }

    /// The files under the home and the operator's folder, by name, with their words.
    fn files(&self) -> Vec<(String, String)> {
        fn walk(at: &Path, out: &mut Vec<PathBuf>) {
            for entry in fs::read_dir(at).into_iter().flatten().flatten() {
                if entry.path().is_dir() { walk(&entry.path(), out) } else { out.push(entry.path()) }
            }
        }
        let mut all = Vec::new();
        walk(&self.dir.path().join("home"), &mut all);
        walk(&self.dir.path().join("data/operator"), &mut all);
        all.sort();
        all.into_iter().map(|path| (path.file_name().unwrap().to_string_lossy().into_owned(), read(&path))).collect()
    }
}

fn read(path: &Path) -> String {
    let bytes = fs::read(path).expect("a file");
    match bytes.strip_prefix(&[0xff, 0xfe]) {
        Some(wide) => {
            let units: Vec<u16> = wide.chunks_exact(2).map(|two| u16::from_le_bytes([two[0], two[1]])).collect();
            String::from_utf16(&units).expect("UTF-16")
        }
        None => String::from_utf8(bytes).expect("UTF-8"),
    }
}

const WINDOWS_EXE: &str = r"C:\Users\Zo\u{eb} 100%\Neue\neue-preview.exe";
const MAC_EXE: &str = "/Applications/Neue & 'Rust'.app/Contents/MacOS/neue-preview";

#[test]
fn windows_keeps_it_by_a_task_and_at_sign_in_under_the_previews_own_name() {
    let place = Place::new();
    let of = place.at(Os::Windows, WINDOWS_EXE);
    assert!(of.can_keep_running() && !of.keep_running_left());
    of.keep_running(true).expect("registered");
    let ran = place.asked.ran();
    let xml = of.path(TASK_FILE).expect("its place");
    assert_eq!(ran, [format!("schtasks /Create /TN Neue (Rust preview) keep running /XML {xml} /F")]);
    let files = place.files();
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["keep-running.vbs", "keep-running.xml", "Neue (Rust preview) keep running.vbs"]);
    let (script, task) = (&files[0].1, &files[1].1);
    assert!(script.contains(WINDOWS_EXE) && script.contains("Name='neue-preview.exe'"), "{script}");
    assert!(script.contains(&format!("q = \"{}\"", of.path("quit").expect("its place"))), "{script}");
    assert_eq!(script, &files[2].1, "at sign-in it is the same check");
    assert!(task.contains("encoding=\"UTF-16\"") && task.contains(&of.path(KEEPER).expect("its place")), "{task}");
    assert!(of.keep_running_left());
    of.keep_running(false).expect("taken away");
    assert_eq!(place.asked.ran(), ["schtasks /Delete /TN Neue (Rust preview) keep running /F"]);
    assert!(place.files().is_empty() && !of.keep_running_left());
    // Taken away twice is taken away, though Windows says there is no such task.
    place.asked.refuse.lock().expect("the list").push("schtasks");
    of.keep_running(false).expect("nothing to take away");
    assert_eq!(of.keep_running(true), Err("schtasks said: no".to_string()));
    assert!(
        !place.files().iter().any(|(name, _)| name.starts_with("Neue")),
        "nothing at sign-in where the task failed"
    );
}

#[test]
fn a_mac_keeps_it_by_an_agent_under_the_previews_own_name() {
    let place = Place::new();
    let of = place.at(Os::Mac, MAC_EXE);
    of.keep_running(true).expect("registered");
    let ran = place.asked.ran();
    let own = "gui/501/io.github.kaiharimoto.neue-rs-preview.keeprunning";
    assert!(ran.len() == 3 && ran[1] == format!("launchctl bootout {own}"), "{ran:?}");
    assert!(ran[2].starts_with("launchctl bootstrap gui/501 ") && ran[2].ends_with("preview.keeprunning.plist"));
    let files = place.files();
    assert_eq!((files.len(), files[0].0.as_str()), (1, "io.github.kaiharimoto.neue-rs-preview.keeprunning.plist"));
    let text = &files[0].1;
    assert!(text.contains("<string>io.github.kaiharimoto.neue-rs-preview.keeprunning</string>"), "{text}");
    assert!(!text.contains(unattended::AGENT) && text.contains("/Applications/Neue &amp; "), "{text}");
    assert!(of.keep_running_left());
    of.keep_running(false).expect("taken away");
    assert!(place.files().is_empty() && !of.keep_running_left());
}

#[test]
fn only_an_installed_app_that_stays_where_it_is_is_kept_running() {
    let place = Place::new();
    for exe in [
        "/private/var/folders/x/AppTranslocation/1-2/d/Neue.app/Contents/MacOS/neue-preview",
        "/Volumes/Neue/Neue.app/Contents/MacOS/neue-preview",
    ] {
        let of = place.at(Os::Mac, exe);
        assert!(of.can_keep_running(), "its switch is there, and says what to do");
        assert!(of.keep_running(true).expect_err(exe).contains("Move Neue to Applications"));
        assert!(of.login_start(true).expect(exe).contains("Move Neue to Applications"));
    }
    let named = place.at(Os::Mac, "/Applications/Neue [old].app/Contents/MacOS/neue-preview");
    assert!(named.keep_running(true).is_err() && named.can_install().is_err() && named.login_start(true).is_some());
    assert!(!place.at(Os::Mac, "/tmp/neue-preview").can_keep_running());
    let linux = place.at(Os::Linux, "/opt/neue/neue-preview");
    assert!(!linux.can_keep_running() && linux.keep_running(true).is_err() && !linux.keep_running_left());
    for os in [Os::Windows, Os::Mac, Os::Linux] {
        let of = Launches { built: true, ..place.at(os, MAC_EXE) };
        assert!(!of.can_keep_running() && of.keep_running(true).is_err() && of.login_start(true).is_some());
    }
    assert!(place.files().is_empty(), "{:?}", place.files());
    // What runs this is one that was built, and starts nothing.
    let root = DataRoot::open_at(&place.dir.path().join("data")).expect("the data folder");
    assert!(!Launches::new(root).can_keep_running());
}

#[test]
fn it_starts_at_login_by_each_systems_own_way() {
    let place = Place::new();
    let of = place.at(Os::Windows, WINDOWS_EXE);
    assert_eq!(of.login_start(true), None);
    let ran = place.asked.ran();
    assert_eq!(ran, [format!("reg add {RUN_KEY} /v NeueRustPreview /t REG_SZ /d \"{WINDOWS_EXE}\" /f")]);
    assert!(of.login_start(false).is_some(), "the entry is still there");
    place.asked.refuse.lock().expect("the list").push("reg query");
    assert_eq!(of.login_start(false), None);

    let of = place.at(Os::Mac, MAC_EXE);
    assert_eq!(of.login_start(true), None);
    let files = place.files();
    assert_eq!(files[0].0, "io.github.kaiharimoto.neue-rs-preview.login.plist");
    assert!(files[0].1.contains("<string>/Applications/Neue &amp; 'Rust'.app/Contents/MacOS/neue-preview</string>"));
    assert_eq!((of.login_start(false), place.files().len()), (None, 0));

    let of = place.at(Os::Linux, "/opt/a \"b\" $c 5%/neue-preview");
    assert_eq!(of.login_start(true), None);
    let files = place.files();
    assert_eq!(files[0].0, "neue-rs-preview.desktop");
    assert!(files[0].1.contains("Exec=\"/opt/a \\\\\"b\\\\\" \\\\$c 5%%/neue-preview\"\n"), "{}", files[0].1);
    assert_eq!((of.login_start(false), of.login_start(false), place.files().len()), (None, None, 0));
}

/// The entries the Kotlin app left, by its own names (`the_app_starts_by_the_kotlin_app_s_own_names`), and what the app that takes its
/// place does with them: each is replaced where it is, and gone once it is switched off.
#[test]
fn what_the_kotlin_app_left_is_replaced_and_can_be_switched_off() {
    let place = Place::new();
    let of = |os: Os, exe: &str| Launches { is: edition::NEUE, ..place.at(os, exe) };
    let home = place.dir.path().join("home");
    let startup = "Microsoft/Windows/Start Menu/Programs/Startup/Neue Master Tool keep running.vbs";
    let left = [
        startup,
        "Library/LaunchAgents/info.kaiharimoto.neue.keeprunning.plist",
        "Library/LaunchAgents/com.kaiharimoto.neue.login.plist",
        ".config/autostart/neue-master-tool.desktop",
    ];
    for name in left {
        write(&home.join(name), b"Kotlin's").expect("written");
    }
    let is = |name: &str| fs::read(home.join(name)).expect("there") != b"Kotlin's";

    let windows = of(Os::Windows, WINDOWS_EXE);
    assert!(windows.keep_running_left(), "found");
    windows.keep_running(true).expect("registered");
    assert!(
        is(startup) && place.asked.ran()[0].starts_with("schtasks /Create /TN Neue Master Tool keep running /XML ")
    );
    assert_eq!(windows.login_start(true), None);
    assert!(place.asked.ran()[0].contains(" /v NeueMasterTool /t REG_SZ "));
    windows.keep_running(false).expect("taken away");
    assert_eq!(place.asked.ran(), ["schtasks /Delete /TN Neue Master Tool keep running /F"]);

    let mac = of(Os::Mac, MAC_EXE);
    assert!(mac.keep_running_left(), "found");
    mac.keep_running(true).expect("registered");
    assert_eq!(place.asked.ran()[1], "launchctl bootout gui/501/info.kaiharimoto.neue.keeprunning");
    assert_eq!(mac.login_start(true), None);
    assert!(is(left[1]) && is(left[2]));
    mac.keep_running(false).expect("taken away");
    assert_eq!(mac.login_start(false), None);

    let linux = of(Os::Linux, "/opt/neue/NeueMasterTool");
    assert_eq!(linux.login_start(true), None);
    assert!(fs::read_to_string(home.join(left[3])).expect("there").contains("\nName=Neue Master Tool\n"));
    assert_eq!(linux.login_start(false), None);
    assert!(left.iter().all(|name| !home.join(name).exists()), "none is left, and none was made beside it");
    assert!(place.files().is_empty(), "{:?}", place.files());
}

#[test]
fn a_path_and_a_moment_are_written_as_the_system_reads_them() {
    assert_eq!(plain(r"\\?\C:\data\quit"), r"C:\data\quit");
    assert_eq!(plain(r"\\?\UNC\there\data"), r"\\?\UNC\there\data");
    assert_eq!(plain("/data/quit"), "/data/quit");
    let at = 1_798_119_523_443;
    assert_eq!(local(at - zone::ahead(at)).len(), 19);
    assert_eq!(local(at - zone::ahead(at)), "2026-12-24T13:38:43");
}

/// kai's own Update: Kotlin's scripts, which wait for this program, put the new version in its place and open it, with no way back.
#[test]
fn a_persons_update_is_put_over_this_app_by_itself() {
    let place = Place::new();
    let of = place.at(Os::Windows, WINDOWS_EXE);
    let new = of.kept("a 100% new.msi").expect("its place");
    assert!(of.updates_itself());
    of.update(Path::new(&new)).expect("begun");
    assert_eq!(place.asked.ran(), ["begun neue-update.cmd"]);
    let script = read(Path::new(&of.kept("neue-update.cmd").expect("its place")));
    let (log, quit) = (of.path("update.log").expect("its place"), of.path("quit").expect("its place"));
    let pid = std::process::id().into();
    // Whatever the installer ended with, the program that stands there afterwards is opened: the old one where it failed.
    let lines: Vec<&str> = script.lines().collect();
    let installs = lines.iter().position(|line| line.contains("msiexec /i")).expect("it installs");
    assert!(lines[installs + 1].starts_with("set \"EXE=") && lines[installs + 2] == "call :open", "{script}");
    let manual = unattended::windows_opens(&unattended::windows_manual(&new, Some(WINDOWS_EXE), pid, &log, &quit));
    assert_eq!(script, manual.replace('\n', "\r\n"));

    let of = place.at(Os::Mac, &a_bundle(&place));
    let new = of.kept("new.dmg").expect("its place");
    assert!(of.updates_itself());
    of.update(Path::new(&new)).expect("begun");
    assert_eq!(place.asked.ran(), ["begun neue-update.sh"]);
    let script = read(Path::new(&of.kept("neue-update.sh").expect("its place")));
    assert!(script.contains(&new) && script.contains("open ") && !script.contains("ALIVE"), "{script}");

    // Where the system or the person does it, nothing is begun.
    for of in [
        place.at(Os::Linux, "/opt/neue/neue-preview"),
        place.at(Os::Mac, "/Volumes/Neue/Neue.app/Contents/MacOS/neue-preview"),
        Launches { built: true, ..place.at(Os::Windows, WINDOWS_EXE) },
    ] {
        assert!(!of.updates_itself() && of.update(Path::new(&new)).is_err());
    }
    assert!(place.asked.ran().is_empty());
}

/// A Mac's bundle in the place's own folder, where another may be put beside it.
fn a_bundle(place: &Place) -> String {
    let bundle = place.dir.path().join("Applications/Neue 'Rust'.app");
    fs::create_dir_all(bundle.join("Contents/MacOS")).expect("a bundle");
    // As a Mac writes it, on Windows too.
    format!("{}/Contents/MacOS/neue-preview", bundle.display()).replace('\\', "/")
}

const UPDATE: Install<'static> =
    Install { installer: "new.msi", kept: "old.msi", version: "1.2.4", from: "1.2.3", server: true };

#[test]
fn an_update_is_a_script_begun_beside_the_installers() {
    let place = Place::new();
    let of = place.at(Os::Windows, WINDOWS_EXE);
    of.install(&UPDATE).expect("begun");
    assert_eq!(place.asked.ran(), ["begun neue-update.cmd"]);
    let script = read(Path::new(&of.kept("neue-update.cmd").expect("its place")));
    assert!(script.starts_with("@echo off\r\ncd /d \"%SystemRoot%\"\r\nchcp 65001 >nul\r\nsetlocal\r\n"), "{script}");
    assert!(
        script.lines().count() > 20 && !script.replace("\r\n", "").contains('\n'),
        "every line ends as Windows' do"
    );
    let own = |name: &str| of.path(name).expect("its place").replace('%', "%%");
    for (name, value) in [
        ("NEW", of.kept("new.msi").expect("its place")),
        ("KEPT", of.kept("old.msi").expect("its place")),
        ("EXE", WINDOWS_EXE.replace('%', "%%")),
        ("ALIVE", own("alive.json")),
        ("LOG", own("update.log")),
        ("QUIT", own("quit")),
    ] {
        assert!(script.contains(&format!("set \"{name}={value}\"\r\n")), "{name}: {script}");
    }
    assert!(script.contains("installing 1.2.4 over 1.2.3") && script.contains("serverAt"), "{script}");
    assert!(script.contains("\"%ENDED%\"==\"3010\""), "installed, and owed a restart: {script}");
    assert!(script.contains(&format!("PID eq {}", std::process::id())), "{script}");
    of.claim.store(false, Ordering::SeqCst);
    of.put_back(&UPDATE, "it crashed").expect("begun");
    let script = read(Path::new(&of.kept("neue-rollback.cmd").expect("its place")));
    assert!(script.contains("rolled back 1.2.4 to 1.2.3: it crashed"), "{script}");

    let of = place.at(Os::Mac, &a_bundle(&place));
    place.asked.ran();
    of.install(&UPDATE).expect("begun");
    of.claim.store(false, Ordering::SeqCst);
    of.put_back(&UPDATE, "it crashed").expect("begun");
    assert_eq!(place.asked.ran(), ["begun neue-update.sh", "begun neue-rollback.sh"]);
    let read_kept = |name: &str| read(Path::new(&of.kept(name).expect("its place")));
    let (update, back) = (read_kept("neue-update.sh"), read_kept("neue-rollback.sh"));
    assert!(update.starts_with("#!/bin/sh\n") && update.contains("new.msi") && update.contains("-lt 180"), "{update}");
    assert!(back.contains("old.msi") && !back.contains("new.msi") && !back.contains("ALIVE"), "{back}");
    let log = read(Path::new(&of.path("update.log").expect("its place")));
    assert_eq!(log, "rolled back 1.2.4 to 1.2.3: it crashed\n");
    // What the system's shell makes of either, though nothing of it is run.
    #[cfg(unix)]
    for name in ["neue-update.sh", "neue-rollback.sh"] {
        let script = of.kept(name).expect("its place");
        assert!(Command::new("/bin/sh").args(["-n", &script]).status().expect("a shell").success(), "{name}");
    }

    let linux = place.at(Os::Linux, "/opt/neue/neue-preview");
    assert!(linux.install(&UPDATE).is_err() && linux.put_back(&UPDATE, "").is_err());
    let built = Launches { built: true, ..place.at(Os::Windows, WINDOWS_EXE) };
    assert!(built.install(&UPDATE).is_err() && built.put_back(&UPDATE, "").is_err());
    assert!(place.at(Os::Mac, "/nowhere/Neue.app/Contents/MacOS/neue-preview").can_install().is_err());
}

#[test]
fn a_version_that_crashed_three_times_within_the_hour_of_its_update_is_put_out_again() {
    let crash = |root: &DataRoot, version: &str, at: i64| {
        root.create_dir("crashes").expect("a folder");
        let text = format!(r#"{{"kind":"caught","at":{at},"version":"{version}","headline":"made up"}}"#);
        root.write(&format!("crashes/{at}.json"), text.as_bytes()).expect("written");
    };
    for (installers, crashes, version, goes) in [
        (&["1.2.3", "1.2.4"][..], 3, "1.2.4", true),
        (&["1.2.3", "1.2.4"], 2, "1.2.4", false),
        (&["1.2.4"], 3, "1.2.4", false),
        (&["1.2.3", "1.2.4"], 3, "1.2.5", false),
    ] {
        let place = Place::new();
        let of = place.at(Os::Windows, WINDOWS_EXE);
        let root = &of.root;
        assert!(!versions::puts_back(root, version, &of), "no update, nothing to put back");
        assert!(root.read("operator/update.log").is_err(), "and nothing written");
        root.create_dir("operator").expect("a folder");
        root.create_dir("updates").expect("a folder");
        for of in installers {
            // The one before kept by the preview's name, as the app's first version did, and this one by its own.
            let name = if *of == "1.2.3" { format!("neue-rs-{of}.msi") } else { kept_name(of, "msi") };
            root.write(&format!("updates/{name}"), b"made up").expect("written");
        }
        root.write("operator/update.log", b"Thu 24/12/2026 13:00 installing 1.2.4 over 1.2.3\n").expect("written");
        assert!(!versions::new_here(root, version));
        assert!(!versions::puts_back(root, version, &of), "its first start");
        let log = || String::from_utf8(root.read("operator/update.log").expect("the log")).expect("text");
        assert_eq!(log().contains("\nstarted 1.2.4 at "), version == "1.2.4", "{}", log());
        assert_eq!(versions::new_here(root, version), version == "1.2.4");
        for n in 0..crashes {
            crash(root, version, now() + n);
        }
        assert_eq!(versions::puts_back(root, version, &of), goes, "{installers:?} {crashes} {version}");
        assert_eq!(log().matches("started 1.2.4").count(), usize::from(version == "1.2.4"), "said once");
        let want: &[&str] = if goes { &["begun neue-rollback.cmd"] } else { &[] };
        assert_eq!(place.asked.ran(), want);
    }
}

#[test]
fn a_first_start_after_an_update_is_written_once() {
    let place = Place::new();
    let of = place.at(Os::Windows, WINDOWS_EXE);
    of.root.create_dir("operator").expect("a folder");
    let log = "operator/update.log";
    of.root.write(log, b"x installing 1.2.18 over 1.2.17\nx alive 1.2.18\n").expect("written");
    for _ in 0..2 {
        assert!(!versions::puts_back(&of.root, "1.2.18", &of));
    }
    let said = String::from_utf8(of.root.read(log).expect("the log")).expect("text");
    assert_eq!(said.lines().filter(|line| line.starts_with("started 1.2.18 at ")).count(), 1, "{said}");
    assert_eq!(unattended::last(Some(&said)).expect("one").word, unattended::STARTED);
}

#[test]
fn three_crashes_with_nothing_kept_are_said_not_rolled_back() {
    let place = Place::new();
    let of = Launches { built: true, ..place.at(Os::Windows, WINDOWS_EXE) };
    of.root.create_dir("operator").expect("a folder");
    let log = "operator/update.log";
    let began = format!("x installing 1.2.18 over 1.2.17\nstarted 1.2.18 at {}\n", now() - 1_000);
    of.root.write(log, began.as_bytes()).expect("written");
    of.root.create_dir("crashes").expect("a folder");
    for n in 0..3 {
        let text = format!(r#"{{"kind":"caught","at":{},"version":"1.2.18","headline":"boom"}}"#, now() - n);
        of.root.write(&format!("crashes/{n}.json"), text.as_bytes()).expect("written");
    }
    assert!(!versions::puts_back(&of.root, "1.2.18", &of));
    assert_eq!(of.root.read(log).expect("the log"), began.as_bytes());
    assert!(place.asked.ran().is_empty());
}

/// Another version put in its place as it runs, as a package manager does it: it starts again by the path it was started at.
#[cfg(unix)]
#[test]
fn a_program_that_was_replaced_is_known_by_the_path_it_was_started_at() {
    const CHILD: &str = "NEUE_REPLACED_CHILD";
    const NAME: &str = "launch::tests::a_program_that_was_replaced_is_known_by_the_path_it_was_started_at";
    if std::env::var_os(CHILD).is_some() {
        let began = program().expect("its path");
        fs::remove_file(began).expect("gone");
        fs::write(began, b"another").expect("replaced");
        assert_eq!(fs::read(program().expect("its path")).expect("what stands there"), b"another");
        return;
    }
    let dir = TempDir::new().expect("a folder");
    let copy = dir.path().join("neue-preview");
    // By a program of its own: a copy this process writes may still be open in another test's child as it is started.
    let copied = Command::new("cp").arg(std::env::current_exe().expect("this test")).arg(&copy).status();
    assert!(copied.expect("cp").success());
    let ended = Command::new(&copy).args(["--exact", NAME]).env(CHILD, "1").output().expect("a child");
    let said = String::from_utf8_lossy(&ended.stdout);
    assert!(ended.status.success() && said.contains("1 passed"), "{said}");
    assert_eq!(fs::read(&copy).expect("read"), b"another");
}

/// A memory restart chosen in the second after an update's script was begun would open the old build beside the installer.
#[cfg(unix)]
#[test]
fn one_script_at_a_time_waits_for_this_process() {
    let place = Place::new();
    let of = |exe: &str| Launches { claim: &WAITS, begins: Box::new(begin), ..place.at(Os::Windows, exe) };
    assert!(!a_script_waits());
    of(WINDOWS_EXE).hand_over("nothing.sh", b"exit 0\n").expect("begun");
    assert!(a_script_waits());
    // Another's hand, and another script: refused, and the one that runs is not written over.
    let again = of(WINDOWS_EXE).hand_over("nothing.sh", b"exit 1\n");
    assert_eq!(again, Err(UNDER_WAY.to_string()));
    assert_eq!(read(Path::new(&of(WINDOWS_EXE).kept("nothing.sh").expect("its place"))), "exit 0\n");
}

/// Claude's update and the person's own, on threads of their own: the second is refused, and the first's script stays as it was. One that
/// could not be begun leaves the way free.
#[test]
fn two_updates_at_once_are_one() {
    let place = Place::new();
    let of = place.at(Os::Windows, WINDOWS_EXE);
    let no = Launches { begins: Box::new(|_| Err("no".into())), claim: of.claim, ..place.at(Os::Windows, WINDOWS_EXE) };
    let (new, script) = (of.kept("new.msi").expect("its place"), of.kept("neue-update.cmd").expect("its place"));
    assert_eq!(no.update(Path::new(&new)), Err("no".to_string()));
    of.update(Path::new(&new)).expect("the way is free");
    let was = read(Path::new(&script));
    assert_eq!(of.install(&UPDATE), Err(UNDER_WAY.to_string()));
    assert_eq!(no.update(Path::new(&new)), Err(UNDER_WAY.to_string()));
    assert_eq!((read(Path::new(&script)), place.asked.ran()), (was, vec!["begun neue-update.cmd".to_string()]));
}

/// B1601: on a share nothing of the scripts is written there, and a start by what keeps Neue running says that nobody began it.
#[test]
fn on_a_share_the_scripts_lie_on_this_computer() {
    let place = Place::new();
    let data = place.dir.path().join("data");
    fs::create_dir(&data).expect("made");
    let of = Launches { root: DataRoot::open_shared_at(&data).expect("a share"), ..place.at(Os::Windows, WINDOWS_EXE) };
    of.keep_running(true).expect("registered");
    assert!(of.keep_running_left() && of.kept("neue-9.9.9.msi").is_ok());
    let there = fs::read_dir(&data).expect("listed").map(|one| one.expect("one").file_name()).collect::<Vec<_>>();
    assert_eq!(there, ["neue-rs-preview.json"], "the folder's own mark, as it was opened");
    let script = read(Path::new(&of.path(KEEPER).expect("its place")));
    let runs = format!("Run \"\"\"{WINDOWS_EXE}\"\" --kept-running\", 1, False");
    assert!(script.contains(&runs), "{script}");
    // The start that follows says that it is at work, and has no server before its person has answered.
    of.install(&UPDATE).expect("begun");
    let update = read(Path::new(&of.kept("neue-update.cmd").expect("its place")));
    assert!(update.contains("1.2.4") && !update.contains("serverAt"), "{update}");
    let on_its_own = place.at(Os::Windows, WINDOWS_EXE);
    on_its_own.keep_running(true).expect("registered");
    let script = read(Path::new(&on_its_own.path(KEEPER).expect("its place")));
    assert!(!script.contains("--kept-running"), "on this computer's own disk as ever: {script}");
}
