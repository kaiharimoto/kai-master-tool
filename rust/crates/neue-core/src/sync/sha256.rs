//! SHA-256 as lowercase hex, ported from `core/sync/Sha256.kt`: what names a synced file's content
//! (`blobs/<sha-256>`) and what the guide's review is hashed with.
//!
//! Kotlin's is written out by hand, because `:core` has no platform to borrow one from. This one is the `sha2`
//! crate's: the lane holds the two to the same digests, which also checks Kotlin's against an audited one.
//!
//! Parity lane: `sha256`.

use sha2::{Digest, Sha256};

/// `Sha256.digest(bytes)`.
#[must_use]
pub fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// `Sha256.hex(bytes)`.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let digest = digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 0xf)]));
    }
    out
}

/// `Sha256.hex(text)`: the hash of the text's UTF-8.
///
/// A Kotlin `String` can hold half of a surrogate pair and a `&str` cannot hold one at all, so that case ends where
/// the text is read, not here. Whoever reads UTF-16 there has to know what the app did with one: on the JVM its
/// UTF-8 encoder writes half a pair as `?` (0x3F), not as U+FFFD, and the lane's case "a question mark" keeps both
/// digests in its note. `String::from_utf16_lossy` writes U+FFFD, which would give one text two blob names.
#[must_use]
pub fn hex_text(text: &str) -> String {
    hex(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standards_examples() {
        assert_eq!(hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex_text("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            hex_text("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }
}
