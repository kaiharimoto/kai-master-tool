//! A recording's sound as the voice model reads it (`VideoAudio`, `VideoListening.jvm.kt`): the `WebM` a course's page recorded of its video,
//! handed to the app's own `FFmpeg` over a pipe, and 16,000 samples a second taken back a piece at a time. No file is written, and no more
//! than a few pieces are held: a video may be two hours long.

use std::io::{self, Read, Write};
use std::process::Stdio;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::time::{Duration, Instant};

use neue_core::ai::voice::pcm;

use crate::program::{LOOKS, Program, Running};
use crate::video::HANGS;

/// The most sound one recording gives, in samples: two hours and a half of it, where the longest video a study plays takes two.
const MOST: usize = pcm::RATE * 9_000;

/// What the program is told: a `WebM` read from a pipe, its sound written to one, in one channel of 32-bit floats.
///
/// The recording is a page's, and the page is somebody else's: it is read as `WebM` with Opus in it, as a browser records, and as nothing
/// else. No other format and no other decoder of the program's hundreds is opened, a picture's neither, as the file is looked at (which
/// `-vn` alone leaves be); it may reach for no file and no address, whatever the recording names; and what it takes of memory is bounded.
/// The lists stand before `-i`, or they are not the input's.
const ARGUMENTS: [&str; 38] = [
    "-loglevel",
    "error",
    "-protocol_whitelist",
    "pipe",
    "-format_whitelist",
    "matroska,webm",
    "-codec_whitelist",
    "opus",
    "-fflags",
    "+nofillin+noparse",
    "-max_streams",
    "4",
    "-max_alloc",
    "33554432",
    "-f",
    "matroska",
    "-threads",
    "1",
    "-i",
    "pipe:0",
    "-map",
    "0:a:0",
    "-vn",
    "-sn",
    "-dn",
    "-map_metadata",
    "-1",
    "-map_chapters",
    "-1",
    "-ac",
    "1",
    "-ar",
    "16000",
    "-c:a",
    "pcm_f32le",
    "-f",
    "f32le",
    "pipe:1",
];
/// How long the program is waited for, all told, beside what the voice model takes: two hours of sound are read in under a minute.
const WAITS: Duration = Duration::from_mins(10);

/// A recording being read. Dropped, the program is ended.
pub struct Heard {
    running: Running,
    pieces: Receiver<io::Result<Vec<f32>>>,
    /// How much longer it is waited for, all told.
    left: Duration,
    /// Whether any of it has come.
    some: bool,
}

impl Program {
    /// `VideoAudio.decode(webm)`: its sound, `piece` samples at a time.
    ///
    /// # Errors
    ///
    /// The program could not be started.
    pub fn hears(&self, webm: Vec<u8>, piece: usize) -> Result<Heard, String> {
        self.hears_at_most(webm, piece, MOST)
    }

    fn hears_at_most(&self, webm: Vec<u8>, piece: usize, most: usize) -> Result<Heard, String> {
        let said = |why: io::Error| format!("The video's sound could not be read: {why}");
        let mut command = self.command();
        command.args(ARGUMENTS).stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut running = Running::new(command).map_err(said)?;
        let (to, from) =
            running.child.stdin.take().zip(running.child.stdout.take()).ok_or("The video's sound has no way in.")?;
        let named = |name: &str| std::thread::Builder::new().name(name.into());
        // Each on a thread of its own: the program takes no more while nobody takes what it gives. One that ended takes nothing, and says why.
        named("a video's recording").spawn(move || drop({ to }.write_all(&webm))).map_err(said)?;
        let (gives, pieces) = sync_channel(2);
        named("a video's sound").spawn(move || taken(from, (piece.max(1), most), &gives)).map_err(said)?;
        Ok(Heard { running, pieces, left: WAITS, some: false })
    }
}

/// `from` in pieces of so many samples, until it is over or is more than `most`.
fn taken(mut from: impl Read, (piece, most): (usize, usize), gives: &SyncSender<io::Result<Vec<f32>>>) {
    let mut many = 0;
    loop {
        let mut bytes = Vec::new();
        let read = from.by_ref().take(piece as u64 * 4).read_to_end(&mut bytes);
        // The half of a sample at the end is none.
        let samples: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        many += samples.len();
        let come = match read {
            Err(why) => Err(why),
            Ok(_) if many > most => Err(io::Error::other("it is longer than any video that is listened to")),
            Ok(_) if samples.is_empty() => return,
            Ok(_) => Ok(samples),
        };
        let over = come.is_err();
        if gives.send(come).is_err() || over {
            return;
        }
    }
}

impl Heard {
    /// The next piece, the last of them shorter than the others; none once it is over.
    ///
    /// # Errors
    ///
    /// The recording does not read or has no sound in it, said in the app's own words, for the program's are the page's in part; it stopped
    /// answering, and is ended; or it is no longer `wanted`.
    pub fn next(&mut self, wanted: &dyn Fn() -> bool) -> Result<Option<Vec<f32>>, String> {
        let failed = |why: &str| Err(format!("The video's sound could not be read: {why}"));
        let began = Instant::now();
        let come = loop {
            match self.pieces.recv_timeout(LOOKS) {
                Err(RecvTimeoutError::Timeout) if !wanted() => return Err("It is no longer wanted.".into()),
                Err(RecvTimeoutError::Timeout) if began.elapsed() < self.left.min(HANGS) => {}
                Err(RecvTimeoutError::Timeout) => {
                    let _ = self.running.child.kill();
                    return failed("FFmpeg stopped answering");
                }
                Ok(piece) => break Some(piece),
                Err(RecvTimeoutError::Disconnected) => break None,
            }
        };
        self.left = self.left.saturating_sub(began.elapsed());
        match come {
            Some(Ok(piece)) => {
                self.some = true;
                return Ok(Some(piece));
            }
            Some(Err(why)) => return failed(&why.to_string()),
            None => {}
        }
        let ended = self.running.ended(HANGS, wanted).map_err(|why| why.to_string())?;
        if !ended {
            return failed("FFmpeg stopped answering");
        }
        match self.running.child.wait() {
            Ok(status) if !status.success() => failed(&format!("FFmpeg made nothing of it ({status})")),
            Ok(_) if self.some => Ok(None),
            Ok(_) => failed("there is none in it"),
            Err(why) => failed(&why.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_is_taken_in_pieces_and_never_past_its_bound() {
        let bytes: Vec<u8> = (0..10_i16).flat_map(|n| f32::from(n).to_le_bytes()).chain([1, 2]).collect();
        let all = |most| {
            let (gives, pieces) = sync_channel(9);
            taken(&bytes[..], (4, most), &gives);
            drop(gives);
            pieces.iter().map(|p| p.map_err(|why| why.to_string())).collect::<Vec<_>>()
        };
        assert_eq!(all(10), [Ok(vec![0.0, 1.0, 2.0, 3.0]), Ok(vec![4.0, 5.0, 6.0, 7.0]), Ok(vec![8.0, 9.0])]);
        assert_eq!(
            all(6),
            [Ok(vec![0.0, 1.0, 2.0, 3.0]), Err("it is longer than any video that is listened to".into())]
        );
    }

    /// A program that hangs is ended by force, and one that never stops giving is not listened to for ever.
    #[cfg(unix)]
    #[test]
    fn one_that_hangs_or_never_ends_is_ended() {
        let made = |lines: &str| {
            let dir = tempfile::tempdir().expect("a folder");
            // A process of its own writes it: held open in this one, it could not be run.
            let mut shell = std::process::Command::new("sh");
            shell.args([
                "-c",
                "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$2/ffmpeg\" && chmod 755 \"$2/ffmpeg\"",
                "sh",
                lines,
            ]);
            assert!(shell.arg(dir.path()).status().expect("a shell").success());
            let program = Program::at(dir.path()).expect("there");
            (dir, program)
        };
        let (_dir, hangs) = made("exec sleep 300");
        let mut heard = hangs.hears(vec![0; 9], 4).expect("begun");
        heard.left = Duration::from_millis(200);
        assert_eq!(heard.next(&|| true), Err("The video's sound could not be read: FFmpeg stopped answering".into()));
        assert!(heard.running.ended(Duration::from_secs(20), &|| true).expect("asked"), "it still runs");
        let (_dir, endless) = made("exec cat /dev/zero");
        let mut heard = endless.hears_at_most(Vec::new(), 1_000, 5_000).expect("begun");
        let came =
            std::iter::repeat_with(|| heard.next(&|| true)).take_while(|come| matches!(come, Ok(Some(_)))).count();
        assert_eq!(came, 5);
        // One that is never long about a piece and never done is waited for so long, all told.
        let (_dir, slow) = made("while :; do printf 0000; sleep 0.05; done");
        let mut heard = slow.hears(Vec::new(), 1).expect("begun");
        heard.left = Duration::from_millis(500);
        let came = std::iter::repeat_with(|| heard.next(&|| true))
            .take_while(|come| matches!(come, Ok(Some(_))))
            .take(200)
            .count();
        assert!((1..100).contains(&came), "{came}");
    }
}
