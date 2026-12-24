//! Git's hash of a file (`site/git_blob.rs`), over what `git hash-object` says of so many letters `a`: none, and either side of
//! where a block ends.

use neue_core::site::git_blob;

#[test]
fn a_files_hash_is_gits() {
    let said = [
        (0, "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"),
        (1, "2e65efe2a145dda7ee51d1741299f848e5bf752e"),
        (47, "5e3bf7e629b4908cce461530c17a64365cb47303"),
        (48, "12d42395b020f44bb7710113b31f688d0ebeda7c"),
        (49, "ffb9b7539bbf3f6537a2dd47b7f5d31b41d52927"),
        (55, "d1985ddc2983785702b9a90effd5aff2f7cfdca4"),
        (56, "1f973e890f52da1f22fa7e5620a628bc4ee74cb3"),
        (57, "d28c6cde5a5ab0b138bd53a288c23e8c011c4171"),
        (119, "1325c3d76ea6a66e75dce490a0b8cb8b12233ee0"),
        (120, "253af86ee859905852357aee8bd83b08601364ae"),
        (1000, "a50be72b20f0e3f078d252e8e56b11b4bec67509"),
    ];
    for (letters, sha) in said {
        assert_eq!(git_blob::sha("a".repeat(letters).as_bytes()), sha, "{letters}");
    }
}

/// FIPS 180-4's own examples.
#[test]
fn a_print_is_sha_1s() {
    assert_eq!(git_blob::plain(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    assert_eq!(git_blob::plain(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
}
