//! A foil shaded by several cores at once. Every pixel is worked out from its own place alone, so who does it changes nothing.
//!
//! A card's foil is a fraction of a millisecond's work, less than it takes to start threads for it, so a few are kept. They sleep
//! until one is handed to them, with no clock of their own, and nobody waits for one that has not woken: whoever asks takes the
//! foil a strip at a time like the rest, to its end, and then waits only for the strips the others took.

use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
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

    /// As many that ended before they were asked: one takes a strip and never gives it back.
    #[cfg(test)]
    pub(crate) fn gone(count: usize) -> Self {
        let begun = |_| {
            let (to, handed) = channel::<Handed>();
            thread::spawn(move || {
                let taken = handed.recv().map(|(foil, _)| foil.take());
                drop(handed);
                taken
            });
            to
        };
        Helpers((0..count).map(begun).collect())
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
        let mut out = vec![0; sheet.bytes(&(0..height))];
        if self.0.is_empty() || out.is_empty() {
            sheet.shade(&(0..height), &mut out);
            return out;
        }
        let rows = height.div_ceil(STRIPS * (self.0.len() + 1));
        let row = place.size.0 * 4;
        let foil = Arc::new(Shared { sheet, rows, next: AtomicUsize::new(0) });
        let (to, done) = channel();
        for helper in &self.0 {
            // One that ended takes nothing, and the rest do it all.
            let _ = helper.send((Arc::clone(&foil), to.clone()));
        }
        drop(to);
        let mut left = vec![true; height.div_ceil(rows)];
        while let Some(rows) = foil.take() {
            left[rows.start / foil.rows] = false;
            foil.sheet.shade(&rows, &mut out[rows.start * row..rows.end * row]);
        }
        while left.contains(&true) {
            let Ok((from, strip)) = done.recv() else { break };
            left[from / foil.rows] = false;
            out[from * row..from * row + strip.len()].copy_from_slice(&strip);
        }
        // One who took it and ended before it was done.
        for from in left.iter().enumerate().filter(|(_, left)| **left).map(|(n, _)| n * foil.rows) {
            let rows = from..height.min(from + foil.rows);
            foil.sheet.shade(&rows, &mut out[rows.start * row..rows.end * row]);
        }
        out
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
