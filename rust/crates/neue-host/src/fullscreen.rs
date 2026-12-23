//! Immersive mode and the window (`Main.kt`'s watch on `h.neue.immersive`): when the window is told to fill the screen or
//! to go back, and how long its frames wait for it to.
//!
//! Kotlin on Windows swaps in a second, borderless window and hands the page over with the last frame kept as a picture
//! (`WindowHandover.kt`), since a frame of AWT's cannot lose its title bar while it shows. The window here is one that
//! can: it is told, and changes in place, so there is no page to hand over. What is left of the handover is its first
//! step: the last frame stays on screen until the window has its new size, so the page is laid out once, at the size it
//! is to have, and no frame shows the bars gone from a window that has not moved yet.

use std::time::{Duration, Instant};

/// How long a frame waits for the window's new size at most (`FREEZE_MS`): a system may answer with the size it had.
pub const WAIT: Duration = Duration::from_millis(500);

/// What the window was last told, and what it is waited for.
#[derive(Debug, Default)]
pub struct FullScreen {
    told: bool,
    /// The size it had when it was told, and when it is no longer waited for.
    waits: Option<((u32, u32), Instant)>,
    /// Whether it has filled its screen since it was told to.
    filled: bool,
}

impl FullScreen {
    /// The app says `immersive` in a window of `size` at `now`: whether the window is to be told to fill the screen, or
    /// (`false`) to go back; none when it was told so already.
    pub fn follow(&mut self, immersive: bool, size: (u32, u32), now: Instant) -> Option<bool> {
        if std::mem::replace(&mut self.told, immersive) == immersive {
            return None;
        }
        self.waits = Some((size, now + WAIT));
        self.filled = false;
        Some(immersive)
    }

    /// Whether the window was last told to fill the screen.
    pub fn told(&self) -> bool {
        self.told
    }

    /// Whether a frame waits: the window was told, and has the size it had.
    pub fn waits(&mut self, size: (u32, u32), now: Instant) -> bool {
        let waits = self.waits.is_some_and(|(had, until)| had == size && now < until);
        if !waits {
            self.waits = None;
        }
        waits
    }

    /// When a frame that waits is drawn whatever the window did.
    pub fn until(&self) -> Option<Instant> {
        self.waits.map(|(_, until)| until)
    }

    /// The window says whether it is `full`, and whether its size `fills` its screen: told to be, and full no longer once it
    /// has answered, it was taken out of it by something else (the green button, a window manager's key). A window of X11's
    /// goes on saying it is full when its manager took it out, so one that filled its screen and does not now was too.
    pub fn left(&mut self, full: bool, fills: bool) -> bool {
        if !self.told || self.waits.is_some() {
            return false;
        }
        self.filled |= fills;
        !full || (self.filled && !fills)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (u32, u32) = (1440, 900);
    const SCREEN: (u32, u32) = (1920, 1080);

    #[test]
    fn the_window_is_told_once_and_a_frame_waits_for_its_new_size() {
        let mut full = FullScreen::default();
        let now = Instant::now();
        assert_eq!(full.follow(false, WINDOW, now), None, "never told, and nothing to tell");
        assert!(!full.waits(WINDOW, now) && full.until().is_none());
        assert_eq!(full.follow(true, WINDOW, now), Some(true));
        assert_eq!(full.follow(true, WINDOW, now), None, "told already");
        assert!(full.waits(WINDOW, now));
        assert_eq!(full.until(), Some(now + WAIT));
        assert!(!full.left(false, false), "it has not answered yet");
        assert!(full.told());
        assert!(!full.waits(SCREEN, now), "it has: the frame is drawn");
        assert_eq!(full.until(), None);
        assert!(!full.waits(WINDOW, now), "and nothing waits again");
        assert_eq!(full.follow(false, SCREEN, now), Some(false));
        assert!(full.waits(SCREEN, now));
        assert!(!full.waits(WINDOW, now));
    }

    #[test]
    fn a_window_that_keeps_its_size_is_drawn_in_the_end() {
        let mut full = FullScreen::default();
        let now = Instant::now();
        full.follow(true, SCREEN, now);
        assert!(full.waits(SCREEN, now + WAIT.saturating_sub(Duration::from_millis(1))));
        assert!(!full.waits(SCREEN, now + WAIT));
        assert_eq!(full.until(), None);
    }

    #[test]
    fn full_screen_left_some_other_way_is_known_and_only_then() {
        let mut full = FullScreen::default();
        let now = Instant::now();
        assert!(!full.left(false, true), "never entered");
        full.follow(true, WINDOW, now);
        full.waits(SCREEN, now);
        assert!(!full.left(true, false), "a Mac's may stop short of its camera");
        assert!(full.left(false, false));
        assert!(!full.left(true, true));
        assert!(full.left(true, false), "it filled the screen, and does not now");
        full.follow(false, SCREEN, now);
        full.waits(WINDOW, now);
        assert!(!full.left(false, false), "left by the app itself");
        full.follow(true, WINDOW, now);
        full.waits(SCREEN, now);
        assert!(!full.left(true, false), "what it filled before is forgotten");
    }
}
