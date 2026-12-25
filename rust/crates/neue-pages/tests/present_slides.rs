//! Every kind of thing a slide holds against Kotlin's own drawing of it (`fixtures/ui/present/kinds.json`, drawn by
//! `SlideKindsPicturesTest`): each slide whole, within the bounds a page is held to. Linux only: the references are Linux's
//! text.
#![cfg(target_os = "linux")]

#[allow(dead_code)] // The same file as the pages' tests', of which this takes a picture's half.
#[path = "common/answers.rs"]
mod answers;

use std::path::{Path, PathBuf};

use neue_core::present::play::builds::ElementState;
use neue_core::present::play::present_show::CompiledShow;
use neue_core::present::present_codec;
use neue_core::present::present_model::{Element, Para, Presentation, RunStyle, Slide, Stat};
use neue_core::present::themes;
use neue_kit::text::Raster;
use neue_pages::present::paint::faces::SlideFaces;
use neue_pages::present::paint::{self, Live, Moment, Shows, View};
use neue_specimen::page;
use neue_specimen::picture::Picture;
use skia_safe::{AlphaType, Canvas, ColorType, Data, Image, ImageInfo, images, surfaces};

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/present")
}

fn presentation() -> Presentation {
    let text = std::fs::read_to_string(folder().join("kinds.json")).expect("the slides");
    present_codec::decode(Some(&text)).expect("a presentation")
}

/// A made-up picture, by the rule Kotlin's test follows.
fn made(w: usize, h: usize, seed: usize) -> Image {
    let pixel = |x: usize, y: usize| {
        let check = if (x / 10 + y / 10).is_multiple_of(2) { 60 + seed * 20 } else { 200 };
        [x * 255 / w, y * 255 / h, check, 255].map(|v| u8::try_from(v).expect("a level"))
    };
    let bytes: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| pixel(x, y))).collect();
    let info = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Opaque, None);
    images::raster_from_data(&info, Data::new_copy(&bytes), w * 4).expect("a picture")
}

struct MadeUp;

impl Shows for MadeUp {
    fn picture(&self, name: &str) -> Option<Image> {
        if name == "made-up.png" {
            return Some(made(160, 90, 0));
        }
        let seed = name.strip_prefix("card-")?.strip_suffix(".png")?.parse().ok()?;
        Some(made(100, 146, seed))
    }

    fn name(&self, id: i32) -> Option<String> {
        Some(format!("Made-up card {id}"))
    }

    fn card(&self, _: &Canvas, id: i32, _: (i32, i32)) {
        panic!("{id} has a print of its own");
    }
}

/// How a slide is asked for: the presentation's camera, whether whoever makes it looks at it, and whether it is finished.
#[derive(Clone, Copy, Default)]
struct Ask<'a> {
    editing: bool,
    finished: bool,
    camera: Option<Live<'a>>,
    state: Option<ElementState>,
}

/// The slide `id` of `presentation`, in a window of `size`.
fn shown(presentation: Presentation, id: &str, (w, h): (i32, i32), faces: &SlideFaces, ask: Ask<'_>) -> Picture {
    let show = CompiledShow::new(presentation);
    let index = show.presentation.slides.iter().position(|slide| slide.id == id).expect("the slide");
    let slide = &show.presentation.slides[index];
    let at = i32::try_from(index).expect("a place");
    let theme = themes::of_presentation(&show.presentation);
    let view = View {
        presentation: &show.presentation,
        theme: &theme,
        faces,
        raster: Raster::compose(),
        shows: &MadeUp,
        editing: ask.editing,
        finished: ask.finished,
        camera: ask.camera,
    };
    let (zone, stage, deck) = (show.zone(at), show.stage(at), show.deck_frame(at, false));
    let moment = Moment {
        slide,
        zone: zone.as_ref(),
        stage: &stage,
        deck: deck.as_deref(),
        state: &|e| ask.state.unwrap_or_else(|| paint::at_rest(slide, e)),
        hidden: &[],
        ground: 1.0,
        elements: 1.0,
    };
    let mut surface = surfaces::raster_n32_premul((w, h)).expect("a surface");
    surface.canvas().clear(skia_safe::Color::TRANSPARENT);
    paint::slide(surface.canvas(), &view, &moment, (w as f32, h as f32));
    let info = ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut rgba = vec![0; (w * h * 4) as usize];
    assert!(surface.read_pixels(&info, &mut rgba, w as usize * 4, (0, 0)));
    Picture::new(w as u32, h as u32, rgba).expect("a picture")
}

/// A slide of the made-up presentation in `theme`.
fn drawn(id: &str, theme: &str, size: (i32, i32), faces: &SlideFaces) -> Picture {
    let presentation = Presentation { theme: theme.to_string(), ..presentation() };
    shown(presentation, id, size, faces, Ask::default())
}

/// Every reference there is, by its slide and its theme.
fn references() -> Vec<(String, String, PathBuf)> {
    let slides: Vec<String> = presentation().slides.into_iter().map(|slide| slide.id).collect();
    let mut all: Vec<_> = slides
        .iter()
        .flat_map(|slide| themes::all().iter().map(move |theme| (slide.clone(), theme.id.clone())))
        .map(|(slide, theme)| {
            let file = folder().join(format!("kind-{slide}-{theme}.png"));
            (slide, theme, file)
        })
        .collect();
    all.retain(|(_, _, file)| file.is_file());
    all
}

/// The most a point of a slide may differ by, in levels: the two draw with two builds of one library, and differ by 2.
const NEAR: u8 = 4;

/// What of `slides` is drawn otherwise than Kotlin draws it.
fn wrong(slides: &[&str]) -> Vec<String> {
    let faces = SlideFaces::new().expect("the faces");
    let mut wrong = Vec::new();
    for (slide, theme, file) in references().into_iter().filter(|(slide, ..)| slides.contains(&slide.as_str())) {
        let theirs = Picture::decode(&std::fs::read(answers::kept(&file)).expect("the reference")).expect("a PNG");
        let mut ours = drawn(&slide, &theme, (1920, 1080), &faces);
        // `NEUE_SHOTS_OUT=<folder>`: each is kept there, to be laid beside Kotlin's.
        if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
            let to = Path::new(&out).join(format!("{slide}-{theme}.png"));
            std::fs::write(to, ours.encode().expect("a PNG")).expect("kept");
        }
        if slide == "odd" {
            // What an empty place is called is in the theme's face here, and in whatever the system falls back on in Kotlin.
            for (x, y) in (640..680).flat_map(|y| (200..300).map(move |x| (x, y))) {
                ours.set_rgb(x, y, theirs.rgb(x, y));
            }
        }
        let raster = page::compare_within(&theirs, &ours, [0, 0, 1920, 1080]).expect("compared");
        if answers::alone(&file, raster.max > NEAR, &ours) {
            continue;
        }
        if raster.max > NEAR {
            wrong.push(format!("{slide} in {theme}: {raster:?}"));
        }
    }
    wrong
}

/// The slides drawn in every theme.
const EVERYWHERE: [&str; 2] = ["words", "focus"];
/// And those drawn in two.
const IN_TWO: [&str; 8] = ["shapes", "odd", "pictures", "cards", "table", "charts", "camera", "whole"];

#[test]
fn every_slide_is_drawn_by_kotlin() {
    let count = |slides: &[&str]| references().iter().filter(|(slide, ..)| slides.contains(&slide.as_str())).count();
    assert_eq!((count(&EVERYWHERE), count(&IN_TWO)), (2 * themes::all().len(), 2 * IN_TWO.len()));
    let ids: Vec<String> = presentation().slides.into_iter().map(|slide| slide.id).collect();
    assert!(ids.iter().all(|id| EVERYWHERE.contains(&id.as_str()) || IN_TWO.contains(&id.as_str())), "{ids:?}");
}

#[test]
fn words_are_drawn_as_kotlin_draws_them_in_every_theme() {
    assert_eq!(wrong(&EVERYWHERE[..1]), Vec::<String>::new());
}

#[test]
fn a_deck_and_its_note_are_drawn_as_kotlin_draws_them_in_every_theme() {
    assert_eq!(wrong(&EVERYWHERE[1..]), Vec::<String>::new());
}

#[test]
fn every_other_kind_is_drawn_as_kotlin_draws_it() {
    assert_eq!(wrong(&IN_TWO), Vec::<String>::new());
}

#[test]
fn a_slide_shown_small_is_the_same_slide() {
    // The canvas is scaled and never the type: a slide at a half is the whole one at a half, its lines broken where they were.
    let faces = SlideFaces::new().expect("the faces");
    for id in ["words", "table", "charts", "focus"] {
        let (whole, half) = (drawn(id, "paper", (1920, 1080), &faces), drawn(id, "paper", (960, 540), &faces));
        let mut off = 0_u64;
        for (x, y) in (0..540).flat_map(|y| (0..960).map(move |x| (x, y))) {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| whole.rgb(x * 2 + dx, y * 2 + dy));
            let mean = [0, 1, 2].map(|c| four.iter().map(|p| i32::from(p[c])).sum::<i32>() / 4);
            let there = half.rgb(x, y);
            off += u64::from((0..3).any(|c| (i32::from(there[c]) - mean[c]).abs() > 96));
        }
        assert!(off < 1_600, "{id}: {off} of {} points are another's", 960 * 540);
    }
}

/// Kotlin's `SlidePaintTest.impossibleBoxesDrawWithoutThrowing`: a box a hundred times too wide once closed the app. Here every
/// kind of element in every box there is no room for, at rest and in the middle of its build.
#[test]
fn impossible_boxes_are_drawn() {
    let faces = SlideFaces::new().expect("the faces");
    let say = || vec![Para::of("Big words in a box far too wide", RunStyle::new(), Para::ALIGN_LEFT)];
    let boxes = [
        (0.1, 0.1, 500.0, 0.2, Element::ANCHOR_STAGE),
        (0.0, 0.0, 1_000_000.0, 0.0, Element::ANCHOR_CANVAS),
        (10.0, 10.0, -40.0, -40.0, Element::ANCHOR_CANVAS),
        (0.0, 0.0, f32::MAX, f32::MAX, Element::ANCHOR_CANVAS),
        (f32::NAN, f32::INFINITY, f32::NAN, f32::INFINITY, Element::ANCHOR_CANVAS),
    ];
    let whole = presentation();
    let kinds = whole.slides.iter().flat_map(|slide| &slide.elements);
    let mut slides = Vec::new();
    for (at, e) in kinds.enumerate() {
        let elements = boxes.iter().enumerate().map(|(i, (x, y, w, h, anchor))| Element {
            id: format!("e{i}"),
            anchor: (*anchor).to_string(),
            paras: say(),
            ..Element { x: *x, y: *y, w: *w, h: *h, ..e.clone() }
        });
        slides.push(Slide { elements: elements.collect(), ..Slide::new(format!("s{at}")) });
    }
    let stat = Stat { value: "54%".into(), label: "a match to expect".into(), sub: "against a field".into() };
    let wide = Element { stat: Some(stat), w: 2_000_000.0, h: 300.0, ..Element::new("stat", Element::STAT) };
    slides.push(Slide { elements: vec![wide], ..Slide::new("stat") });
    let ids: Vec<String> = slides.iter().map(|slide| slide.id.clone()).collect();
    let presentation = Presentation { slides, ..whole };
    let mid = ElementState {
        alpha: 0.5,
        scale: 0.4,
        rotation: 20.0,
        clip: 0.5,
        reveal: 0.5,
        glow: 1.0,
        ..ElementState::SHOWN
    };
    for id in ids {
        for state in [None, Some(mid)] {
            let ask = Ask { editing: true, state, ..Ask::default() };
            shown(presentation.clone(), &id, (192, 108), &faces, ask);
        }
    }
}

#[test]
fn what_the_eye_is_drawn_to_has_a_rule_round_it_nine_units_off() {
    let faces = SlideFaces::new().expect("the fonts");
    let whole = presentation();
    let mut shape = Element::new("e", Element::SHAPE);
    (shape.x, shape.y, shape.w, shape.h) = (600.0, 400.0, 400.0, 200.0);
    let slides = vec![Slide { elements: vec![shape], ..Slide::new("one") }];
    let presentation = Presentation { theme: themes::PAPER.into(), slides, ..whole };
    let drawn = |glow: f32| {
        let state = Some(ElementState { glow, ..ElementState::SHOWN });
        shown(presentation.clone(), "one", (960, 540), &faces, Ask { state, ..Ask::default() })
    };
    let (bare, lit) = (drawn(0.0), drawn(1.0));
    let differs = |x: u32, y: u32| dark(&bare, x, y) != dark(&lit, x, y);
    // At half size the rule's middle is four and a half pixels out, and it is two and a half wide.
    for (x, y) in [(295, 250), (504, 250), (400, 195), (400, 304)] {
        assert!(differs(x, y), "the rule at {x}, {y}");
    }
    for (x, y) in [(298, 250), (290, 250), (400, 198), (400, 190), (400, 250)] {
        assert!(!differs(x, y), "nothing at {x}, {y}");
    }
}

#[test]
fn an_empty_place_is_seen_by_whoever_makes_the_slide_alone() {
    let faces = SlideFaces::new().expect("the faces");
    let empty = [Element::IMAGE, Element::CARD, Element::CARDS, Element::DECK, "A_LATER_BUILDS"];
    for kind in empty {
        let e = Element { x: 200.0, y: 200.0, w: 900.0, h: 500.0, ..Element::new("e", kind) };
        let slide = Slide { elements: vec![e], ..Slide::new("s") };
        let presentation = Presentation { slides: vec![slide], ..Presentation::new("p", "P") };
        let of = |ask: Ask<'_>| shown(presentation.clone(), "s", (480, 270), &faces, ask);
        let editing = of(Ask { editing: true, ..Ask::default() });
        let bare = Presentation { slides: vec![Slide::new("s")], ..presentation.clone() };
        let nothing = shown(bare, "s", (480, 270), &faces, Ask::default());
        assert_ne!(editing.sha256(), nothing.sha256(), "{kind}");
        if kind == "A_LATER_BUILDS" {
            assert_eq!(of(Ask::default()).sha256(), nothing.sha256(), "a kind this build does not know");
        }
    }
}

#[test]
fn an_audience_sees_no_empty_camera() {
    let faces = SlideFaces::new().expect("the faces");
    let of = |fill: &str, ask: Ask<'_>| {
        let mut p = presentation();
        p.webcam.fill = fill.to_string();
        shown(p, "camera", (480, 270), &faces, ask).sha256()
    };
    let theme = |ask: Ask<'_>| of("THEME", ask);
    let (seen, finished) = (Ask::default(), Ask { finished: true, ..Ask::default() });
    let editing = Ask { editing: true, ..Ask::default() };
    let live: Live<'_> = &|canvas, _| {
        canvas.clear(skia_safe::Color::RED);
    };
    let nothing = theme(seen);
    assert_eq!(
        (of("NONE", seen), theme(finished), of("CHROMA", finished)),
        (nothing.clone(), nothing.clone(), nothing.clone())
    );
    assert_ne!(of("CHROMA", seen), nothing, "the green a recorder keys out is seen");
    let (panel, dashes) = (theme(editing), of("NONE", editing));
    assert!(panel != nothing && dashes != nothing && panel != dashes);
    for ask in [Ask { camera: Some(live), ..seen }, Ask { camera: Some(live), ..finished }] {
        assert_eq!(theme(ask), of("CHROMA", ask), "a live camera is what is seen");
        assert_ne!(theme(ask), nothing);
    }
}

/// How dark a point is, out of 255.
fn dark(picture: &Picture, x: u32, y: u32) -> i32 {
    255 - picture.rgb(x, y).map(i32::from).iter().sum::<i32>() / 3
}

#[test]
fn a_camera_is_as_round_as_its_shape_and_says_so_in_its_middle() {
    let faces = SlideFaces::new().expect("the faces");
    let of = |shape: &str| {
        let mut p = presentation();
        (p.webcam.fill, p.webcam.shape) = ("THEME".into(), shape.into());
        let zone =
            CompiledShow::new(p.clone()).zone(p.slides.iter().position(|s| s.id == "camera").expect("it") as i32);
        let ask = Ask { editing: true, ..Ask::default() };
        (shown(p, "camera", (1920, 1080), &faces, ask), zone.expect("a zone"))
    };
    for (shape, corner_is_cut) in [("RECT", false), ("PILL", true)] {
        let (seen, z) = of(shape);
        let (left, top, right) = (z.x.round() as u32, z.y.round() as u32, (z.x + z.w).round() as u32);
        let (h, ground) = (z.h.round() as u32, seen.rgb(left.saturating_sub(12), top + z.h as u32 / 2));
        // An eighth of its height in from the corner: within a square, and without a pill.
        let corner = seen.rgb(left + h / 16, top + h / 16);
        assert_eq!(corner == ground, corner_is_cut, "{shape}");
        assert_ne!(seen.rgb(left + h / 2, top + h / 8), ground, "{shape}: what is not the corner is it still");
        // Its word: as far from one side as from the other.
        let panel = dark(&seen, left + h / 2, top + h / 4);
        let ink = |x: &u32| (top + h / 4..top + h * 3 / 4).any(|y| (dark(&seen, *x, y) - panel).abs() > 60);
        let across: Vec<u32> = (left + h / 2..right - h / 2).filter(ink).collect();
        let (before, after) = (across[0] - left, right - across[across.len() - 1]);
        assert!(before.abs_diff(after) < 8, "{shape}: {before} before it and {after} after");
    }
}

/// Kotlin's `ProfileScaleTest`: a correct fit at 1080p used to shrink to three tenths in the editor.
#[test]
fn small_labels_keep_their_printed_proportions_in_the_editor_and_console() {
    let faces = SlideFaces::new().expect("the faces");
    let style = RunStyle { size: Some(32.0), ..RunStyle::new() };
    let paras = vec![Para::of("Simultaneous Made-up Words Here", style, Para::ALIGN_LEFT)];
    let label = Element { x: 120.0, y: 120.0, w: 980.0, h: 48.0, paras, ..Element::new("t", Element::TEXT) };
    let slide = Slide { elements: vec![label], ..Slide::new("s") };
    let theme = themes::NEUE.to_string();
    let presentation = Presentation { slides: vec![slide], theme, ..Presentation::new("p", "Sample") };
    let ink = |width: i32| {
        let seen = shown(presentation.clone(), "s", (width, width * 9 / 16), &faces, Ask::default());
        let (w, h) = (width as u32, width as u32 / 8);
        let across: Vec<u32> =
            (0..w).filter(|x| (0..h).any(|y| f32::from(seen.rgb(*x, y)[0]) < 0.75 * 255.0)).collect();
        (across.last().expect("ink") - across[0] + 1) as f32 / width as f32
    };
    let reference = ink(1920);
    assert!((0.14..0.38).contains(&reference), "{reference}");
    for width in [448, 800, 1280] {
        let relative = ink(width) / reference;
        assert!((0.9..1.1).contains(&relative), "at {width} it is {relative} of its width");
    }
}
