//! Left in an older build, `rust/crates/neue-store/tests/`, and run with NEUE_AGES: see `every_age.rs`.
#![allow(clippy::expect_used)]
use std::fs;
use std::path::PathBuf;

use neue_profile::DataRoot;
use neue_store::backup;

#[test]
fn takes_what_the_laid_tree_gave() {
    let folder = std::env::var_os("NEUE_AGES").map(PathBuf::from).expect("a folder");
    let read = backup::read(&fs::read(folder.join("laid.nmtbackup")).expect("given")).expect("a backup");
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let connection = neue_store::open(&root).expect("the library");
    let done = backup::restore(&connection, &root, &read, 1_798_761_600_000).expect("put back");
    println!("{done:?}");
    let made = backup::Made { version: "1.90.3", reason: "By hand", device: "Older", at: 1_798_761_700_000 };
    fs::write(folder.join("taken-1903.nmtbackup"), backup::write(&connection, &root, &made).expect("made")).expect("there");
}
