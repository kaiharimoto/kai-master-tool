//! A whole page drawn by the Rust kit against the studio's picture of it (`fixtures/ui/kit/`, `docs/rust/R3.md`): every
//! pixel compared, and the page held to R3's raster bound, as the specimen's lines are. Where the page stands is held
//! exactly elsewhere, by the bounds of every element (`neue-kit/tests/kit_page.rs`); this says how near its pixels are.

use crate::picture::{Picture, distance};
use crate::{BOUND_ANY, BOUND_MEAN, BOUND_OVER_64};

/// How near a page's pixels are: over the ink, every pixel that is not the page's own colour in either picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PageRaster {
    /// Pixels that are ink in either picture.
    pub ink: u64,
    /// Of them, how many differ at all.
    pub differ: u64,
    /// How many by more than 64 levels.
    pub over64: u64,
    /// The sum of the differences.
    pub sum: u64,
    /// The largest difference.
    pub max: u8,
}

impl PageRaster {
    /// The share of the ink that differs at all.
    pub fn share_differ(&self) -> f64 {
        if self.ink == 0 { 0.0 } else { self.differ as f64 / self.ink as f64 }
    }

    /// The share more than 64 levels off.
    pub fn share_over64(&self) -> f64 {
        if self.ink == 0 { 0.0 } else { self.over64 as f64 / self.ink as f64 }
    }

    /// The mean difference over the ink, in levels.
    pub fn mean(&self) -> f64 {
        if self.ink == 0 { 0.0 } else { self.sum as f64 / self.ink as f64 }
    }

    /// Whether it is within R3's bound ([`BOUND_ANY`], [`BOUND_OVER_64`], [`BOUND_MEAN`]).
    pub fn within_bound(&self) -> bool {
        self.share_differ() <= BOUND_ANY && self.share_over64() <= BOUND_OVER_64 && self.mean() <= BOUND_MEAN
    }
}

/// R3's bound on one element of a page, within its own bounds: at most this share of its ink more than 64 levels off.
/// Set on 15 December 2026 from the kit's page, whose worst elements are its two titles (6.4 % in Dark), so that one
/// control drawn in another state (a tone or a weight flipped, which a whole page's share can hide) is noticed.
pub const ELEMENT_OVER_64: f64 = 0.10;

/// R3's bound on one element's mean difference over its ink, in levels: 14.7 at worst on the kit's page.
pub const ELEMENT_MEAN: f64 = 20.0;

impl PageRaster {
    /// Whether one element is within its bound ([`ELEMENT_OVER_64`], [`ELEMENT_MEAN`]).
    pub fn element_within_bound(&self) -> bool {
        self.share_over64() <= ELEMENT_OVER_64 && self.mean() <= ELEMENT_MEAN
    }
}

/// `candidate` against `reference` within `[left, top, right, bottom)` alone.
pub fn compare_within(reference: &Picture, candidate: &Picture, bounds: [u32; 4]) -> Result<PageRaster, String> {
    if (reference.width(), reference.height()) != (candidate.width(), candidate.height()) {
        return Err("the pictures are not the same size".to_string());
    }
    let [left, top, right, bottom] = bounds;
    if right > reference.width() || bottom > reference.height() || left > right || top > bottom {
        return Err(format!("{bounds:?} is not inside the page"));
    }
    let paper = reference.rgb(0, 0);
    let mut raster = PageRaster::default();
    for y in top..bottom {
        for x in left..right {
            let (a, b) = (reference.rgb(x, y), candidate.rgb(x, y));
            if a == paper && b == paper {
                continue;
            }
            raster.ink += 1;
            let d = distance(a, b);
            raster.differ += u64::from(d > 0);
            raster.over64 += u64::from(d > 64);
            raster.sum += u64::from(d);
            raster.max = raster.max.max(d);
        }
    }
    Ok(raster)
}

/// `candidate` against `reference`, the page's colour read from the reference's top-left pixel.
pub fn compare(reference: &Picture, candidate: &Picture) -> Result<PageRaster, String> {
    if (reference.width(), reference.height()) != (candidate.width(), candidate.height()) {
        return Err(format!(
            "{} x {}, and the reference is {} x {}",
            candidate.width(),
            candidate.height(),
            reference.width(),
            reference.height()
        ));
    }
    let paper = reference.rgb(0, 0);
    let mut raster = PageRaster::default();
    for y in 0..reference.height() {
        for x in 0..reference.width() {
            let (a, b) = (reference.rgb(x, y), candidate.rgb(x, y));
            if a == paper && b == paper {
                continue;
            }
            raster.ink += 1;
            let d = distance(a, b);
            raster.differ += u64::from(d > 0);
            raster.over64 += u64::from(d > 64);
            raster.sum += u64::from(d);
            raster.max = raster.max.max(d);
        }
    }
    Ok(raster)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(ink_at: u32) -> Picture {
        let (w, h) = (40, 10);
        let mut rgba = vec![255u8; (w * h * 4) as usize];
        for x in ink_at..ink_at + 10 {
            for y in 2..8 {
                let i = ((y * w + x) * 4) as usize;
                rgba[i..i + 3].copy_from_slice(&[0, 0, 0]);
            }
        }
        Picture::new(w, h, rgba).expect("a picture")
    }

    #[test]
    fn the_same_page_is_within_and_a_moved_one_is_not() {
        let same = compare(&page(5), &page(5)).expect("compared");
        assert_eq!((same.ink, same.differ), (60, 0));
        assert!(same.within_bound());
        let moved = compare(&page(5), &page(7)).expect("compared");
        assert!(!moved.within_bound(), "{moved:?}");
        assert!(compare(&page(5), &Picture::new(1, 1, vec![255; 4]).expect("one pixel")).is_err());
    }
}
