//! A camera that works, stalls, is pulled out and fills the disk, over made-up ones and over a made-up program.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::io::{BufReader, Cursor};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_core::present::record::encoder_pick;
use neue_takes::camera::{Camera, InTime, Moment, Next, Source, Woken};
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
    let ends = "-an -fps_mode passthrough -vf settb=1/1000,metadata=mode=add:key=at:value=1,metadata=mode=print:file=pipe\\\\:2:direct=1 -c:v mjpeg -q:v 3 -pix_fmt yuvj420p -flush_packets 1 -f mpjpeg pipe:1";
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

/// How late each picture is said to be: taken a thirtieth of a second apart by a clock that began anywhere, each `(taken, came)`.
fn late(pictures: &[(i64, i64)]) -> Vec<i64> {
    let mut in_time = InTime::default();
    pictures.iter().map(|(taken, came)| in_time.late(*taken, *came)).collect()
}

/// A machine that stands still for a quarter of a second has the pictures of it at once after it, each at its own moment.
#[test]
fn pictures_held_up_are_as_late_as_the_machine_stood_still() {
    const BEGAN: i64 = 987_654_321;
    let taken = |n: i64| BEGAN + n * 100 / 3;
    let own: Vec<_> =
        (0..30).map(|n| (taken(n), 40 + n * 100 / 3 + if (10..18).contains(&n) { 0 } else { n % 3 })).collect();
    let mut held = own.clone();
    for one in &mut held[10..18] {
        one.1 = own[17].1;
    }
    let late = late(&held);
    assert!(late[..10].iter().chain(&late[18..]).all(|ms| (0..=3).contains(ms)), "{late:?}");
    let true_to = |n: usize| (held[n].1 - late[n] - 40) - (held[n].0 - BEGAN);
    assert!((0..30).all(|n| (0..=3).contains(&true_to(n))), "{late:?}");
    assert_eq!((late[10], late[17]), (233, 0));
}

/// A camera's clock that runs a little slow never makes a picture seem later and later, and one that is set begins anew.
#[test]
fn a_cameras_clock_may_drift_and_be_set() {
    // Two hundred parts in a million, for an hour: seven tenths of a second by its end.
    let slow: Vec<_> = (0..3_600 * 30).map(|n| (n * 100 / 3 * 9_998 / 10_000, n * 100 / 3)).collect();
    assert!(late(&slow).into_iter().all(|ms| (0..=4).contains(&ms)));
    let quick: Vec<_> = (0..3_600 * 30).map(|n| (n * 100 / 3 * 10_002 / 10_000, n * 100 / 3)).collect();
    assert!(late(&quick).into_iter().all(|ms| (0..=2).contains(&ms)));
    assert_eq!(late(&[(0, 10), (33, 43), (-9_000_000, 76), (-8_999_967, 110)]), [0, 0, 0, 1]);
    assert_eq!(late(&[(0, 10), (9_000_000, 43), (9_000_033, 76)]), [0, 0, 0]);
    assert_eq!(
        late(&[(i64::MIN, i64::MAX), (i64::MAX, 0), (0, 0)]).len(),
        3,
        "a clock that says anything ends nothing"
    );
}

#[test]
fn a_take_keeps_every_picture_of_a_moment_the_machine_stood_still() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.frames");
    let (hand, source) = hand();
    let camera = Camera::new("Made-up eye", source, quiet()).expect("open");
    let number = |camera: &Camera| camera.picture().map_or(0, |picture| picture.number);
    hand.send(Next::Taken(vec![0], 1_000_000)).expect("sent");
    until("the first", || number(&camera) == 1);
    let first = Instant::now();
    // The take's clock goes on with the machine's, as the app's does: whenever the machine stands still, it does for both.
    let began = Instant::now();
    camera.record(&path, Box::new(move || i64::try_from(began.elapsed().as_millis()).ok())).expect("begun");
    std::thread::sleep(Duration::from_secs(1));
    // By its clock they were taken a thirtieth of a second apart, the last of them now.
    let last = 1_000_000 + i64::try_from(first.elapsed().as_millis()).expect("a while");
    for n in 0..6 {
        hand.send(Next::Taken(vec![n + 1], last - i64::from(5 - n) * 34)).expect("sent");
    }
    until("all", || number(&camera) == 7);
    camera.stop_recording();
    let kept: Vec<i64> = Reader::open(&path).expect("whole").entries().iter().map(|entry| entry.at).collect();
    assert_eq!(kept.len(), 6, "{kept:?}");
    assert!(kept.windows(2).all(|two| (30..=38).contains(&(two[1] - two[0]))), "{kept:?}");
}

/// It comes once the take is under way, held up on its way from before there was one.
#[test]
fn a_picture_taken_before_the_take_began_is_none_of_it() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.frames");
    let (hand, source) = hand();
    let camera = Camera::new("Made-up eye", source, quiet()).expect("open");
    let shown = |n: u64| until("the picture", || camera.picture().is_some_and(|it| it.number == n));
    hand.send(Next::Taken(vec![0], 1_000_000)).expect("sent");
    shown(1);
    // A hundredth of a second and a half after the first the take begins, and that one's picture comes in it, however late.
    let first = Instant::now();
    std::thread::sleep(Duration::from_millis(15));
    let began = Instant::now();
    camera.record(&path, Box::new(move || i64::try_from(began.elapsed().as_millis()).ok())).expect("begun");
    std::thread::sleep(Duration::from_millis(100));
    hand.send(Next::Taken(vec![1], 1_000_000)).expect("sent");
    shown(2);
    let since = i64::try_from(first.elapsed().as_millis()).expect("a while");
    hand.send(Next::Taken(vec![2], 1_000_000 + since)).expect("sent");
    shown(3);
    camera.stop_recording();
    let kept = Reader::open(&path).expect("whole").entries().iter().map(|entry| entry.at).collect::<Vec<_>>();
    assert!(kept.len() == 1 && kept[0] > 60, "{kept:?}");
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

    /// The program says each picture's time beside it, among what goes wrong, and only what goes wrong is told.
    #[test]
    fn a_picture_comes_with_its_own_time() {
        let said =
            |n: i64, at: i64| format!("printf 'frame:{n}    pts:{at}       pts_time:0.1\\nat=1\\n' >&2\n{PICTURE}");
        // The third says none.
        let lines = [said(0, 7), said(1, 40), PICTURE.to_string(), "echo 'No such device' >&2".into()].join("\n");
        let (_dir, program) = program(&lines);
        let mut source = program.camera(encoder_pick::LINUX, "/dev/video0", &|| true).expect("open");
        let abc = || b"abc".to_vec();
        assert_eq!(
            [source(), source(), source()],
            [Next::Taken(abc(), 7), Next::Taken(abc(), 40), Next::Picture(abc())]
        );
        let next = std::iter::repeat_with(&mut source).find(|next| *next != Next::Waiting);
        assert_eq!(next, Some(Next::Gone("No such device".into())));
    }

    /// A camera takes a second or so to give its first picture, and is asked once.
    #[test]
    fn one_that_is_slow_to_open_is_waited_for() {
        let (dir, program) = program(&format!("sleep 0.6\n{PICTURE}\nexec sleep 30"));
        let mut source = program.camera(encoder_pick::LINUX, "/dev/video0", &|| true).expect("open");
        assert_eq!((source(), asked(&dir).len()), (Next::Picture(b"abc".to_vec()), 1));
    }

    /// And one that takes longer than cameras do is asked no second time; whoever wants it no more waits no longer (B1606).
    #[test]
    fn one_that_takes_its_time_is_not_asked_again() {
        let (dir, program) = program(&format!("sleep 6\n{PICTURE}\nexec sleep 30"));
        let mut source = program.camera(encoder_pick::LINUX, "/dev/video0", &|| true).expect("open");
        assert_eq!((source(), asked(&dir).len()), (Next::Picture(b"abc".to_vec()), 1));
        quick(Duration::from_secs(5), || {
            let began = Instant::now();
            let given =
                program.camera(encoder_pick::LINUX, "/dev/video0", &|| began.elapsed() < Duration::from_millis(200));
            assert!(given.is_err());
            began.elapsed()
        });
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

/// The first picture of a new stretch may be one that was held up: what the last stretch knew still says so.
#[test]
fn a_picture_held_up_as_a_stretch_begins_is_still_late() {
    let mut pictures: Vec<_> = (0..155).map(|n| (n * 100 / 3, n * 100 / 3 + 40)).collect();
    pictures[150].1 += 200;
    let late = late(&pictures);
    assert_eq!((late[149], late[150], late[151]), (0, 200, 0));
}

#[test]
fn a_take_that_ended_keeps_no_picture_put_past_its_end() {
    let dir = tempfile::tempdir().expect("a folder");
    let (path, other) = (dir.path().join("camera.frames"), dir.path().join("other.frames"));
    let (hand, source) = hand();
    let camera = Camera::new("Made-up eye", source, quiet()).expect("open");
    for (path, end, kept) in [(&path, 1_010, 1), (&other, 1_040, 2)] {
        let (now, moment) = clock();
        now.store(1_000, Ordering::SeqCst);
        camera.record(path, moment).expect("begun");
        let before = camera.picture().map_or(0, |it| it.number);
        // Two at a time: the second is put into the place after the first's.
        for n in 1..=2 {
            hand.send(Next::Picture(vec![n])).expect("sent");
        }
        until("both", || camera.picture().is_some_and(|it| it.number == before + 2));
        camera.stop_recording_at(end);
        assert_eq!(Reader::open(path).expect("whole").entries().len(), kept, "ended at {end}");
    }
}

#[test]
fn somebody_is_told_once_of_what_a_camera_does() {
    let told = Arc::new(AtomicUsize::new(0));
    let (own, times) = (Arc::clone(&told), || told.load(Ordering::SeqCst));
    let (hand, source) = hand();
    let woken: Woken = Arc::new(move || {
        own.fetch_add(1, Ordering::SeqCst);
    });
    let camera = Camera::stalling("Eye", source, woken, Duration::from_millis(50)).expect("open");
    until("it sends nothing", || camera.error().is_some());
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(times(), 1, "that it sends nothing is told once");
    hand.send(Next::Stalls("another app has it".into())).expect("sent");
    until("told", || times() == 2);
    assert_eq!(camera.error().as_deref(), Some("another app has it"));
    drop(hand);
    until("told", || times() == 3);
}
