//! What the measuring examples share: a full-sized made-up pool in a folder of its own, the app opened on it, and the picture it
//! is drawn in on the processor.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use neue_core::model::card::{Card, CardId};
use neue_host::{Host, Pictures, seed};
use neue_pages::faces;
use neue_profile::DataRoot;
use skia_safe::{Color, EncodedImageFormat, Paint, Surface, surfaces};

/// As many cards as the real pool holds, near enough.
const CARDS: usize = 14_000;

pub fn folder() -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    fill(&root);
    (dir, root)
}

/// The made-up scene's pool made as large as the real one, each card a copy of one of the scene's by a name of its own.
pub fn fill(root: &DataRoot) {
    let mut store = neue_store::open(root).expect("the store");
    let few = neue_store::cards::all(&store).expect("the scene's cards");
    let many: Vec<Card> = (0..CARDS)
        .map(|i| {
            let mut card = few[i % few.len()].clone();
            if i >= few.len() {
                card.id = CardId(910_000_000 + i32::try_from(i).expect("small"));
                card.name = format!("{} {i}", card.name);
            }
            card
        })
        .collect();
    neue_store::cards::replace_all(&mut store, &many, 1_797_893_759_000).expect("a full pool");
}

/// The cards drawn without their picture, as a window's own fetcher is told of them.
pub struct Waiting(pub Rc<RefCell<Vec<i32>>>);

impl Pictures for Waiting {
    fn may_ask(&self, _: &str) -> bool {
        true
    }
    fn want(&mut self, cards: Vec<(i32, String)>) {
        *self.0.borrow_mut() = cards.into_iter().map(|(card, _)| card).collect();
    }
}

/// The app, the picture it draws in, and a card's picture as the web keeps one: a JPEG of 268 by 391.
pub struct Slow {
    pub host: Host,
    pub surface: Surface,
    pub waiting: Rc<RefCell<Vec<i32>>>,
    pub jpeg: Vec<u8>,
}

/// A made-up card's picture at the size and in the kind the real ones have, busy enough to take as long to open.
pub fn jpeg() -> Vec<u8> {
    let mut surface = surfaces::raster_n32_premul((268, 391)).expect("a picture");
    let mut paint = Paint::default();
    for n in 0..4_000u32 {
        let of = |by: u32, to: u32| (n.wrapping_mul(by) >> 3) % to;
        paint.set_color(Color::from_rgb(of(7_919, 256) as u8, of(104_729, 256) as u8, of(1_299_709, 256) as u8));
        surface.canvas().draw_circle((of(15_485_863, 268) as f32, of(32_452_843, 391) as f32), 9.0, &paint);
    }
    let image = surface.image_snapshot();
    image.encode(None, EncodedImageFormat::JPEG, Some(90)).expect("a JPEG").as_bytes().to_vec()
}

impl Slow {
    pub fn draw(&mut self) {
        self.host.lay_out().expect("a page");
        self.host.paint(self.surface.canvas());
    }

    /// Drawn, then every picture it asked for opened and drawn with. A window opens them on threads of its own, which on one
    /// core take the same time from it.
    pub fn whole(&mut self) {
        self.draw();
        while !self.waiting.borrow().is_empty() {
            for card in self.waiting.take() {
                self.host.picture(card, Some(faces::decode(card, &self.jpeg).expect("it opens")));
            }
            self.draw();
        }
    }

    /// `n` frames, each after `change`, with every picture it brought.
    pub fn frames(&mut self, n: usize, mut change: impl FnMut(&mut Host, usize)) -> (f64, f64) {
        let one = |i| {
            let began = Instant::now();
            change(&mut self.host, i);
            self.host.invalidate();
            self.whole();
            began.elapsed()
        };
        spread((0..n).map(one).collect())
    }
}

/// The middle one and the one that nineteen of twenty are under, in milliseconds.
pub fn spread(mut times: Vec<Duration>) -> (f64, f64) {
    times.sort();
    let at = |part: usize| times[(times.len() * part / 100).min(times.len() - 1)].as_secs_f64() * 1000.0;
    (at(50), at(95))
}

/// What is drawn now, kept where `NEUE_SLOW_PICTURES` says, for whoever asks what was measured.
pub fn picture(surface: &mut Surface, name: &str) {
    let Some(folder) = std::env::var_os("NEUE_SLOW_PICTURES") else { return };
    let png = surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None).expect("a picture");
    std::fs::write(PathBuf::from(folder).join(name), png.as_bytes()).expect("kept");
}

/// The most memory the process has held, in megabytes; 0 where the system does not say.
pub fn peak() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    line.and_then(|line| line.split_ascii_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) / 1024
}
