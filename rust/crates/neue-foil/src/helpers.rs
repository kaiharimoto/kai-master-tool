//! A foil shaded by several cores at once. Every pixel is worked out from its own place alone, so who does it changes nothing.
//!
//! A card's foil is a fraction of a millisecond's work, less than it takes to start threads for it, so a few are kept. They sleep
//! until one is handed to them, with no clock of their own, and nobody waits for one that has not woken: whoever asks takes the
//! foil a strip at a time like the rest, to its end, and then waits only for the strips the others took.

use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, OnceLock};
use std::thread;

use crate::{Place, Sheet, Uniforms};

/// The most that shade at once, whoever asks among them: past these a foil is in too small pieces.
const MOST: usize = 8;
/// The same on a phone, whose cores are not alike and which warms.
const MOST_ON_A_PHONE: usize = 2;
/// A foil of fewer pixels than this is done sooner alone.
const ALONE: usize = 8_000;
/// About how many strips there are for each that shades: a card's middle rows are far less work than its first and last.
const STRIPS: usize = 4;

/// One foil under way.
struct Shared {
    sheet: Sheet,
    /// How many rows a strip is, and the first that nobody has taken.
    rows: usize,
    next: AtomicUsize,
}

impl Shared {
    fn take(&self) -> Option<Range<usize>> {
        let from = self.next.fetch_add(self.rows, Ordering::Relaxed);
        let height = self.sheet.place.size.1;
        (from < height).then(|| from..height.min(from + self.rows))
    }

    /// All of it, by whoever asked for it: what nobody has taken yet, and what comes of the others' by `done`.
    fn whole(&self, done: &Receiver<Strip>) -> Vec<u8> {
        let (width, height) = self.sheet.place.size;
        let row = width * 4;
        let mut out = vec![0; height * row];
        let mut left = vec![true; height.div_ceil(self.rows)];
        while let Some(rows) = self.take() {
            left[rows.start / self.rows] = false;
            self.sheet.shade(&rows, &mut out[rows.start * row..rows.end * row]);
        }
        while left.contains(&true) {
            let Ok((from, strip)) = done.recv() else { break };
            left[from / self.rows] = false;
            out[from * row..from * row + strip.len()].copy_from_slice(&strip);
        }
        // One who took it and ended before it was done.
        for from in left.iter().enumerate().filter(|(_, left)| **left).map(|(n, _)| n * self.rows) {
            let rows = from..height.min(from + self.rows);
            self.sheet.shade(&rows, &mut out[rows.start * row..rows.end * row]);
        }
        out
    }
}

/// A strip shaded: its first row, and its pixels.
type Strip = (usize, Vec<u8>);
type Handed = (Arc<Shared>, Sender<Strip>);

/// Threads that shade for whoever asks. They end when this is let go of.
pub struct Helpers(Vec<Sender<Handed>>);

impl Helpers {
    /// As many as `count`, or as the system gives.
    pub fn new(count: usize) -> Self {
        let begun = |_| {
            let (to, handed) = channel::<Handed>();
            let work = move || {
                for (foil, done) in handed {
                    while let Some(rows) = foil.take() {
                        let mut out = vec![0; foil.sheet.bytes(&rows)];
                        foil.sheet.shade(&rows, &mut out);
                        if done.send((rows.start, out)).is_err() {
                            break;
                        }
                    }
                }
            };
            thread::Builder::new().name("foil".to_string()).spawn(work).ok().map(|_| to)
        };
        Helpers((0..count).map_while(begun).collect())
    }

    /// The app's: with whoever asks, one fewer than there are cores.
    fn all() -> &'static Helpers {
        static ALL: OnceLock<Helpers> = OnceLock::new();
        ALL.get_or_init(|| {
            let most = if cfg!(target_os = "android") { MOST_ON_A_PHONE } else { MOST };
            let cores = thread::available_parallelism().map_or(1, usize::from);
            Helpers::new((cores - 1).min(most).saturating_sub(1))
        })
    }

    /// [`crate::shade`] by these and whoever asks, however small.
    pub fn shade(&self, foil: &Uniforms, back: &[f32; 9], place: Place) -> Vec<u8> {
        let sheet = Sheet::new(foil, back, place);
        let height = place.size.1;
        if self.0.is_empty() || height == 0 {
            let mut out = vec![0; sheet.bytes(&(0..height))];
            sheet.shade(&(0..height), &mut out);
            return out;
        }
        let rows = height.div_ceil(STRIPS * (self.0.len() + 1));
        let foil = Arc::new(Shared { sheet, rows, next: AtomicUsize::new(0) });
        let (to, done) = channel();
        for helper in &self.0 {
            // One that ended takes nothing, and the rest do it all.
            let _ = helper.send((Arc::clone(&foil), to.clone()));
        }
        drop(to);
        foil.whole(&done)
    }
}

/// `foil` over `place` by as many cores as it is worth.
pub(crate) fn shade(foil: &Uniforms, back: &[f32; 9], place: Place) -> Vec<u8> {
    const NONE: Helpers = Helpers(Vec::new());
    if place.size.0 * place.size.1 < ALONE {
        NONE.shade(foil, back, place)
    } else {
        Helpers::all().shade(foil, back, place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_that_were_taken_and_never_came_are_done_again() {
        let foil = Uniforms { size: [40.0, 58.0], groove: 3.0, sheet: true, ..Uniforms::default() };
        let same = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let place = Place { at: (0, 0), size: (40, 58) };
        let one = Helpers::new(0).shade(&foil, &same, place);
        // Eight strips, the last of two rows: none came, and then the second alone.
        for came in [false, true] {
            let foil = Shared { sheet: Sheet::new(&foil, &same, place), rows: 8, next: AtomicUsize::new(0) };
            let (to, done) = channel();
            for taken in 0..3 {
                let rows = foil.take().expect("a strip");
                if came && taken == 1 {
                    let mut out = vec![0; foil.sheet.bytes(&rows)];
                    foil.sheet.shade(&rows, &mut out);
                    to.send((rows.start, out)).expect("it is waited for");
                }
            }
            drop(to);
            assert_eq!(foil.whole(&done), one);
        }
    }

    #[test]
    fn helpers_who_ended_are_done_without() {
        let foil = Uniforms { size: [40.0, 58.0], groove: 3.0, sheet: true, ..Uniforms::default() };
        let same = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let place = Place { at: (0, 0), size: (40, 58) };
        let gone = Helpers(vec![channel().0, channel().0]);
        assert_eq!(gone.shade(&foil, &same, place), Helpers::new(0).shade(&foil, &same, place));
    }
}
