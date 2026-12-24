//! A seminar's sound kept small (`core/ai/seminar/SeminarAudio.kt`): recorded at the microphone's own rate, then made 16 kHz and
//! one channel, which is what the speech model reads. What was recorded goes only once the small one is whole.

use std::fs;
use std::io;
use std::path::Path;

use neue_core::ai::seminar::resample_16k::{self, Resample16k};

use crate::sound::{Reader, Writer};

/// `to16k(raw, out)`: the sound at `raw` made small at `kept`, by way of `part`. Whether it was; else `raw` stays, no sound that
/// can be read, or one that would not be written.
///
/// # Errors
///
/// The disk would not give it, or would not take it.
pub fn to_16k(raw: &Path, part: &Path, kept: &Path) -> io::Result<bool> {
    let Some(mut reader) = Reader::open(raw)? else { return Ok(false) };
    // One recorded at less is taken for one at this, as Kotlin takes it.
    let Some(mut smaller) = Resample16k::new(reader.rate().max(resample_16k::RATE)) else { return Ok(false) };
    let channels = usize::try_from(reader.channels()).unwrap_or(1).max(1);
    let mut writer = Writer::new(part, resample_16k::RATE, 1)?;
    let mut through = 0;
    loop {
        // A second at a time, and never past the file's end, where there would be silence.
        let some = i64::from(reader.rate()).min(reader.samples().1);
        if some <= 0 {
            break;
        }
        through += some;
        let block = reader.take(through)?;
        writer.write(&smaller.push(&one_channel(&block, channels)))?;
    }
    writer.write(&smaller.flush())?;
    writer.close()?;
    drop(reader);
    fs::rename(part, kept)?;
    fs::remove_file(raw)?;
    Ok(true)
}

fn one_channel(block: &[i16], channels: usize) -> Vec<i16> {
    let mean = |all: &[i16]| (all.iter().map(|s| i64::from(*s)).sum::<i64>() / channels as i64) as i16;
    block.chunks_exact(channels).map(mean).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(path: &Path, rate: i32, channels: i32, samples: &[i16]) {
        let mut writer = Writer::new(path, rate, channels).expect("a file");
        writer.write(samples).expect("written");
        writer.close().expect("closed");
    }

    #[test]
    fn a_sound_is_made_small_and_the_recorded_one_goes() {
        let dir = tempfile::tempdir().expect("a folder");
        let at = |name: &str| dir.path().join(name);
        // Two channels a third of the size at once, a tone of one and nothing of the other.
        let samples: Vec<i16> = (0..48_000).flat_map(|i| [if i % 48 < 24 { 8_000 } else { -8_000 }, 0]).collect();
        sound(&at("a.raw.wav"), 48_000, 2, &samples);
        fs::write(at("a.wav"), "an older one").expect("written");
        assert!(to_16k(&at("a.raw.wav"), &at("a.wav.part"), &at("a.wav")).expect("made"));
        assert!(!at("a.raw.wav").exists() && !at("a.wav.part").exists());
        let mut kept = Reader::open(&at("a.wav")).expect("a file").expect("a sound");
        assert_eq!((kept.rate(), kept.channels(), kept.samples().1), (16_000, 1, 16_000));
        let kept = kept.take(16_000).expect("samples");
        let loudest = kept[1_000..15_000].iter().map(|s| s.unsigned_abs()).max().expect("some");
        assert!((3_500..=5_500).contains(&loudest), "the mean of the two: {loudest}");
    }

    #[test]
    fn what_is_no_sound_stays_as_it_is() {
        let dir = tempfile::tempdir().expect("a folder");
        let at = |name: &str| dir.path().join(name);
        fs::write(at("a.raw.wav"), "not a sound at all").expect("written");
        assert!(!to_16k(&at("a.raw.wav"), &at("a.wav.part"), &at("a.wav")).unwrap_or(false));
        assert!(at("a.raw.wav").exists() && !at("a.wav").exists());
        assert!(to_16k(&at("b.raw.wav"), &at("b.wav.part"), &at("b.wav")).is_err(), "there is none");
    }
}
