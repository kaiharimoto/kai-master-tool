//! A course's video heard: what the program is handed and asked, what is taken of it, and how it ends. A shell stands in for `FFmpeg`; where
//! the computer has one, a made-up tone goes the whole way through it.
#![cfg(unix)]

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use neue_takes::program::Program;

/// A shell's few lines in the program's place, which writes down what it was asked.
fn program(lines: &str) -> (tempfile::TempDir, Program) {
    let dir = tempfile::tempdir().expect("a folder");
    // A process of its own writes it: held open in this one, it could not be run.
    let lines = format!("#!/bin/sh\necho \"$*\" > \"{}/asked\"\n{lines}\n", dir.path().display());
    let mut shell = std::process::Command::new("sh");
    shell.args(["-c", "printf %s \"$1\" > \"$2/ffmpeg\" && chmod 755 \"$2/ffmpeg\"", "sh"]).arg(lines).arg(dir.path());
    assert!(shell.status().expect("a shell").success());
    let program = Program::at(dir.path()).expect("there");
    (dir, program)
}

fn all(program: &Program, webm: &[u8], piece: usize) -> Result<Vec<Vec<f32>>, String> {
    let (mut heard, mut out) = (program.hears(webm.to_vec(), piece)?, Vec::new());
    while let Some(piece) = heard.next(&|| true)? {
        out.push(piece);
    }
    Ok(out)
}

#[test]
fn the_recording_goes_through_a_pipe_and_its_sound_comes_back_in_pieces() {
    // It gives back what it is handed: six samples, larger than a pipe holds at once four times over.
    let (dir, echo) = program("exec cat");
    let samples: Vec<f32> = (0..100_000).map(|n: i32| f32::from((n % 60_000) as u16) / 65_536.0).collect();
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let pieces = all(&echo, &bytes, 30_000).expect("heard");
    assert_eq!(pieces.iter().map(Vec::len).collect::<Vec<_>>(), [30_000, 30_000, 30_000, 10_000]);
    assert_eq!(pieces.concat(), samples);
    let asked = std::fs::read_to_string(dir.path().join("asked")).expect("asked");
    assert_eq!(
        asked.trim_end_matches('\n'),
        "-hide_banner -nostdin -loglevel error -protocol_whitelist pipe -format_whitelist matroska,webm -codec_whitelist opus \
         -fflags +nofillin+noparse -max_streams 4 -max_alloc 33554432 -f matroska -threads 1 -i pipe:0 -map 0:a:0 -vn -sn -dn \
         -map_metadata -1 -map_chapters -1 -ac 1 -ar 16000 -c:a pcm_f32le -f f32le pipe:1"
    );
    let left: Vec<_> = std::fs::read_dir(dir.path()).expect("listed").flatten().map(|f| f.file_name()).collect();
    assert_eq!(left.len(), 2, "no file but the program and what it was asked: {left:?}");
}

#[test]
fn one_that_does_not_read_is_said_in_the_apps_own_words() {
    let (_dir, refuses) = program("cat > /dev/null; echo '[in#0 @ 0x5] EBML header parsing failed' >&2; exit 1");
    let why = all(&refuses, b"no film", 4).expect_err("no sound");
    assert_eq!(why, "The video's sound could not be read: FFmpeg made nothing of it (exit status: 1)");
    // What came before it failed is not passed off as the whole.
    let (_dir, breaks) = program("head -c 16; echo 'Broken off' >&2; exit 1");
    assert!(all(&breaks, &[0; 64], 4).is_err());
    // One with nothing in it is not one where nobody speaks.
    let (_dir, empty) = program("cat > /dev/null");
    let why = all(&empty, b"a film", 4).expect_err("no sound");
    assert_eq!(why, "The video's sound could not be read: there is none in it");
}

#[test]
fn it_ends_as_soon_as_it_is_not_wanted_and_leaves_nothing_running() {
    let (dir, hangs) = program("echo $$ > \"$(dirname \"$0\")/pid\"; exec sleep 300");
    let (wanted, began) = (AtomicBool::new(true), Instant::now());
    let mut heard = hangs.hears(vec![0; 1 << 20], 4).expect("begun");
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(300));
            wanted.store(false, Ordering::SeqCst);
        });
        assert_eq!(heard.next(&|| wanted.load(Ordering::SeqCst)), Err("It is no longer wanted.".into()));
    });
    drop(heard);
    assert!(began.elapsed() < Duration::from_secs(20), "{:?}", began.elapsed());
    let pid = std::fs::read_to_string(dir.path().join("pid")).expect("it ran");
    let mut asks = std::process::Command::new("kill");
    asks.args(["-0", pid.trim_end_matches('\n')]).stderr(std::process::Stdio::null());
    assert!(!asks.status().expect("asked").success(), "it still runs");
}

/// A page may hand it anything: what is no `WebM`, and names a file of the person's, is not read as what it says it is.
#[test]
fn what_is_no_recording_reaches_for_nothing() {
    let folder = std::env::var_os("NEUE_FFMPEG").map_or_else(|| "/usr/bin".into(), std::path::PathBuf::from);
    let Some(program) = Program::at(Path::new(&folder)) else {
        println!("No FFmpeg here: skipped.");
        return;
    };
    for list in ["#EXTM3U\n#EXTINF:1,\nfile:///etc/hostname\n", "ffconcat version 1.0\nfile '/etc/hostname'\n", ""] {
        let why = all(&program, list.as_bytes(), 16_000).expect_err("no sound");
        assert!(why.starts_with("The video's sound could not be read: "), "{why}");
        assert!(!why.contains("hostname"), "{why}");
    }
}

/// The real program, where there is one: `NEUE_FFMPEG`'s folder, else this computer's own.
#[test]
fn a_made_up_tone_is_heard_as_it_was_made() {
    let folder = std::env::var_os("NEUE_FFMPEG").map_or_else(|| "/usr/bin".into(), std::path::PathBuf::from);
    let Some(program) = Program::at(Path::new(&folder)) else {
        println!("No FFmpeg here: skipped.");
        return;
    };
    // Two seconds of a tone and one of nothing, as a page records it: WebM, Opus, two channels at 48,000 a second.
    let made = std::process::Command::new(folder.join("ffmpeg"))
        .args(["-loglevel", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=2", "-af", "apad=pad_dur=1"])
        .args(["-ac", "2", "-ar", "48000", "-c:a", "libopus", "-f", "webm", "pipe:1"])
        .output()
        .expect("made");
    if made.stdout.is_empty() {
        println!("This FFmpeg makes no Opus: {}", String::from_utf8_lossy(&made.stderr));
        return;
    }
    let pieces = all(&program, &made.stdout, 16_000).expect("heard");
    let long: usize = pieces.iter().map(Vec::len).sum();
    assert!((47_000..=49_500).contains(&long), "three seconds: {long}");
    let turns = |s: &[f32]| s.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!((435..=445).contains(&turns(&pieces[0])), "a second of 440: {}", turns(&pieces[0]));
    let loudest = |s: &[f32]| s.iter().fold(0.0_f32, |most, v| most.max(v.abs()));
    assert!(loudest(&pieces[0]) > 0.05 && loudest(&pieces[2][1_000..]) < 0.004, "a tone, and then nothing");
    // Cut off in the middle, as one is whose page left: what there is of it is heard.
    let half = all(&program, &made.stdout[..made.stdout.len() / 2], 16_000);
    assert!(half.is_ok_and(|half| !half.is_empty()));
}

/// Of the program's many decoders the one a browser records with is opened, and no other, whatever the recording says is in it.
#[test]
fn only_what_a_browser_records_is_opened() {
    let folder = std::env::var_os("NEUE_FFMPEG").map_or_else(|| "/usr/bin".into(), std::path::PathBuf::from);
    let Some(program) = Program::at(Path::new(&folder)) else {
        println!("No FFmpeg here: skipped.");
        return;
    };
    let made = |sound: &str, kind: &str| {
        let mut makes = std::process::Command::new(folder.join("ffmpeg"));
        makes.args(["-loglevel", "error", "-f", "lavfi", "-i", "sine=duration=1", "-c:a", sound, "-f", kind, "pipe:1"]);
        let made = makes.output().expect("made").stdout;
        assert!(!made.is_empty(), "{sound} in {kind}");
        made
    };
    // Another decoder in the same format, and another format altogether: sound the program reads when it is let.
    for other in [made("pcm_s16le", "matroska"), made("flac", "matroska"), made("pcm_s16le", "wav")] {
        assert!(all(&program, &other, 16_000).is_err());
    }
}
