//! Chessy in poses that are the same every time, held to Kotlin's studio (`tools/shoot.sh --chessy=stills`): her three sheet
//! faces turned, talking, blinking and with her hair swung; her twenty moods, one halfway to another, and her head alone; and
//! each mood's marks in their foil. The studio draws without a graphics card and samples her pictures whole, so here she is
//! drawn from them whole; how a window samples them is held in `neue-android`'s `tests/paths.rs`. The bounds were stated before the first comparison and are not widened.
#![cfg(target_os = "linux")]

use std::path::PathBuf;

use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chessy::chessy_mood::{ChessyMarks, ChessyMood};
use neue_core::ai::chessy::chessy_mood_blend::ChessyMoodBlend;
use neue_core::ai::chessy::chessy_rig::{ChessyFrame, ChessyMouth, ChessyRig, Moment};
use neue_pages::chessy::figure::{self, Figure};
use neue_pages::chessy::pictures::Assets;
use neue_specimen::picture::{Picture, distance};
use skia_safe::{AlphaType, Canvas, Color, ColorType, ImageInfo, surfaces};

/// The most one cell may differ on average, in levels of 255.
const MEAN: f64 = 1.0;
/// A point this far off is seen.
const SEEN: u8 = 32;
/// The most of a cell's points that may be.
const SHARE: f64 = 0.005;

const CELL: (u32, u32) = (240, 316);

/// A pose: her rig stepped toward an aim for a while, then a mouth, a blink or a swing set by hand.
fn pose((x, y): (f32, f32), mouth: ChessyMouth, open: f32, swing: f32) -> ChessyFrame {
    let mut rig = ChessyRig::new(2, false, 1.0);
    let moment = Moment { aim: Some((x, y)), blinks: false, ..Moment::default() };
    for _ in 0..160 {
        rig.step(16.0, &moment, None);
    }
    let mut f = rig.frame().clone();
    f.mouth = mouth;
    (f.blink, f.blink_open) = (open < 1.0, open);
    for (i, at) in f.swing_x.iter_mut().enumerate() {
        *at = if i >= 4 { swing * 0.01 } else { swing };
    }
    f.swing_y.fill(0.0);
    (f.ear_l, f.ear_r, f.bob) = (0.0, 0.0, 0.0);
    f.rim_mix = if swing == 0.0 { 0.0 } else { 1.0 };
    f
}

fn drawn(draws: impl FnOnce(&Canvas)) -> Picture {
    let (w, h) = CELL;
    let info = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(Color::WHITE);
    draws(surface.canvas());
    let pixels = surface.peek_pixels().expect("its pixels");
    Picture::new(w, h, pixels.bytes().expect("bytes").to_vec()).expect("a picture")
}

/// A square of a cell, so that a small thing left out of her is not lost in the rest: an eye is about two of them.
const SQUARE: u32 = 20;
/// Her marks alone are judged a cell at a time: their foil is a level or two off along its bands, all over them.
const WHOLE: u32 = 400;

/// How far the worst square of `ours` is from the `i`th cell of `sheet`: on average, and the share of its points that are seen
/// to be off.
fn off(sheet: &Picture, ours: &Picture, i: usize, square: u32) -> (f64, f64) {
    let (x, y) = (i as u32 % 5 * 256 + 8, i as u32 / 5 * 332 + 8);
    let mut worst = (0.0, 0.0);
    let corners = (0..CELL.1)
        .step_by(square as usize)
        .flat_map(|top| (0..CELL.0).step_by(square as usize).map(move |left| (left, top)));
    for (left, top) in corners {
        let (mut sum, mut seen, mut all) = (0.0, 0.0, 0.0);
        for py in top..(top + square).min(CELL.1) {
            for px in left..(left + square).min(CELL.0) {
                let most = distance(sheet.rgb(x + px, y + py), ours.rgb(px, py));
                sum += f64::from(most);
                seen += f64::from(u8::from(most > SEEN));
                all += 1.0;
            }
        }
        worst = (f64::max(worst.0, sum / all), f64::max(worst.1, seen / all));
    }
    worst
}

fn holds(name: &str, square: u32, cells: &[(String, Picture)]) {
    if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
        for (i, (_, ours)) in cells.iter().enumerate() {
            std::fs::write(format!("{out}/{name}-{i}.png"), ours.encode().expect("a PNG")).expect("written");
        }
    }
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/ai").join(name);
    let sheet = Picture::decode(&std::fs::read(&path).expect("the studio's sheet")).expect("a PNG");
    let mut wrong = Vec::new();
    for (i, (what, ours)) in cells.iter().enumerate() {
        let (mean, share) = off(&sheet, ours, i, square);
        if mean > MEAN || share > SHARE {
            wrong.push(format!("{i} {what}: {mean:.3} on average, {:.3} % seen", share * 100.0));
        }
    }
    assert!(wrong.is_empty(), "{name}\n{}", wrong.join("\n"));
}

fn figure(frame: &ChessyFrame, e: Expression) -> Figure<'_> {
    Figure { frame, mood: ChessyMood::of(e), body: None, blend: None, head: false, light: (0.0, 0.0) }
}

const SIZE: (f32, f32) = (CELL.0 as f32, CELL.1 as f32);

#[test]
fn her_poses_are_kotlins() {
    let all = Assets::read().expect("her pictures");
    all.as_kotlin_asks();
    let own = ChessyMouth::Own;
    let poses = [
        pose((0.0, 0.0), own, 1.0, 0.0),
        pose((-1.0, -0.6), own, 1.0, 0.0),
        pose((1.0, 0.6), own, 1.0, 0.0),
        pose((0.0, 0.0), ChessyMouth::Open, 1.0, 0.0),
        pose((0.0, 0.0), ChessyMouth::Closed, 1.0, 0.0),
        pose((0.0, 0.0), own, 0.0, 0.0),
        pose((0.0, 0.0), own, 0.5, 0.0),
        pose((0.4, 0.0), own, 1.0, 30.0),
    ];
    let mut cells = Vec::new();
    for worn in [Expression::Working, Expression::Found, Expression::Love] {
        for (i, f) in poses.iter().enumerate() {
            let ours = drawn(|canvas| figure::draw(canvas, SIZE, &all, &figure(f, worn)));
            cells.push((format!("{worn:?}, pose {i}"), ours));
        }
    }
    holds("chessy-poses.png", SQUARE, &cells);
}

#[test]
fn her_moods_are_kotlins() {
    let all = Assets::read().expect("her pictures");
    all.as_kotlin_asks();
    let rest = pose((0.0, 0.0), ChessyMouth::Own, 1.0, 0.0);
    let one = |what: String, f: &Figure<'_>| (what, drawn(|canvas| figure::draw(canvas, SIZE, &all, f)));
    let mut cells: Vec<_> = Expression::ENTRIES.into_iter().map(|e| one(format!("{e:?}"), &figure(&rest, e))).collect();
    let mut between = ChessyMoodBlend::new(false);
    between.show(Expression::Love);
    between.step(0.1);
    between.show(Expression::Angry);
    between.step(0.04);
    let halfway = Figure { blend: Some(&between), ..figure(&rest, Expression::Angry) };
    cells.push(one("loving to angry".into(), &halfway));
    cells.push(one("her head".into(), &Figure { head: true, ..figure(&rest, Expression::Idle) }));
    holds("chessy-moods.png", SQUARE, &cells);
}

/// Her at `side` pixels in `worn`, her `times` as large made that small from every one of its pixels.
fn at_a_size(all: &Assets, worn: Expression, side: usize, times: usize) -> Vec<[f64; 3]> {
    let wide = side * times;
    let mut surface = surfaces::raster_n32_premul((wide as i32, wide as i32)).expect("a surface");
    surface.canvas().clear(Color::WHITE);
    figure::still(surface.canvas(), wide as f32, all, worn, false);
    let pixels = surface.peek_pixels().expect("its pixels");
    let mut out = vec![[0.0; 3]; side * side];
    for (x, y) in (0..wide).flat_map(|y| (0..wide).map(move |x| (x, y))) {
        let c = pixels.get_color((x as i32, y as i32));
        let to = &mut out[y / times * side + x / times];
        for (sum, one) in to.iter_mut().zip([c.r(), c.g(), c.b()]) {
            *sum += f64::from(one) / (times * times) as f64;
        }
    }
    out
}

/// Skia without a graphics card samples a bent picture whole however small it is drawn: her lines broke up, and her mouth was
/// lost. Held here to her drawn eight times as large and made small from all of it; `neue-android`'s `tests/paths.rs` holds
/// her to Kotlin's own sampling, where there is GL.
#[test]
fn made_small_she_is_whole() {
    let (ours, whole) = (Assets::read().expect("her pictures"), Assets::read().expect("her pictures"));
    whole.as_kotlin_asks();
    for worn in [Expression::Idle, Expression::Found, Expression::Love] {
        let large = at_a_size(&whole, worn, 104, 8);
        let far = |all: &Assets| {
            let small = at_a_size(all, worn, 104, 1);
            let most = |a: &[f64; 3], b: &[f64; 3]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
            small.iter().zip(&large).filter(|(a, b)| most(a, b) > 48.0).count()
        };
        let (small, rough) = (far(&ours), far(&whole));
        assert!(small * 2 < rough, "{worn:?}: {small} of her pixels are far off, and {rough} from her pictures whole");
    }
}

#[test]
fn her_marks_are_kotlins() {
    let mut cells = Vec::new();
    for e in Expression::ENTRIES {
        let mut body = ChessyMarks::new(false);
        body.show(e);
        for _ in 0..40 {
            body.step(0.05);
        }
        cells.push((format!("{e:?}"), drawn(|canvas| figure::marks_alone(canvas, SIZE, &body, (-0.4, -0.6)))));
    }
    holds("chessy-marks.png", WHOLE, &cells);
}

/// `ChessyMeshLeakTest`: what this process holds of the machine's memory, in kilobytes.
fn held() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").expect("this process");
    let line = status.lines().find(|l| l.starts_with("VmRSS:")).expect("what it holds");
    line.split_whitespace().nth(1).and_then(|n| n.parse().ok()).expect("a number")
}

#[test]
fn ten_thousand_frames_of_her_leave_nothing_behind() {
    let all = Assets::read().expect("her pictures");
    let mut rig = ChessyRig::new(2, false, 1.0);
    let info = ImageInfo::new((33, 44), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    let mut frames = |n: i32| {
        for i in 0..n {
            let frame = rig.step(16.0, &Moment::default(), None).clone();
            let worn = Expression::ENTRIES[i as usize / 7 % 20];
            figure::draw(surface.canvas(), (33.0, 44.0), &all, &figure(&frame, worn));
        }
    };
    frames(1_000);
    let before = held();
    frames(10_000);
    let after = held();
    // Kotlin lost some two hundred bytes an index a frame before it was mended, which here would be hundreds of megabytes.
    assert!(after < before + 8_192, "{before} KB, then {after} KB");
}
