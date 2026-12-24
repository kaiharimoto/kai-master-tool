//! How large a file may be that the system's picker or another app hands this one (B544): a deck's file is words, and a
//! picture is one a person chose to scan. Read whole whatever its size, one of a few hundred megabytes ended the app.

use neue_host::system::Opens;

/// The largest deck's file, in bytes. A phone holds it three times over on its way in: as it is read, as Java's words, which
/// are twice as large, and as Rust's. The largest a desk opens is more than a phone's Java has.
const DECK: u64 = 16 * 1024 * 1024;

/// The most a file may hold that is a picture, or else a deck.
pub fn most(picture: bool) -> u64 {
    if picture { Opens::Picture.most() } else { DECK.min(Opens::Deck.most()) }
}

/// What is said of one that holds more.
pub fn refused(picture: bool) -> String {
    let (what, most) = (if picture { "picture" } else { "file" }, most(picture) / (1024 * 1024));
    format!("That {what} is too large to open: {most} MB at most.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_of_file_has_a_limit_and_says_it() {
        assert_eq!((most(false), most(true)), (16_777_216, 67_108_864));
        assert_eq!(refused(false), "That file is too large to open: 16 MB at most.");
        assert_eq!(refused(true), "That picture is too large to open: 64 MB at most.");
    }
}
