//! `EvalPicturesTest`: the decklist pictures are drawn, legibly sized, the same every time, and inside what a model is sent
//! without shrinking. None is kept: `NEUE_SHOTS_OUT=<folder>` writes them there to be looked at.

use neue_core::ai::eval::decklist_pictures::{self, DecklistPicture, Look};
use neue_core::ai::vision::picture_fit;
use neue_pages::ai::eval_pictures;
use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo};

fn pixels(image: &Image) -> Vec<[u8; 4]> {
    let size = (image.width(), image.height());
    let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
    let row = size.0 as usize * 4;
    let mut bytes = vec![0; row * size.1 as usize];
    assert!(image.read_pixels(&info, &mut bytes, row, (0, 0), skia_safe::image::CachingHint::Allow));
    bytes.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
}

/// Two drawings of one picture, pixel for pixel; if they are not the same, how many are not, by how much at most, and where.
fn the_same(named: &str, width: i32, one: &[[u8; 4]], other: &[[u8; 4]]) -> Result<(), String> {
    if one.len() != other.len() {
        return Err(format!("{named}: two sizes"));
    }
    let apart = |(a, b): (&[u8; 4], &[u8; 4])| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
    let steps: Vec<u8> = one.iter().zip(other).map(apart).collect();
    let off: Vec<(usize, usize)> =
        (0..steps.len()).filter(|i| steps[*i] > 0).map(|i| (i % width as usize, i / width as usize)).collect();
    if off.is_empty() {
        return Ok(());
    }
    let ends = |all: &mut dyn Iterator<Item = usize>| all.fold((usize::MAX, 0), |(a, b), v| (a.min(v), b.max(v)));
    let (x, y) = (ends(&mut off.iter().map(|p| p.0)), ends(&mut off.iter().map(|p| p.1)));
    let most = steps.iter().max();
    Err(format!("{named}: {} pixels are not the same twice, by {most:?} at most, in {x:?} by {y:?}", off.len()))
}

/// A picture drawn twice and written twice, each a drawing of its own: the file, or what is not the same twice.
fn twice(p: &DecklistPicture) -> Result<Vec<u8>, String> {
    let image = eval_pictures::draw(p).expect("a picture");
    let (width, height) = (image.width(), image.height());
    let named = format!("{} ({:?}): {width}\u{d7}{height}", p.title, p.look);
    let first = pixels(&image);
    let (png, size) = eval_pictures::png(p).expect("a PNG");
    assert_eq!(size, (width, height));
    assert!(png.starts_with(b"\x89PNG"));
    the_same(&named, width, &first, &pixels(&eval_pictures::draw(p).expect("a picture")))?;
    // What the two files show first, and then their bytes.
    let again = eval_pictures::png(p).expect("a PNG").0;
    let shown = |file: &[u8]| pixels(&Image::from_encoded(Data::new_copy(file)).expect("a picture that opens"));
    the_same(&format!("{named}, in the first file"), width, &first, &shown(&png))?;
    the_same(&format!("{named}, in the second file"), width, &first, &shown(&again))?;
    if png != again {
        return Err(format!("{named}: one picture, and two files of {} and {} bytes", png.len(), again.len()));
    }
    Ok(png)
}

/// How often a picture may be drawn anew before what is not the same twice falls. The letters are the system's own. Of twenty new
/// Windows machines seven drew one picture's two words a little otherwise in the first run of this file, by twenty-two pixels at
/// most, and from its next drawing on the same (30 December 2026); never one of some seven hundred runs that followed another. Why
/// Windows does is not known; what is never the same still falls.
const GOES: usize = if cfg!(target_os = "windows") { 3 } else { 1 };

#[test]
fn every_picture_is_drawn_the_same_each_time_and_fits_a_model_s_eye() {
    for (i, p) in decklist_pictures::all().iter().enumerate() {
        let image = eval_pictures::draw(p).expect("a picture");
        let (width, height) = (image.width(), image.height());
        let named = format!("{} ({:?}): {width}\u{d7}{height}", p.title, p.look);
        assert!(width.max(height) <= picture_fit::LONG_SIDE, "{named}, larger than a model is sent");
        assert!(width.min(height) >= 300, "{named}");
        let pixels = pixels(&image);
        let inked = pixels.iter().filter(|p| **p != pixels[0]).count() as f64 / pixels.len() as f64;
        assert!(inked > 0.02, "{named}: only {inked:.3} of it drawn on");
        let mut said = Vec::new();
        let png = (0..GOES).find_map(|_| twice(p).map_err(|why| said.push(why)).ok());
        let png = png.unwrap_or_else(|| panic!("never the same twice: {said:#?}"));
        for why in said {
            eprintln!("settled since: {why}");
        }
        if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
            std::fs::write(format!("{out}/eval-{:02}.png", i + 1), png).expect("written");
        }
    }
}

const ROWS: &[(i32, &str)] = &[(3, "Paper Lantern"), (1, "The Lantern Keeper Who Never Once Forgot a Single Name")];

fn of(look: Look, title: &'static str) -> DecklistPicture {
    DecklistPicture { look, title, sections: &[("Main Deck", ROWS), ("Side Deck", &[(2, "Tin Heron")])] }
}

#[test]
fn each_look_is_its_own() {
    let looks = [Look::Notes, Look::NameFirst, Look::Columns, Look::Dark, Look::Sheet, Look::Photo, Look::Small];
    let size = |look| {
        let image = eval_pictures::draw(&of(look, "Lanterns")).expect("a picture");
        (image.width(), image.height())
    };
    assert_eq!(size(Look::Dark).0, 720, "a phone's width, long names wrapped");
    let (notes, small, photo) = (size(Look::Notes), size(Look::Small), size(Look::Photo));
    assert_eq!(photo, (notes.0 + 192, notes.1 + 192), "the notes on a desk");
    assert!(small.0 < notes.0 && small.1 < notes.1);
    assert!(size(Look::Columns).0 > size(Look::Columns).1, "side by side");
    for look in looks {
        let pixels = pixels(&eval_pictures::draw(&of(look, "Lanterns")).expect("a picture"));
        let paper = if look == Look::Dark { 0 } else { 255 };
        if look != Look::Photo {
            assert_eq!(pixels[0], [paper, paper, paper, 255], "{look:?}");
        }
        assert!(pixels.iter().all(|[r, g, b, _]| r == g && g == b), "{look:?} has a colour");
    }
    let bands = pixels(&eval_pictures::draw(&of(Look::Sheet, "Lanterns")).expect("a picture"));
    let width = size(Look::Sheet).0 as usize;
    let black = |row: &[[u8; 4]]| row[44..width - 44].iter().filter(|p| p[0] == 0).count() > width * 3 / 4;
    let rows = bands.chunks_exact(width).filter(|row| black(row)).count();
    assert!((60..=100).contains(&rows), "a band a section, 46 tall but for its words: {rows}");
}

#[test]
fn the_specks_are_the_list_s_own() {
    let photo = |title| pixels(&eval_pictures::draw(&of(Look::Photo, title)).expect("a picture"));
    assert!((0..GOES).any(|_| photo("Lanterns") == photo("Lanterns")) && photo("Lanterns") != photo("Lanternz"));
}
