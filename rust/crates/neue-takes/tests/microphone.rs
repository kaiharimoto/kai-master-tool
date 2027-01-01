//! A take's sound: in step with its clock for an hour, whatever the device's own clock does, and kept through its faults.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use neue_takes::microphone::{Ear, Heard, InStep, Microphone, silent};
use neue_takes::sound::Reader;

/// How far, in ms, the sound is from the clock at the furthest, in its first five seconds and after them, over `minutes`: a
/// device whose clock runs `parts` in a million fast, whose pieces of ten samples come up to `late` ms late, and which loses what
/// `lost` says is lost. Each sample says when it was heard.
fn furthest(parts: i64, late: i64, minutes: i64, lost: impl Fn(i64) -> bool) -> (i64, i64) {
    const RATE: i64 = 1_000;
    let mut step = InStep::new(RATE as u32);
    let (mut written, mut worst, mut heard) = (0_i64, (0_i64, 0_i64), 0_i64);
    let mut dice = 7_u64;
    // The moment a sample is heard, by the take's clock.
    let when = |sample: i64| sample * 1_000_000 / (1_000_000 + parts);
    while when(heard) < minutes * 60_000 {
        let piece: Vec<i16> = (heard..heard + 10).map(|sample| (when(sample) % 30_000) as i16 + 1).collect();
        heard += 10;
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let at = when(heard) + (dice >> 33) as i64 % (late + 1);
        if lost(at) {
            continue;
        }
        for sample in step.push(&piece, at) {
            let stands = written * 1_000 / RATE;
            written += 1;
            // Silence says nothing; and that some was lost is known within a quarter of a second.
            if sample > 0 && !(0..=250).any(|ago| lost(at - ago)) {
                let apart = (stands - i64::from(sample - 1)).rem_euclid(30_000);
                let apart = apart.min(30_000 - apart);
                let worst = if at < 5_000 { &mut worst.0 } else { &mut worst.1 };
                *worst = apart.max(*worst);
            }
        }
    }
    worst
}

/// A frame at 60 a second, in ms.
const FRAME: i64 = 16;

#[test]
fn an_hour_of_sound_is_never_a_frame_from_the_picture() {
    std::thread::scope(|all| {
        for (parts, late) in [(0, 30), (-100, 0), (200, 30), (-200, 30)] {
            all.spawn(move || {
                let (first, after) = furthest(parts, late, 60, |_| false);
                assert!(after < FRAME, "{parts} parts in a million, {late} ms late: {after} ms apart");
                // Its first piece may be a late one, and that is made up for in its first seconds.
                assert!(first <= late + 1, "{parts} parts in a million, {late} ms late: {first} ms apart at first");
            });
        }
    });
}

#[test]
fn what_a_device_loses_is_silence_and_the_rest_is_where_it_was() {
    // Two seconds gone, a minute in.
    let (_, worst) = furthest(50, 10, 3, |at| (60_000..62_000).contains(&at));
    assert!(worst < FRAME, "{worst} ms apart");
}

#[test]
fn a_piece_that_is_only_late_is_not_taken_for_a_loss() {
    let mut step = InStep::new(1_000);
    let given: usize = (1..=400_i64)
        .map(|n| {
            // Half a second in which nothing came, and then all of it at once.
            let at = if (100..150).contains(&n) { 1_500 } else { n * 10 };
            step.push(&[1; 10], at).len()
        })
        .sum();
    assert_eq!(given, 4_000);
}

#[test]
fn a_piece_that_is_in_step_is_written_as_it_was_heard() {
    let mut step = InStep::new(1_000);
    let piece: Vec<i16> = (0..100).collect();
    // The take was 30 ms old before its first sound.
    let first = step.push(&piece, 130);
    assert_eq!((&first[..30], &first[30..]), (&[0; 30][..], &piece[..]));
    for at in (230..5_000).step_by(100) {
        assert_eq!(step.push(&piece, at), piece, "at {at}");
    }
}

fn hand() -> (Sender<Heard>, Ear) {
    let (to, from) = channel();
    let ear = move || match from.recv_timeout(Duration::from_millis(5)) {
        Ok(heard) => heard,
        Err(RecvTimeoutError::Timeout) => Heard::Waiting,
        Err(RecvTimeoutError::Disconnected) => Heard::Gone("it was pulled out".into()),
    };
    (to, Box::new(ear))
}

fn until(what: &str, done: impl Fn() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < Duration::from_mins(1), "never: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn it_is_heard_and_kept_only_while_a_take_records_and_is_not_paused() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("audio.wav");
    let (hand, ear) = hand();
    let microphone = Microphone::new(ear, Arc::new(|| {})).expect("begun");
    assert!(microphone.record(&path, Box::new(|| Some(0))).is_err() && !path.exists(), "it is not open yet");
    hand.send(Heard::Open(1_000)).expect("sent");
    until("open", || microphone.open());
    let now = Arc::new(AtomicI64::new(0));
    let clock = Arc::clone(&now);
    let say = |level: i16, at: i64| {
        now.store(at, Ordering::SeqCst);
        hand.send(Heard::Samples(vec![level; 10])).expect("sent");
        let wanted = (f32::from(level) / 32_768.0 * 4.0).min(1.0);
        until("its level", || (microphone.level() - wanted).abs() < 0.001);
    };
    // Before the take, in it, paused, carried on, and after it.
    say(100, 0);
    let moment = move || Some(clock.load(Ordering::SeqCst)).filter(|at| *at >= 0);
    microphone.record(&path, Box::new(moment)).expect("begun");
    say(200, 10);
    say(300, -1);
    say(20_000, 20);
    microphone.stop_recording();
    say(500, 30);
    assert!(!microphone.recording() && microphone.error().is_none());
    let mut kept = Reader::open(&path).expect("read").expect("a WAV");
    assert_eq!(kept.rate(), 1_000);
    let sound = kept.take(30).expect("all of it");
    assert_eq!((&sound[..10], &sound[10..20], &sound[20..]), (&[200; 10][..], &[20_000; 10][..], &[0; 10][..]));
}

#[test]
fn one_pulled_out_is_said_and_what_it_heard_is_whole() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("audio.wav");
    let (hand, ear) = hand();
    let microphone = Microphone::new(ear, Arc::new(|| {})).expect("begun");
    hand.send(Heard::Open(1_000)).expect("sent");
    until("open", || microphone.open());
    microphone.record(&path, Box::new(|| Some(4))).expect("begun");
    hand.send(Heard::Samples(vec![9_000; 4])).expect("sent");
    drop(hand);
    until("gone", || microphone.error().is_some());
    assert_eq!(microphone.error().as_deref(), Some("The microphone stopped: it was pulled out"));
    assert!(microphone.level().abs() < f32::EPSILON, "the meter falls");
    drop(microphone);
    assert_eq!(
        Reader::open(&path).expect("read").expect("a WAV").take(5).expect("sound"),
        [9_000, 9_000, 9_000, 9_000, 0]
    );
}

/// B993: it is told of once as it begins and once as it is over, and what comes meanwhile is still written.
#[test]
fn one_another_app_has_says_so_until_it_is_let_go_of() {
    let (hand, ear) = hand();
    let woken = Arc::new(AtomicI64::new(0));
    let wakes = Arc::clone(&woken);
    let microphone = Microphone::new(ear, Arc::new(move || _ = wakes.fetch_add(1, Ordering::SeqCst))).expect("begun");
    hand.send(Heard::Open(1_000)).expect("sent");
    until("open", || microphone.open());
    assert!(!microphone.silenced());
    for now in [true, true, false, false] {
        hand.send(Heard::Silenced(now)).expect("sent");
    }
    hand.send(Heard::Silenced(true)).expect("sent");
    until("told", || microphone.silenced() && woken.load(Ordering::SeqCst) == 4);
    assert!(microphone.error().is_none(), "nothing went wrong with it");
}

/// The person coughs: what they say meanwhile is nowhere in the file, nor the end of it that was still on its way as they are
/// heard again; and what comes after is where it was said.
#[test]
fn one_that_is_muted_writes_silence_as_long_as_it_is() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("audio.wav");
    let (hand, ear) = hand();
    let microphone = Microphone::new(ear, Arc::new(|| {})).expect("begun");
    hand.send(Heard::Open(1_000)).expect("sent");
    until("open", || microphone.open());
    let clock = Arc::new(AtomicI64::new(0));
    let own = Arc::clone(&clock);
    microphone.record(&path, Box::new(move || Some(own.load(Ordering::SeqCst)))).expect("begun");
    for (voice, muted) in [(4_000, false), (7_000, true), (6_000, false), (5_000, false)] {
        microphone.mute(muted);
        assert_eq!(microphone.muted(), muted);
        clock.fetch_add(3, Ordering::SeqCst);
        hand.send(Heard::Samples(vec![voice; 3])).expect("sent");
        // The level is told after the piece is written.
        let level = f32::from(voice) / 32_768.0 * 4.0;
        until("written", || (microphone.level() - level).abs() < 0.001);
    }
    drop(microphone);
    let sound = Reader::open(&path).expect("read").expect("a WAV").take(12).expect("sound");
    assert_eq!(sound, [4_000, 4_000, 4_000, 0, 0, 0, 0, 0, 0, 5_000, 5_000, 5_000]);
}

#[cfg(target_os = "linux")]
#[test]
fn a_full_disk_ends_the_sound_and_not_the_meter() {
    let (hand, ear) = hand();
    let microphone = Microphone::new(ear, Arc::new(|| {})).expect("begun");
    hand.send(Heard::Open(48_000)).expect("sent");
    until("open", || microphone.open());
    microphone.record(std::path::Path::new("/dev/full"), Box::new(|| Some(0))).expect("begun");
    hand.send(Heard::Samples(vec![1; 9_600])).expect("sent");
    until("said", || microphone.error().is_some());
    assert!(microphone.error().expect("said").starts_with("The sound's file: ") && !microphone.recording());
    hand.send(Heard::Samples(vec![20_000; 10])).expect("sent");
    until("the meter", || microphone.level() > 0.9);
}

#[cfg(target_os = "linux")]
#[test]
fn a_disk_that_fills_at_the_sound_s_end_is_said() {
    let (hand, ear) = hand();
    let microphone = Microphone::new(ear, Arc::new(|| {})).expect("begun");
    hand.send(Heard::Open(48_000)).expect("sent");
    until("open", || microphone.open());
    microphone.record(std::path::Path::new("/dev/full"), Box::new(|| Some(0))).expect("begun");
    hand.send(Heard::Samples(vec![20_000; 10])).expect("sent");
    until("heard", || microphone.level() > 0.9);
    assert!(microphone.error().is_none());
    microphone.stop_recording();
    assert!(microphone.error().expect("said").starts_with("The sound's file: "));
}

#[test]
fn silence_comes_at_the_clocks_pace() {
    let mut ear = silent();
    assert_eq!(ear(), Heard::Open(48_000));
    let began = Instant::now();
    let mut heard = 0;
    while began.elapsed() < Duration::from_millis(200) {
        let Heard::Samples(some) = ear() else { panic!("silence is sound") };
        assert!(some.iter().all(|sample| *sample == 0));
        heard += some.len();
    }
    let due = began.elapsed().as_millis() as usize * 48;
    assert!(heard <= due + 48 && heard + 48 * 30 > due, "{heard} for {due}");
}

#[test]
fn nobody_is_woken_for_how_loud_it_is_until_somebody_looks() {
    let woken = Arc::new(AtomicI64::new(0));
    let count = Arc::clone(&woken);
    let mut loud = 0;
    let ear: Ear = Box::new(move || {
        loud += 1;
        std::thread::sleep(Duration::from_millis(1));
        if loud == 1 { Heard::Open(8_000) } else { Heard::Samples(vec![loud % 9_000; 8]) }
    });
    let told = move || {
        count.fetch_add(1, Ordering::SeqCst);
    };
    let microphone = Microphone::new(ear, Arc::new(told)).expect("begun");
    until("it hears", || microphone.level() > 0.0);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(woken.load(Ordering::SeqCst), 1, "that it is open");
    microphone.metered();
    let since = Instant::now();
    while woken.load(Ordering::SeqCst) < 5 {
        assert!(since.elapsed() < Duration::from_mins(1), "never woken");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The sound of a device that is `off` ms from the clock from its second piece on: `at` 1,000 samples a second, each its own number.
fn told_apart(off: i64) -> Vec<i16> {
    let mut step = InStep::new(1_000);
    let piece = |n: i64| (0..10).map(|own| i16::try_from(n * 10 + own).expect("few")).collect::<Vec<_>>();
    let mut out = step.push(&piece(0), 10);
    for n in 1..3_000 {
        out.extend(step.push(&piece(n), n * 10 + 10 + off));
    }
    out
}

/// What is made up for is made up for a sample at a time, a tenth of a second apart, so nobody hears it; and then no more is.
#[test]
fn sound_is_drawn_out_or_drawn_in_one_sample_in_a_hundred() {
    let longer = told_apart(20);
    let twice: Vec<usize> = (1..longer.len()).filter(|n| longer[*n] == longer[n - 1]).collect();
    assert_eq!((twice.len(), longer.len()), (20, 30_020));
    assert!(twice.windows(2).all(|two| two[1] - two[0] >= 100), "{twice:?}");
    let shorter = told_apart(-20);
    let gone: Vec<usize> = (1..shorter.len()).filter(|n| shorter[*n] != shorter[n - 1] + 1).collect();
    assert_eq!((gone.len(), shorter.len()), (20, 29_980));
    assert!(gone.windows(2).all(|two| two[1] - two[0] >= 99), "{gone:?}");
    // Nearer than a two-hundredth of a second it is left as it is.
    assert_eq!((told_apart(4).len(), told_apart(-4).len()), (30_000, 30_000));
}

/// A machine that is held up now and then loses nothing: each time all of it comes a moment after.
#[test]
fn pieces_late_more_than_once_are_not_taken_for_a_loss() {
    let mut step = InStep::new(1_000);
    let given: usize = (1..=1_000_i64)
        .map(|n| {
            let at = if n % 100 < 30 && n > 100 { n / 100 * 1_000 + 300 } else { n * 10 };
            step.push(&[1; 10], at).len()
        })
        .sum();
    assert_eq!(given, 10_000);
}

#[test]
fn a_sound_let_go_of_as_it_records_is_whole_and_says_how_long_it_is() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("audio.wav");
    let (hand, ear) = hand();
    let microphone = Microphone::new(ear, Arc::new(|| {})).expect("begun");
    hand.send(Heard::Open(1_000)).expect("sent");
    until("open", || microphone.open());
    let clock = Arc::new(AtomicI64::new(3));
    let own = Arc::clone(&clock);
    microphone.record(&path, Box::new(move || Some(own.load(Ordering::SeqCst)))).expect("begun");
    // Told again that it is heard, though nobody muted it: nothing of it is lost.
    microphone.mute(false);
    hand.send(Heard::Samples(vec![9_000; 3])).expect("sent");
    until("written", || microphone.level() > 0.5);
    drop(microphone);
    assert_eq!(Reader::open(&path).expect("read").expect("a WAV").take(3).expect("sound"), [9_000; 3]);
    let file = std::fs::read(&path).expect("there");
    assert_eq!((file.len(), &file[40..44]), (50, &6_u32.to_le_bytes()[..]), "another program reads its length there");
}

#[test]
fn nobody_is_woken_by_what_is_written_and_somebody_is_when_it_goes() {
    let folder = tempfile::tempdir().expect("a folder");
    let woken = Arc::new(AtomicI64::new(0));
    let (count, times) = (Arc::clone(&woken), || woken.load(Ordering::SeqCst));
    let (hand, ear) = hand();
    let tells = move || {
        count.fetch_add(1, Ordering::SeqCst);
    };
    let microphone = Microphone::new(ear, Arc::new(tells)).expect("begun");
    hand.send(Heard::Open(1_000)).expect("sent");
    until("open", || microphone.open() && times() == 1);
    // Paused, and then not.
    for (path, at) in [("a.wav", None), ("b.wav", Some(3))] {
        microphone.record(&folder.path().join(path), Box::new(move || at)).expect("begun");
        for voice in [3_000, 6_000] {
            hand.send(Heard::Samples(vec![voice; 3])).expect("sent");
            until("heard", || (microphone.level() - f32::from(voice) / 8_192.0).abs() < 0.001);
        }
    }
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(times(), 1);
    drop(hand);
    until("told", || times() == 2);
    assert!(microphone.error().is_some() && microphone.level() == 0.0);
}
