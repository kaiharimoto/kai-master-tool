//! `FFmpeg` itself, where it is: `NEUE_FFMPEG=<its folder> cargo test -p neue-takes --test by_hand -- --ignored`.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::present::record::encoder_pick;
use neue_takes::camera::Camera;
use neue_takes::frames::Reader;
use neue_takes::program::Program;

#[test]
#[ignore = "it needs FFmpeg beside it"]
fn ffmpegs_pictures_come_thirty_a_second_and_are_kept() {
    let real = PathBuf::from(std::env::var_os("NEUE_FFMPEG").expect("NEUE_FFMPEG names its folder")).join("ffmpeg");
    let dir = tempfile::tempdir().expect("a folder");
    // The program as it is asked, but for the camera: a made-up picture at a camera's pace stands in for one.
    let lines = format!(
        "#!/bin/bash\nall=(); while [ $# -gt 0 ]; do case \"$1\" in video4linux2) all+=(lavfi);; /dev/video0) \
         all+=(testsrc=size=1280x720:rate=30,realtime);; -video_size|-framerate) shift;; *) all+=(\"$1\");; esac; shift; done\n\
         exec \"{}\" \"${{all[@]}}\"\n",
        real.display()
    );
    let path = dir.path().join("ffmpeg");
    std::fs::write(&path, lines).expect("written");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("allowed");
    let program = Program::at(dir.path()).expect("there");
    let source = program.camera(encoder_pick::LINUX, "/dev/video0", &|| true).expect("open");
    let camera = Camera::new("Made-up eye", source, Arc::new(|| {})).expect("begun");
    let file = dir.path().join("camera.frames");
    let began = Instant::now();
    camera.record(&file, Box::new(move || i64::try_from(began.elapsed().as_millis()).ok())).expect("begun");
    std::thread::sleep(Duration::from_secs(3));
    camera.stop_recording();
    assert_eq!(camera.error(), None);
    let mut reader = Reader::open(&file).expect("whole");
    let count = reader.entries().len();
    assert!((80..=92).contains(&count), "{count} pictures in three seconds");
    let first = reader.read(0).expect("one");
    assert!(first.starts_with(&[0xFF, 0xD8]) && first.ends_with(&[0xFF, 0xD9]), "a whole JPEG");
}
