//! The repository's own sample decks go through the port and back.
//!
//! The lanes hold the codecs to Kotlin on made-up decks and read no files. The two `.ydkx` files the repository ships
//! as samples are real decks with real payloads, so this reads each, writes it, and reads what it wrote: the deck, its
//! maker and its payload come back equal, the payload as JSON, and writing again gives the same text.

use std::fs;
use std::path::Path;

use neue_core::ydk::ydk_codec;

/// The samples, below the repository.
const SAMPLES: &[&str] = &["lab.ydkx", "ydk/lab.ydkx"];

#[test]
fn the_sample_decks_round_trip() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    for sample in SAMPLES {
        let text = fs::read_to_string(root.join(sample)).unwrap_or_else(|e| panic!("{sample}: {e}"));
        let read = ydk_codec::parse(&text);
        assert!(read.warnings.is_empty(), "{sample} reads with warnings: {:?}", read.warnings);
        assert!(read.document.is_ydkx(), "{sample} has no payload");
        assert!(!read.document.deck.main.is_empty(), "{sample} has no Main Deck");

        let written = ydk_codec::write_document(&read.document).unwrap_or_else(|e| panic!("{sample}: {e}"));
        let again = ydk_codec::parse(&written);
        assert_eq!(again.document.deck, read.document.deck, "{sample}: the deck changed");
        assert_eq!(again.document.created_by, read.document.created_by, "{sample}: its maker changed");
        assert_eq!(again.document.extended, read.document.extended, "{sample}: the payload changed as JSON");
        assert!(again.warnings.is_empty(), "{sample} written back reads with warnings: {:?}", again.warnings);

        let twice = ydk_codec::write_document(&again.document).unwrap_or_else(|e| panic!("{sample}: {e}"));
        assert_eq!(twice, written, "{sample}: writing what was written gave other text");
    }
}
