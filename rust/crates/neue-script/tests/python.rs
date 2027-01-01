//! The person's own Python (`WorldPython.jvm.kt`): found, run in the world's folder with few names round it, heard a line
//! at a time, and ended with everything it began. Where this machine has no Python 3, only its absence is held.
#![cfg(not(target_os = "android"))]

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_core::world::world_prelude;
use neue_script::python::{Ended, Found, Job, find, run};
use quick::quick;

type Heard = Arc<Mutex<Vec<(String, bool)>>>;

fn python() -> Option<Found> {
    let found = find("");
    if found.is_none() {
        eprintln!("no Python 3 on this machine: nothing run");
    }
    found
}

/// A folder of a test's own.
fn folder() -> neue_profile::Scratch {
    neue_profile::DataRoot::scratch().expect("a folder")
}

fn path(of: &neue_profile::Scratch) -> std::path::PathBuf {
    of.root().file_path("a").expect("a path").parent().expect("a folder").to_path_buf()
}

fn go(python: &Found, dir: &Path, code: &str, seconds: u32, stop: impl Fn() -> bool) -> (Ended, Vec<(String, bool)>) {
    let heard: Heard = Arc::default();
    let told = Arc::clone(&heard);
    let args = ["-c".to_string(), code.to_string()];
    let job = Job { dir, args: &args, seconds };
    let ended = run(python, job, move |l, e| told.lock().expect("no one else").push((l.to_string(), e)), stop);
    let heard = heard.lock().expect("no one else").clone();
    (ended, heard)
}

fn out(heard: &[(String, bool)]) -> Vec<&str> {
    heard.iter().filter(|(_, error)| !error).map(|(l, _)| l.as_str()).collect()
}

#[test]
fn none_is_found_where_there_is_none() {
    assert_eq!(find("/nowhere/at/all/python3"), None);
    let folder = folder();
    let missing = Found { command: vec!["/nowhere/at/all/python3".to_string()], version: String::new() };
    let (ended, heard) = go(&missing, &path(&folder), "1", 5, || false);
    assert_eq!(ended.code, None);
    assert!(ended.why.starts_with("Python could not start: "), "{}", ended.why);
    assert!(heard.is_empty());
}

/// A program that is no Python, one that says nothing and one that never ends are none.
#[cfg(unix)]
#[test]
fn what_is_no_python_is_not_taken_for_one() {
    for other in ["/bin/echo", "/bin/true", "/bin/false", "/bin/cat"] {
        assert_eq!(find(other), None, "{other}");
    }
}

/// What answers as a Python might and is none: it is not waited for without end, and is not left running.
#[cfg(unix)]
#[test]
fn a_program_that_only_talks_like_a_python_is_none_and_is_ended() {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = folder();
    let dir = path(&folder);
    let program = |name: &str, body: &str| {
        let at = dir.join(name);
        // By another process: a file this one holds open to write as another test starts a program cannot be run then.
        let written = std::process::Command::new("sh")
            .args(["-c", "printf '%s\\n' '#!/bin/sh' \"$1\" > \"$0\""])
            .arg(&at)
            .arg(body)
            .status();
        assert!(written.is_ok_and(|end| end.success()));
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).expect("it may run");
        at.to_str().expect("text").to_string()
    };
    let good = program("good", "echo ' Python 3.99.1 '");
    assert_eq!(find(&good).map(|f| f.version).as_deref(), Some("Python 3.99.1"));
    for (name, body) in [
        ("older", "echo 'Python 2.7.18'"),
        ("other", "echo 'Not a Python 3'"),
        ("wrong", "echo 'Python 3.12.1'; exit 1"),
    ] {
        assert_eq!(find(&program(name, body)), None, "{name}");
    }
    let late = |name: &str| dir.join(format!("{name}.late"));
    let stays =
        program("stays", &format!("echo 'Python 3.12.1'; exec >&-; sleep 3; touch {}", late("stays").display()));
    let mute = program("mute", &format!("sleep 8; echo 'Python 3.12.1'; touch {}", late("mute").display()));
    let began = Instant::now();
    std::thread::scope(|all| {
        all.spawn(|| {
            assert_eq!(find(&stays), None);
            assert!((900..2_500).contains(&began.elapsed().as_millis()), "{:?}", began.elapsed());
        });
        all.spawn(|| {
            assert_eq!(find(&mute), None);
            assert!((4_900..6_500).contains(&began.elapsed().as_millis()), "{:?}", began.elapsed());
        });
    });
    std::thread::sleep(Duration::from_secs(9).saturating_sub(began.elapsed()));
    assert!(!late("stays").exists() && !late("mute").exists(), "it was left running");
}

#[test]
fn it_runs_in_the_world_s_folder_and_is_heard_a_line_at_a_time() {
    let Some(python) = python() else { return };
    assert!(python.version.starts_with("Python 3"));
    assert_eq!(find(&format!(" {} ", python.command[0])).map(|f| f.version), Some(python.version.clone()));
    let folder = folder();
    let dir = path(&folder);
    let code = "import os, sys\nprint('caf\u{e9}')\nprint(os.getcwd())\nprint('', end='a\\rb\\n')\nprint('oops', file=sys.stderr)\nprint(repr(sys.stdin.read()))\nsys.exit(3)";
    let (ended, heard) = go(&python, &dir, code, 20, || false);
    assert_eq!(ended, Ended { code: Some(3), why: String::new() });
    let said = out(&heard);
    assert_eq!((said[0], &said[2..]), ("caf\u{e9}", &["a", "b", "''"][..]));
    assert_eq!(std::fs::canonicalize(said[1]).ok(), std::fs::canonicalize(&dir).ok());
    assert!(heard.contains(&("oops".to_string(), true)));
}

#[test]
fn little_of_the_person_s_own_is_round_it() {
    let Some(python) = python() else { return };
    let folder = folder();
    let dir = path(&folder);
    let code = "import os, sys\nprint(sorted(os.environ))\nprint(os.environ['HOME'])\nprint(sys.flags.isolated)\nprint(sys.flags.utf8_mode, sys._xoptions)";
    let (_, heard) = go(&python, &dir, code, 20, || false);
    let said = out(&heard);
    let kept = "PATH SYSTEMROOT COMSPEC PATHEXT TEMP TMP WINDIR LANG LC_ALL LC_CTYPE HOME USERPROFILE MPLBACKEND __CF_USER_TEXT_ENCODING";
    let names = said[0].trim_matches(['[', ']']).split(", ").map(|n| n.trim_matches('\'').to_uppercase());
    for name in names {
        assert!(kept.split(' ').any(|k| k == name), "{name}");
    }
    assert_eq!(said[1], dir.to_str().expect("text"));
    assert_eq!(said[2], "1");
    assert_eq!(said[3], "1 {'utf8': True}", "whatever letters the computer's own settings have");
}

#[test]
fn it_is_stopped_with_everything_it_began() {
    let Some(python) = python() else { return };
    quick(Duration::from_millis(1_900), || {
        let folder = folder();
        let dir = path(&folder);
        // It begins another that writes a file a second later, unless it is ended too.
        let late = "import time, pathlib; time.sleep(1.5); pathlib.Path('late').write_text('x')";
        let code = format!(
            "import subprocess, sys, time\nsubprocess.Popen([sys.executable, '-c', {late:?}])\nprint('begun')\ntime.sleep(60)"
        );
        let began = Instant::now();
        let (ended, heard) = go(&python, &dir, &code, 60, || began.elapsed() > Duration::from_millis(900));
        assert_eq!(ended, Ended { code: None, why: "Stopped.".to_string() });
        let took = began.elapsed();
        assert_eq!(out(&heard), ["begun"]);
        let (ended, _) = go(&python, &dir, "while True: pass", 1, || false);
        assert_eq!(ended.why, "Stopped: past 1 seconds.");
        std::thread::sleep(Duration::from_millis(1_200));
        // Of one stopped in time: the other may have written its file before it was.
        assert!(took >= Duration::from_millis(1_900) || !dir.join("late").exists(), "what it began went on");
        took
    });
}

#[test]
fn what_it_leaves_running_ends_with_it() {
    let Some(python) = python() else { return };
    let folder = folder();
    let dir = path(&folder);
    let late = "import time, pathlib; time.sleep(2.5); pathlib.Path('late').write_text('x')";
    let code = format!("import subprocess, sys\nsubprocess.Popen([sys.executable, '-c', {late:?}])\nprint('done')");
    let (ended, heard) = go(&python, &dir, &code, 30, || false);
    assert_eq!((ended.code, out(&heard)), (Some(0), vec!["done"]));
    std::thread::sleep(Duration::from_secs(3));
    if cfg!(unix) {
        assert!(!dir.join("late").exists(), "what it left went on");
    }
}

/// The module the app writes beside a script, as a script reads it.
#[test]
fn the_world_s_own_module_reads_what_was_written_beside_it() {
    let Some(python) = python() else { return };
    let folder = folder();
    let dir = path(&folder);
    let write = |name: &str, text: &str| folder.root().write(name, text.as_bytes()).expect("written");
    write(world_prelude::PY_MODULE, world_prelude::PYTHON);
    write(world_prelude::PY_DATA, "{\"open\":\"d1\",\"decks_list\":[],\"decks\":{\"d1\":{\"name\":\"Paper\"}}}");
    let code = "import sys, os; sys.path.insert(0, os.getcwd())\nimport ygo\nprint(ygo.deck()['name'], round(ygo.at_least(40, 3, 5, 1), 4))\nygo.show('stat', {'value': 1})";
    let (ended, heard) = go(&python, &dir, code, 20, || false);
    assert_eq!(ended.code, Some(0), "{heard:?}");
    let said = out(&heard);
    assert_eq!(said[0], "Paper 0.3376");
    assert!(said[1].starts_with(world_prelude::SHOW_MARK), "{}", said[1]);
}
