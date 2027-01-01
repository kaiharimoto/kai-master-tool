//! What a person sees while a first start copies their data, or a way back puts it in its place, where that takes longer than a
//! moment: one page in the kit's words, on the desk in a window of its own and on Android in the app's. It is drawn before anything of
//! theirs is read, so it is always the light look, and it is handed the count and nothing else.

use accesskit::TreeUpdate;
use neue_core::data::pool_sync::grouped;
use neue_kit::fonts::Fonts;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, Constraints, Modifier, Node, Placed, measure};
use neue_kit::reader::{Is, What};
use neue_kit::tokens::{Look, tokens};
use neue_store::start::Began;
use neue_store::watch::Far;
use skia_safe::Canvas;
use skia_safe::textlayout::TextAlign;

use crate::reader;

/// How long a start may take before the page is shown.
pub const SHOWN_AFTER: std::time::Duration = std::time::Duration::from_secs(1);
/// How often it looks how far the copy is.
pub const LOOKS: std::time::Duration = std::time::Duration::from_millis(100);
/// How long the page was there for its end to be said aloud too.
pub const SAID_OVER_AFTER: std::time::Duration = std::time::Duration::from_secs(5);
/// How large its window opens on a desk, in dp.
pub const SIZE: (f64, f64) = (560.0, 220.0);

/// The same for the window that waits for the library ([`held`]), whose words take more lines.
pub const HELD_SIZE: (f64, f64) = (560.0, 260.0);

/// The same where it names another computer, which may have a long name.
pub const NAMED_SIZE: (f64, f64) = (560.0, 300.0);

/// The room round its words, in dp.
const PADDING: f32 = 32.0;

/// What the page says: its heading, how far it is, and what the person may count on.
#[must_use]
pub fn words(far: Far, desk: bool) -> [String; 3] {
    let count = |n: usize| grouped(i64::try_from(n).unwrap_or(i64::MAX));
    let Far { done, of, back, again } = far;
    let title = match (again, back) {
        (true, _) => "Checking the copy of your data once more",
        (false, true) => "Putting back the data that was kept",
        (false, false) => "Making a copy of your data before the first start",
    };
    let progress = match (done, of) {
        (_, 0) => "Looking through your files".to_string(),
        (done, of) if done >= of && again => "Almost done".to_string(),
        (done, of) if done >= of => "Checking the copy".to_string(),
        (done, of) => format!("{} of {} {}", count(done), count(of), if of == 1 { "file" } else { "files" }),
    };
    let promise = match (back, desk) {
        (_, true) if again => "Nothing of yours is changed. Close this window to stop: the next start goes on with it.",
        (_, false) if again => "Nothing of yours is changed. Keep Neue open until it is done.",
        (true, _) => "What is here now is kept as well.",
        (false, true) => {
            "Nothing of yours is changed meanwhile. Close this window to stop: the half copy is removed, and the next start \
             begins again."
        }
        (false, false) => "Nothing of yours is changed meanwhile. Keep Neue open until it is done.",
    };
    [title.to_string(), progress, promise.to_string()]
}

/// What the page says while another program has the library (`CrashReport.kt`'s `LibraryHeld`).
#[must_use]
pub fn held() -> [String; 3] {
    [
        "Another program is using your library",
        "Neue opens by itself as soon as it lets go. It may be the Neue before this one, still closing, or a backup, a cloud folder \
         or a virus scanner reading the file.",
        "Nothing of yours is changed meanwhile. Close this window to stop waiting.",
    ]
    .map(String::from)
}

/// The page said aloud in one breath, where no reader is told the page itself: its heading and its promise.
#[must_use]
pub fn aloud([title, _, promise]: &[String; 3]) -> String {
    format!("{title}. {promise}")
}

/// Said aloud once it is over: what the start did, as it answers it, and nothing where it did none of what the page said. A way back that
/// could not be made has a note of the app's own, with why.
#[must_use]
pub fn over(began: &Began, far: Far) -> Option<&'static str> {
    match began {
        Began::Kept(_) => Some("The copy of your data is made. Neue opens."),
        Began::PutBack(_) => Some("The data that was kept is back. Neue opens."),
        // Looked at for as long as a start may wait, and not always to its end: that it is checked is not said.
        Began::AsEver if far.again => Some("Neue opens."),
        Began::AsEver | Began::Gone | Began::NotPutBack(_) => None,
    }
}

/// The page drawn on `canvas`, `size` pixels large at `density` pixels a dp, clear of the system's `insets` (left, top, right, bottom).
pub fn paint(
    canvas: &Canvas,
    fonts: &Fonts,
    room: ((i32, i32), f32),
    insets: (i32, i32, i32, i32),
    words: &[String; 3],
) {
    canvas.clear(tokens().colors(Look::Light, false).paper);
    laid(fonts, room, insets, words).paint(canvas);
}

/// The same for a screen reader, in a window called `window`: its heading and its two lines, where they stand.
#[must_use]
pub fn told(fonts: &Fonts, room: ((i32, i32), f32), words: &[String; 3], window: &str) -> TreeUpdate {
    reader::tree(&laid(fonts, room, (0, 0, 0, 0), words).said(), None, window, None)
}

fn laid(
    fonts: &Fonts,
    (size, density): ((i32, i32), f32),
    (left, top, right, bottom): (i32, i32, i32, i32),
    [title, progress, promise]: &[String; 3],
) -> Placed {
    let kit = Kit::new(fonts.clone(), *tokens().colors(Look::Light, false), density);
    let room = kit.px(PADDING);
    let said = vec![
        // On a phone the heading takes two lines.
        kit.nu_text(title, Role::Title, kit.colors.ink, None, TextAlign::Left).is(Is::a(What::Heading)),
        kit.words(progress, false, false),
        kit.words(promise, false, true),
    ];
    let page = Node::column(kit.px(tokens().grid.line as f32), Bias::START, said).with(Modifier::Padding(
        left + room,
        top + room,
        right + room,
        bottom + room,
    ));
    measure(&page, Constraints::fixed(size.0.max(1), size.1.max(1)))
}

#[cfg(test)]
mod tests {
    use neue_core::files::open_there;
    use neue_store::adopt::{Back, Copied, Stops};
    use neue_store::check::Snapshot;

    use super::*;

    fn far(done: usize, of: usize) -> Far {
        Far { done, of, ..Far::default() }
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

    /// A copy looked at again is not the first one made, and nothing half made is thrown away by closing the window.
    #[test]
    fn a_copy_looked_at_again_has_words_of_its_own() {
        for desk in [true, false] {
            let [title, progress, promise] = words(Far { again: true, ..far(12, 988) }, desk);
            assert_eq!([&*title, &*progress], ["Checking the copy of your data once more", "12 of 988 files"]);
            assert!(!promise.contains("half copy") && promise.contains("window") == desk, "{promise}");
        }
        assert_eq!(words(Far { again: true, ..far(988, 988) }, true)[1], "Almost done");
    }

    /// Said aloud on Android: what it does and what holds, with no count.
    #[test]
    fn it_is_said_aloud_as_it_begins() {
        assert_eq!(
            aloud(&words(far(12, 988), false)),
            "Making a copy of your data before the first start. Nothing of yours is changed meanwhile. Keep Neue open until it is done."
        );
    }

    /// What is said at the end is what the start did, never what the page set out to do.
    #[test]
    fn its_end_is_said_as_it_came_out() {
        let kept = || {
            Began::Kept(Copied {
                place: "made-up".into(),
                version: 4,
                held: Snapshot { decks: Vec::new(), cards: Vec::new(), saved: None, prefs: Vec::new() },
                files: 988,
                links: 0,
                recovered: 0,
                unrecovered: 0,
            })
        };
        let (new, back) = (far(988, 988), Far { back: true, ..far(988, 988) });
        let again = Far { again: true, ..far(988, 988) };
        for page in [new, back, again] {
            assert_eq!(over(&kept(), page), Some("The copy of your data is made. Neue opens."));
            let put = Began::PutBack(Back { place: "backups/kept".into(), put: 988, aside: None, since: 0 });
            assert_eq!(over(&put, page), Some("The data that was kept is back. Neue opens."));
            // The app's own note has why.
            assert_eq!(over(&Began::NotPutBack(Stops::Midway("made up".into())), page), None);
            assert_eq!(over(&Began::NotPutBack(Stops::Nothing), page), None);
            assert_eq!(over(&Began::Gone, page), None);
        }
        assert_eq!(over(&Began::AsEver, again), Some("Neue opens."));
        // An activity made anew in the middle, whose copy was another's.
        assert_eq!(over(&Began::AsEver, new), None);
        assert_eq!(over(&Began::AsEver, back), None);
        assert_eq!(over(&Began::AsEver, Far::default()), None);
    }

    #[test]
    fn a_screen_reader_hears_all_it_says() {
        let fonts = Fonts::new().expect("the family");
        let words = words(far(1_204, 5_988), true);
        let told = told(&fonts, ((560, 220), 1.0), &words, "Neue");
        let of = |role: accesskit::Role| {
            let of = told.nodes.iter().filter(move |(_, node)| node.role() == role);
            of.filter_map(|(_, node)| node.label().or(node.value()).map(String::from)).collect::<Vec<_>>()
        };
        assert_eq!(of(accesskit::Role::Window), ["Neue"]);
        assert_eq!(of(accesskit::Role::Heading), words[..1]);
        assert_eq!(of(accesskit::Role::Label), words[1..]);
    }

    /// In a desk's window nothing is cut off at its foot: a taller one shows no more.
    #[test]
    fn a_desks_window_shows_all_of_it() {
        let fonts = Fonts::new().expect("the family");
        let (id, name, run) = ("desk1234".into(), "A computer with quite a long name of its own".into(), "r".into());
        let theirs = open_there::OpenThere { id, name, run, opened: 0, renewed: 0, closed: false };
        let ink = |height: i32, said: &[String; 3]| {
            let mut surface = skia_safe::surfaces::raster_n32_premul((560, height)).expect("a surface");
            paint(surface.canvas(), &fonts, ((560, height), 1.0), (0, 0, 0, 0), said);
            let pixels = surface.peek_pixels().expect("its pixels");
            let paper = pixels.get_color((0, 0));
            (0..height).flat_map(|y| (0..560).map(move |x| (x, y))).filter(|at| pixels.get_color(*at) != paper).count()
        };
        let desk = |far| (SIZE, words(far, true));
        let (copies, watches) = ((NAMED_SIZE, open_there::copies()), (NAMED_SIZE, open_there::watches(&theirs)));
        for (size, said) in [desk(far(1_204, 5_988)), (HELD_SIZE, held()), copies, watches] {
            assert_eq!(ink(size.1 as i32, &said), ink(900, &said), "{said:?}");
        }
    }

    /// Every word is inside the smallest window it is drawn in: a desk's own, and a phone's under its bars.
    #[test]
    fn its_words_stand_inside_the_window() {
        let fonts = Fonts::new().expect("the family");
        let copy = |desk| words(far(1_204, 5_988), desk);
        let (id, name, run) = ("desk1234".into(), "A computer with quite a long name".into(), "r".into());
        let theirs = open_there::OpenThere { id, name, run, opened: 0, renewed: 0, closed: false };
        for (size, density, insets, said) in [
            ((560, 220), 1.0, (0, 0, 0, 0), copy(true)),
            ((720, 1_560), 2.0, (0, 96, 0, 48), copy(false)),
            ((560, 260), 1.0, (0, 0, 0, 0), held()),
            ((560, 300), 1.0, (0, 0, 0, 0), open_there::copies()),
            ((560, 300), 1.0, (0, 0, 0, 0), open_there::watches(&theirs)),
        ] {
            let mut surface = skia_safe::surfaces::raster_n32_premul(size).expect("a surface");
            paint(surface.canvas(), &fonts, (size, density), insets, &said);
            if let Ok(folder) = std::env::var("NEUE_WAITING_PICTURES") {
                let picture = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, None);
                std::fs::write(format!("{folder}/{}x{}.png", size.0, size.1), &*picture.expect("a picture"))
                    .expect("written");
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
