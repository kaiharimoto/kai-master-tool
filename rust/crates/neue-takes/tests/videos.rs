//! A video written, and a camera's file read back, by a program that is not `FFmpeg`: what it is told, and that nothing waits for
//! one that hangs, ends early or refuses. `FFmpeg` itself is asked in `by_hand.rs`.
#![cfg(unix)]

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use neue_core::present::present_model::Presentation;
use neue_core::present::record::encoder_pick;
use neue_core::present::record::take::Take;
use neue_profile::DataRoot;
use neue_takes::program::Program;
use neue_takes::sound::Writer;
use neue_takes::store::Store;
use neue_takes::video::{Shape, Video};
use quick::quick;

const SHAPE: Shape = Shape { size: (4, 2), fps: 30, frames: 3 };

/// The program, a shell's `script`, in `folder`; written by a program of its own, so no fork of ours holds it open.
fn program(folder: &Path, script: &str) -> Program {
    let path = folder.join("ffmpeg");
    let write = format!("cat > '{}' <<'END'\n#!/bin/bash\n{script}\nEND\n", path.display());
    assert!(std::process::Command::new("sh").args(["-c", &write]).status().expect("a shell").success());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("allowed");
    Program::at(folder).expect("there")
}

fn picture() -> Arc<Vec<u8>> {
    Arc::new(vec![7; 4 * 2 * 4])
}

#[test]
fn a_video_is_asked_for_as_kotlin_asks_for_it() {
    let dir = tempfile::tempdir().expect("a folder");
    let said = dir.path().join("said");
    let ours = program(dir.path(), &format!("printf '%s\\n' \"$@\" > '{}'; cat > \"${{@: -1}}\"", said.display()));
    let sound = dir.path().join("audio.wav");
    let mut writer = Writer::new(&sound, 44_100, 2).expect("begun");
    writer.write(&[1; 200]).expect("written");
    writer.close().expect("whole");
    let to = dir.path().join("a video.mp4");
    let mut video = Box::new(ours.write_video(&to, "h264_mf", &SHAPE, Some(&sound)).expect("begun"));
    for _ in 0..3 {
        video.picture(&picture(), &|| true).expect("taken");
    }
    video.finish(&|| true).expect("whole");
    assert_eq!(std::fs::read(&to).expect("there").len(), 3 * 32, "every picture, and nothing else");
    let said = std::fs::read_to_string(said).expect("said");
    let said: Vec<&str> = said.lines().skip(2).collect();
    let (wav, mp4) = (sound.to_str().expect("a name"), to.to_str().expect("a name"));
    let wanted = [
        "-loglevel error -y -f rawvideo -pix_fmt bgra -video_size 4x2 -framerate 30 -i pipe:0",
        "-skip_initial_bytes 44 -f s16le -sample_rate 44100 -ch_layout 2c -i WAV -map 0:v -map 1:a",
        "-af atrim=end_sample=100,apad -c:a aac -ar 48000 -b:a 160000",
        "-c:v h264_mf -pix_fmt nv12 -b:v 2000000 -g 60 OPTIONS -t 0.100000 -f mp4 MP4",
    ];
    let options =
        encoder_pick::options("h264_mf").iter().flat_map(|(name, value)| [format!("-{name}"), (*value).into()]);
    let options: Vec<String> = options.collect();
    let wanted: Vec<String> = wanted
        .join(" ")
        .split(' ')
        .flat_map(|word| match word {
            "WAV" => vec![wav.to_string()],
            "MP4" => vec![mp4.to_string()],
            "OPTIONS" => options.clone(),
            word => vec![word.to_string()],
        })
        .collect();
    assert_eq!(said, wanted);
}

#[test]
fn the_first_encoder_that_opens_is_the_one_and_openh264_is_never_asked() {
    let dir = tempfile::tempdir().expect("a folder");
    let said = dir.path().join("said");
    let script = format!(
        "echo \"$@\" >> '{}'; case \"$*\" in *h264_qsv*) exit 0;; *) echo 'No device' >&2; exit 1;; esac",
        said.display()
    );
    let ours = program(dir.path(), &script);
    assert_eq!(ours.encoder(encoder_pick::WINDOWS, &SHAPE, &|| true).expect("one"), "h264_qsv");
    let asked = std::fs::read_to_string(&said).expect("asked");
    assert_eq!(asked.lines().count(), 3);
    assert!(!asked.contains("libopenh264") && !asked.contains("libx264"));
    let none = ours.encoder(encoder_pick::LINUX, &SHAPE, &|| true).expect_err("none opens");
    assert_eq!(none, "No video encoder would open here: h264_nvenc (No device); libvpx-vp9 (No device)");
}

#[test]
fn a_program_that_ends_early_says_why_and_one_that_hangs_is_not_waited_for() {
    let dir = tempfile::tempdir().expect("a folder");
    let to = dir.path().join("video.mp4");
    let ours = program(dir.path(), "echo '[mp4 @ 0x1] No space left on device' >&2; exit 1");
    let mut video = Box::new(ours.write_video(&to, "libvpx-vp9", &SHAPE, None).expect("begun"));
    let mut taken = Ok(());
    let until = Instant::now() + Duration::from_secs(10);
    while taken.is_ok() && Instant::now() < until {
        taken = video.picture(&picture(), &|| true);
    }
    assert_eq!(taken, Err("No space left on device".into()));
    // One that says nothing at the end is no video either.
    let ours = program(dir.path(), "cat > /dev/null; exit 1");
    let mut video = Box::new(ours.write_video(&to, "libvpx-vp9", &SHAPE, None).expect("begun"));
    video.picture(&picture(), &|| true).expect("taken");
    assert_eq!(video.finish(&|| true), Err("it ended".into()));
    // Stopped, while it takes nothing and while it never ends.
    quick(Duration::from_secs(5), || {
        let ours = program(dir.path(), "exec sleep 60");
        let wanted = Arc::new(AtomicBool::new(true));
        let mut video = Box::new(ours.write_video(&to, "libvpx-vp9", &SHAPE, None).expect("begun"));
        let own = Arc::clone(&wanted);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            own.store(false, Ordering::SeqCst);
        });
        let (began, large) = (Instant::now(), Arc::new(vec![0; 1 << 20]));
        let wants = || wanted.load(Ordering::SeqCst);
        while video.picture(&large, &wants).is_ok() {
            assert!(began.elapsed() < Duration::from_secs(10));
        }
        assert_eq!(video.finish(&wants), Err("It is no longer wanted.".into()));
        began.elapsed()
    });
}

#[test]
fn what_it_says_is_no_longer_than_a_note_is_read() {
    let dir = tempfile::tempdir().expect("a folder");
    let ours = program(dir.path(), "printf 'x%.0s' {1..900} >&2; exit 1");
    let video = Box::new(ours.write_video(&dir.path().join("a.mp4"), "h264_mf", &SHAPE, None).expect("begun"));
    assert_eq!(video.finish(&|| true).err(), Some("x".repeat(200)));
}

#[test]
fn a_camera_file_that_does_not_read_is_said_and_one_that_is_not_there_is_none() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    store.begin(&Presentation::new("p", "A made-up talk"), "t").expect("begun");
    let take = |camera: &str| Take { camera: Some(camera.into()), ..Take::new("t", "p") };
    let tools = tempfile::tempdir().expect("a folder");
    let ours = program(tools.path(), "echo 'EBML header parsing failed' >&2; exit 1");
    assert!(ours.film(&store, &Take::new("t", "p"), &|| true).is_ok_and(|film| film.is_none()));
    assert!(ours.film(&store, &take(Take::CAMERA), &|| true).is_ok_and(|film| film.is_none()));
    std::fs::write(store.place("p", "t", Take::CAMERA).expect("a place"), "no Matroska").expect("written");
    let why = ours.film(&store, &take(Take::CAMERA), &|| true).err();
    assert_eq!(why.as_deref(), Some("The camera's file could not be read: EBML header parsing failed"));
    // Two moments and one picture, as of a file cut off: the last picture stands.
    let script = "case \"$*\" in *-copyts\\ -f\\ matroska\\ -i*mkvtimestamp_v2*) printf '# timecode format v2\\n0\\n33\\n100\\n';; \
                  *) printf -- '--ffmpeg\\r\\nContent-length: 2\\r\\n\\r\\nab\\r\\n--ffmpeg\\r\\nContent-length: 2\\r\\n\\r\\ncd\\r\\n';; esac";
    let ours = program(tools.path(), script);
    let mut film = ours.film(&store, &take(Take::CAMERA), &|| true).expect("read").expect("one");
    let mut at = |ms: i64| film.advance_to(ms, &|| true).expect("read");
    assert_eq!((at(0), at(32), at(66), at(100), at(500)), (Some(b"ab".into()), None, Some(b"cd".into()), None, None));
}

/// A phone's take rendered on a desk: its pictures are read as they are, and no program is asked.
#[test]
fn a_phones_camera_file_is_read_without_the_program() {
    let dir = DataRoot::scratch().expect("a folder");
    let store = Store::new(dir.root().clone());
    store.begin(&Presentation::new("p", "A made-up talk"), "t").expect("begun");
    let take = Take { camera: Some("camera.frames".into()), ..Take::new("t", "p") };
    let path = store.place("p", "t", "camera.frames").expect("a place");
    let mut writer = neue_takes::frames::Writer::new(&path).expect("begun");
    writer.write(b"ab", 0).expect("written");
    writer.close().expect("whole");
    let tools = tempfile::tempdir().expect("a folder");
    let mut film = program(tools.path(), "exit 1").film(&store, &take, &|| true).expect("read").expect("one");
    assert_eq!(film.advance_to(10, &|| true).expect("read"), Some(b"ab".into()));
}
