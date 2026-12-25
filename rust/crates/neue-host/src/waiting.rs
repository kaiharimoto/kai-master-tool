//! What a person sees while a first start copies their data, or a way back puts it in its place, where that takes longer than a
//! moment: one page in the kit's words, on the desk in a window of its own and on Android in the app's. It is drawn before anything of
//! theirs is read, so it is always the light look, and it is handed the count and nothing else.

use neue_core::data::pool_sync::grouped;
use neue_kit::fonts::Fonts;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, Constraints, Modifier, Node, measure};
use neue_kit::tokens::{Look, tokens};
use neue_store::watch::Far;
use skia_safe::Canvas;
use skia_safe::textlayout::TextAlign;

/// How long a start may take before the page is shown.
pub const SHOWN_AFTER: std::time::Duration = std::time::Duration::from_secs(1);
/// How often it looks how far the copy is.
pub const LOOKS: std::time::Duration = std::time::Duration::from_millis(100);
/// How large its window opens on a desk, in dp.
pub const SIZE: (f64, f64) = (560.0, 220.0);

/// The room round its words, in dp.
const PADDING: f32 = 32.0;

/// What the page says: its heading, how far it is, and what the person may count on.
#[must_use]
pub fn words(far: Far, desk: bool) -> [String; 3] {
    let count = |n: usize| grouped(i64::try_from(n).unwrap_or(i64::MAX));
    let Far { done, of, back } = far;
    let title =
        if back { "Putting back the data that was kept" } else { "Making a copy of your data before the first start" };
    let progress = match (done, of) {
        (_, 0) => "Looking through your files".to_string(),
        (done, of) if done >= of => "Checking the copy".to_string(),
        (done, of) => format!("{} of {} {}", count(done), count(of), if of == 1 { "file" } else { "files" }),
    };
    let promise = match (back, desk) {
        (true, _) => "What is here now is kept as well.",
        (false, true) => {
            "Nothing of yours is changed meanwhile. Close this window to stop: the half copy is removed, and the next start \
             begins again."
        }
        (false, false) => "Nothing of yours is changed meanwhile. Keep Neue open until it is done.",
    };
    [title.to_string(), progress, promise.to_string()]
}

/// The page drawn on `canvas`, `size` pixels large at `density` pixels a dp, clear of the system's `insets` (left, top, right, bottom).
pub fn paint(
    canvas: &Canvas,
    fonts: &Fonts,
    (size, density): ((i32, i32), f32),
    insets: (i32, i32, i32, i32),
    [title, progress, promise]: &[String; 3],
) {
    let kit = Kit::new(fonts.clone(), *tokens().colors(Look::Light, false), density);
    canvas.clear(kit.colors.paper);
    let (left, top, right, bottom) = insets;
    let room = kit.px(PADDING);
    let said = vec![
        // On a phone the heading takes two lines.
        kit.nu_text(title, Role::Title, kit.colors.ink, None, TextAlign::Left),
        kit.words(progress, false, false),
        kit.words(promise, false, true),
    ];
    let page = Node::column(kit.px(tokens().grid.line as f32), Bias::START, said).with(Modifier::Padding(
        left + room,
        top + room,
        right + room,
        bottom + room,
    ));
    measure(&page, Constraints::fixed(size.0.max(1), size.1.max(1))).paint(canvas);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn far(done: usize, of: usize) -> Far {
        Far { done, of, back: false }
    }

    #[test]
    fn it_says_how_far_the_copy_is() {
        let progress = |far: Far| words(far, true)[1].clone();
        assert_eq!(progress(far(0, 0)), "Looking through your files");
        assert_eq!(progress(far(1_204, 5_988)), "1,204 of 5,988 files");
        assert_eq!(progress(far(0, 1)), "0 of 1 file");
        assert_eq!(progress(far(5_988, 5_988)), "Checking the copy");
    }

    /// Only a desk has a window to close, and a way back changes things, so neither says what is not so.
    #[test]
    fn it_promises_only_what_holds() {
        assert!(words(far(1, 2), true)[2].contains("Close this window to stop"));
        assert!(!words(far(1, 2), false)[2].contains("window"));
        assert!(!words(Far { back: true, ..far(1, 2) }, true)[2].contains("Nothing of yours is changed"));
    }

    /// Every word is inside the smallest window it is drawn in: a desk's own, and a phone's under its bars.
    #[test]
    fn its_words_stand_inside_the_window() {
        let fonts = Fonts::new().expect("the family");
        for (size, density, insets, desk) in
            [((560, 220), 1.0, (0, 0, 0, 0), true), ((720, 1_560), 2.0, (0, 96, 0, 48), false)]
        {
            let mut surface = skia_safe::surfaces::raster_n32_premul(size).expect("a surface");
            paint(surface.canvas(), &fonts, (size, density), insets, &words(far(1_204, 5_988), desk));
            if let Ok(folder) = std::env::var("NEUE_WAITING_PICTURES") {
                let picture = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, None);
                std::fs::write(format!("{folder}/{}.png", size.0), &*picture.expect("a picture")).expect("written");
            }
            let pixels = surface.peek_pixels().expect("its pixels");
            let paper = pixels.get_color((0, 0));
            let (mut inked, edge) = (0, (16.0 * density) as i32);
            for y in 0..size.1 {
                for x in 0..size.0 {
                    if pixels.get_color((x, y)) != paper {
                        inked += 1;
                        let inside =
                            x >= edge && x < size.0 - edge && y >= insets.1 + edge && y < size.1 - insets.3 - edge;
                        assert!(inside, "something at {x}, {y} of {size:?}");
                    }
                }
            }
            assert!(inked > 500, "{inked} pixels of words");
        }
    }
}
