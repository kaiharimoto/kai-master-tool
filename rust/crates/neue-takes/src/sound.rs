//! A take's sound (`core/present/record/WavFiles.kt`): 16-bit samples behind a header whose lengths go in when it is closed, so
//! one cut short still reads.

use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

use neue_core::present::record::wav;

/// How much of a file its header is looked for in.
const HEAD: u64 = 4_096;

/// `WavWriter`.
#[derive(Debug)]
pub struct Writer {
    out: BufWriter<File>,
    rate: i32,
    channels: i32,
    bytes: i64,
}

impl Writer {
    /// A new file at `path`, of `channels` at `rate` samples a second.
    pub fn new(path: &Path, rate: i32, channels: i32) -> io::Result<Self> {
        // Small, so what a crash leaves is all but the last moment.
        let mut out = BufWriter::with_capacity(4_096, File::create(path)?);
        out.write_all(&wav::header(rate, channels, 0))?;
        Ok(Self { out, rate, channels, bytes: 0 })
    }

    /// Samples as they were heard, the channels in turn.
    pub fn write(&mut self, samples: &[i16]) -> io::Result<()> {
        for sample in samples {
            self.out.write_all(&sample.to_le_bytes())?;
            self.bytes += 2;
        }
        Ok(())
    }

    /// `silence(frames)`: for a microphone that is not there.
    pub fn silence(&mut self, frames: i64) -> io::Result<()> {
        for _ in 0..frames.max(0) * i64::from(self.channels) {
            self.write(&[0])?;
        }
        Ok(())
    }

    /// The file closed, its lengths in its header.
    pub fn close(mut self) -> io::Result<()> {
        self.out.seek(SeekFrom::Start(0))?;
        self.out.write_all(&wav::header(self.rate, self.channels, self.bytes))?;
        self.out.flush()
    }
}

/// `WavReader`: read in order, in the samples each of a video's frames takes.
#[derive(Debug)]
pub struct Reader {
    file: File,
    rate: i32,
    channels: i32,
    /// Where its samples begin.
    start: u64,
    /// How many samples there are left, of every channel.
    left: i64,
    given: i64,
}

impl Reader {
    /// The file at `path`; none when it is not a 16-bit WAV.
    pub fn open(path: &Path) -> io::Result<Option<Self>> {
        let mut file = File::open(path)?;
        let length = i64::try_from(file.metadata()?.len()).map_err(io::Error::other)?;
        let mut head = Vec::new();
        (&mut file).take(HEAD).read_to_end(&mut head)?;
        let info = wav::read(&head, length).map_err(|_| io::Error::other("the sound's header does not read"))?;
        let Some(info) = info else { return Ok(None) };
        let start = u64::try_from(info.data_start).map_err(io::Error::other)?;
        file.seek(SeekFrom::Start(start))?;
        Ok(Some(Self { file, rate: info.rate, channels: info.channels, start, left: info.data_bytes / 2, given: 0 }))
    }

    /// Samples a second.
    #[must_use]
    pub fn rate(&self) -> i32 {
        self.rate
    }

    /// How many channels.
    #[must_use]
    pub fn channels(&self) -> i32 {
        self.channels
    }

    /// Where in the file its samples begin, and how many of each channel have not been handed out.
    #[must_use]
    pub fn samples(&self) -> (u64, i64) {
        (self.start, self.left / i64::from(self.channels.max(1)))
    }

    /// `take(through)`: the samples up to `through`, of each channel, not handed out yet; silence past the file's end.
    pub fn take(&mut self, through: i64) -> io::Result<Vec<i16>> {
        let want = (through - self.given).max(0);
        self.given += want;
        let want = want * i64::from(self.channels);
        let there = want.min(self.left);
        self.left -= there;
        let mut bytes = vec![0; usize::try_from(there * 2).map_err(io::Error::other)?];
        self.file.read_exact(&mut bytes)?;
        let mut samples: Vec<i16> = bytes.chunks_exact(2).map(|two| i16::from_le_bytes([two[0], two[1]])).collect();
        samples.resize(usize::try_from(want).map_err(io::Error::other)?, 0);
        Ok(samples)
    }
}
