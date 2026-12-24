//! Each system's entries, written into made-up folders with a record kept in place of the system's own programs.

use std::sync::{Arc, Mutex};

use tempfile::TempDir;

use super::*;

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
        let root = DataRoot::open_at(&self.dir.path().join("data")).expect("the data folder");
        let config = Some(home.join(".config"));
        Launches { os, exe: Some(exe.into()), built: false, home: Some(home), config, root, runs: Box::new(runs) }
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

#[test]
fn a_path_and_a_moment_are_written_as_the_system_reads_them() {
    assert_eq!(plain(r"\\?\C:\data\quit"), r"C:\data\quit");
    assert_eq!(plain(r"\\?\UNC\there\data"), r"\\?\UNC\there\data");
    assert_eq!(plain("/data/quit"), "/data/quit");
    let at = 1_798_119_523_443;
    assert_eq!(local(at - zone::ahead(at)).len(), 19);
    assert_eq!(local(at - zone::ahead(at)), "2026-12-24T13:38:43");
}
