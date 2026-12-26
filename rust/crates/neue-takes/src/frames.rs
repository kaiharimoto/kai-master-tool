//! A camera's pictures as a file of the app's own (`core/present/record/CameraFrames.kt`): each a JPEG stamped with its moment
//! on the take's clock. Kotlin's phone writes this file and its desk reads it beside its own Matroska; here every camera writes
//! it, and nothing is encoded twice.
//!
//! The file: [`MAGIC`], then a record a picture: its moment in ms (8 bytes) and its length (4 bytes), both big-endian, then its
//! bytes. A record cut short ends the file, and every picture before it reads.

use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

use neue_core::present::record::render_plan;

/// `MAGIC`: the file's first eight bytes.
pub const MAGIC: [u8; 8] = *b"NMTCAMF1";
/// `FPS`: pictures a second kept, at the most.
pub const FPS: i64 = 30;
/// `MOST_BYTES`: the largest picture a record may say it holds.
pub const MOST_BYTES: usize = 32 * 1024 * 1024;
/// A record's moment and its length.
const HEAD: u64 = 12;

/// `isFrames(file)`: whether it is one of these, by its first bytes.
#[must_use]
pub fn is_frames(path: &Path) -> bool {
    let mut head = [0; MAGIC.len()];
    File::open(path).and_then(|mut file| file.read_exact(&mut head)).is_ok() && head == MAGIC
}

/// `slot(atMs)`: the thirtieth of a second a picture taken at `at` stands in.
#[must_use]
pub fn slot(at: i64) -> i64 {
    (at * FPS + 500) / 1_000
}

/// `Writer`: pictures written as a take records.
#[derive(Debug)]
pub struct Writer {
    out: BufWriter<File>,
    last: i64,
    /// How long the file is, and how long it was before the last picture, with that one's moment.
    length: u64,
    before: Option<(u64, i64)>,
    count: usize,
}

impl Writer {
    /// A new file at `path`.
    pub fn new(path: &Path) -> io::Result<Self> {
        let mut out = BufWriter::with_capacity(1 << 16, File::create(path)?);
        out.write_all(&MAGIC)?;
        Ok(Self { out, last: -1, length: MAGIC.len() as u64, before: None, count: 0 })
    }

    /// How many are written.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// `write(jpeg, atMs)`: kept when its slot is free, and whether it was: not when the camera is quicker than [`FPS`], nor
    /// when a late picture's moment comes before the last.
    ///
    /// One whose slot was taken by the picture before it is put into the next, and never further: pictures come two at a time
    /// where a system runs its timers together, and one of each two was thrown away (B1071).
    pub fn write(&mut self, jpeg: &[u8], at: i64) -> io::Result<bool> {
        let mut own = slot(at);
        let mut at = at;
        if own < self.last {
            return Ok(false);
        }
        if own == self.last {
            own += 1;
            at = own * 1_000 / FPS;
        }
        let length = u32::try_from(jpeg.len()).ok().filter(|_| jpeg.len() <= MOST_BYTES);
        let length = length.ok_or_else(|| io::Error::other(format!("a picture of {} bytes", jpeg.len())))?;
        self.out.write_all(&at.to_be_bytes())?;
        self.out.write_all(&length.to_be_bytes())?;
        self.out.write_all(jpeg)?;
        self.before = Some((self.length, at));
        self.length += HEAD + u64::from(length);
        (self.last, self.count) = (own, self.count + 1);
        Ok(true)
    }

    /// [`Writer::close`] for a take that ended at `end`: a picture put into the place after its own that lies past it is let go of.
    /// No frame of the video ever asks for one there ([`render_plan::frames`]), in Kotlin's either, which keeps it in its file.
    pub fn close_at(mut self, end: i64) -> io::Result<()> {
        self.out.flush()?;
        match self.before {
            Some((length, at)) if at > end => self.out.get_ref().set_len(length),
            _ => Ok(()),
        }
    }

    /// Everything written in the file. Dropped without this, what is written of it is there and a failure is not said.
    pub fn close(mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// `Entry`: a picture's moment, and where its bytes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// On the take's clock, in ms.
    pub at: i64,
    offset: u64,
    length: usize,
}

/// `Reader`: a file's pictures, listed as it opens and read one by one.
#[derive(Debug)]
pub struct Reader {
    file: File,
    entries: Vec<Entry>,
}

impl Reader {
    /// The file at `path`; one with nothing in it holds no pictures.
    ///
    /// # Errors
    ///
    /// A file that is not one of these, or cannot be read.
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let size = file.metadata()?.len();
        let mut entries = Vec::new();
        if size >= MAGIC.len() as u64 {
            let mut magic = [0; MAGIC.len()];
            file.read_exact(&mut magic)?;
            if magic != MAGIC {
                return Err(io::Error::other("not a camera frames file"));
            }
            let mut at = MAGIC.len() as u64;
            while at + HEAD <= size {
                file.seek(SeekFrom::Start(at))?;
                let (mut moment, mut length) = ([0; 8], [0; 4]);
                file.read_exact(&mut moment)?;
                file.read_exact(&mut length)?;
                let length = u32::from_be_bytes(length);
                let end = at + HEAD + u64::from(length);
                if length as usize > MOST_BYTES || end > size {
                    break;
                }
                entries.push(Entry { at: i64::from_be_bytes(moment), offset: at + HEAD, length: length as usize });
                at = end;
            }
        }
        Ok(Self { file, entries })
    }

    /// Every whole picture, in the order written.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The bytes of the picture numbered `i`.
    pub fn read(&mut self, i: usize) -> io::Result<Vec<u8>> {
        let entry = self.entries.get(i).ok_or_else(|| io::Error::other("no such picture"))?;
        let mut bytes = vec![0; entry.length];
        self.file.seek(SeekFrom::Start(entry.offset))?;
        self.file.read_exact(&mut bytes)?;
        Ok(bytes)
    }
}

/// `Track`: a file read front to back as a video's frames ask for its pictures.
#[derive(Debug)]
pub struct Track {
    reader: Reader,
    next: usize,
}

impl Track {
    /// From the first picture of `reader`.
    #[must_use]
    pub fn new(reader: Reader) -> Self {
        Self { reader, next: 0 }
    }

    /// `advanceTo(atMs)`: the newest picture at or before `at`, once, when it is a new one; none while the last stands.
    pub fn advance_to(&mut self, at: i64) -> io::Result<Option<Vec<u8>>> {
        let first = self.next;
        while render_plan::advance_camera(self.reader.entries.get(self.next).map(|entry| entry.at), at) {
            self.next += 1;
        }
        if self.next == first { Ok(None) } else { self.reader.read(self.next - 1).map(Some) }
    }
}
