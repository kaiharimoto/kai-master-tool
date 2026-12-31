//! `GuideHomeCover.kt` and the pictures of a custom home (`TextPhoto`): the cover on the grid its author chose, its art a
//! still plate, and a photograph beside the paragraph it belongs to. The plate's light, which follows the pointer in
//! Kotlin's window, is the page's own in the browser, as it is on Android.

use std::rc::Rc;

use neue_core::ai::report::book::book_flow::BookFlow;
use neue_core::ai::report::book::book_grid::{self, BookGrid};
use neue_core::ai::report::book::book_pdf;
use neue_core::ai::report::book::guide_home::GuideHome;
use neue_core::ai::report::book::ink::{Area, Drawing};
use neue_core::ai::report::book::key_tagline;
use neue_core::ai::report::book::pen::{Setting, two};
use neue_core::kotlin;
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node, Painter, Rect};
use skia_safe::{Canvas, CubicResampler, Image, Paint, SamplingOptions};

use crate::faces::skia_rect;

/// A home's cover, and where its art stands in it, in points.
pub struct HomeCover {
    /// Its words, and the places to touch.
    pub drawing: Rc<Drawing>,
    /// The art's left edge.
    pub art_x: f32,
    /// Its width and height.
    pub art: (f32, f32),
}

/// `homeCover`: the same grid as the live cover, its chapters and where they are touched as tall as their titles.
/// `has_poster` keeps room for the art of a pack.
pub fn cover(flow: &BookFlow<'_>, has_poster: bool, grid: BookGrid) -> HomeCover {
    let phone = grid == book_grid::PHONE;
    let (book, home) = (flow.book, &flow.book.home);
    let size = if phone { &home.mobile_size } else { &home.desktop_size };
    let custom = home.artwork == "custom";
    let picture = if home.artwork == "cover" { book_pdf::hero(book) } else { None };
    let columns = match size.as_str() {
        _ if picture.is_none() && !(custom && has_poster) => 0,
        "small" => 2,
        "medium" => {
            if grid == book_grid::WIDE {
                4
            } else {
                3
            }
        }
        _ if phone => 6,
        _ => grid.columns / 2,
    };
    let art_wide = if columns == 0 { 0.0 } else { grid.span(columns) };
    let art_tall = if custom { (art_wide * 6.0 / 5.0).min(624.0) } else { art_wide };
    let content = grid.between_margins();
    let art_x = if size == "medium" && columns > 0 { content - art_wide } else { 0.0 };
    let stacked = columns == grid.columns;
    let beside = !phone && size == "large" && columns > 0;
    let line = book_grid::LINE;
    let copy_x = if art_x == 0.0 && !stacked { grid.col(columns + 1) } else { 0.0 };
    let copy_wide = (if art_x > 0.0 { art_x - grid.gutter } else { content }) - copy_x;
    let facts = &flow.known.facts;
    let drawing = flow.pen().record(content, |pen| {
        let (big, body) = (grid.scale.big, grid.scale.body);
        if let Some(picture) = &picture {
            pen.square(picture, art_x, 0.0, art_wide);
        }
        let mut y = if stacked { art_tall + line } else { 0.0 };
        y += pen.set(&book.title, copy_x, y, copy_wide, big);
        if !kotlin::is_blank(&book.big_idea) {
            y += line;
            y += pen.set(&book.big_idea, copy_x, y, copy_wide, body);
        }
        if facts.deck_size > 0 && book.key_tagline.template != key_tagline::DECK_SIZE {
            y += line;
            y += pen.label(&format!("{} cards in the Main Deck", facts.deck_size), copy_x, y, copy_wide);
        }
        if !beside {
            y = y.max(art_tall);
        }
        let x = if beside { copy_x } else { 0.0 };
        let wide = content - x;
        let indent = if wide < 400.0 { 48.0 } else { grid.col(2) };
        if let Some(tag) = book.key_tagline.resolve(facts) {
            y += line;
            let fits = pen.faces.regular.width(&tag.value, big.size, 0.0) <= indent - grid.gutter;
            let apart = !tag.value.is_empty() && fits;
            let tall = pen.set(&tag.value, x, y, if apart { indent - grid.gutter } else { wide }, big);
            let from = if apart { x + indent } else { x };
            if !apart {
                y += tall;
            }
            let caption = pen.set(&tag.text, from, y, content - from, body);
            y += caption.max(if apart { tall } else { 0.0 });
        }
        y += line;
        for (i, chapter) in book.chapters.iter().enumerate() {
            let number = two(i32::try_from(i + 1).unwrap_or(i32::MAX));
            pen.set(&number, x, y, indent - grid.gutter, Setting::from(body).in_face(grid.scale.label.weight));
            let tall = line.max(pen.set(&chapter.title, x + indent, y, wide - indent, body));
            pen.ink.tag(&format!("chapter:{}", chapter.id), Area::new(x, y, wide, tall));
            y += tall;
        }
        for back in flow.back(&|_| String::new()) {
            let tall = pen.set(&back.title, x + indent, y, wide - indent, body);
            pen.ink.tag(&format!("chapter:{}", back.id), Area::new(x, y, wide, tall));
            y += tall;
        }
        y.max(art_tall)
    });
    HomeCover { drawing: Rc::new(drawing), art_x, art: (art_wide, art_tall) }
}

/// Whether a home is drawn with a pack of its own.
pub fn has_pack(home: &GuideHome) -> bool {
    home.artwork == "custom" && !kotlin::is_blank(&home.asset_id)
}

/// `image` whole inside `size` pixels, in the middle (`ContentScale.Fit`), called `said` to a screen reader.
pub fn picture(image: Image, size: (i32, i32), said: Option<&str>) -> Node {
    let draw = Painter::still(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        let (wide, tall) = (bounds.width as f32, bounds.height as f32);
        let scale = (wide / image.width() as f32).min(tall / image.height() as f32);
        let [w, h] = [image.width(), image.height()].map(|side| (side as f32 * scale).round() as i32);
        let to = Rect {
            x: bounds.x + ((bounds.width - w) as f32 / 2.0).round() as i32,
            y: bounds.y + ((bounds.height - h) as f32 / 2.0).round() as i32,
            width: w,
            height: h,
        };
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        let sampling = SamplingOptions::from(CubicResampler::mitchell());
        canvas.draw_image_rect_with_sampling_options(&image, None, skia_rect(to), sampling, &paint);
    }));
    let mut chain = vec![Modifier::Width(size.0), Modifier::Height(size.1), Modifier::Draw(draw)];
    chain.extend(said.map(|said| Modifier::Describes(said.to_string())));
    Node::space().outside(chain)
}

/// A photograph as wide as `room` pixels lets it be, 390 dp at the most, its own shape kept.
pub fn photo(kit: &Kit, image: Image, room: i32, said: &str) -> Node {
    let wide = room.min(kit.px(390.0));
    let tall = (wide as f32 * image.height() as f32 / image.width().max(1) as f32).round() as i32;
    let said = Some(said).filter(|said| !kotlin::is_blank(said));
    picture(image, (wide, tall), said).outside(vec![Modifier::Padding(0, 0, 0, kit.px(20.0))])
}
