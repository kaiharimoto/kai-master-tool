//! Hands the program the skia-safe version this build is locked to, read from `Cargo.lock`, so that a sidecar names
//! the version that drew its picture and nothing has to be kept in step by hand.

use std::fs;

fn main() {
    println!("cargo:rerun-if-changed=Cargo.lock");
    let lock = fs::read_to_string("Cargo.lock").expect("Cargo.lock beside Cargo.toml");
    let version = lock
        .split("[[package]]")
        .find(|package| package.lines().any(|line| line == "name = \"skia-safe\""))
        .and_then(|package| package.lines().find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"')))
        .expect("skia-safe in Cargo.lock");
    println!("cargo:rustc-env=SKIA_SAFE_VERSION={version}");
}
