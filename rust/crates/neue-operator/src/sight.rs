//! What the operator sees of the window (`WindowGrab.kt`, `WindowSight.kt`): a picture of it or of a part, small enough to
//! send, with its pixels kept for a later comparison; and the window's tree, in the same pixels.
//!
//! **Whose tree.** Kotlin's window hands its semantics to Java's accessibility, and that is the tree Kotlin reads: nested, with
//! a role a node (`push button`, `text`) and the window's own frame and bars round it. This app has no system tree yet, so what
//! is read is what the page says of itself ([`Placed::presses`] and [`Placed::readings`]), the list a screen reader's tree
//! will be made of. It is flat, in the order the page is painted. It says what Kotlin's cannot: why a control is off, what its
//! tip says, that a second button opens a menu, and that something stands over it. It does not say what Kotlin's does: the
//! window's own bars, which control holds the focus, what is selected or checked, and which part stands in which.

use neue_core::ai::withheld;
use neue_core::kotlin;
use neue_core::operator::desk_sight::{ShotBox, SightNode};
use neue_kit::layout::{Placed, Property};
use neue_kit::press::Press;
use neue_pages::{builder, faces};
use skia_safe::{AlphaType, Canvas, Color, ColorType, EncodedImageFormat, Image, ImageInfo, Rect, surfaces};

/// The most points a picture on the disk may have: 200 MB while it is made smaller.
const MAX_POINTS: i64 = 50_000_000;
/// `OperatorCenter.MAX_WIDTH`.
pub const MAX_WIDTH: i32 = 1_280;
const QUALITY: u32 = 85;
/// `WindowSight.NODES`.
pub const NODES: usize = 6_000;

/// `Shot`: a picture of the window, or of a part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    /// The JPEG sent.
    pub jpeg: Vec<u8>,
    /// The window's size in its own pixels.
    pub window: (u32, u32),
    /// The part sent; none for the whole window.
    pub part: Option<ShotBox>,
    /// The pixels sent, ARGB, for a later comparison, with their size.
    pub pixels: Vec<u32>,
    /// As wide and as high as the pixels are.
    pub size: (usize, usize),
}

/// `JpegFit.Fitted`: a picture small enough to send, and the pixels it was made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fitted {
    /// The JPEG.
    pub jpeg: Vec<u8>,
    /// Its pixels, ARGB.
    pub pixels: Vec<u32>,
    /// As wide and as high as they are.
    pub size: (usize, usize),
}

/// `JpegFit.fitPart(image, part, maxWidth)`: a picture, or a part of it, as a JPEG at most so wide, on paper, with its
/// pixels.
///
/// # Errors
///
/// It could not be drawn or encoded.
pub fn fit(image: &Image, part: Option<ShotBox>, max_width: i32) -> Result<Fitted, String> {
    let from = part.unwrap_or(ShotBox { x: 0, y: 0, w: image.width(), h: image.height() });
    let scale = if from.w > max_width { max_width as f32 / from.w as f32 } else { 1.0 };
    let size = (((from.w as f32 * scale) as i32).max(1), ((from.h as f32 * scale) as i32).max(1));
    let failed = || "The picture could not be encoded".to_string();
    let mut surface = surfaces::raster_n32_premul(size).ok_or_else(failed)?;
    // JPEG has no alpha: paper under the picture, not black.
    surface.canvas().clear(Color::WHITE);
    let src = Rect::from_xywh(from.x as f32, from.y as f32, from.w as f32, from.h as f32);
    let to = Rect::from_wh(size.0 as f32, size.1 as f32);
    surface.canvas().draw_image_rect(
        image,
        Some((&src, skia_safe::canvas::SrcRectConstraint::Strict)),
        to,
        &skia_safe::Paint::default(),
    );
    let snap = surface.image_snapshot();
    let jpeg = snap.encode(None, EncodedImageFormat::JPEG, QUALITY).ok_or_else(failed)?;
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut bytes = vec![0; w * h * 4];
    let info = ImageInfo::new(size, ColorType::BGRA8888, AlphaType::Premul, None);
    if !snap.read_pixels(&info, &mut bytes, w * 4, (0, 0), skia_safe::image::CachingHint::Allow) {
        return Err(failed());
    }
    let pixel = |p: &[u8]| u32::from_le_bytes([p[0], p[1], p[2], 255]);
    Ok(Fitted { jpeg: jpeg.as_bytes().to_vec(), pixels: bytes.chunks_exact(4).map(pixel).collect(), size: (w, h) })
}

/// `JpegFit.fit(bytes, maxWidth)`: an encoded picture as a JPEG at most so wide.
///
/// # Errors
///
/// It is no picture, or could not be encoded.
pub fn fit_file(bytes: &[u8], max_width: i32) -> Result<Vec<u8>, String> {
    // A course's picture may be of a kind that Skia does not read here and the app does.
    let image = Image::from_encoded(skia_safe::Data::new_copy(bytes)).or_else(|| faces::pixels(bytes));
    let image = image.ok_or("It is not a picture that reads")?;
    // Its size is read off its head; its points are not made until it is drawn. A small file may hold a great many.
    let points = i64::from(image.width()) * i64::from(image.height());
    if points > MAX_POINTS {
        return Err(format!("It is {}\u{d7}{} points: too large to send", image.width(), image.height()));
    }
    Ok(fit(&image, None, max_width)?.jpeg)
}

/// `shot(maxWidth, crop)`: the window drawn afresh by `paint`, whatever covers it on the screen, and the part asked for.
///
/// # Errors
///
/// The window has no size, or the part is outside it.
pub fn shot(window: (u32, u32), crop: Option<ShotBox>, paint: impl FnOnce(&Canvas)) -> Result<Shot, String> {
    let size = (i32::try_from(window.0).unwrap_or(0), i32::try_from(window.1).unwrap_or(0));
    let surface = (size.0 > 0 && size.1 > 0).then(|| surfaces::raster_n32_premul(size)).flatten();
    let mut surface = surface.ok_or("No window is open")?;
    let part = match crop {
        None => None,
        Some(asked) => Some(
            ShotBox::inside(asked, window)
                .ok_or_else(|| format!("That part is outside the window ({}\u{d7}{})", window.0, window.1))?,
        ),
    };
    surface.canvas().clear(Color::WHITE);
    paint(surface.canvas());
    let Fitted { jpeg, pixels, size } = fit(&surface.image_snapshot(), part, MAX_WIDTH)?;
    Ok(Shot { jpeg, window, part, pixels, size })
}

/// How far past its edge a key is covered: what is drawn there is smoothed into its neighbours.
const EDGE: f32 = 4.0;

/// `JpegFit.covered`: one flat grey box over each of `spots`, shown or as dots, so that neither a key nor how long it is is told;
/// in the picture handed on alone, before anything is cut from it, made smaller, kept or compared.
pub fn cover(canvas: &Canvas, spots: &[[f32; 4]]) {
    for [left, top, right, bottom] in spots {
        canvas.save();
        canvas.clip_rect(Rect::new(left - EDGE, top - EDGE, right + EDGE, bottom + EDGE), None, false);
        // Cleared, so that nothing under it is left at all.
        canvas.clear(Color::from_rgb(128, 128, 128));
        canvas.restore();
    }
}

/// From this many characters a key is looked for inside other words too.
const PART: usize = 4;

/// `WindowSight.seen`: what is read, or that it is withheld: one of `keys` on the page, as it is or as dots, whose number
/// tells its length.
fn seen(text: &str, keys: &[&str]) -> Option<String> {
    let dots = text.chars().count();
    let all = dots > 0 && text.chars().all(|c| c == '\u{2022}');
    // A page draws a dot for a letter as Compose counts them, or as Rust does.
    let hides = |key: &str| all && (kotlin::length(key) == dots || key.chars().count() == dots);
    let holds = |key: &&str| text == *key || (kotlin::length(key) >= PART && text.contains(*key)) || hides(key);
    keys.iter().any(holds).then(|| withheld::KEY.to_string())
}

fn pixels(r: [f32; 4]) -> Option<ShotBox> {
    let [left, top, right, bottom] = r;
    // What is scrolled away or covered by its clip is there to be read, and nowhere to be pressed.
    (right > left && bottom > top).then(|| {
        let (x, y) = (left.floor() as i32, top.floor() as i32);
        ShotBox { x, y, w: right.ceil() as i32 - x, h: bottom.ceil() as i32 - y }
    })
}

/// What a node is called and says beside its place: `words` are those drawn inside it.
fn pressed(press: &Press, at: [f32; 4], words: &[String]) -> SightNode {
    let own = press.label.clone().filter(|l| !kotlin::is_blank(l));
    let shown = || Some(words.join(" ")).filter(|w| !kotlin::is_blank(w));
    // The name whoever answers it knows it by, only where it has no other.
    let name = own.or_else(shown).or_else(|| press.caption.clone()).unwrap_or_else(|| press.name.clone());
    let mut says: Vec<String> =
        [&press.caption, &press.tip].into_iter().flatten().filter(|w| **w != name).cloned().collect();
    if press.off
        && let Some(reason) = &press.reason
    {
        says.push(format!("off: {reason}"));
    }
    if press.menu {
        says.push("a second button opens its menu".to_string());
    }
    SightNode {
        role: if press.text { "text field" } else { "push button" }.to_string(),
        name,
        description: says.join("; "),
        states: if press.off { vec!["disabled".to_string()] } else { Vec::new() },
        bounds: pixels(at),
        children: Vec::new(),
    }
}

/// Whether the middle of `inner` is in `outer`.
fn holds(outer: [f32; 4], inner: [f32; 4]) -> bool {
    let (x, y) = (f32::midpoint(inner[0], inner[2]), f32::midpoint(inner[1], inner[3]));
    x >= outer[0] && x < outer[2] && y >= outer[1] && y < outer[3]
}

/// Whether `over` leaves nothing of `under` to press.
fn covers(over: [f32; 4], under: [f32; 4]) -> bool {
    over[0] <= under[0] && over[1] <= under[1] && over[2] >= under[2] && over[3] >= under[3]
}

fn area(r: [f32; 4]) -> f32 {
    (r[2] - r[0]) * (r[3] - r[1])
}

/// Whether nothing of `r` is on show.
fn empty(r: [f32; 4]) -> bool {
    r[2] <= r[0] || r[3] <= r[1]
}

/// `tree()`: what the page as laid out says and offers to press.
#[must_use]
pub fn tree(title: &str, window: (u32, u32), page: &Placed) -> SightNode {
    let presses = page.presses();
    // What is only in the way of a press is nothing to press.
    let offered = |press: &Press| !press.name.is_empty() || press.label.is_some();
    // The builder's cards and its search answer a press by their place, not as controls.
    let (cards, fields) = (page.targets(builder::TARGET), page.targets("field:"));
    let mut inside: Vec<Vec<String>> = vec![Vec::new(); presses.len()];
    let mut texts = Vec::new();
    let keys: Vec<&str> = page.keys_shown().into_iter().map(|(_, words)| words).collect();
    for mut reading in page.readings() {
        if let Some(withheld) = seen(&reading.value, &keys) {
            reading.value = withheld;
        }
        // The smallest thing to press that has the whole of it: what is painted over both says nothing of whose words they are.
        let on = (0..presses.len())
            .filter(|i| offered(presses[*i].0) && covers(presses[*i].1, reading.exact) && !empty(reading.exact))
            .min_by(|a, b| area(presses[*a].1).total_cmp(&area(presses[*b].1)));
        let role = match reading.property {
            Property::Text => "text",
            Property::ContentDescription => "image",
            Property::EditableText => "text field",
        };
        match on {
            // Its name, said once.
            Some(i) if presses[i].0.label.as_ref() == Some(&reading.value) => {}
            Some(i) if presses[i].0.label.is_none() && !presses[i].0.text => inside[i].push(reading.value),
            _ => texts.push(SightNode {
                role: if reading.property == Property::ContentDescription
                    && cards.iter().any(|(_, at)| holds(*at, reading.exact))
                {
                    "card"
                } else {
                    role
                }
                .to_string(),
                // A field with nothing typed in it is called what it is for.
                name: if kotlin::is_blank(&reading.value) {
                    let field = fields.iter().find(|(_, at)| holds(*at, reading.exact));
                    field.map(|(name, _)| name.replacen("field:", "", 1)).unwrap_or_default()
                } else {
                    reading.value
                },
                bounds: pixels(reading.exact),
                ..SightNode::default()
            }),
        }
    }
    let mut nodes = Vec::new();
    for (n, ((press, at), words)) in presses.iter().zip(&inside).enumerate() {
        if !offered(press) {
            continue;
        }
        let mut node = pressed(press, *at, words);
        node.name = seen(&node.name, &keys).unwrap_or(node.name);
        node.description = seen(&node.description, &keys).unwrap_or(node.description);
        // Something painted after it takes a press anywhere on it: a dialog, a menu, the ground of either.
        if node.bounds.is_some() && presses[n + 1..].iter().any(|(_, over)| covers(*over, *at)) {
            let says = if node.description.is_empty() { "" } else { "; " };
            node.description.push_str(says);
            node.description.push_str("covered by what stands over it");
        }
        nodes.push(node);
    }
    nodes.append(&mut texts);
    let more = nodes.len().saturating_sub(NODES);
    if more > 0 {
        nodes.truncate(NODES);
        nodes.push(SightNode {
            role: "note".to_string(),
            name: format!("{more} more not read: the tree is larger than {NODES} nodes"),
            ..SightNode::default()
        });
    }
    let whole = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
    SightNode {
        role: "frame".to_string(),
        name: title.to_string(),
        bounds: Some(ShotBox { x: 0, y: 0, w: whole(window.0), h: whole(window.1) }),
        children: nodes,
        ..SightNode::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two keys on one page: each covered, past its edge too, and the page round them as it was drawn.
    #[test]
    fn every_key_is_covered_and_nothing_else_is() {
        let spots = [[20.0, 20.0, 40.0, 30.0], [70.0, 60.0, 90.0, 70.0]];
        let shot = shot((120, 100), None, |canvas| {
            canvas.clear(Color::BLACK);
            cover(canvas, &spots);
        });
        let shot = shot.expect("drawn");
        let at = |x: usize, y: usize| shot.pixels[y * 120 + x];
        let (grey, black) = (0xff80_8080, 0xff00_0000);
        for [left, top, right, bottom] in spots.map(|spot| spot.map(|edge| edge as usize)) {
            for (x, y) in [(left - 4, top - 4), (right + 3, bottom + 3), (left, bottom), (right, top)] {
                assert_eq!(at(x, y), grey, "{x}, {y}");
            }
            for (x, y) in [(left - 5, top), (right + 4, top), (left, top - 5), (left, bottom + 4)] {
                assert_eq!(at(x, y), black, "{x}, {y}");
            }
        }
    }

    #[test]
    fn a_key_on_the_page_is_withheld_as_it_is_inside_other_words_and_as_dots() {
        let keys = ["made-up-0123", "abc", "\u{1d552}23456"];
        let dots = |n: usize| "\u{2022}".repeat(n);
        let hidden = Some(withheld::KEY.to_string());
        for text in ["made-up-0123", "Bearer made-up-0123.", "abc", &dots(12), &dots(3), &dots(6), &dots(7)] {
            assert_eq!(seen(text, &keys), hidden, "{text}");
        }
        for text in ["", "made-up-012", "an abc of it", &dots(5), &format!("{} left", dots(12)), "twelve chars"] {
            assert_eq!(seen(text, &keys), None, "{text}");
        }
        assert_eq!(seen("made-up-0123", &[]), None);
    }
}
