//! `SitePublisher.kt`'s `blobSha`: git's own hash of a file (`git hash-object`), which is what GitHub calls its `sha`, so a
//! file in the repository can be told for the app's.
//!
//! SHA-1 is git's name for a file here and keeps nothing safe. Held by `tests/git_blob.rs`, over what git itself says.

use std::fmt::Write;

/// `blobSha(bytes)`.
#[must_use]
pub fn sha(bytes: &[u8]) -> String {
    let mut whole = format!("blob {}\0", bytes.len()).into_bytes();
    whole.extend_from_slice(bytes);
    said(whole)
}

/// The same with nothing before it: what `AiFiles.putImage` calls a picture's file by.
#[must_use]
pub fn plain(bytes: &[u8]) -> String {
    said(bytes.to_vec())
}

fn said(text: Vec<u8>) -> String {
    let mut out = String::new();
    for word in sha1(text) {
        // A string takes whatever is written to it.
        let _ = write!(out, "{word:08x}");
    }
    out
}

/// FIPS 180-4's SHA-1.
fn sha1(mut text: Vec<u8>) -> [u32; 5] {
    let bits = u64::try_from(text.len()).unwrap_or(u64::MAX).wrapping_mul(8);
    text.push(0x80);
    while text.len() % 64 != 56 {
        text.push(0);
    }
    text.extend_from_slice(&bits.to_be_bytes());
    let mut state = [0x6745_2301_u32, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    let (blocks, _) = text.as_chunks::<64>();
    for block in blocks {
        let mut words = [0u32; 80];
        let (each, _) = block.as_chunks::<4>();
        for (word, bytes) in words.iter_mut().zip(each) {
            *word = u32::from_be_bytes(*bytes);
        }
        for at in 16..80 {
            words[at] = (words[at - 3] ^ words[at - 8] ^ words[at - 14] ^ words[at - 16]).rotate_left(1);
        }
        let mut now = state;
        for (at, word) in words.iter().enumerate() {
            let [first, second, third, fourth, fifth] = now;
            let (mixed, constant) = match at {
                0..20 => ((second & third) | (!second & fourth), 0x5A82_7999),
                20..40 => (second ^ third ^ fourth, 0x6ED9_EBA1),
                40..60 => ((second & third) | (second & fourth) | (third & fourth), 0x8F1B_BCDC),
                _ => (second ^ third ^ fourth, 0xCA62_C1D6),
            };
            let next = [mixed, fifth, constant, *word].into_iter().fold(first.rotate_left(5), u32::wrapping_add);
            now = [next, first, second.rotate_left(30), third, fourth];
        }
        for (kept, new) in state.iter_mut().zip(now) {
            *kept = kept.wrapping_add(new);
        }
    }
    state
}
