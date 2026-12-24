//! SHA-1 (`sha1.rs`), over FIPS 180-4's own examples.

use neue_core::sha1;

#[test]
fn a_print_is_sha_1s() {
    assert_eq!(sha1::of(b"abc".to_vec()), "a9993e364706816aba3e25717850c26c9cd0d89d");
    assert_eq!(sha1::of(Vec::new()), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
}
