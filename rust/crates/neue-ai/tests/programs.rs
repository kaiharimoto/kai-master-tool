//! Starting a program (`AiDesk.which`, `run`, `lines`), against one that stands in for either command-line app: neither is
//! ever run here. What Kotlin has no test of is held here too: a program that never reads, never writes, writes without
//! end, or stops in the middle of a letter; and that nothing it began is left.

mod common;
#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use common::{SOON, StandIn, alive, eventually, launch};
use neue_ai::last_words::{self, AtWork};
use neue_ai::programs::find::{self, Places};
use neue_ai::programs::{self, Launch, Lines, Next};
use neue_net::live::Stop;
use quick::quick;

fn all(lines: &mut Lines) -> (Vec<String>, i32, String) {
    let mut said = Vec::new();
    loop {
        match lines.next(Some(SOON)) {
            Next::Line(line) => said.push(line),
            Next::Exit { code, errors } => return (said, code, errors),
            other => panic!("{other:?} after {said:?}"),
        }
    }
}

fn read(plan: &str) -> (Vec<String>, i32, String) {
    let one = StandIn::new(plan);
    all(&mut programs::lines(&launch(&one.program, &[]), false, &Stop::new()))
}

#[test]
fn every_line_comes_whole_in_order_and_then_its_end() {
    let (said, code, errors) = read("part one\\ntwo\\r\\nthree\\rfour\\n\\nsix\nerr a word\nerr another\nexit 3");
    assert_eq!(said, ["one", "two", "three", "four", "", "six"]);
    assert_eq!((code, errors.as_str()), (3, "a word\nanother"));

    assert_eq!(read("part \\nfirst\\r\\r").0, ["", "first", ""], "an empty line is one, the first too");

    // A line's end cut between its two halves is one end.
    let (said, code, _) = read("part one\\r\nsleep 80\npart \\ntwo\\n");
    assert_eq!((said.join("|").as_str(), code), ("one|two", 0));

    // More than waits at once, read slowly.
    let plan = (0..700).fold(String::new(), |plan, n| plan + &format!("out {n}\n"));
    let one = StandIn::new(&plan);
    let mut lines = programs::lines(&launch(&one.program, &[]), false, &Stop::new());
    // Longer than what is left behind has: whoever reads slowly loses nothing for it.
    std::thread::sleep(Duration::from_millis(4500));
    let want: Vec<String> = (0..700).map(|n| n.to_string()).collect();
    assert_eq!(all(&mut lines).0, want);
    assert!(matches!(lines.next(None), Next::Exit { code: 0, .. }), "its end again");
}

#[test]
fn half_a_letter_is_a_mark_and_one_cut_in_two_is_whole() {
    let (said, ..) = read("bytes e3 83\nsleep 50\nbytes 87 0a e3 83");
    assert_eq!(said, ["\u{30c7}", "\u{fffd}"]);
}

#[test]
fn only_the_last_errors_are_kept_and_a_long_one_is_cut() {
    let plan = (0..30).fold(String::new(), |plan, n| plan + &format!("err {n}\n"));
    let (_, _, errors) = read(&plan);
    assert_eq!(errors, (10..30).map(|n| n.to_string()).collect::<Vec<_>>().join("\n"));
    let (_, _, errors) = read(&format!("err {}\nerr after", "y".repeat(100_000)));
    assert_eq!(errors.len(), 8 * 1024 + "\nafter".len());
}

#[test]
fn a_program_that_is_not_there_says_so_and_never_what_it_was_given() {
    let missing = Launch { args: vec!["/no/such/program".into(), "a-secret".into()], ..Launch::default() };
    let mut lines = programs::lines(&missing, false, &Stop::new());
    let Next::Exit { code: -1, errors } = lines.next(Some(SOON)) else { panic!("it began") };
    assert!(
        errors.starts_with("Cannot run program \"/no/such/program\": ") && !errors.contains("a-secret"),
        "{errors}"
    );
    let ran = programs::run(&missing, SOON, &Stop::new());
    assert!(ran.exit == -1 && ran.err == errors && !ran.ok());
    assert!(!format!("{missing:?}").contains("a-secret"));
    let none = programs::run(&Launch::default(), SOON, &Stop::new());
    assert_eq!(none.exit, -1);
}

/// Arguments are a list on every system, and a `.cmd` on Windows is handed each of them whole.
#[test]
fn hard_arguments_arrive_as_they_were_given() {
    let one = StandIn::new("args args");
    let hard = [
        "plain",
        "two words",
        "a\"quote",
        "%PATH%",
        "a&b|c>d",
        "^",
        "back\\slash\\",
        "$HOME `x` 'y'",
        "é界",
        "--x=",
        "!",
    ];
    for program in [one.program.clone(), one.script()] {
        let _ = fs::remove_file(one.at("args"));
        let ran = programs::run(&launch(&program, &hard), SOON, &Stop::new());
        assert!(ran.ok(), "{ran:?}");
        assert_eq!(one.read("args").split('\n').collect::<Vec<_>>(), hard);
    }
}

#[test]
fn a_program_run_to_its_end_says_its_words_its_errors_and_its_code() {
    let one = StandIn::new("all heard\npart words\\r\\nmore\nerr wrong\nexit 7");
    let ask = Launch { stdin: Some("what it is told é".into()), ..launch(&one.program, &[]) };
    let ran = programs::run(&ask, SOON, &Stop::new());
    assert_eq!((ran.exit, ran.out.as_str(), ran.err.replace('\r', "").as_str()), (7, "words\r\nmore", "wrong\n"));
    assert_eq!(one.read("heard"), "what it is told é");
    // None given is an empty input, closed.
    assert!(programs::run(&launch(&one.program, &[]), SOON, &Stop::new()).exit == 7 && one.read("heard").is_empty());
}

#[test]
fn a_program_run_too_long_is_ended_with_what_it_began() {
    let one = StandIn::new("pid pid\nout begun\nchild\nrest");
    let began = Instant::now();
    let ran = programs::run(&launch(&one.program, &[]), Duration::from_secs(2), &Stop::new());
    assert!(began.elapsed() < Duration::from_secs(10));
    assert_eq!((ran.exit, ran.err.as_str(), ran.out.as_str()), (-1, "Timed out after 2 s", "begun\n"));
    eventually("both gone", || !alive(&one.read("pid")) && !alive(&one.read("child")));

    // One that writes without end is read, and little of it kept.
    let ran = programs::run(&launch(&StandIn::new("flood").program, &[]), Duration::from_secs(1), &Stop::new());
    assert!(ran.exit == -1 && ran.out.len() <= 4 * 1024 * 1024, "{}", ran.out.len());
}

#[test]
fn a_stop_ends_a_program_run_to_its_end() {
    let one = StandIn::new("pid pid\nrest");
    let (stop, other) = (Stop::new(), Stop::new());
    let begun = {
        let (program, stop) = (one.program.clone(), stop.clone());
        std::thread::spawn(move || programs::run(&launch(&program, &[]), Duration::from_mins(5), &stop))
    };
    eventually("begun", || one.at("pid").exists());
    stop.stop();
    let ran = begun.join().expect("answered");
    assert_eq!((ran.exit, ran.err.as_str()), (-1, "Stopped"));
    eventually("gone", || !alive(&one.read("pid")));
    other.stop();
    assert_eq!(programs::run(&launch(&one.program, &[]), SOON, &other).err, "Stopped");
}

#[test]
fn it_runs_where_it_is_told_with_the_environment_of_the_app_and_what_is_added() {
    let one = StandIn::new("place place\nenv env");
    let folder = one.at("made/for it");
    let ask = Launch {
        work_dir: Some(folder.clone()),
        env: vec![("NEUE_MADE_UP".into(), "a value".into())],
        ..launch(&one.program, &[])
    };
    assert!(programs::run(&ask, SOON, &Stop::new()).ok());
    let at = one.read("place");
    let at = fs::canonicalize(at.lines().next().expect("a place")).expect("there");
    assert_eq!(at, fs::canonicalize(&folder).expect("made"));
    let env = one.read("env");
    let value = |name: &str| {
        let mut all = env.lines().filter_map(|l| l.split_once('='));
        all.find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.to_string())
    };
    assert_eq!(value("NEUE_MADE_UP").as_deref(), Some("a value"));
    // Its own folder first, so that a `node` beside it is found, and the app's own PATH is all there.
    let path = value("PATH").expect("a PATH");
    let folders: Vec<_> = std::env::split_paths(&path).collect();
    assert_eq!(folders[0], one.program.parent().expect("a folder"));
    for own in std::env::split_paths(&std::env::var_os("PATH").expect("a PATH")).filter(|p| !p.as_os_str().is_empty()) {
        assert!(folders.contains(&own), "{} is lost", own.display());
    }
    // All the app has is handed on, as Kotlin hands it on, and nothing else is added.
    for (name, _) in std::env::vars() {
        assert!(value(&name).is_some() || name.starts_with('='), "{name} is lost");
    }
    assert!(!env.contains("NEUE_MCP_TOKEN"));
}

#[test]
fn words_are_fed_while_it_runs_until_its_input_is_closed() {
    let one = StandIn::new("line first\nout one\nline second\nout two\nall rest\nout three");
    let ask = Launch { stdin: Some("a\n".into()), ..launch(&one.program, &[]) };
    let mut lines = programs::lines(&ask, true, &Stop::new());
    assert_eq!(lines.next(Some(SOON)), Next::Line("one".into()));
    assert_eq!(lines.next(Some(Duration::from_millis(100))), Next::Quiet);
    assert!(lines.say("b\n".into()));
    assert_eq!(lines.next(Some(SOON)), Next::Line("two".into()));
    assert!(lines.say("c\n".into()) && lines.say("d\n".into()));
    lines.close();
    assert!(!lines.say("too late\n".into()));
    assert_eq!(all(&mut lines).0, ["three"]);
    assert_eq!([one.read("first"), one.read("second"), one.read("rest")], ["a\n", "b\n", "c\nd\n"]);

    // One that is not fed has its input closed once it is told.
    let one = StandIn::new("all heard\nout read");
    let ask = Launch { stdin: Some("whole".into()), ..launch(&one.program, &[]) };
    let mut lines = programs::lines(&ask, false, &Stop::new());
    assert!(!lines.say("more".into()));
    assert_eq!(all(&mut lines).0, ["read"]);
    assert_eq!(one.read("heard"), "whole");
}

/// Stopped by the person: answered at once, whatever the program does, and it and what it began are gone.
#[test]
fn a_stop_is_answered_at_once_and_nothing_is_left() {
    // Silent; talking; with no end of a line; never reading what it is told.
    for plan in ["rest", "out a word\nrest", "flood lines", "flood", "err e\nsleep 100000"] {
        quick(Duration::from_millis(900), || {
            let one = StandIn::new(&format!("pid pid\nchild\n{plan}"));
            let ask = Launch { stdin: Some("z".repeat(4 * 1024 * 1024)), ..launch(&one.program, &[]) };
            let stop = Stop::new();
            let mut lines = programs::lines(&ask, true, &stop);
            eventually("begun", || one.at("child").exists());
            let later = {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(200));
                    stop.stop();
                    Instant::now()
                })
            };
            while !matches!(lines.next(None), Next::Stopped) {}
            let answered = Instant::now();
            let stopped = later.join().expect("stopped");
            assert_eq!(lines.next(None), Next::Stopped, "it stays stopped");
            assert!(!lines.say("more".into()));
            eventually(plan, || !alive(&one.read("pid")) && !alive(&one.read("child")));
            answered.saturating_duration_since(stopped)
        });
    }
    let stop = Stop::new();
    stop.stop();
    let one = StandIn::new("pid pid");
    assert_eq!(programs::lines(&launch(&one.program, &[]), false, &stop).next(None), Next::Stopped);
    std::thread::sleep(Duration::from_millis(100));
    assert!(!one.at("pid").exists(), "one stopped before it began never begins");
}

#[test]
fn letting_go_of_one_ends_it() {
    let one = StandIn::new("pid pid\nchild\nout ready\nrest");
    let mut lines = programs::lines(&launch(&one.program, &[]), true, &Stop::new());
    assert_eq!(lines.next(Some(SOON)), Next::Line("ready".into()));
    assert!(alive(&one.read("pid")) && alive(&one.read("child")));
    drop(lines);
    eventually("gone", || !alive(&one.read("pid")) && !alive(&one.read("child")));
}

/// What it had printed as it was stopped is there to be read, whole and in order: the line that came in that very moment too.
#[test]
fn what_a_stopped_one_had_printed_is_still_read() {
    let plan = (0..200).map(|n| format!("out {n}")).chain(["pid pid".into(), "rest".into()]).collect::<Vec<_>>();
    for round in 0..60u32 {
        let one = StandIn::new(&plan.join("\n"));
        let stop = Stop::new();
        let mut lines = programs::lines(&launch(&one.program, &[]), false, &stop);
        eventually("all said", || one.at("pid").exists());
        // Both at once, and the Stop a little later each time: somewhere among the lines, all of which are here.
        let both = std::sync::Arc::new(std::sync::Barrier::new(2));
        let ready = both.clone();
        let hand = std::thread::spawn(move || {
            ready.wait();
            (0..round * 20).for_each(|_| std::hint::spin_loop());
            stop.stop();
        });
        let mut said = Vec::new();
        both.wait();
        while let Next::Line(line) = lines.next(None) {
            said.push(line);
        }
        let until = Instant::now() + SOON;
        said.extend(std::iter::from_fn(|| lines.last(until)));
        hand.join().expect("stopped");
        assert_eq!(said, (0..200).map(|n| n.to_string()).collect::<Vec<_>>(), "round {round}");
        assert!(Instant::now() < until, "it is read to its end, and no longer");
    }
    // Nobody listens past the time there is, though it prints without pause.
    let one = StandIn::new("flood lines");
    let mut lines = programs::lines(&launch(&one.program, &[]), false, &Stop::new());
    assert!(matches!(lines.next(None), Next::Line(_)));
    assert_eq!(lines.last(Instant::now()), None);
}

/// The next run of a conversation waits until the one before it was heard out, and no longer than that; a Stop of its own ends the wait.
#[test]
fn the_next_run_waits_for_the_last_words_of_the_one_before() {
    let of = |id: &str, stop: &Stop| last_words::of(id, stop);
    let at_work = AtWork::on("waited for");
    let hand = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        at_work.had_read(vec!["Keep three".into()]);
    });
    assert_eq!(of("waited for", &Stop::new()), ["Keep three"]);
    hand.join().expect("over");
    // Said until the conversation has it.
    assert_eq!(of("waited for", &Stop::new()), ["Keep three"]);
    last_words::told("waited for");
    assert!(of("waited for", &Stop::new()).is_empty());

    let (_hangs, began) = (AtWork::on("hangs"), Instant::now());
    let stop = Stop::new();
    let its = stop.clone();
    let hand = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        its.stop();
    });
    assert!(of("hangs", &stop).is_empty() && began.elapsed() < last_words::HEARD_OUT / 2);
    hand.join().expect("stopped");
    assert!(of("hangs", &Stop::new()).is_empty() && began.elapsed() >= last_words::HEARD_OUT);
}

/// What it left running holds its output open: Kotlin waits for that for ever, here it has two seconds.
#[test]
fn what_a_program_leaves_behind_does_not_hold_its_end() {
    let one = StandIn::new("child\nout done\nexit 5");
    let began = Instant::now();
    let (said, code, _) = all(&mut programs::lines(&launch(&one.program, &[]), false, &Stop::new()));
    assert_eq!((said, code), (vec!["done".to_string()], 5));
    assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
    eventually("gone", || !alive(&one.read("child")));
}

/// What it left has a moment to say its last, and is heard.
#[cfg(unix)]
#[test]
fn what_a_program_leaves_behind_may_finish_its_words() {
    let script = "(sleep 0.6; echo later) & echo now";
    let ask = Launch { args: ["/bin/sh", "-c", script].map(String::from).to_vec(), ..Launch::default() };
    assert_eq!(all(&mut programs::lines(&ask, false, &Stop::new())).0, ["now", "later"]);
}

/// The shell beside a program is apart from the app's own group, which a terminal's Ctrl C ends, and goes with the program.
#[cfg(unix)]
#[test]
fn the_shell_beside_a_program_goes_with_it() {
    let one = StandIn::new("pid pid\nline go\nout done");
    let beside = || {
        let ask =
            Launch { args: ["ps", "-A", "-o", "pid=,pgid=,args="].map(String::from).to_vec(), ..Launch::default() };
        let mark = format!("neue-watch {}", one.read("pid"));
        let ran = programs::run(&ask, SOON, &Stop::new());
        let line = ran.out.lines().find(|l| l.split_ascii_whitespace().collect::<Vec<_>>().join(" ").ends_with(&mark));
        line.map(|l| l.split_ascii_whitespace().take(2).map(String::from).collect::<Vec<_>>())
    };
    let mut lines = programs::lines(&launch(&one.program, &[]), true, &Stop::new());
    eventually("begun", || one.at("pid").exists());
    // It stands there a moment after the program does.
    let mut ids = None;
    eventually("the shell beside it", || {
        ids = beside();
        ids.is_some()
    });
    let ids = ids.expect("seen");
    assert_eq!(ids[0], ids[1], "a group of its own");
    assert!(lines.say("go\n".into()));
    assert_eq!(all(&mut lines).0, ["done"]);
    assert_eq!(beside(), None);
}

/// One that left the group on purpose is out of reach, and does not hold the program's end all the same.
#[cfg(target_os = "linux")]
#[test]
fn what_left_the_group_does_not_hold_its_end() {
    let script = "setsid sh -c 'echo $$; exec sleep 25' & sleep 0.3; echo done";
    let ask = Launch { args: ["/bin/sh", "-c", script].map(String::from).to_vec(), ..Launch::default() };
    let began = Instant::now();
    let (said, code, _) = all(&mut programs::lines(&ask, false, &Stop::new()));
    assert_eq!((said.len(), said[1].as_str(), code), (2, "done", 0));
    assert!(began.elapsed() < Duration::from_secs(12), "{:?}", began.elapsed());
    assert!(alive(&said[0]));
    let ran = programs::run(&ask, SOON, &Stop::new());
    assert!(ran.ok() && ran.out.contains("done"), "{ran:?}");
}

/// Before how long both stops took to be answered, in milliseconds.
#[cfg(unix)]
const TOOK: &str = "both stopped after ";

/// The app of the test below, whose login shell never answers.
#[cfg(unix)]
#[test]
#[ignore = "run by the test below, in a process of its own"]
fn an_app_whose_login_shell_is_silent() {
    let one = StandIn::new("out here");
    let stop = Stop::new();
    let stopping = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            stop.stop();
        })
    };
    let began = Instant::now();
    let ask = launch(&one.program, &[]);
    assert_eq!(programs::lines(&ask, false, &stop).next(None), Next::Stopped);
    assert_eq!(programs::run(&ask, SOON, &stop).err, "Stopped");
    // Judged by the test below: the shell is asked once a process, so it is measured again in another.
    println!("\n{TOOK}{}", began.elapsed().as_millis());
    stopping.join().expect("stopped");
    // Nobody's stop is the answer for the next: it waits for the shell's time to be over, and runs with the app's own PATH.
    assert_eq!(all(&mut programs::lines(&ask, false, &Stop::new())).0, ["here"]);
    assert!((4..15).contains(&began.elapsed().as_secs()), "{:?}", began.elapsed());
    // It is asked once: no other waits for it.
    quick(Duration::from_secs(4), || {
        let began = Instant::now();
        assert!(programs::run(&ask, SOON, &Stop::new()).ok());
        began.elapsed()
    });
}

#[cfg(unix)]
#[test]
fn a_stop_while_the_login_shell_is_asked_is_answered_at_once() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().expect("a folder");
    let shell = folder.path().join("shell");
    // By another process: a file this one holds open to write as another test starts a program cannot be run then.
    let written =
        std::process::Command::new("sh").args(["-c", "printf '#!/bin/sh\nsleep 100\n' > \"$0\""]).arg(&shell).status();
    assert!(written.expect("a shell").success());
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).expect("set");
    quick(Duration::from_secs(1), || {
        let ran = std::process::Command::new(std::env::current_exe().expect("this test"))
            .args(["--exact", "an_app_whose_login_shell_is_silent", "--ignored", "--nocapture"])
            .env("SHELL", &shell)
            .output()
            .expect("the app");
        let said = String::from_utf8_lossy(&ran.stdout);
        assert!(ran.status.success(), "{said}{}", String::from_utf8_lossy(&ran.stderr));
        let took = said.lines().find_map(|line| line.strip_prefix(TOOK)?.parse().ok());
        Duration::from_millis(took.unwrap_or_else(|| panic!("nothing was measured: {said}")))
    });
}

#[test]
fn a_line_with_no_end_ends_the_program_and_says_why() {
    let one = StandIn::new("pid pid\nflood");
    let (said, _, errors) = all(&mut programs::lines(&launch(&one.program, &[]), false, &Stop::new()));
    assert!(said.is_empty());
    assert_eq!(errors, "It printed a line longer than the app reads.");
    eventually("gone", || !alive(&one.read("pid")));
}

/// Asked first, and made to when it will not.
#[cfg(unix)]
#[test]
fn a_program_that_will_not_end_is_made_to() {
    let folder = tempfile::tempdir().expect("a folder");
    let pid = folder.path().join("pid");
    let script = format!("trap '' TERM; echo $$ > '{}'; echo ready; while :; do sleep 1; done", pid.display());
    let ask = Launch { args: ["/bin/sh", "-c", &script].map(String::from).to_vec(), ..Launch::default() };
    let mut lines = programs::lines(&ask, false, &Stop::new());
    assert_eq!(lines.next(Some(SOON)), Next::Line("ready".into()));
    let pid = fs::read_to_string(&pid).expect("its number");
    drop(lines);
    eventually("gone", || !alive(&pid));

    // One that has something to say as it ends says it, for its own sake: nobody hears it any more.
    let script = "trap 'echo asked > \"$0\"; exit 0' TERM; echo ready; while :; do sleep 0.05; done";
    let note = folder.path().join("asked");
    let args = ["/bin/sh", "-c", script, &note.display().to_string()].map(String::from).to_vec();
    let mut lines = programs::lines(&Launch { args, ..Launch::default() }, false, &Stop::new());
    assert_eq!(lines.next(Some(SOON)), Next::Line("ready".into()));
    drop(lines);
    eventually("asked first", || note.exists());
}

#[cfg(unix)]
#[test]
fn one_ended_by_a_signal_has_javas_code() {
    let ask = Launch { args: ["/bin/sh", "-c", "kill -9 $$"].map(String::from).to_vec(), ..Launch::default() };
    assert_eq!(programs::run(&ask, SOON, &Stop::new()).exit, 137);
}

/// This test is the app of the one below: it starts a program that stays, and waits to be killed.
#[test]
#[ignore = "run by the test below, in a process of its own"]
fn an_app_that_is_killed() {
    let program = std::env::var("NEUE_TEST_PROGRAM").expect("a program");
    let mut lines = programs::lines(&launch(Path::new(&program), &[]), true, &Stop::new());
    let _ = lines.next(None);
    std::thread::sleep(Duration::from_mins(5));
}

/// The app killed outright, as a crash ends it: nothing of it runs any more, and the program and what it began go too.
#[test]
fn nothing_outlives_an_app_that_is_killed() {
    let one = StandIn::new("pid pid\nchild\nout ready\nrest");
    let mut app = std::process::Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", "an_app_that_is_killed", "--ignored"])
        .env("NEUE_TEST_PROGRAM", &one.program)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the app");
    eventually("begun", || one.at("child").exists());
    // A moment for the app to have it in hand.
    std::thread::sleep(Duration::from_millis(500));
    assert!(alive(&one.read("pid")) && alive(&one.read("child")));
    app.kill().expect("killed");
    app.wait().expect("gone");
    eventually("gone with the app", || !alive(&one.read("pid")) && !alive(&one.read("child")));
}

#[test]
fn a_program_is_found_where_it_was_said_then_on_the_path_then_where_installers_put_it() {
    let data = tempfile::tempdir().expect("a folder");
    let one = StandIn::new("");
    let name = |stem: &str, end: &str| if cfg!(windows) { format!("{stem}.{end}") } else { stem.to_string() };
    let put = |at: &str| {
        let at = data.path().join(at);
        fs::create_dir_all(at.parent().expect("a folder")).expect("made");
        fs::copy(&one.program, &at).expect("a program");
        at
    };
    let own = |at: &str| data.path().join(at);
    let mut places = Places {
        path: std::env::join_paths([own("a"), own("b")]).expect("a PATH"),
        home: own("home"),
        app_data: Some(own("roaming")),
        local_app_data: Some(own("local")),
    };
    assert_eq!(places.find("made-up-app", None), None);
    let far = put(&format!("home/.nvm/versions/node/v20/bin/{}", name("made-up-app", "cmd")));
    assert_eq!(places.find("made-up-app", None), Some(far));
    // Made in no order, so that the order they are found in is not the one they are looked through in.
    for version in ["v21", "v23", "v19", "v22", "v18"] {
        put(&format!("home/.nvm/versions/node/{version}/bin/{}", name("made-up-app", "cmd")));
    }
    let newest = own(&format!("home/.nvm/versions/node/v23/bin/{}", name("made-up-app", "cmd")));
    assert_eq!(places.find("made-up-app", None), Some(newest), "the newest node's");
    for at in ["local/Microsoft/WinGet/Links", "local/Programs/claude", "roaming/npm"] {
        let npm = put(&format!("{at}/{}", name("made-up-app", "cmd")));
        assert_eq!(places.find("made-up-app", None), Some(npm));
    }
    for at in
        ["home/.volta/bin", "home/.bun/bin", "home/.npm-global/bin", "home/.claude/local", "home/.local/bin", "b", "a"]
    {
        let here = put(&format!("{at}/{}", name("made-up-app", "cmd")));
        assert_eq!(places.find("made-up-app", None), Some(here), "{at}");
    }
    if cfg!(windows) {
        let exe = put("a/made-up-app.exe");
        assert_eq!(places.find("made-up-app", None), Some(exe), "a program before npm's own script");
    }
    let hint = one.program.display().to_string();
    assert_eq!(places.find("made-up-app", Some(&hint)), Some(one.program.clone()));
    // A hint that is gone, or a folder, is passed by.
    for not in [own("nowhere"), own("a")] {
        assert_ne!(places.find("made-up-app", Some(&not.display().to_string())), Some(not));
    }
    places.path = std::ffi::OsString::new();
    places.home = own("nobody");
    (places.app_data, places.local_app_data) = (None, None);
    assert_eq!(places.find("made-up-app", None), None);
    #[cfg(unix)]
    assert_eq!(places.find("env", None), Some("/usr/bin/env".into()), "the system's own folders");
}

#[cfg(unix)]
#[test]
fn a_file_nobody_may_run_is_no_program() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().expect("a folder");
    let file = folder.path().join("made-up-app");
    fs::write(&file, "#!/bin/sh\n").expect("written");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).expect("set");
    assert!(!find::runs(&file) && !find::runs(folder.path()));
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("set");
    assert!(find::runs(&file));
}

#[test]
fn this_computers_own_places_hold_its_path() {
    let here = Places::here(&Stop::new());
    let own = std::env::var_os("PATH").expect("a PATH");
    let all: Vec<_> = std::env::split_paths(&here.path).collect();
    assert!(std::env::split_paths(&own).filter(|p| !p.as_os_str().is_empty()).all(|p| all.contains(&p)));
    assert!(find::env("PATH").is_some() && find::env("NEUE_NO_SUCH_NAME").is_none());
}
