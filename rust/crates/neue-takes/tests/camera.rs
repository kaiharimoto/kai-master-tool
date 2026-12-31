//! A camera that works, stalls, is pulled out and fills the disk, over made-up ones and over a made-up program.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::io::{BufReader, Cursor};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_core::present::record::encoder_pick;
use neue_takes::camera::{Camera, Moment, Next, Source, Woken};
use neue_takes::frames::Reader;
use neue_takes::program::{camera_arguments, next_picture};
use quick::quick;

/// A camera whose pictures the test hands it.
fn hand() -> (Sender<Next>, Source) {
    let (to, from): (Sender<Next>, Receiver<Next>) = channel();
    let source = move || match from.recv_timeout(Duration::from_millis(5)) {
        Ok(next) => next,
        Err(RecvTimeoutError::Timeout) => Next::Waiting,
        Err(RecvTimeoutError::Disconnected) => Next::Gone("it was pulled out".into()),
    };
    (to, Box::new(source))
}

fn quiet() -> Woken {
    Arc::new(|| {})
}

fn until(what: &str, done: impl Fn() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < Duration::from_mins(1), "never: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A take's clock the test sets: none below nothing, as when it is paused.
fn clock() -> (Arc<AtomicI64>, Moment) {
    let now = Arc::new(AtomicI64::new(0));
    let own = Arc::clone(&now);
    (now, Box::new(move || Some(own.load(Ordering::SeqCst)).filter(|at| *at >= 0)))
}

#[test]
fn each_picture_is_shown_and_told_of_and_kept_only_while_a_take_records() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.frames");
    let (hand, source) = hand();
    let told = Arc::new(AtomicUsize::new(0));
    let own = Arc::clone(&told);
    let camera = Camera::new(
        "Made-up eye",
        source,
        Arc::new(move || {
            own.fetch_add(1, Ordering::SeqCst);
        }),
    )
    .expect("open");
    assert!(camera.picture().is_none() && camera.name() == "Made-up eye");
    let (now, moment) = clock();
    let mut moment = Some(moment);
    // Before the take, at its start, paused, carried on, and after it.
    for (n, at) in [(1_u8, None), (2, Some(0)), (3, Some(-1)), (4, Some(40)), (5, Some(-2))] {
        match at {
            Some(0) => camera.record(&path, moment.take().expect("once")).expect("begun"),
            Some(-2) => camera.stop_recording(),
            _ => {}
        }
        now.store(at.unwrap_or(0), Ordering::SeqCst);
        hand.send(Next::Picture(vec![n])).expect("sent");
        until("the picture", || camera.picture().is_some_and(|it| it.number == u64::from(n)));
        assert_eq!(*camera.picture().expect("it").jpeg, [n]);
    }
    until("told of each", || told.load(Ordering::SeqCst) == 5);
    assert!(!camera.recording() && camera.error().is_none());
    let mut reader = Reader::open(&path).expect("whole though the camera is open");
    assert_eq!(reader.entries().iter().map(|entry| entry.at).collect::<Vec<_>>(), [0, 40]);
    assert_eq!((reader.read(0).expect("one"), reader.read(1).expect("two")), (vec![2], vec![4]));
}

#[test]
fn one_that_stalls_is_said_until_it_sends_again() {
    let (hand, source) = hand();
    let camera = Camera::stalling("Eye", source, quiet(), Duration::from_millis(60)).expect("open");
    until("it stalls", || camera.error().is_some());
    assert_eq!(camera.error().as_deref(), Some("The camera sends no picture."));
    hand.send(Next::Picture(vec![1])).expect("sent");
    until("it is back", || camera.picture().is_some() && camera.error().is_none());
}

#[test]
fn one_that_goes_on_sending_never_stalls() {
    let (hand, source) = hand();
    let camera = Camera::stalling("Eye", source, quiet(), Duration::from_millis(400)).expect("open");
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(1) {
        hand.send(Next::Picture(vec![1])).expect("sent");
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(camera.error(), None, "after {:?}", began.elapsed());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_disk_that_fills_at_the_file_s_end_is_said() {
    let (hand, source) = hand();
    let camera = Camera::new("Eye", source, quiet()).expect("open");
    camera.record(std::path::Path::new("/dev/full"), clock().1).expect("begun");
    // Little enough to be kept in memory until the file is closed.
    hand.send(Next::Picture(vec![1; 10])).expect("sent");
    until("the picture", || camera.picture().is_some());
    assert!(camera.error().is_none());
    camera.stop_recording();
    assert!(camera.error().expect("said").starts_with("The camera's file: "));
}

#[test]
fn one_pulled_out_is_said_and_what_was_recorded_is_whole() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.frames");
    let (hand, source) = hand();
    let camera = Camera::new("Eye", source, quiet()).expect("open");
    camera.record(&path, clock().1).expect("begun");
    hand.send(Next::Picture(vec![7])).expect("sent");
    drop(hand);
    until("it is gone", || camera.error().is_some());
    assert_eq!(camera.error().as_deref(), Some("The camera stopped: it was pulled out"));
    assert_eq!(*camera.picture().expect("its last stays").jpeg, [7]);
    camera.stop_recording();
    assert_eq!(Reader::open(&path).expect("whole").entries().len(), 1);
}

#[test]
fn it_is_let_go_of_when_it_is_closed_whatever_it_is_doing() {
    quick(Duration::from_secs(1), closed);
}

/// How long closing one took.
fn closed() -> Duration {
    struct Device(Arc<Mutex<bool>>);
    impl Drop for Device {
        fn drop(&mut self) {
            *self.0.lock().expect("free") = true;
        }
    }
    let free = Arc::new(Mutex::new(false));
    let device = Device(Arc::clone(&free));
    let (_hand, mut source) = hand();
    let camera = Camera::new("Eye", Box::new(move || (source(), &device).0), quiet()).expect("open");
    assert!(!*free.lock().expect("held"));
    let began = Instant::now();
    drop(camera);
    let took = began.elapsed();
    assert!(*free.lock().expect("free"));
    took
}

#[cfg(target_os = "linux")]
#[test]
fn a_full_disk_ends_the_file_and_not_the_camera() {
    let (hand, source) = hand();
    let camera = Camera::new("Eye", source, quiet()).expect("open");
    camera.record(std::path::Path::new("/dev/full"), clock().1).expect("begun");
    // Past what is kept in memory, so the disk is asked.
    hand.send(Next::Picture(vec![1; 200_000])).expect("sent");
    until("it is said", || camera.error().is_some());
    assert!(camera.error().expect("said").starts_with("The camera's file: ") && !camera.recording());
    hand.send(Next::Picture(vec![2])).expect("sent");
    until("the next picture", || camera.picture().is_some_and(|it| it.number == 2));
}

#[test]
fn pictures_are_parted_by_their_lengths_and_never_by_what_is_in_them() {
    // A picture may hold the very words that part one from the next.
    let tricky = b"\xFF\xD8\r\n--ffmpeg\r\nContent-length: 3\r\n\r\n\xFF\xD9";
    let mut stream = Vec::new();
    for picture in [&tricky[..], b"\xFF\xD8", b""] {
        let head = format!("--ffmpeg\r\nContent-type: image/jpeg\r\nContent-length: {}\r\n\r\n", picture.len());
        stream.extend([head.as_bytes(), picture, b"\r\n"].concat());
    }
    stream.extend(b"--ffmpeg\r\n");
    let mut from = BufReader::with_capacity(7, Cursor::new(stream.clone()));
    let mut next = || next_picture(&mut from).expect("read");
    assert_eq!([next(), next(), next(), next()], [Some(tricky.to_vec()), Some(vec![0xFF, 0xD8]), Some(vec![]), None]);
    let of = |bytes: &[u8]| next_picture(&mut Cursor::new(bytes.to_vec()));
    assert!(of(&stream[..90]).is_err(), "cut short");
    assert!(of(b"--ffmpeg\r\nContent-length: 99999999999\r\n\r\n").is_err(), "larger than any");
    assert_eq!(of(b"").expect("nothing"), None);
}

#[test]
fn each_system_is_asked_for_its_camera_its_own_way() {
    let said = |os, input, asks: &[&'static str]| camera_arguments(os, input, asks).join(" ");
    let ends = "-an -fps_mode passthrough -c:v mjpeg -q:v 3 -pix_fmt yuvj420p -flush_packets 1 -f mpjpeg pipe:1";
    let sized = ["-video_size", "1280x720", "-framerate", "30"];
    assert_eq!(
        said(encoder_pick::WINDOWS, "video=Made-up eye", &sized),
        format!(
            "-loglevel error -fflags nobuffer -f dshow -video_size 1280x720 -framerate 30 -i video=Made-up eye {ends}"
        )
    );
    assert!(
        said(encoder_pick::MAC, "0:none", &[])
            .starts_with("-loglevel error -fflags nobuffer -f avfoundation -i 0:none ")
    );
    assert!(said(encoder_pick::LINUX, "/dev/video0", &[]).contains("-f video4linux2 -i /dev/video0 "));
}

/// A made-up program: a shell's few lines in its place.
#[cfg(unix)]
mod made_up {
    use neue_takes::program::Program;

    use super::*;

    fn program(lines: &str) -> (tempfile::TempDir, Program) {
        let dir = tempfile::tempdir().expect("a folder");
        assert!(Program::at(dir.path()).is_none());
        // A process of its own writes it: were it open in this one, another test's child would hold it, and what is held open
        // for writing cannot be run.
        let lines = format!("#!/bin/sh\necho \"$*\" >> \"{}/asked\"\n{lines}\n", dir.path().display());
        let mut shell = std::process::Command::new("sh");
        shell
            .args(["-c", "printf %s \"$1\" > \"$2/ffmpeg\" && chmod 755 \"$2/ffmpeg\"", "sh"])
            .arg(lines)
            .arg(dir.path());
        assert!(shell.status().expect("a shell").success());
        let program = Program::at(dir.path()).expect("there now");
        (dir, program)
    }

    fn asked(dir: &tempfile::TempDir) -> Vec<String> {
        let all = std::fs::read_to_string(dir.path().join("asked")).expect("it was asked");
        all.lines().map(str::to_string).collect()
    }

    const PICTURE: &str = r"printf -- '--ffmpeg\r\nContent-type: image/jpeg\r\nContent-length: 3\r\n\r\nabc\r\n'";

    #[test]
    fn a_camera_that_refuses_a_size_is_asked_for_less() {
        quick(Duration::from_secs(5), || {
            let lines = format!(
                "case \"$*\" in *video_size*) echo '[in#0 @ 0x5] No such size' >&2; exit 1;; esac\n{PICTURE}\nexec sleep 30"
            );
            let (dir, program) = program(&lines);
            let mut source = program.camera(encoder_pick::LINUX, "/dev/video0", &|| true).expect("open");
            assert_eq!(source(), Next::Picture(b"abc".to_vec()));
            assert_eq!(source(), Next::Waiting);
            let asked = asked(&dir);
            assert!(
                asked.len() == 2 && asked[1].contains("-framerate 30") && !asked[1].contains("video_size"),
                "{asked:?}"
            );
            let began = Instant::now();
            drop(source);
            began.elapsed()
        });
    }

    /// A camera takes a second or so to give its first picture, and is asked once.
    #[test]
    fn one_that_is_slow_to_open_is_waited_for() {
        let (dir, program) = program(&format!("sleep 0.6\n{PICTURE}\nexec sleep 30"));
        let mut source = program.camera(encoder_pick::LINUX, "/dev/video0", &|| true).expect("open");
        assert_eq!((source(), asked(&dir).len()), (Next::Picture(b"abc".to_vec()), 1));
    }

    #[test]
    fn linux_is_asked_for_its_cameras_itself() {
        let (dir, program) = program("exit 0");
        assert!(program.cameras(encoder_pick::LINUX, &|| true).is_ok());
        assert!(!dir.path().join("asked").exists(), "the program knows none there");
    }

    #[test]
    fn one_that_never_opens_says_why_and_one_that_ends_says_so() {
        let (dir, refuses) =
            program("echo '[in#0 @ 0x5] Cannot open it: busy' >&2; echo 'Error opening input files' >&2; exit 1");
        let why = refuses.camera(encoder_pick::LINUX, "/dev/video0", &|| true).err();
        assert_eq!((why.as_deref(), asked(&dir).len()), (Some("Cannot open it: busy"), 3));
        let (_dir, ends) = program(&format!("{PICTURE}\necho 'No such device' >&2"));
        let mut source = ends.camera(encoder_pick::LINUX, "/dev/video0", &|| true).expect("open");
        assert_eq!(source(), Next::Picture(b"abc".to_vec()));
        let next = std::iter::repeat_with(&mut source).find(|next| *next != Next::Waiting);
        assert_eq!(next, Some(Next::Gone("No such device".into())));
    }

    #[test]
    fn only_the_apps_own_is_run_never_one_found_by_its_name() {
        for folder in ["", ".", "ffmpeg", "../"] {
            assert!(Program::at(std::path::Path::new(folder)).is_none(), "{folder:?}");
        }
        // One there by a path that is not whole is not taken either.
        let (dir, _) = program("exit 0");
        let here = std::env::current_dir().expect("here");
        let up: std::path::PathBuf = here.components().skip(1).map(|_| "..").collect();
        let round = up.join(dir.path().strip_prefix("/").expect("a whole path"));
        assert!(round.join("ffmpeg").is_file() && Program::at(&round).is_none());
    }

    #[test]
    fn one_no_longer_wanted_is_not_waited_for() {
        quick(Duration::from_secs(4), || {
            let (_dir, program) = program("exec sleep 30");
            let began = Instant::now();
            let wanted = || began.elapsed() < Duration::from_millis(100);
            assert!(program.camera(encoder_pick::LINUX, "/dev/video0", &wanted).is_err());
            assert!(program.cameras(encoder_pick::MAC, &wanted).is_err());
            began.elapsed()
        });
    }

    #[test]
    fn the_cameras_are_read_off_what_it_prints_though_it_ends_badly() {
        let lines = r#"echo '[dshow @ 000001] "Made-up eye" (video)' >&2
echo '[dshow @ 000001]   Alternative name "@device_pnp_1"' >&2
echo '[dshow @ 000001] "Made-up ear" (audio)' >&2
exit 1"#;
        let (dir, program) = program(lines);
        let cameras = program.cameras(encoder_pick::WINDOWS, &|| true).expect("listed");
        let cameras: Vec<_> = cameras.iter().map(|it| (it.name.as_str(), it.input.as_str())).collect();
        assert_eq!(cameras, [("Made-up eye", "video=Made-up eye")]);
        assert_eq!(asked(&dir), ["-hide_banner -nostdin -f dshow -list_devices true -i dummy"]);
    }
}
