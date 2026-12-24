//! How large a file may be that the system's picker or another app hands this one (B544): a deck's file is words, and a
//! picture is one a person chose to scan. Read whole whatever its size, one of a few hundred megabytes ended the app.

use neue_host::system::Opens;

/// The largest deck's file, in bytes. A phone holds it three times over on its way in: as it is read, as Java's words, which
/// are twice as large, and as Rust's. The largest a desk opens is more than a phone's Java has.
const DECK: u64 = 16 * 1024 * 1024;

/// The most a file opened for `kind` may hold.
pub fn most(kind: &Opens) -> u64 {
    if *kind == Opens::Deck { DECK.min(kind.most()) } else { kind.most() }
}

/// `NeueActivity.NO_MEMORY`: Java's word for a file under its limit that the device has no memory for.
pub const NO_MEMORY: &str = "no memory";

/// What is said of one that holds more, or, by Java's word `why`, that the device cannot hold.
pub fn refused(kind: &Opens, why: &str) -> String {
    if why == NO_MEMORY {
        return "That file is too large for this device to open.".into();
    }
    let (what, most) = (if *kind == Opens::Picture { "picture" } else { "file" }, most(kind) / (1024 * 1024));
    format!("That {what} is too large to open: {most} MB at most.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_of_file_has_a_limit_and_says_it() {
        assert_eq!((most(&Opens::Deck), most(&Opens::Picture)), (16_777_216, 67_108_864));
        assert_eq!(refused(&Opens::Deck, ""), "That file is too large to open: 16 MB at most.");
        assert_eq!(refused(&Opens::Picture, ""), "That picture is too large to open: 64 MB at most.");
        assert_eq!(refused(&Opens::Picture, NO_MEMORY), "That file is too large for this device to open.");
        assert_eq!(refused(&Opens::Art, ""), "That file is too large to open: 128 MB at most.");
        let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
        assert!(java.contains(&format!("static final String NO_MEMORY = \"{NO_MEMORY}\";")));
    }
}
