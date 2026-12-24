//! A seminar's sound on this device (`SeminarAudio`, `WavFiles.kt`): recorded at the microphone's own rate beside the seminar,
//! kept at 16 kHz once it stops, and read back a stretch at a time.
//!
//! The recording's header says nothing was written for as long as it stands, as Kotlin's does until it is closed: its samples
//! are counted from the file's own length, so one a crash left behind reads whole.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use neue_core::ai::seminar::resample_16k::{RATE, Resample16k};
use neue_core::present::record::wav;
use neue_profile::DataRoot;

/// `SeminarAudio.rawOf(kept)`: the recording beside the sound kept.
pub fn raw_of(kept: &str) -> String {
    format!("{}.raw.wav", kept.strip_suffix(".wav").unwrap_or(kept))
}

/// Samples as a file holds them.
pub fn bytes(samples: &[i16]) -> Vec<u8> {
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

/// `WavReader`: a sound read in order.
pub struct Wave {
    file: File,
    /// Samples a second.
    pub rate: i32,
    /// How many channels.
    pub channels: i32,
    /// How many bytes of sound are still to be read.
    left: u64,
}

impl Wave {
    /// `WavReader.open`; none for what is not a WAV that can be read.
    pub fn open(root: &DataRoot, path: &str) -> Option<Self> {
        let mut file = File::open(root.file_path(path).ok()?).ok()?;
        let long = i64::try_from(file.metadata().ok()?.len()).ok()?;
        let mut head = Vec::new();
        (&mut file).take(4096).read_to_end(&mut head).ok()?;
        let info = wav::read(&head, long).ok()??;
        file.seek(SeekFrom::Start(u64::try_from(info.data_start).ok()?)).ok()?;
        let left = u64::try_from(info.data_bytes).ok()?;
        Some(Self { file, rate: info.rate, channels: info.channels.max(1), left })
    }

    fn frame(&self) -> u64 {
        2 * u64::from(self.channels.unsigned_abs())
    }

    /// `framesLeft`.
    pub fn frames_left(&self) -> u64 {
        self.left / self.frame()
    }

    /// Past the next `frames`.
    pub fn skip(&mut self, frames: u64) {
        let by = (frames * self.frame()).min(self.left);
        if self.file.seek_relative(i64::try_from(by).unwrap_or(i64::MAX)).is_ok() {
            self.left -= by;
        }
    }

    /// `take`: the next `frames`, their channels made one; fewer at the end.
    pub fn next(&mut self, frames: u64) -> Vec<i16> {
        let most = (frames * self.frame()).min(self.left);
        let mut read = Vec::new();
        // What cannot be read is the sound's end.
        let got = (&mut self.file).take(most).read_to_end(&mut read).unwrap_or(0);
        self.left = if (got as u64) < most { 0 } else { self.left - most };
        let samples: Vec<i32> = read.chunks_exact(2).map(|s| i32::from(i16::from_le_bytes([s[0], s[1]]))).collect();
        let whole = samples.chunks_exact(usize::try_from(self.channels).unwrap_or(1));
        whole.map(|one| i16::try_from(one.iter().sum::<i32>() / self.channels).unwrap_or(0)).collect()
    }
}

/// The recording at `raw` at 16 kHz, a second at a time.
fn each(root: &DataRoot, raw: &str, mut to: impl FnMut(&[i16]) -> Result<(), String>) -> Result<(), String> {
    let mut sound = Wave::open(root, raw).ok_or("it is not a sound that can be read")?;
    let mut to_16k = Resample16k::new(sound.rate.max(RATE)).ok_or("its rate cannot be read")?;
    while sound.frames_left() > 0 {
        let second = sound.next(u64::from(sound.rate.unsigned_abs()));
        to(&to_16k.push(&second))?;
    }
    to(&to_16k.flush())
}

/// `SeminarAudio.to16k(raw, out)`: the recording at `raw` brought to 16 kHz in `out`, and gone once that is whole.
///
/// # Errors
///
/// Why it could not be; the recording is kept.
pub fn to_16k(root: &DataRoot, raw: &str, out: &str) -> Result<(), String> {
    let part = format!("{out}.part");
    // One a crash left half written.
    let _ = root.remove_file(&part);
    let mut samples = 0;
    each(root, raw, |more| {
        samples += more.len() as i64;
        Ok(())
    })?;
    let said = |why: neue_profile::Refusal| why.to_string();
    root.append(&part, &wav::header(RATE, 1, samples * 2)).map_err(said)?;
    let written = each(root, raw, |more| root.append(&part, &bytes(more)).map_err(said));
    if let Err(why) = written.and_then(|()| root.put_in_place(&part, out).map_err(said)) {
        let _ = root.remove_file(&part);
        return Err(why);
    }
    let _ = root.remove_file(raw);
    Ok(())
}
