//! The smaller copies of Chessy's pictures that she is drawn from ([`Assets`](super::pictures::Assets)), and how long they are
//! kept: as many as twice what one painting of the window has needed lately, and none a few seconds after she was last drawn. A few
//! megabytes of them always stay: all of them at the size of her place in the chat, which is opened and shut all day.

use std::collections::HashMap;

use super::pictures::Sized;

/// How long after she was last drawn her copies are let go of, in milliseconds. Drawn again, they are made again.
const UNSEEN_MS: i64 = 5_000;
/// What is not worth letting go of, in bytes: every one of her pictures at the size she is drawn at in the chat at twice the pixels a
/// dp takes less than two megabytes.
const LITTLE: usize = 4 * 1024 * 1024;
/// Over how many paintings what one of them needs is looked back on.
const LATELY: u64 = 60;

/// A copy: what it is, what it takes in bytes, and the painting that last drew it.
struct Copy {
    of: Sized,
    taken: usize,
    used: u64,
}

/// The copies by picture and size in steps.
#[derive(Default)]
pub(super) struct Copies {
    kept: HashMap<(String, i32), Copy>,
    bytes: usize,
    /// The painting under way, and what it has drawn so far, in bytes.
    painting: u64,
    drawn: usize,
    /// The most a painting drew in the block of them under way, and in the one before.
    most: [usize; 2],
    /// When a painting last drew one.
    seen: Option<i64>,
}

impl Copies {
    /// The copy `key` names, made by `makes` where it is not here. None is let go of for it: the painting under way may have
    /// drawn any of them.
    pub fn of(&mut self, key: (String, i32), makes: impl FnOnce() -> Option<(Sized, usize)>) -> Option<Sized> {
        let now = self.painting;
        if let Some(copy) = self.kept.get_mut(&key) {
            if copy.used != now {
                copy.used = now;
                self.drawn += copy.taken;
            }
            return Some(copy.of.clone());
        }
        let (of, taken) = makes()?;
        self.bytes += taken;
        self.drawn += taken;
        self.kept.insert(key, Copy { of: of.clone(), taken, used: now });
        Some(of)
    }

    /// The window was painted at `time`: the copies drawn longest ago go, down to twice the most a painting lately needed.
    pub fn painted(&mut self, time: i64) {
        if self.kept.is_empty() {
            return;
        }
        if self.drawn > 0 {
            self.seen = Some(time);
        }
        // One that was made outside any painting is held from here on too.
        self.seen.get_or_insert(time);
        self.most[0] = self.most[0].max(self.drawn);
        let room = (self.most[0].max(self.most[1]) * 2).max(LITTLE);
        if self.bytes > room {
            let mut old: Vec<_> = self.kept.iter().map(|(key, copy)| (copy.used, key.clone())).collect();
            old.sort_unstable();
            for (_, key) in old {
                if self.bytes <= room {
                    break;
                }
                self.bytes -= self.kept.remove(&key).map_or(0, |copy| copy.taken);
            }
        }
        self.painting += 1;
        self.drawn = 0;
        if self.painting.is_multiple_of(LATELY) {
            self.most = [0, self.most[0]];
        }
    }

    /// Whether they may stay: a little, and none of them a whole picture under another name.
    fn little(&self) -> bool {
        self.bytes <= LITTLE && self.kept.keys().all(|(_, step)| *step > 0)
    }

    /// When all of them are to be let go of, unless she is drawn before.
    pub fn go_at(&self) -> Option<i64> {
        self.seen.filter(|_| !self.little()).map(|seen| seen.saturating_add(UNSEEN_MS))
    }

    /// Let go of, where at `time` it is time.
    pub fn rest(&mut self, time: i64) {
        if self.go_at().is_some_and(|at| time >= at) {
            *self = Copies { painting: self.painting, ..Copies::default() };
        }
    }

    /// How many there are, and what they take in bytes.
    pub fn held(&self) -> (usize, usize) {
        (self.kept.len(), self.bytes)
    }
}

#[cfg(test)]
mod tests {
    use skia_safe::{Paint, surfaces};

    use super::*;

    /// How much a picture takes here.
    const EACH: usize = 10_000;

    /// A painting that draws `which` pictures at `step`.
    fn draws(copies: &mut Copies, which: std::ops::Range<i32>, step: i32) -> usize {
        let mut made = 0;
        let image = surfaces::raster_n32_premul((1, 1)).expect("a surface").image_snapshot();
        for i in which {
            let makes = || {
                made += 1;
                Some((Sized { image: image.clone(), paint: Paint::default(), by: (1.0, 1.0), cut: true }, EACH))
            };
            copies.of((i.to_string(), step), makes).expect("a copy");
        }
        made
    }

    #[test]
    fn nothing_a_painting_drew_goes_while_it_is_under_way_and_twice_that_is_all_that_stays() {
        let mut copies = Copies::default();
        // However much one needs.
        assert_eq!(draws(&mut copies, 0..500, 0), 500);
        assert_eq!(draws(&mut copies, 0..500, 0), 0, "made once");
        copies.painted(0);
        assert_eq!(copies.held(), (500, 500 * EACH));
        // A window drawn out, a new size every painting.
        for step in 1..40 {
            assert_eq!(draws(&mut copies, 0..500, step), 500);
            copies.painted(i64::from(step));
            assert!(copies.held().1 <= 1_000 * EACH, "{:?} at {step}", copies.held());
        }
        assert_eq!(draws(&mut copies, 0..500, 39), 0, "the last is here");
    }

    #[test]
    fn made_small_what_she_needed_large_is_not_what_she_may_keep() {
        let mut copies = Copies::default();
        draws(&mut copies, 0..500, 0);
        copies.painted(0);
        for n in 0..2 * LATELY as i64 {
            draws(&mut copies, 0..3, 9);
            copies.painted(n);
        }
        assert!((3..=LITTLE / EACH).contains(&copies.held().0), "{:?}", copies.held());
    }

    #[test]
    fn a_while_after_she_was_last_drawn_all_go_whether_the_window_is_painted_or_not() {
        let mut copies = Copies::default();
        assert_eq!(copies.go_at(), None);
        draws(&mut copies, 0..900, 0);
        copies.painted(1_000);
        assert_eq!(copies.go_at(), Some(1_000 + UNSEEN_MS));
        // Painted without her, she is no less gone.
        copies.painted(3_000);
        assert_eq!(copies.go_at(), Some(1_000 + UNSEEN_MS));
        copies.rest(UNSEEN_MS);
        assert_eq!(copies.held().0, 900, "not yet");
        copies.rest(1_000 + UNSEEN_MS);
        assert_eq!((copies.held(), copies.go_at()), ((0, 0), None), "and nothing more is asked for");
        assert_eq!(draws(&mut copies, 0..900, 0), 900, "drawn again, they are made again");
    }

    #[test]
    fn a_little_of_them_stays_however_long_she_is_not_drawn() {
        let mut copies = Copies::default();
        draws(&mut copies, 0..90, 9);
        copies.painted(1_000);
        assert_eq!(copies.go_at(), None, "and no wake is asked for");
        copies.rest(1_000_000);
        assert_eq!(draws(&mut copies, 0..90, 9), 0, "they are here");
        // Not where one is the whole picture, which is not counted in what they take.
        draws(&mut copies, 0..1, 0);
        copies.painted(2_000);
        assert_eq!(copies.go_at(), Some(2_000 + UNSEEN_MS));
    }
}
