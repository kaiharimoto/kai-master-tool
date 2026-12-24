//! `SitePublisher.kt`'s `blobSha`: git's own hash of a file (`git hash-object`), which is what GitHub calls its `sha`, so a
//! file in the repository can be told for the app's.
//!
//! SHA-1 is git's name for a file here and keeps nothing safe. Held by `tests/git_blob.rs`, over what git itself says.

use crate::sha1;

/// `blobSha(bytes)`.
#[must_use]
pub fn sha(bytes: &[u8]) -> String {
    let mut whole = format!("blob {}\0", bytes.len()).into_bytes();
    whole.extend_from_slice(bytes);
    sha1::of(whole)
}
