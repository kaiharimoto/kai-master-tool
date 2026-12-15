//! `cargo xtask kit-page --candidate <folder>`: the kit's own page drawn by the Rust kit (`cargo run -p neue-kit
//! --example kit_page`) against the studio's (`fixtures/ui/kit/`), in Light and Dark, each held to R3's raster bound
//! (`docs/rust/R3.md`). Where every element stands is held exactly by `neue-kit`'s own test.

use std::fs;
use std::path::Path;

use neue_specimen::page;
use neue_specimen::picture::Picture;

use crate::args::{Args, Takes};
use crate::repository;

/// The page's pictures, by name.
const PICTURES: [&str; 2] = ["kit-light", "kit-dark"];

pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read("kit-page", args, &[("--candidate", Takes::One)])?;
    let folder = args.one("--candidate").ok_or("kit-page: --candidate <folder> is the kit's pictures")?;
    let reference = repository().join("fixtures/ui/kit");
    let read = |dir: &Path, name: &str| -> Result<Picture, String> {
        let file = dir.join(format!("{name}.png"));
        Picture::decode(&fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?)
    };
    let mut outside = Vec::new();
    for name in PICTURES {
        let raster = page::compare(&read(&reference, name)?, &read(Path::new(folder), name)?)?;
        println!(
            "kit-page: {name}: of {} ink pixels {:.2}% differ, {:.2}% by more than 64 levels, mean {:.2}, largest {}",
            raster.ink,
            raster.share_differ() * 100.0,
            raster.share_over64() * 100.0,
            raster.mean(),
            raster.max
        );
        if !raster.within_bound() {
            outside.push(name);
        }
    }
    if outside.is_empty() {
        println!("kit-page: both pictures are within the bound");
        Ok(())
    } else {
        Err(format!("kit-page: outside the bound: {}", outside.join(", ")))
    }
}
