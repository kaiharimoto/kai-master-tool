//! One `cloudflared` for the Lounge's door and the operator's (`TunnelHolderTest`), and how a program is run as one: by a
//! stand-in that opens nothing. The real one is never run.

#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use neue_net::tunnel::{Ended, LOUNGE, Line, OPERATOR, Tunnel};

const UP: &str = "INF Registered tunnel connection connIndex=";
const DOWN: &str = "INF Unregistered tunnel connection connIndex=";

#[derive(Default)]
struct Runs {
    starts: Mutex<Vec<(String, Line, Ended)>>,
    stops: AtomicUsize,
}

impl Runs {
    fn starts(&self) -> usize {
        self.starts.lock().unwrap().len()
    }

    fn stops(&self) -> usize {
        self.stops.load(Ordering::SeqCst)
    }

    /// What the program started `n`th says.
    fn says(&self, n: usize, line: &str) {
        let told = Arc::clone(&self.starts.lock().unwrap()[n].1);
        told(line);
    }

    fn ends(&self, n: usize, code: i32) {
        let told = Arc::clone(&self.starts.lock().unwrap()[n].2);
        told(code);
    }
}

type Token = Arc<Mutex<Option<String>>>;

fn tunnel() -> (Arc<Runs>, Token, Tunnel) {
    let runs = Arc::new(Runs::default());
    let token = Arc::new(Mutex::new(Some("t".to_string())));
    let (mine, asked) = (Arc::clone(&runs), Arc::clone(&token));
    let start = move |token: &str, line: Line, ended: Ended| {
        if token == "bad" {
            return Err("it does not start".to_string());
        }
        mine.starts.lock().unwrap().push((token.to_string(), line, ended));
        let stopped = Arc::clone(&mine);
        let stop = move || {
            stopped.stops.fetch_add(1, Ordering::SeqCst);
        };
        Ok(Box::new(stop) as Box<dyn FnOnce() + Send>)
    };
    let tunnel = Tunnel::new(Box::new(start), Box::new(move || asked.lock().unwrap().clone()));
    (runs, token, tunnel)
}

type Heard = Arc<Mutex<Vec<String>>>;

/// A door that writes down what it hears.
fn door() -> (Heard, Line, Ended) {
    let heard = Heard::default();
    let (lines, ends) = (Arc::clone(&heard), Arc::clone(&heard));
    let line = move |said: &str| lines.lock().unwrap().push(said.to_string());
    let ended = move |code: i32| ends.lock().unwrap().push(format!("ended {code}"));
    (heard, Arc::new(line), Arc::new(ended))
}

fn took(heard: &Heard) -> Vec<String> {
    std::mem::take(&mut *heard.lock().unwrap())
}

#[test]
fn one_process_while_either_door_wants_it() {
    let (runs, _, tunnel) = tunnel();
    let ((lounge, a, b), (operator, c, d)) = (door(), door());
    tunnel.want(LOUNGE, &a, &b).unwrap();
    runs.says(0, &format!("{UP}0"));
    runs.says(0, &format!("{UP}2"));
    runs.says(0, &format!("{DOWN}0"));
    runs.says(0, "INF something else");
    tunnel.want(OPERATOR, &c, &d).unwrap();
    assert_eq!((runs.starts(), took(&operator)), (1, vec![format!("{UP}2")]), "it joins, and hears what is up");
    assert_eq!(took(&lounge).len(), 4);
    tunnel.release(LOUNGE);
    assert_eq!((runs.stops(), tunnel.runs(), tunnel.wanting()), (0, true, vec![OPERATOR.to_string()]));
    runs.says(0, "more");
    assert_eq!((took(&lounge), took(&operator)), (vec![], vec!["more".to_string()]));
    tunnel.release(OPERATOR);
    assert_eq!((runs.stops(), tunnel.runs()), (1, false));
    tunnel.release(OPERATOR);
    assert_eq!(runs.stops(), 1);
}

#[test]
fn turning_the_operator_off_leaves_friends_in() {
    let (runs, _, tunnel) = tunnel();
    let ((_, a, b), (lounge, c, d)) = (door(), door());
    tunnel.want(OPERATOR, &a, &b).unwrap();
    tunnel.want(LOUNGE, &c, &d).unwrap();
    tunnel.release(OPERATOR);
    assert_eq!((runs.stops(), tunnel.wanting()), (0, vec![LOUNGE.to_string()]));
    runs.says(0, "still here");
    assert_eq!(took(&lounge), ["still here"]);
}

#[test]
fn an_ended_process_starts_again_for_the_next_door_and_an_old_end_is_not_heard() {
    let (runs, _, tunnel) = tunnel();
    let ((lounge, a, b), (_, c, d)) = (door(), door());
    tunnel.want(LOUNGE, &a, &b).unwrap();
    runs.says(0, &format!("{UP}0"));
    runs.ends(0, 1);
    assert_eq!((tunnel.runs(), took(&lounge)), (false, vec![format!("{UP}0"), "ended 1".to_string()]));
    tunnel.want(OPERATOR, &c, &d).unwrap();
    assert_eq!((runs.starts(), took(&lounge)), (2, vec![]), "what was up before is not up now");
    runs.ends(0, 2);
    runs.says(0, "late");
    assert_eq!((tunnel.runs(), took(&lounge)), (true, vec![]));
}

#[test]
fn start_again_starts_one_new_process_for_both_doors_with_the_new_token() {
    let (runs, token, tunnel) = tunnel();
    let ((heard, a, b), (_, c, d)) = (door(), door());
    tunnel.restart().unwrap();
    assert_eq!(runs.starts(), 0, "nobody wants it");
    tunnel.want(OPERATOR, &a, &b).unwrap();
    tunnel.want(LOUNGE, &c, &d).unwrap();
    *token.lock().unwrap() = Some("new".into());
    tunnel.restart().unwrap();
    let tokens: Vec<String> = runs.starts.lock().unwrap().iter().map(|s| s.0.clone()).collect();
    assert_eq!((tokens, runs.stops()), (vec!["t".to_string(), "new".to_string()], 1));
    assert_eq!(tunnel.wanting(), [OPERATOR, LOUNGE]);
    runs.says(1, "hello");
    assert_eq!(took(&heard), ["hello"]);
    drop(tunnel);
    assert_eq!(runs.stops(), 2, "it does not outlive the app");
}

#[test]
fn no_token_says_so_and_neither_does_one_that_will_not_start() {
    let (runs, token, tunnel) = tunnel();
    let (_, a, b) = door();
    *token.lock().unwrap() = None;
    assert!(tunnel.want(LOUNGE, &a, &b).unwrap_err().starts_with("No tunnel token yet"));
    *token.lock().unwrap() = Some("bad".into());
    assert_eq!(tunnel.restart().unwrap_err(), "it does not start");
    assert!(!tunnel.runs());
    *token.lock().unwrap() = Some("good".into());
    tunnel.restart().unwrap();
    assert_eq!(runs.starts(), 1);
}

#[cfg(unix)]
mod a_program {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::sync::OnceLock;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::{Ended, LOUNGE, Line, Tunnel};
    use neue_net::tunnel::{self, Left};
    use std::sync::Arc;

    /// Nothing is kept of the ones before.
    struct Nothing;

    impl Left for Nothing {
        fn began(&self, _: u32) {}
        fn end(&self) -> bool {
            false
        }
    }

    fn running(find: fn() -> Option<PathBuf>) -> tunnel::Start {
        tunnel::running(find, Nothing)
    }

    /// What is asked of [`Left`], in its order.
    struct Asked(Sender<String>);

    impl Left for Asked {
        fn began(&self, pid: u32) {
            self.0.send(format!("began {pid}")).unwrap();
        }
        fn end(&self) -> bool {
            self.0.send("ends what was left".into()).unwrap();
            true
        }
    }

    /// A script in `cloudflared`'s place: it says what it was given, a line too long, and then what its token asks of it.
    #[allow(clippy::unnecessary_wraps)] // As `cloudflared` is looked for.
    fn stand_in() -> Option<PathBuf> {
        static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
        let made = PROGRAM.get_or_init(|| {
            let file = std::env::temp_dir().join(format!("neue-stand-in-{}", std::process::id()));
            let script = "#!/bin/sh\necho \"args $*\"\necho \"token $TUNNEL_TOKEN\" >&2\nhead -c 100000 /dev/zero | tr '\\0' x\necho\necho \"pid $$\"\necho after\n\
                          [ \"$TUNNEL_TOKEN\" = waits ] && exec sleep 600\nexit 7\n";
            // By another process: a file this one holds open to write as another test starts a program cannot be run then.
            let written = Command::new("sh").args(["-c", "printf '%s' \"$1\" > \"$0\""]).arg(&file).arg(script).status();
            assert!(written.unwrap().success());
            fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
            file
        });
        Some(made.clone())
    }

    fn started(token: &'static str) -> (Tunnel, Receiver<String>) {
        let tunnel = Tunnel::new(running(stand_in), Box::new(move || Some(token.into())));
        let (tells, told) = channel();
        let ends = tells.clone();
        let line: Line = Arc::new(move |said| drop(tells.send(said.to_string())));
        let ended: Ended = Arc::new(move |code| drop(ends.send(format!("ended {code}"))));
        tunnel.want(LOUNGE, &line, &ended).unwrap();
        (tunnel, told)
    }

    fn next(told: &Receiver<String>) -> String {
        told.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    #[test]
    fn it_is_given_its_token_in_its_environment_and_its_lines_and_end_are_heard() {
        let (tunnel, told) = started("ends");
        assert_eq!(next(&told), "args tunnel --no-autoupdate run", "the token is on no command line");
        assert_eq!(next(&told), "token ends");
        assert_eq!(next(&told).len(), 8 * 1024, "no line is read without end");
        assert_eq!([next(&told).starts_with("pid "), next(&told) == "after", next(&told) == "ended 7"], [true; 3]);
        assert!(!tunnel.runs());
    }

    #[test]
    fn it_is_ended_when_nobody_wants_it() {
        let (tunnel, told) = started("waits");
        let pid = loop {
            if let Some(pid) = next(&told).strip_prefix("pid ") {
                break pid.to_string();
            }
        };
        let lives = || Command::new("kill").args(["-0", &pid]).stderr(Stdio::null()).status().unwrap().success();
        assert!(lives());
        tunnel.release(LOUNGE);
        assert!(!tunnel.runs());
        let until = Instant::now() + Duration::from_secs(10);
        while lives() {
            assert!(Instant::now() < until, "it is ended, and waited for");
            thread::sleep(Duration::from_millis(20));
        }
        assert!(!told.try_iter().any(|said| said.starts_with("ended")), "its end is nobody's news");
    }

    #[test]
    fn one_that_was_left_is_ended_first_and_the_new_one_written_down() {
        let (tells, told) = channel();
        let tunnel = Tunnel::new(tunnel::running(stand_in, Asked(tells)), Box::new(|| Some("waits".into())));
        let (says, said) = channel();
        let line: Line = Arc::new(move |words| drop(says.send(words.to_string())));
        tunnel.want(LOUNGE, &line, &(Arc::new(|_| {}) as Ended)).unwrap();
        let pid = loop {
            if let Some(pid) = next(&said).strip_prefix("pid ") {
                break pid.to_string();
            }
        };
        assert_eq!([next(&told), next(&told)], ["ends what was left".to_string(), format!("began {pid}")]);
    }

    #[test]
    fn a_program_that_is_not_there_is_said() {
        let nowhere = Tunnel::new(running(|| None), Box::new(|| Some("t".into())));
        let (line, ended): (Line, Ended) = (Arc::new(|_| {}), Arc::new(|_| {}));
        let why = nowhere.want(LOUNGE, &line, &ended).unwrap_err();
        assert!(why.starts_with("cloudflared is not installed"), "{why}");
        let wrong = Tunnel::new(running(|| Some("/nowhere/at/all".into())), Box::new(|| Some("made-up".into())));
        let why = wrong.want(LOUNGE, &line, &ended).unwrap_err();
        assert!(why.starts_with("cloudflared could not start") && !why.contains("made-up"), "{why}");
    }
}
