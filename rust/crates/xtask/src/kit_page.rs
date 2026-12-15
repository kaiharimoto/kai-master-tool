//! `cargo xtask kit-page --candidate <folder>`: the kit's own page drawn by the Rust kit (`cargo run -p neue-kit
//! --example kit_page`) against the studio's (`fixtures/ui/kit/`), in Light and Dark, each held to R3's raster bound
//! (`docs/rust/R3.md`). Where every element stands is held exactly by `neue-kit`'s own test.

use std::fs;
use std::path::Path;

use neue_specimen::page;
use neue_specimen::picture::Picture;

use crate::args::{Args, Takes};
use crate::repository;

/// Every element of the page the studio named, with its bounds in whole pixels, from `bounds.json`.
fn elements(reference: &Path) -> Result<Vec<(String, [u32; 4])>, String> {
    let file = reference.join("bounds.json");
    let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let named: std::collections::BTreeMap<String, [f64; 4]> =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    named
        .into_iter()
        .map(|(name, [l, t, r, b])| {
            let whole = |v: f64| {
                if v.fract() == 0.0 && v >= 0.0 {
                    Ok(v as u32)
                } else {
                    Err(format!("{name}: {v} is not a whole pixel"))
                }
            };
            Ok((name.clone(), [whole(l)?, whole(t)?, whole(r)?, whole(b)?]))
        })
        .collect()
}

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
    let mut outside: Vec<String> = Vec::new();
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
            outside.push(name.to_string());
        }
        // Each element within its own bounds too, so one control in another state cannot hide in the page's share.
        let reference_picture = read(&reference, name)?;
        let candidate_picture = read(Path::new(folder), name)?;
        let mut worst: Option<(String, page::PageRaster)> = None;
        for (element, rect) in elements(&reference)? {
            let raster = page::compare_within(&reference_picture, &candidate_picture, rect)?;
            if !raster.element_within_bound() {
                outside.push(format!("{name}: {element}"));
            }
            if worst.as_ref().is_none_or(|(_, w)| raster.share_over64() > w.share_over64()) {
                worst = Some((element, raster));
            }
        }
        if let Some((element, raster)) = worst {
            println!(
                "kit-page: {name}: its worst element is {element}: {:.2}% of its ink more than 64 levels off, mean {:.2}",
                raster.share_over64() * 100.0,
                raster.mean()
            );
        }
    }
    if outside.is_empty() {
        println!("kit-page: both pictures are within the bound");
        Ok(())
    } else {
        Err(format!("kit-page: outside the bound: {}", outside.join(", ")))
    }
}
