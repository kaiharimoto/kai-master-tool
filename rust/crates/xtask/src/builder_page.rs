//! `cargo xtask builder-page --candidate <folder>`: the builder page drawn by the Rust pages (`cargo run -p neue-pages
//! --example builder_page -- <folder>`) against the studio's pictures of the made-up scene (`fixtures/ui/builder/shots/`),
//! for each shot the whole page, every element the studio's semantics tree names and round every card the strips where a
//! group's outline and name tab are drawn, each held to R3's raster bound (`docs/rust/R3.md`). Where every element
//! stands is held exactly by `neue-pages`' own test.
//!
//! The shots: `plain`, the groups out As is, Fitted and Separate, `dark`, and `selected`, a card raised and read in the
//! side column.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use neue_specimen::page;
use neue_specimen::picture::Picture;

use crate::args::{Args, Takes};
use crate::repository;

/// The shots, by name (`neue_pages::scene::Shot`).
const PICTURES: [&str; 6] = ["plain", "groups-as-is", "groups-fitted", "groups-separate", "dark", "selected"];

/// What is not yet within its own bound, by shot and the element's bounds: still compared, and left out of the page and
/// of the elements held to their own bound; and what is within its own bound but left out of the page. The same lists
/// as `neue-pages/tests/pixels.rs`'s `NOT_YET` and `NOT_IN_PAGE`, which say why each is here and hold the lists to each
/// other.
const NOT_YET: &[(&str, [u32; 4])] = &[];
const NOT_IN_PAGE: &[(&str, [u32; 4])] = &[
    ("groups-separate", [142, 396, 212, 498]),
    ("groups-separate", [282, 600, 352, 702]),
    ("groups-separate", [212, 804, 282, 906]),
    ("groups-separate", [72, 906, 142, 1008]),
];

fn listed(list: &[(&str, [u32; 4])], name: &str) -> Vec<[u32; 4]> {
    list.iter().filter(|(s, _)| *s == name).map(|(_, b)| *b).collect()
}

/// The page less `left_out`.
fn page_less(studio: &Picture, ours: &Picture, left_out: &[[u32; 4]]) -> Result<page::PageRaster, String> {
    let mut raster = page::compare(studio, ours)?;
    for b in left_out {
        let left = page::compare_within(studio, ours, *b)?;
        raster.ink -= left.ink;
        raster.differ -= left.differ;
        raster.over64 -= left.over64;
        raster.sum -= left.sum;
    }
    Ok(raster)
}

/// The square of a group's colour beside its name in the Groups panel, which no node of the tree names.
const SQUARE: u32 = 16;
const SQUARE_GAP: u32 = 8;

/// A group's outline round a piece and the name tab over it, in pixels (`FRAME`, `nameTab`).
const FRAME: u32 = 5;
const TAB: u32 = 20;

/// The properties a node is read by.
const READ: [&str; 3] = ["Text", "ContentDescription", "EditableText"];

/// The first line of the words of a picture the Rust app wrote, which is of no node: Kotlin's have one there (B1432).
const OURS: &str = "{\"written\":\"by the Rust app\"}";

/// Every element the studio's semantics tree names by words, with its bounds in whole pixels: each box once, however
/// many of its nodes say something of it, and none that is not on screen; and round each card the four strips its
/// piece's outline and its group's tab are drawn in, held to the page.
fn elements(file: &Path, page: (u32, u32)) -> Result<Vec<(String, [u32; 4])>, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut out = BTreeSet::new();
    for line in text.lines().filter(|line| *line != OURS) {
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
        if bounds.iter().any(|v| *v < 0.0) {
            return Err(format!("{}: {bounds:?} is off the page", file.display()));
        }
        if right <= left || bottom <= top {
            continue;
        }
        let Some(words) = READ.iter().find_map(|p| node["props"][*p].as_str()) else { continue };
        // A box in a layer (the selected card) stands a fraction of a pixel off the grid: the whole pixels that cover it.
        let [l, t, r, b] = [left.floor() as u32, top.floor() as u32, right.ceil() as u32, bottom.ceil() as u32];
        out.insert((words.to_string(), [l, t, r, b]));
        let card =
            node["props"]["ContentDescription"].as_str().is_some_and(|w| w.starts_with("[Made-up")) && r - l >= 40;
        let group = node["props"]["EditableText"].as_str().is_some_and(|w| w.starts_with("Made-up")) && l >= 1500;
        if group {
            let (right, middle) = (l - SQUARE_GAP, u32::midpoint(t, b));
            out.insert((
                format!("the square of {words}"),
                [right - SQUARE, middle - SQUARE / 2, right, middle + SQUARE / 2],
            ));
        }
        if card {
            let held = |[l, t, r, b]: [u32; 4]| [l.min(page.0), t.min(page.1), r.min(page.0), b.min(page.1)];
            let strips = [
                ("left of", [l.saturating_sub(FRAME), t.saturating_sub(FRAME), l, b + FRAME]),
                ("right of", [r, t.saturating_sub(FRAME), r + FRAME, b + FRAME]),
                ("over", [l.saturating_sub(FRAME), t.saturating_sub(TAB), r + FRAME, t]),
                ("under", [l.saturating_sub(FRAME), b, r + FRAME, b + FRAME]),
            ];
            for (side, strip) in strips {
                let strip = held(strip);
                if strip[2] > strip[0] && strip[3] > strip[1] {
                    out.insert((format!("{side} {words}"), strip));
                }
            }
        }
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
        let waiting = listed(NOT_YET, name);
        let mut left_out = waiting.clone();
        left_out.extend(listed(NOT_IN_PAGE, name));
        // The page less what is not yet within its bound, and less what is left out of it.
        let raster = page_less(&studio, &ours, &left_out)?;
        for b in &waiting {
            if page::compare_within(&studio, &ours, *b)?.element_within_bound() {
                outside.push(format!("{name}: {b:?} is listed as not yet within its bound and is now"));
            }
        }
        if !listed(NOT_IN_PAGE, name).is_empty() && page_less(&studio, &ours, &waiting)?.within_bound() {
            outside.push(format!("{name}: the page is within its bound with what is left out of it"));
        }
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
        let named = elements(&shots.join(format!("{name}.semantics.jsonl")), (studio.width(), studio.height()))?;
        for (words, rect) in &named {
            if waiting.contains(rect) {
                continue;
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// B1432.
    #[test]
    fn the_words_of_a_picture_the_rust_app_wrote_are_read_as_kotlin_s_are() {
        let dir = tempfile::tempdir().expect("a folder");
        let node = "{\"bounds\":[10.0,20.0,60.0,36.0],\"props\":{\"Text\":\"[Groups]\"}}\n";
        let read = |text: &str| {
            let file = dir.path().join("words.semantics.jsonl");
            fs::write(&file, text).expect("written");
            elements(&file, (100, 100))
        };
        let kotlin = read(node).expect("read");
        assert_eq!(kotlin, [("[Groups]".to_string(), [10, 20, 60, 36])]);
        assert_eq!(read(&format!("{OURS}\n{node}")), Ok(kotlin));
    }
}
