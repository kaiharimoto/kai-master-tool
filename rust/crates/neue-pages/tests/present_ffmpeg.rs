//! A take made into a video by the `FFmpeg` that is shipped, on any desk and with that system's own encoders:
//! `NEUE_FFMPEG=<its folder> cargo test -p neue-pages --test present_ffmpeg -- --ignored`.

use neue_pages_common as common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use common::takes::{Table, brought, table};
use neue_core::present::record::encoder_pick;
use neue_takes::program::Program;
use neue_takes::video::Cutting;

fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("NEUE_FFMPEG").expect("NEUE_FFMPEG names its folder"))
}

/// Renders are made with `program` from now on, by the encoders the app asks for on this system.
fn cuts(t: &Table, program: Program) {
    let os = encoder_pick::os_of(std::env::consts::OS);
    *t.devices.studio.lock().expect("free") = Some(Arc::new(Cutting { os, program }));
}

/// What `ffprobe` reads in a video, every picture counted, a line each.
fn read(video: &Path) -> Vec<String> {
    let run = Command::new(folder().join(format!("ffprobe{}", std::env::consts::EXE_SUFFIX)))
        .args(["-v", "error", "-count_frames", "-show_entries"])
        .args(["stream=codec_name,codec_type,width,height,nb_read_frames,sample_rate,duration:format=format_name"])
        .args(["-of", "default=nw=1"])
        .arg(video)
        .output()
        .expect("read");
    println!("{} {}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    String::from_utf8_lossy(&run.stdout).lines().map(str::to_string).collect()
}

/// The words for the video a render ended with, held to what is in the file.
fn held(t: &Table, video: &Path, lasts: &str, pictures: usize) {
    let lines = read(video);
    let has = |line: &str| lines.iter().any(|own| own == line);
    let (codec, sound) = if has("codec_name=h264") { ("H.264", "aac") } else { ("VP9", "opus") };
    println!("in {codec} here");
    assert!(t.says(&format!("Take 1 is a video: {lasts}, {codec} MP4")), "{:?}", t.window.said());
    for line in ["width=1920", "height=1080", &format!("nb_read_frames={pictures}"), &format!("codec_name={sound}")] {
        assert!(has(line), "{line}: {lines:?}");
    }
}

fn rendered(t: &mut Table) {
    t.until("whole", |t| t.takes().rendering.is_none() && !t.takes().busy());
}

/// `TakeRenderTest`, whole: a real MP4 out of a take just recorded, read back.
#[test]
#[ignore = "it needs FFmpeg beside it"]
fn a_take_renders_into_a_real_video() {
    let mut t = table(true);
    cuts(&t, Program::at(&folder()).expect("there"));
    let take = t.taken(3_000, &[1_200]);
    t.press("Render");
    t.until("begun", |t| t.says("Rendering Take 1"));
    rendered(&mut t);
    let video = t.place(&take, "Take 1.mp4");
    held(&t, &video, "0:03", 90);
    if let Some(out) = std::env::var_os("NEUE_RECORD_OUT") {
        std::fs::copy(video, PathBuf::from(out).join("ours.mp4")).expect("kept");
    }
}

/// The same with `FFmpeg`: its camera, a Matroska file, stands in the video from the moment it began.
#[test]
#[ignore = "it needs FFmpeg beside it"]
fn a_take_kotlin_recorded_renders_here() {
    let mut t = table(true);
    let program = Program::at(&folder()).expect("there");
    let take = brought(&mut t);
    let mut film = program.film(&t.store(), &take, &|| true).expect("read").expect("a camera");
    let begins: Vec<i64> =
        (0..30).map(|n| n * 1_000 / 30).filter(|at| film.advance_to(*at, &|| true).expect("read").is_some()).collect();
    // A Matroska file's moments are whole milliseconds, rounded, and a frame's are cut: one picture in three stands a frame late, and
    // the next takes its place there. Kotlin's own render has them so.
    assert_eq!((begins.len(), begins[0]), (16, 200), "{begins:?}");
    cuts(&t, program);
    t.press("Render");
    rendered(&mut t);
    held(&t, &t.place(&take, "Take 1.mp4"), "0:01", 30);
}
