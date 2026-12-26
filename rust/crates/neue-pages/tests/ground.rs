//! Material's ground as it moves: fifteen steps a second and none at rest, the same moment before a rest and after it, the
//! pointer it answers, the fewer and larger steps of a slow machine, and what is held on it meanwhile.

mod common;

use neue_core::stored::documents;
use neue_core::stored::generated::MaterialSettings;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Node, Placed, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::ground::WindowGround;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

const SIZE: (i32, i32) = (480, 320);
const STEP: i64 = 1_000_000_000 / 15;

struct Window {
    ground: WindowGround,
    kit: Kit,
    settings: MaterialSettings,
    page: Placed,
}

impl Window {
    fn new() -> Self {
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Material, false), 1.0);
        let settings = documents::default_preferences().material;
        let page = measure(&Node::space(), Constraints::fixed(SIZE.0, SIZE.1));
        let mut window = Window { ground: WindowGround::default(), kit, settings, page };
        window.drawn();
        window
    }

    fn drawn(&mut self) -> Vec<u8> {
        let info = ImageInfo::new(SIZE, ColorType::RGBA8888, AlphaType::Premul, None);
        let mut surface = surfaces::raster(&info, None, None).expect("a surface");
        self.ground.paint(surface.canvas(), &self.kit, Some(&self.settings), SIZE, &mut self.page);
        let mut pixels = vec![0; info.compute_min_byte_size()];
        assert!(surface.read_pixels(&info, &mut pixels, info.min_row_bytes(), (0, 0)));
        pixels
    }

    /// Ticked when it says, from `from` for so many steps; when it was last ticked.
    fn runs(&mut self, from: i64, steps: usize) -> i64 {
        let (mut wall, mut taken) = (from, 0);
        while taken < steps {
            wall += self.ground.due(wall, true).expect("it moves");
            taken += usize::from(self.ground.tick(wall, true));
        }
        wall
    }
}

#[test]
fn it_steps_fifteen_times_a_second_and_asks_for_nothing_at_rest() {
    let mut window = Window::new();
    let first = window.drawn();
    assert_eq!(window.ground.due(5, false), None, "at rest as it opens");
    let end = window.runs(5, 15);
    assert!((end - 5 - 15 * STEP).abs() < 100, "a second for fifteen of them: {end}");
    let moved = window.drawn();
    assert_ne!(moved, first);
    assert_eq!(window.drawn(), moved, "painting it is not a step");
    // Told once that it rests, it is never due.
    assert_eq!(window.ground.due(end + 10, false), Some(0));
    assert!(!window.ground.tick(end + 10, false), "the last frame holds");
    assert_eq!(window.ground.due(end + 20, false), None);
    assert_eq!(window.drawn(), moved);
    // On paper there is nothing to step.
    let mut paper = WindowGround::default();
    assert_eq!((paper.due(0, true), paper.tick(0, true)), (None, false));
}

#[test]
fn a_rest_is_no_time_to_it() {
    let (mut rested, mut kept) = (Window::new(), Window::new());
    let end = rested.runs(0, 20);
    assert_eq!(kept.runs(0, 20), end);
    // A night.
    rested.ground.tick(end, false);
    let morning = end + 30_000_000_000_000;
    rested.runs(morning, 5);
    kept.runs(end, 5);
    let (a, b) = (rested.drawn(), kept.drawn());
    let far = a.iter().zip(&b).filter(|(a, b)| a.abs_diff(**b) > 2).count();
    assert!(far < a.len() / 200, "{far} of {} channels are another moment's", a.len());
}

#[test]
fn it_answers_the_pointer_and_a_phone_that_is_tipped() {
    // Its light and its wake short of the window's other side.
    let near = |part: bool| {
        let mut window = Window::new();
        let react = &mut window.settings.react;
        (react.light.r, react.wake.r, react.part.on) = (80.0, 80.0, part);
        window.drawn();
        window
    };
    let (mut alone, mut under, mut tipped) = (near(false), near(false), near(true));
    let mut wall = 0;
    for i in 0..12 {
        under.ground.points(Some((100.0 + 6.0 * i as f32, 160.0)), wall + 1);
        tipped.ground.tips(Some((0.9, -0.6)));
        for window in [&mut alone, &mut under, &mut tipped] {
            window.runs(wall, 1);
        }
        wall += STEP + 1;
    }
    let still = alone.drawn();
    let changed = |pixels: &[u8], left: usize, right: usize| {
        let at = |x: usize, y: usize| (y * SIZE.0 as usize + x) * 4;
        (0..SIZE.1 as usize)
            .flat_map(|y| (left..right).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let i = at(*x, *y);
                pixels[i..i + 3] != still[i..i + 3]
            })
            .count()
    };
    let lit = under.drawn();
    assert!(changed(&lit, 60, 240) > 2 * changed(&lit, 300, 480).max(1), "round the pointer, and far from it hardly");
    assert!(changed(&tipped.drawn(), 0, 480) > 1_000, "the layers part");
}

#[test]
fn a_slow_machine_takes_fewer_steps_and_then_larger_pixels_and_rests_at_its_own() {
    let mut window = Window::new();
    window.ground.slower(100_000);
    let end = window.runs(0, 160);
    assert_eq!(window.ground.rung(), Some(4), "ten seconds on");
    let again = window.runs(end, 4);
    assert!(again - end >= 11 * STEP, "every third step: {}", (again - end) / STEP);
    // The tile is at twice the pixel while it moves, and at its own as it rests.
    let blocks = |pixels: &[u8]| {
        let at = |x: usize, y: usize| &pixels[(y * SIZE.0 as usize + x) * 4..][..3];
        let edges = |every: usize| (every..480).step_by(every).filter(|x| at(*x, 160) != at(x - 1, 160)).count();
        (1..=16).rev().find(|every| edges(*every) == edges(1)).expect("a pixel")
    };
    let moving = blocks(&window.drawn());
    assert!(window.ground.tick(again + 1, false), "drawn once more to rest");
    let rested = blocks(&window.drawn());
    assert_eq!(moving, rested * 2, "{moving} and {rested}");
    assert!(!window.ground.tick(again + 2, false));
}

/// What a step costs, measured and never held to a number a machine might miss:
/// `cargo test --release -p neue-pages --test ground -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn a_step_in_a_window() {
    let settings = documents::default_preferences().material;
    for (size, density) in [((1920, 1080), 1.0), ((2560, 1440), 1.5), ((3840, 2160), 2.0), ((1080, 2400), 2.625)] {
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Material, false), density);
        let mut page = measure(&Node::space(), Constraints::fixed(size.0, size.1));
        let mut surface = surfaces::raster_n32_premul(size).expect("a surface");
        let mut ground = WindowGround::default();
        ground.paint(surface.canvas(), &kit, Some(&settings), size, &mut page);
        let (mut wall, mut spent) = (0, std::time::Duration::ZERO);
        for _ in 0..30 {
            wall += STEP + 1;
            ground.points(Some((300.0, 300.0)), wall);
            let begun = std::time::Instant::now();
            ground.tick(wall, true);
            spent += begun.elapsed();
        }
        println!("{size:?}: {:.2} ms a step", spent.as_secs_f64() * 1_000.0 / 30.0);
    }
}

#[test]
fn on_a_thread_it_takes_the_same_steps_a_moment_later() {
    let (mut here, mut there) = (Window::new(), Window::new());
    let waker = neue_pages::shell::Waker::default();
    there.ground.on_a_thread(waker);
    let mut wall = 0;
    there.ground.tick(wall, true);
    for _ in 0..8 {
        wall = here.runs(wall, 1);
        assert!(!there.ground.tick(wall, true), "nothing to show yet");
        assert!(there.ground.due(wall, true).is_some());
        // Asked again meanwhile, it begins nothing.
        let begun = std::time::Instant::now();
        while !there.ground.tick(wall, true) {
            assert!(begun.elapsed().as_secs() < 20, "the step never came");
            std::thread::yield_now();
        }
    }
    assert!(here.drawn() == there.drawn(), "the same picture");
    // Something opened over it while a step is away is in the picture once it is back.
    there.ground.tick(wall + STEP + 1, true);
    let at = wall + STEP + 2;
    let begun = std::time::Instant::now();
    while !there.ground.tick(at, false) {
        assert!(there.ground.due(at, false).is_some(), "it waits for what is away");
        assert!(begun.elapsed().as_secs() < 20, "the step never came");
        std::thread::yield_now();
    }
    assert_eq!(there.ground.due(at, false), None, "and for nothing after it");
}

#[test]
fn a_ground_a_dialog_recedes_runs_at_two_fifths_of_its_speed() {
    use neue_core::look::material::tile::{MaterialTile, Window};
    let settings = neue_core::stored::documents::default_preferences().material;
    let mut tile = MaterialTile::new(Window::of(240, 170, 1.0), settings, Vec::new(), false);
    assert_eq!(tile.rate().to_bits(), 1.0_f64.to_bits());
    tile.set_recede(true);
    assert_eq!(tile.rate().to_bits(), 0.4_f64.to_bits());
}

#[test]
fn it_recedes_under_a_dialog_and_comes_back_after_it() {
    use neue_kit::grounds::Ground;
    use neue_kit::layout::Modifier;
    let mut window = Window::new();
    window.runs(5, 4);
    let sum = |pixels: &[u8]| pixels.iter().map(|p| u64::from(*p)).sum::<u64>();
    let before = window.drawn();
    // A veil of no colour of its own: what differs is the ground.
    let veil = Modifier::Ground(Ground::Veil(skia_safe::Color::from_argb(0, 0, 0, 0)));
    let page = Node::space().outside(vec![Modifier::FillMaxSize, veil]);
    let bare = std::mem::replace(&mut window.page, measure(&page, Constraints::fixed(SIZE.0, SIZE.1)));
    let under = window.drawn();
    assert!(sum(&under) < sum(&before), "darker, and its layers fainter");
    window.page = bare;
    let after = window.drawn();
    let apart = before.iter().zip(&after).filter(|(a, b)| a != b).count();
    // All but the few dots that keep the size they had last, which is what a step does with a dot at the bound of two.
    assert!(apart * 50 < before.len(), "the same moment as it was: {apart} of {}", before.len());
}
