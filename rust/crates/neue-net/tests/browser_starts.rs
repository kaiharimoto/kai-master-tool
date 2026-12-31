//! How the study's browser starts, with a made-up program in its place: one that ends, says nothing, names no socket or what is no
//! browser. Whatever it does, it is said, and it is not left running.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use neue_net::browser::{self, Launch, finder};
use neue_net::live::Stop;
use quick::quick;

fn program(dir: &Path, does: &str) -> PathBuf {
    let file = dir.join("made-up-browser");
    let words = format!("#!/bin/sh\nprofile=\"${{1#--user-data-dir=}}\"\necho $$ > \"$profile/pid\"\n{does}\n");
    // Written by a program of its own. Written here, it would be open in whatever another test starts at that moment, and Linux runs
    // no file that somebody has open to write.
    let mut writes = Command::new("sh")
        .args(["-c", "cat > \"$0\" && chmod 755 \"$0\""])
        .arg(&file)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    writes.stdin.take().unwrap().write_all(words.as_bytes()).unwrap();
    assert!(writes.wait().unwrap().success());
    file
}

fn starts(does: &str) -> (String, String, bool) {
    starts_while(does, Stop::new(), |_| ())
}

/// The same, with what somebody does meanwhile, who is told where the program writes that it runs.
fn starts_while(does: &str, stop: Stop, meanwhile: impl FnOnce(&Path) + Send) -> (String, String, bool) {
    let dir = tempfile::tempdir().unwrap();
    let profile = dir.path().join("browser");
    fs::create_dir_all(&profile).unwrap();
    // What an earlier one left is not taken for this one's.
    fs::write(profile.join("DevToolsActivePort"), "9\n/devtools/old").unwrap();
    let program = program(dir.path(), does);
    let how = Launch { program: &program, profile: &profile, start: "about:blank", visible: true, extra: &[] };
    let runs = profile.join("pid");
    let fault = thread::scope(|scope| {
        scope.spawn(|| meanwhile(&runs));
        browser::launch(how, stop).expect_err("it did not open")
    });
    let log = fs::read_to_string(dir.path().join("browser.log")).unwrap();
    let pid = fs::read_to_string(profile.join("pid")).unwrap_or_else(|why| panic!("{why}: {fault}"));
    let runs = Path::new("/proc").join(pid.trim_ascii()).exists();
    (fault, log, runs)
}

#[test]
fn a_browser_that_ends_as_it_starts_is_said_and_its_words_are_kept() {
    let (fault, log, _) = starts("echo \"$@\"\necho 'the profile is in use' >&2\nexit 21");
    assert_eq!(fault, "The browser closed as it started (is another window of it using this profile?).");
    assert!(log.contains("the profile is in use"), "{log}");
    let flags = log.lines().next().unwrap();
    assert!(
        flags.contains("--remote-debugging-port=0 --no-first-run --no-default-browser-check --disable-sync"),
        "{flags}"
    );
    // It works behind other windows, where a browser would slow it. Kotlin's asks for none of these (B1583).
    for one in ["background-timer-throttling", "renderer-backgrounding", "backgrounding-occluded-windows"] {
        assert!(flags.contains(&format!(" --disable-{one} ")), "{flags}");
    }
    assert!(flags.ends_with("--mute-audio about:blank") && !flags.contains("headless"), "{flags}");
}

#[test]
fn one_that_names_no_socket_is_ended() {
    let writes = |what: &str| format!("printf '{what}' > \"$profile/DevToolsActivePort\"\nexec sleep 60");
    for (what, why) in
        [("9\\n/devtools/x", "Connection refused"), ("9\\nhttp://elsewhere/", "the browser's address is not one")]
    {
        let (fault, _, runs) = starts(&writes(what));
        assert!(fault.starts_with(why), "{what}: {fault}");
        assert!(!runs, "{what}: it is not left running on the profile");
    }
}

#[test]
fn one_that_never_says_its_port_is_waited_for_until_it_is_stopped() {
    quick(Duration::from_secs(5), || {
        let stop = Stop::new();
        let mut stopped = None;
        let (fault, _, runs) = starts_while("exec sleep 60", stop.clone(), |pid| {
            // It runs, and its port is waited for: only then is there something to stop.
            let until = Instant::now() + Duration::from_mins(1);
            while !fs::read_to_string(pid).is_ok_and(|pid| pid.ends_with('\n')) {
                assert!(Instant::now() < until, "it never ran");
                thread::sleep(Duration::from_millis(5));
            }
            thread::sleep(Duration::from_millis(700));
            stopped = Some(Instant::now());
            stop.stop();
        });
        let took = stopped.expect("stopped").elapsed();
        assert_eq!(fault, browser::STOPPED);
        assert!(!runs);
        took
    });
}

#[test]
fn the_persons_own_choice_is_the_one_or_there_is_none() {
    let dir = tempfile::tempdir().unwrap();
    let mine = program(dir.path(), "");
    assert_eq!(finder::find(mine.to_str().unwrap()), Some(mine.clone()));
    fs::set_permissions(&mine, fs::Permissions::from_mode(0o644)).unwrap();
    let none = mine.to_str().unwrap();
    assert_eq!(finder::find(none), None, "it cannot be run, and no other is run in its place");
    assert!(finder::MISSING.starts_with("No Chrome, Edge or Chromium was found"));
    // A Mac app's folder is named for itself.
    let inside = dir.path().join("Made Up.app/Contents/MacOS");
    fs::create_dir_all(&inside).unwrap();
    fs::copy(&mine, inside.join("Made Up")).unwrap();
    fs::set_permissions(inside.join("Made Up"), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(finder::find(dir.path().join("Made Up.app").to_str().unwrap()), Some(inside.join("Made Up")));
}
