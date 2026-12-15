//! `cargo xtask builder-page --candidate <folder>`: the builder page drawn by the Rust pages (`cargo run -p neue-pages
//! --example builder_page -- <folder>`) against the studio's picture of the made-up scene (`fixtures/ui/builder/shots/`),
//! the whole page and every element the studio's semantics tree names each held to R3's raster bound
//! (`docs/rust/R3.md`). Where every element stands is held exactly by `neue-pages`' own test.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use neue_specimen::page;
use neue_specimen::picture::Picture;

use crate::args::{Args, Takes};
use crate::repository;

/// The shots, by name.
const PICTURES: [&str; 1] = ["plain"];

/// The properties a node is read by.
const READ: [&str; 3] = ["Text", "ContentDescription", "EditableText"];

/// Every element the studio's semantics tree names by words, with its bounds in whole pixels: each box once, however
/// many of its nodes say something of it, and none that is not on screen.
fn elements(file: &Path) -> Result<Vec<(String, [u32; 4])>, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut out = BTreeSet::new();
    for line in text.lines() {
        let node: serde_json::Value = serde_json::from_str(line).map_err(|e| format!("{}: {e}", file.display()))?;
        let bounds: Vec<f64> = node["bounds"]
            .as_array()
            .ok_or_else(|| format!("{}: a node without bounds", file.display()))?
            .iter()
            .filter_map(serde_json::Value::as_f64)
            .collect();
        let [left, top, right, bottom] = bounds[..] else {
            return Err(format!("{}: bounds of {} numbers", file.display(), bounds.len()));
        };
        if bounds.iter().any(|v| v.fract() != 0.0 || *v < 0.0) {
            return Err(format!("{}: {bounds:?} is not whole pixels", file.display()));
        }
        if right <= left || bottom <= top {
            continue;
        }
        let Some(words) = READ.iter().find_map(|p| node["props"][*p].as_str()) else { continue };
        out.insert((words.to_string(), [left as u32, top as u32, right as u32, bottom as u32]));
    }
    Ok(out.into_iter().collect())
}

pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read("builder-page", args, &[("--candidate", Takes::One)])?;
    let folder = args.one("--candidate").ok_or("builder-page: --candidate <folder> is the pages' pictures")?;
    let shots = repository().join("fixtures/ui/builder/shots");
    let read = |dir: &Path, name: &str| -> Result<Picture, String> {
        let file = dir.join(format!("{name}.png"));
        Picture::decode(&fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?)
    };
    let mut outside: Vec<String> = Vec::new();
    for name in PICTURES {
        let (studio, ours) = (read(&shots, name)?, read(Path::new(folder), name)?);
        let raster = page::compare(&studio, &ours)?;
        println!(
            "builder-page: {name}: of {} ink pixels {:.2}% differ, {:.2}% by more than 64 levels, mean {:.2}, largest {}",
            raster.ink,
            raster.share_differ() * 100.0,
            raster.share_over64() * 100.0,
            raster.mean(),
            raster.max
        );
        if !raster.within_bound() {
            outside.push(name.to_string());
        }
        let mut worst: Option<(String, page::PageRaster)> = None;
        let named = elements(&shots.join(format!("{name}.semantics.jsonl")))?;
        for (words, rect) in &named {
            let raster = page::compare_within(&studio, &ours, *rect)?;
            let element = format!("{words} {rect:?}");
            if !raster.element_within_bound() {
                outside.push(format!("{name}: {element}"));
            }
            if worst.as_ref().is_none_or(|(_, w)| raster.share_over64() > w.share_over64()) {
                worst = Some((element, raster));
            }
        }
        if let Some((element, raster)) = worst {
            println!(
                "builder-page: {name}: of {} elements the worst is {element}: {:.2}% of its ink more than 64 levels off, \
                 mean {:.2}",
                named.len(),
                raster.share_over64() * 100.0,
                raster.mean()
            );
        }
    }
    if outside.is_empty() {
        println!("builder-page: every picture and element is within the bound");
        Ok(())
    } else {
        Err(format!("builder-page: outside the bound: {}", outside.join(", ")))
    }
}
