//! An installer fetched (`docs/release/UPDATES.md`): what is asked for when part of it is here already, and whether what came is
//! what GitHub published. Kotlin fetches an installer whole each time, and checks only that the server answered; here one that
//! was cut off is gone on with, and nothing is handed to the system but the very bytes of the release.
//!
//! GitHub works out each file's SHA-256 as it is uploaded and says it beside the file's name and size (`digest`,
//! `sha256:` and 64 letters). It is asked over HTTPS from the API, and the file comes from another host, so a file
//! changed on its way or at the other host is told apart.

use sha2::{Digest, Sha256};

use super::release_track::ReleaseAsset;

/// The largest installer taken. The Kotlin app's are about 210 MB.
pub const MOST: u64 = 1024 * 1024 * 1024;

/// Why an installer is not fetched, or what came is not used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// Its name is not a plain file's, or its size makes no sense.
    Odd,
    /// GitHub said no digest for it, so nothing could tell whether it is whole.
    NoDigest,
    /// It ended early: what is here, and how much there should be. What is here is kept, to go on from.
    Short(u64, u64),
    /// It is not what was published: nothing of it is kept.
    Other,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Odd | Self::NoDigest => {
                write!(f, "this release's installer cannot be checked. Take it from its page")
            }
            Self::Short(..) => write!(f, "the download was cut off. It goes on from there next time"),
            Self::Other => write!(f, "what came is not the installer that was published, so it was thrown away"),
        }
    }
}

/// An installer as GitHub describes it, looked at before anything of it is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// Its name, and the file's.
    pub name: String,
    /// Where it is.
    pub url: String,
    /// Its size.
    pub size: u64,
    /// Its SHA-256, in small letters.
    pub sha256: String,
}

impl Wanted {
    /// `asset` as something to fetch.
    ///
    /// # Errors
    ///
    /// [`Fault::Odd`] and [`Fault::NoDigest`].
    pub fn of(asset: &ReleaseAsset) -> Result<Self, Fault> {
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
        let name = &asset.name;
        let named = !name.is_empty() && name.len() <= 120 && name.chars().all(plain) && !name.starts_with('.');
        let size = u64::try_from(asset.size_bytes).ok().filter(|size| (1..=MOST).contains(size));
        let (true, Some(size)) = (named, size) else { return Err(Fault::Odd) };
        let digest = asset.digest.as_deref().and_then(|digest| digest.strip_prefix("sha256:"));
        let hex = |digest: &&str| digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit());
        let sha256 = digest.filter(hex).ok_or(Fault::NoDigest)?.to_ascii_lowercase();
        Ok(Self { name: name.clone(), url: asset.url.clone(), size, sha256 })
    }
}

/// What to do about an installer of which this much is here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Ask for it from this byte on; 0 is the whole of it.
    Fetch(u64),
    /// It may all be here: look at it.
    Look,
}

/// What to do, `here` being how many bytes of it lie on the disk.
#[must_use]
pub fn next(wanted: &Wanted, here: u64) -> Next {
    match here.cmp(&wanted.size) {
        std::cmp::Ordering::Less => Next::Fetch(here),
        std::cmp::Ordering::Equal => Next::Look,
        // More than there is of it: another file under its name.
        std::cmp::Ordering::Greater => Next::Fetch(0),
    }
}

/// Where a server that was asked from `asked` on begins, by its status and `Content-Range`: some answer with the whole file
/// however they are asked. None when it answered with another part, which fits nothing here.
#[must_use]
pub fn begins(asked: u64, status: u16, range: Option<&str>) -> Option<u64> {
    match status {
        200 => Some(0),
        206 => {
            let from = range?.strip_prefix("bytes ")?.split('-').next()?.parse::<u64>().ok()?;
            (from == asked).then_some(from)
        }
        _ => None,
    }
}

/// The bytes looked at as they come, or as they are read back.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    hash: Sha256,
    length: u64,
}

impl Seen {
    /// More of it.
    pub fn take(&mut self, bytes: &[u8]) {
        self.hash.update(bytes);
        self.length += u64::try_from(bytes.len()).unwrap_or(u64::MAX - self.length);
    }

    /// How much there was.
    #[must_use]
    pub fn length(&self) -> u64 {
        self.length
    }

    /// Whether that is the whole of `wanted`, and nothing else.
    ///
    /// # Errors
    ///
    /// [`Fault::Short`] and [`Fault::Other`].
    pub fn is(self, wanted: &Wanted) -> Result<(), Fault> {
        if self.length < wanted.size {
            return Err(Fault::Short(self.length, wanted.size));
        }
        let mut digest = String::new();
        for byte in self.hash.finalize() {
            digest.push_str(&format!("{byte:02x}"));
        }
        if self.length == wanted.size && digest == wanted.sha256 { Ok(()) } else { Err(Fault::Other) }
    }
}
