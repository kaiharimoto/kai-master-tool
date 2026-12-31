//! `FFmpeg` itself, where it is: `NEUE_FFMPEG=<its folder> cargo test -p neue-takes --test by_hand -- --ignored`.

use std::path::PathBuf;
use std::sync::Arc;

use neue_core::present::record::encoder_pick;
use neue_takes::program::Program;
use neue_takes::sound::Writer;
use neue_takes::video::{Shape, Video};

/// The system's encoders are the ones the app asks for on it.
fn here() -> &'static str {
    encoder_pick::os_of(std::env::consts::OS)
}

/// Three seconds of a made-up camera.
#[cfg(unix)]
struct Took {
    kept: usize,
    /// How far each picture kept is from the one before it, in ms, the furthest first.
    apart: Vec<i64>,
    /// When each picture reached the take, on its clock, in ms.
    came: Vec<i64>,
    /// The longest a sleep of a thirtieth of a second took meanwhile, in ms: the made-up camera keeps its pace by such sleeps.
    slept: u128,
}

/// Where a camera stands in as a script in `FFmpeg`'s place, which Windows has no way to start: three seconds of `eye`,
/// and where it `stands`, the program held still for four tenths of a second in the middle of them.
#[cfg(unix)]
fn three_seconds_of(eye: &str, stands: bool) -> Took {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use neue_takes::camera::Camera;
    use neue_takes::frames::Reader;

    let real = PathBuf::from(std::env::var_os("NEUE_FFMPEG").expect("NEUE_FFMPEG names its folder")).join("ffmpeg");
    let dir = tempfile::tempdir().expect("a folder");
    // The program as it is asked, but for the camera: a made-up picture at a camera's pace stands in for one.
    let lines = format!(
        "#!/bin/bash\nall=(); while [ $# -gt 0 ]; do case \"$1\" in video4linux2) all+=(lavfi);; /dev/video0) \
         all+=({eye});; -video_size|-framerate) shift;; *) all+=(\"$1\");; esac; shift; done\n\
         echo $$ > \"{}/number\"; exec \"{}\" \"${{all[@]}}\"\n",
        dir.path().display(),
        real.display()
    );
    let path = dir.path().join("ffmpeg");
    std::fs::write(&path, lines).expect("written");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("allowed");
    let program = Program::at(dir.path()).expect("there");
    let source = program.camera(encoder_pick::LINUX, "/dev/video0", &|| true).expect("open");
    let camera = Camera::new("Made-up eye", source, Arc::new(|| {})).expect("begun");
    // The program takes a second or two to begin on a Mac that has not run it before: a take begins with the camera on show.
    let asked = Instant::now();
    while camera.picture().is_none() {
        assert!(asked.elapsed() < Duration::from_mins(1), "no picture came: {:?}", camera.error());
        std::thread::sleep(Duration::from_millis(5));
    }
    let file = dir.path().join("camera.frames");
    let came = Arc::new(Mutex::new(Vec::new()));
    let (began, noted) = (Instant::now(), Arc::clone(&came));
    let moment = move || {
        let at = i64::try_from(began.elapsed().as_millis()).ok();
        noted.lock().expect("whole").extend(at);
        at
    };
    camera.record(&file, Box::new(moment)).expect("begun");
    let shown = || camera.picture().map_or(0, |picture| picture.number);
    let before = shown();
    let mut slept = 0;
    if stands {
        std::thread::sleep(Duration::from_secs(1));
        let number = std::fs::read_to_string(dir.path().join("number")).expect("it said its number");
        for signal in ["-STOP", "-CONT"] {
            let sent = std::process::Command::new("kill").args([signal, neue_core::kotlin::trim(&number)]).status();
            assert!(sent.expect("sent").success());
            std::thread::sleep(Duration::from_millis(400));
        }
    }
    while began.elapsed() < Duration::from_secs(3) {
        let lay = Instant::now();
        std::thread::sleep(Duration::from_millis(33));
        slept = slept.max(lay.elapsed().as_millis());
    }
    // One is shown once the take had its turn at it; the first after `before` may have come before the take was there.
    let gave = shown() - before;
    camera.stop_recording();
    assert_eq!(camera.error(), None);
    let mut reader = Reader::open(&file).expect("whole");
    let first = reader.read(0).expect("one");
    assert!(first.starts_with(&[0xFF, 0xD8]) && first.ends_with(&[0xFF, 0xD9]), "a whole JPEG");
    let came = came.lock().expect("whole").clone();
    assert!(came.len() as u64 + 1 >= gave, "{gave} were shown, and the take was asked about {} alone", came.len());
    let mut apart: Vec<i64> = reader.entries().windows(2).map(|two| two[1].at - two[0].at).collect();
    apart.sort_unstable_by_key(|ms| std::cmp::Reverse(*ms));
    Took { kept: reader.entries().len(), apart, came, slept }
}

/// How many of the pictures that came at these moments a take has a place for: each stands in the thirtieth of a second it came in,
/// or in the one after it.
#[cfg(unix)]
fn places(came: &[i64]) -> usize {
    let mut taken = std::collections::BTreeSet::new();
    let has_one = |at: &i64| {
        let own = (at * 30 + 500) / 1_000;
        taken.insert(own) || taken.insert(own + 1)
    };
    came.iter().copied().filter(has_one).count()
}

/// Every picture that has a place is kept, each time, whatever the machine does: where some came at once, more than that, for each has
/// its own time. And where the machine stands still in no more than
/// half of the tries, they come thirty a second and are kept so.
#[cfg(unix)]
#[test]
#[ignore = "it needs FFmpeg beside it"]
fn ffmpegs_pictures_come_thirty_a_second_and_are_kept() {
    use std::time::{Duration, Instant};
    // One at a time, and two at a time as they come where the system runs its timers together.
    for eye in ["testsrc=size=1280x720:rate=30,realtime", "testsrc=size=1280x720:rate=15,realtime,fps=30"] {
        let (began, mut tries, mut stood) = (Instant::now(), 0, 0);
        loop {
            let Took { kept, came, slept, .. } = three_seconds_of(eye, false);
            let said = format!("{kept} kept of the {} that {eye} gave in three seconds", came.len());
            let said = format!("{said}; the longest sleep of 33 ms took {slept}");
            println!("{said}");
            assert!((places(&came) - 2..=came.len()).contains(&kept), "{said}; they came at {came:?}");
            if (80..=92).contains(&kept) {
                break;
            }
            // Four pictures at once have two places: a machine that stands still for three of them takes the pace from any camera.
            (tries, stood) = (tries + 1, stood + usize::from(slept >= 100));
            if began.elapsed() >= Duration::from_mins(3) {
                assert!(stood * 2 > tries, "it stood still in {stood} of {tries} tries: {said}; they came at {came:?}");
                assert!((80..=100).contains(&came.len()), "{said}");
                println!("this machine stood still in {stood} of {tries} tries: no more is asked of the pace here");
                break;
            }
        }
    }
}

/// A camera whose machine stood still gives what it took meanwhile at once. Each goes where it was taken, and none is missing (LATER 72).
#[cfg(unix)]
#[test]
#[ignore = "it needs FFmpeg beside it"]
fn a_camera_held_up_loses_none_of_its_pictures() {
    let Took { kept, apart, came, slept } = three_seconds_of("testsrc=size=1280x720:rate=30,realtime", true);
    let gaps = came.windows(2).map(|two| two[1] - two[0]).max().unwrap_or(0);
    println!(
        "{kept} kept of the {} that came, the furthest apart {:?}; the longest wait for one was {gaps}, of a sleep {slept}",
        came.len(),
        &apart[..5]
    );
    assert!(gaps >= 350, "it was not held up: {came:?}");
    // The machine itself may stand still beside it: then its own test above says so.
    assert!(slept >= 100 || kept + 2 >= came.len() && apart[0] <= 70, "{apart:?}; they came at {came:?}");
}

fn real() -> Program {
    Program::at(&PathBuf::from(std::env::var_os("NEUE_FFMPEG").expect("NEUE_FFMPEG names its folder"))).expect("there")
}

/// What `ffprobe`, beside it, says `of` the stream `which` of a file.
fn probed(path: &std::path::Path, which: &str, of: &str) -> Vec<String> {
    let probe = PathBuf::from(std::env::var_os("NEUE_FFMPEG").expect("its folder"))
        .join(format!("ffprobe{}", std::env::consts::EXE_SUFFIX));
    let run = std::process::Command::new(probe)
        .args(["-v", "error", "-select_streams", which, "-show_entries", of, "-of", "csv=p=0"])
        .arg(path)
        .output()
        .expect("asked");
    String::from_utf8_lossy(&run.stdout).lines().map(str::to_string).collect()
}

/// A made-up hour, a flash and a click together at its beginning and near its end: they are as near each other at both.
#[test]
#[ignore = "it needs FFmpeg beside it, and some minutes"]
fn an_hours_sound_and_pictures_stay_together() {
    const RATE: i32 = 8_000;
    let dir = tempfile::tempdir().expect("a folder");
    let shape = Shape { size: (64, 36), fps: 30, frames: 3_600 * 30 };
    let flashes = [30, shape.frames - 60];
    let sound = dir.path().join("audio.wav");
    let mut writer = Writer::new(&sound, RATE, 1).expect("begun");
    let mut second = vec![0_i16; RATE as usize];
    for at in 0..3_600 {
        // The second whose first sample is a flash's moment.
        let clicks = flashes.contains(&(at * 30));
        for (i, sample) in second.iter_mut().take(400).enumerate() {
            *sample = if clicks { if i % 8 < 4 { 20_000 } else { -20_000 } } else { 0 };
        }
        writer.write(&second).expect("written");
    }
    writer.close().expect("whole");
    let to = dir.path().join("hour.mp4");
    let program = real();
    let codec = program.encoder(here(), &shape, &|| true).expect("one opens");
    println!("an hour in {codec}");
    let mut video = Box::new(program.write_video(&to, codec, &shape, Some(&sound)).expect("begun"));
    let (dark, light) = (Arc::new(vec![0; 64 * 36 * 4]), Arc::new(vec![255; 64 * 36 * 4]));
    for n in 0..shape.frames {
        let lit = flashes.iter().any(|flash| (*flash..*flash + 3).contains(&n));
        video.picture(if lit { &light } else { &dark }, &|| true).expect("taken");
    }
    video.finish(&|| true).expect("whole");
    let lasts = |which: &str| probed(&to, which, "stream=duration")[0].parse::<f64>().expect("a length");
    assert!(
        (lasts("v:0") - 3_600.0).abs() < 0.001 && (lasts("a:0") - 3_600.0).abs() < 0.034,
        "{} {}",
        lasts("v:0"),
        lasts("a:0")
    );
    // Where the picture turns light and where the sound begins, as the program itself finds them.
    let finds = |filter: &str, kind: &str, word: &str| -> Vec<f64> {
        let folder = PathBuf::from(std::env::var_os("NEUE_FFMPEG").expect("its folder"));
        let run = std::process::Command::new(folder.join(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX)))
            .args(["-hide_banner", "-i"])
            .arg(&to)
            .args([kind, filter, "-f", "null", "-"])
            .output()
            .expect("asked");
        let said = String::from_utf8_lossy(&run.stderr).to_string();
        let after = |line: &str| neue_core::kotlin::trim(line.split_once(word)?.1).split(' ').next()?.parse().ok();
        said.lines().filter_map(after).collect()
    };
    let light = finds("blackdetect=d=0.01:pix_th=0.5", "-vf", "black_end:");
    let loud = finds("silencedetect=n=-20dB:d=0.5", "-af", "silence_end:");
    assert!(light.len() >= 2 && loud.len() >= 2, "{light:?} {loud:?}");
    for (picture, sound) in light.iter().zip(&loud).take(2) {
        assert!((picture - sound).abs() < 1.0 / 30.0, "{light:?} {loud:?}");
    }
}
