//! A program run by the app, against a stand-in of our own: what it is given, what it says, and that nothing it began is
//! left when it ends, is stopped, or the app is gone.

use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::program::{self, Got, Start};
use neue_ai::programs::{Places, Programs, System};
use neue_net::live::Stop;
use stand::{Stand, gone, runs};

mod stand;

fn start(stand: &Stand, args: &[&str]) -> Start {
    let args = std::iter::once(stand.at.as_str()).chain(args.iter().copied());
    Start { args: args.map(str::to_string).collect(), ..Start::default() }
}

fn all(start: &Start) -> (Vec<String>, i32, String) {
    let mut running = program::begin(start, false, &Stop::new());
    let mut out = Vec::new();
    loop {
        match running.got(None) {
            Got::Line(line) => out.push(line),
            Got::Exit { code, errors } => {
                assert_eq!(running.got(None), Got::Nothing, "nothing comes after its end");
                return (out, code, errors);
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn it_is_given_a_list_a_folder_an_environment_and_words() {
    let stand = Stand::new("made up", "plain");
    let args = ["", "two words", "a\"b", "$HOME", "%PATH%", "a;b", "*", "caf\u{e9}", "\\", "--x=\n"];
    let mut start = start(&stand, &args[..9]);
    start.folder = Some(stand.path("deep/folder"));
    start.env = vec![("NEUE_MCP_TOKEN".to_string(), "made-up-token".to_string())];
    start.stdin = Some("Words\nto it.".to_string());
    let (out, code, errors) = all(&start);
    assert_eq!((out.len(), code, errors.as_str()), (2, 0, ""));
    assert_eq!(stand.kept("args"), args[..9].join("\n"), "each as it is, and none read by a shell");
    assert_eq!(stand.kept("stdin"), "Words\nto it.");
    assert!(stand.kept("folder").ends_with("folder"));
    assert!(stand.kept("env").ends_with("\nmade-up-token"));
    assert!(!format!("{start:?}").contains("made-up-token"));
}

#[test]
fn every_line_comes_in_order_and_the_last_of_its_errors() {
    let stand = Stand::new("talks", "talks");
    let mut start = start(&stand, &[]);
    // More than a pipe holds, to one that says its own words first.
    start.stdin = Some("x".repeat(1 << 20));
    let (out, code, errors) = all(&start);
    assert_eq!((out.len(), code), (20_000, 3));
    assert!(out.iter().enumerate().all(|(n, line)| *line == format!("{n} caf\u{e9}")));
    assert_eq!(errors.lines().collect::<Vec<_>>(), (30..50).map(|n| format!("wrong {n}")).collect::<Vec<_>>());
    assert_eq!(stand.kept("stdin").len(), 1 << 20);
}

#[test]
fn one_that_is_not_there_says_so() {
    let nowhere = Start { args: vec!["/made-up/nowhere".to_string()], ..Start::default() };
    let (out, code, errors) = all(&nowhere);
    assert!(out.is_empty() && code == -1 && errors.starts_with("Could not start /made-up/nowhere: "), "{errors}");
    assert_eq!(all(&Start::default()).2, "No program was named.");
}

#[test]
fn a_stop_ends_it_and_what_it_began_at_once() {
    let stand = Stand::new("works", "works");
    let stop = Stop::new();
    let mut running = program::begin(&start(&stand, &[]), true, &stop);
    assert!(matches!(running.got(None), Got::Line(_)));
    let child = stand.kept("child");
    assert!(runs(&child));
    let by = stop.clone();
    let stopped = thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        by.stop();
        Instant::now()
    });
    while running.got(None) != Got::Stopped {}
    assert!(stopped.join().expect("stopped").elapsed() < Duration::from_millis(300));
    assert_eq!(running.got(None), Got::Stopped);
    assert!(gone(&child), "what it began runs on");
    // One begun after the stop is over before it says a word.
    let mut late = program::begin(&start(&stand, &[]), false, &stop);
    assert_eq!(late.got(None), Got::Stopped);
}

#[test]
fn one_let_go_of_is_ended() {
    let stand = Stand::new("works", "works");
    let running = program::begin(&start(&stand, &[]), false, &Stop::new());
    let child = stand.kept("child");
    drop(running);
    assert!(gone(&child));
}

#[test]
fn one_that_ends_takes_what_it_left_with_it() {
    for mode in ["leaves", "holds"] {
        let stand = Stand::new("made-up", mode);
        let began = Instant::now();
        let (out, code, _) = all(&start(&stand, &[]));
        assert_eq!((out, code), (vec!["done".to_string()], 0), "{mode}");
        assert!(began.elapsed() < Duration::from_secs(6), "{mode}: waited for what it left");
        assert!(gone(&stand.kept(mode)), "{mode}");
    }
}

#[test]
fn one_run_for_what_it_says_takes_so_long_and_no_longer() {
    let stand = Stand::new("plain", "plain");
    let mut version = start(&stand, &["--version"]);
    version.stdin = Some("x".to_string());
    let ran = program::run(&version, Duration::from_secs(20), &Stop::new());
    assert_eq!((ran.code, ran.out.lines().count(), ran.errors.as_str()), (0, 2, ""));
    let stand = Stand::new("works", "works");
    let ran = program::run(&start(&stand, &[]), Duration::from_secs(1), &Stop::new());
    assert_eq!((ran.code, ran.errors.as_str()), (-1, "Timed out after 1 s"));
    assert!(ran.out.contains("Noted."), "what it said until then is kept");
    assert!(gone(&stand.kept("child")));
    let stop = Stop::new();
    stop.stop();
    assert_eq!(program::run(&start(&stand, &[]), Duration::from_secs(9), &stop).errors, "Stopped.");
}

/// The app itself ended by the system, with no chance to say anything: this test begun again as one that runs a program.
#[test]
fn none_outlives_the_app_however_it_ends() {
    const ROLE: &str = "NEUE_AI_TEST_IS_THE_APP";
    if let Ok(program) = std::env::var(ROLE) {
        let start = Start { args: vec![program], ..Start::default() };
        let mut running = program::begin(&start, true, &Stop::new());
        while matches!(running.got(None), Got::Line(_)) {}
        return;
    }
    let stand = Stand::new("stubborn", "stubborn");
    let me = std::env::current_exe().expect("this test");
    let mut app = std::process::Command::new(me)
        .args(["--exact", "none_outlives_the_app_however_it_ends", "--nocapture"])
        .env(ROLE, &stand.at)
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("the app");
    let child = stand.kept("child");
    thread::sleep(Duration::from_millis(200));
    assert!(runs(&child));
    app.kill().expect("killed");
    app.wait().expect("over");
    assert!(gone(&child), "it outlived the app");
}

fn put(at: &Path) -> String {
    fs::create_dir_all(at.parent().expect("a folder")).expect("made");
    fs::write(at, "").expect("written");
    #[cfg(unix)]
    fs::set_permissions(at, std::os::unix::fs::PermissionsExt::from_mode(0o755)).expect("runs");
    at.to_string_lossy().into_owned()
}

#[test]
fn a_program_is_found_by_its_hint_the_path_then_the_usual_folders() {
    let home = tempfile::tempdir().expect("a home");
    let at = |name: &str| home.path().join(name);
    let places = |path: &str| Places {
        path: at(path).to_string_lossy().into_owned(),
        home: home.path().to_string_lossy().into_owned(),
        shell: Some("/made-up/shell".to_string()),
        app_data: Some(at("roaming").to_string_lossy().into_owned()),
        local_app_data: Some(at("local").to_string_lossy().into_owned()),
    };
    let found = |hint: Option<&str>| Programs::new(System::here(), places("on-path")).which("made-up-cli", hint);
    assert_eq!(found(None), None);
    let name = if cfg!(windows) { "made-up-cli.cmd" } else { "made-up-cli" };
    let old = put(&at(".nvm/versions/node/v20").join("bin").join(name));
    assert_eq!(found(None).map(|p| p.replace('\\', "/")), Some(old.replace('\\', "/")));
    let new = put(&at(".nvm/versions/node/v22").join("bin").join(name));
    assert_eq!(found(None).map(|p| p.replace('\\', "/")), Some(new.replace('\\', "/")));
    let usual = put(&at(".local/bin").join(name));
    assert_eq!(found(None).map(|p| p.replace('\\', "/")), Some(usual.replace('\\', "/")));
    let first = put(&at("on-path").join(name));
    assert_eq!(found(None), Some(first));
    let hint = put(&at("elsewhere").join(name));
    assert_eq!(found(Some(&hint)), Some(hint));
    assert_ne!(found(Some("/made-up/gone")), None, "a hint that is gone is passed by");
    #[cfg(unix)]
    {
        fs::set_permissions(at("on-path").join(name), std::os::unix::fs::PermissionsExt::from_mode(0o644))
            .expect("set");
        assert_eq!(found(None), Some(usual), "one that does not run is passed by");
    }
}

#[test]
fn windows_and_the_macs_are_looked_through_too() {
    let places = Places {
        path: "C:\\a;C:\\b".to_string(),
        home: "C:\\made-up".to_string(),
        shell: None,
        app_data: Some("C:\\r".to_string()),
        local_app_data: Some("C:\\l".to_string()),
    };
    let windows = Programs::new(System::Windows, places);
    assert_eq!(windows.path(), "C:\\a;C:\\b");
    let usual = windows.usual();
    for folder in
        ["C:\\r\\npm", "C:\\l\\Programs\\claude", "C:\\l\\Microsoft\\WinGet\\Links", "C:\\made-up\\.local\\bin"]
    {
        assert!(usual.iter().any(|at| at == folder), "{folder}: {usual:?}");
    }
    assert_eq!(
        windows.terminals("claude /login"),
        [["cmd", "/c", "start", "\"Neue Master Tool\"", "cmd", "/k", "claude /login"].map(str::to_string)]
    );
    let mac = Programs::new(System::Mac, Places::default());
    let asked = mac.terminals(r#""/a b/claude" \x"#);
    assert_eq!(asked[0][2], r#"tell application "Terminal" to do script "\"/a b/claude\" \\x""#);
    let linux = Programs::new(System::Linux, Places::default()).terminals("codex login");
    assert_eq!(linux.len(), 7);
    assert_eq!(linux[1][..4], ["gnome-terminal", "--", "bash", "-lc"].map(str::to_string));
    assert_eq!(linux[4][3], "codex login; exec \"${SHELL:-bash}\"");
}

#[cfg(unix)]
#[test]
fn the_login_shells_path_comes_before_the_apps() {
    let home = tempfile::tempdir().expect("a home");
    let shell = |says: &str| {
        let at = home.path().join("shell");
        fs::write(&at, format!("#!/bin/sh\n{says}\n")).expect("written");
        fs::set_permissions(&at, std::os::unix::fs::PermissionsExt::from_mode(0o755)).expect("runs");
        let shell = Some(at.to_string_lossy().into_owned());
        let places = Places { path: "/own:/both::".to_string(), shell, ..Places::default() };
        Programs::new(System::Linux, places)
    };
    let asked = shell(
        "echo hello; [ \"$1\" = -ilc ] && PATH=/theirs:/both sh -c \"$2\" 2>/dev/null || PATH=/theirs:/both; eval \"$2\"",
    );
    assert_eq!(asked.path(), "/theirs:/both:/own");
    let env = asked.environment("/apps/claude", &[("A".to_string(), "b".to_string())]);
    assert_eq!(env[0], ("PATH".to_string(), "/apps:/theirs:/both:/own".to_string()));
    assert_eq!(env[1], ("A".to_string(), "b".to_string()));
    assert_eq!(shell("exit 1").path(), "/own:/both", "one that says nothing");
    let began = Instant::now();
    assert_eq!(shell("exec sleep 60").path(), "/own:/both", "one that never ends");
    assert!(began.elapsed() < Duration::from_secs(8));
}
