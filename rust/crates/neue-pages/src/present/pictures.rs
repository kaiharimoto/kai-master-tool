//! The pictures of the slides, decoded (`SlidePictures.kt`): those drawn stay, however large they are together, and past them a
//! bounded shelf of the latest, for Back and for what comes in next.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use skia_safe::Image;

/// How many pixels the shelf keeps (`recentSlidePixelBudget`): a phone's memory is a phone's.
pub const SHELF: i64 = if cfg!(target_os = "android") { 12_000_000 } else { 48_000_000 };

struct Kept {
    image: Image,
    /// The frame it was last drawn in.
    drawn: u64,
    /// Its turn among all that were asked for, the latest the highest.
    turn: u64,
}

/// `SlidePictures`. Kotlin's painter holds what it shows and the shelf only hears of it; here a picture asked for in this frame or
/// the last is one that is shown.
pub struct SlidePictures {
    shelf: i64,
    kept: RefCell<HashMap<String, Kept>>,
    frame: Cell<u64>,
    turn: Cell<u64>,
}

impl SlidePictures {
    /// An empty shelf of so many pixels.
    pub fn new(shelf: i64) -> Self {
        SlidePictures { shelf, kept: RefCell::default(), frame: Cell::new(0), turn: Cell::new(0) }
    }

    /// A frame begins.
    pub fn frame(&self) {
        self.frame.set(self.frame.get() + 1);
    }

    /// The picture of that name, if it is here still.
    pub fn get(&self, name: &str) -> Option<Image> {
        let mut kept = self.kept.borrow_mut();
        let one = kept.get_mut(name)?;
        (one.drawn, one.turn) = (self.frame.get(), self.next());
        Some(one.image.clone())
    }

    /// A picture decoded.
    pub fn put(&self, name: &str, image: Image) {
        let one = Kept { image, drawn: self.frame.get(), turn: self.next() };
        self.kept.borrow_mut().insert(name.to_string(), one);
        self.clear_away();
    }

    /// How many pixels are kept.
    pub fn held(&self) -> i64 {
        self.kept.borrow().values().map(|one| pixels(&one.image)).sum()
    }

    fn next(&self) -> u64 {
        self.turn.set(self.turn.get() + 1);
        self.turn.get()
    }

    /// The longest not asked for go first, and none that is drawn.
    fn clear_away(&self) {
        let mut over = self.held() - self.shelf;
        let mut kept = self.kept.borrow_mut();
        let shown = self.frame.get().saturating_sub(1);
        let mut away: Vec<(u64, String)> =
            kept.iter().filter(|(_, one)| one.drawn < shown).map(|(name, one)| (one.turn, name.clone())).collect();
        away.sort_unstable();
        for (_, name) in away {
            if over <= 0 {
                break;
            }
            over -= kept.remove(&name).map_or(0, |one| pixels(&one.image));
        }
    }
}

fn pixels(image: &Image) -> i64 {
    i64::from(image.width()) * i64::from(image.height())
}

#[cfg(test)]
mod tests {
    use skia_safe::surfaces;

    use super::*;

    fn picture(side: i32) -> Image {
        surfaces::raster_n32_premul((side, side)).expect("a surface").image_snapshot()
    }

    /// Kotlin's `ProfileArchiveTest.activePicturesStayAvailableWhenThePreviewShelfFills`.
    #[test]
    fn active_pictures_stay_available_when_the_preview_shelf_fills() {
        let shelf = SlidePictures::new(100);
        for name in ["shown", "old", "older"] {
            shelf.put(name, picture(8));
        }
        assert_eq!(shelf.held(), 192, "all of one frame are shown, whatever they weigh");
        for _ in 0..3 {
            shelf.frame();
            assert!(shelf.get("shown").is_some());
        }
        shelf.put("next", picture(8));
        assert_eq!(shelf.held(), 128, "what is shown and what came last, past the shelf together");
        assert!(shelf.get("shown").is_some() && shelf.get("next").is_some());
        assert!(shelf.get("old").is_none() && shelf.get("older").is_none());
    }

    #[test]
    fn the_longest_not_asked_for_goes_first_and_no_more_than_need_to() {
        let shelf = SlidePictures::new(150);
        for name in ["a", "b"] {
            shelf.put(name, picture(8));
        }
        shelf.frame();
        assert!(shelf.get("a").is_some());
        (0..3).for_each(|_| shelf.frame());
        shelf.put("c", picture(8));
        assert!(shelf.get("b").is_none() && shelf.get("a").is_some() && shelf.get("c").is_some());
        shelf.put("a", picture(2));
        assert_eq!(shelf.held(), 68, "one of a name takes the other's place");
    }
}
