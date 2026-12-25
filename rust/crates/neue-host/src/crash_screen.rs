//! The crash report shown when the app cannot open its own window (`:neue`'s `CrashReport.kt`): drawn before the theme and
//! without it, since it must stand when what broke was the theme. A white ground, black words at 20, 14 and 12 in the
//! system's own faces, the trace in its fixed-width one. **Nothing here may name the kit, the pages or a look**, which a
//! test below reads this file for: it takes a trace and a canvas, and says what was pressed.
//!
//! The trace is picked out by dragging over it, and what is picked out is copied by its keys. Copy takes all of it.

use skia_safe::textlayout::{FontCollection, Paragraph, ParagraphBuilder, ParagraphStyle, TextStyle};
use skia_safe::{Canvas, Color, FontMgr, Paint, Rect};

/// How large its window opens, in dp (`Main.kt`).
pub const SIZE: (f64, f64) = (900.0, 640.0);

const WORDS: &str = "This is all a report holds. Report opens it on GitHub, where you read it and send it, or do not.";

/// Its padding, the room between its parts and the trace's own room above and below, in dp.
const PADDING: f32 = 32.0;
const GAP: f32 = 16.0;
const ROOM: f32 = 12.0;
/// A verb's room above and below its words, in dp.
const VERB: f32 = 10.0;
/// What a notch of the wheel moves the trace by, in dp.
const NOTCH: f32 = 64.0;
/// Behind what is picked out.
const PICKED: Color = Color::from_rgb(0xCC, 0xCC, 0xCC);

/// The system's faces, the first there is: each family Windows, a Mac or Linux has.
const SANS: [&str; 6] = ["Segoe UI", "Helvetica Neue", "Noto Sans", "DejaVu Sans", "Liberation Sans", "Arial"];
const MONO: [&str; 6] = ["Consolas", "Menlo", "Noto Sans Mono", "DejaVu Sans Mono", "Liberation Mono", "Courier New"];

/// What can be pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    /// The whole trace to the clipboard.
    Copy,
    /// An issue begun with it.
    Report,
    /// The app opened after all.
    Continue,
}

/// Each verb and its words, in the order they stand.
const VERBS: [(Verb, &str); 3] =
    [(Verb::Copy, "Copy"), (Verb::Report, "Report \u{2192}"), (Verb::Continue, "Continue \u{2192}")];

/// The report of one trace.
pub struct CrashScreen {
    name: &'static str,
    fonts: FontCollection,
    /// The trace, as it was written.
    pub trace: String,
    /// How far down the trace is, in pixels.
    down: f32,
    /// The furthest it goes, and the verbs' places, as last drawn.
    furthest: f32,
    verbs: Vec<(Verb, Rect)>,
    /// The verb the button went down on.
    pressed: Option<Verb>,
    /// The trace as last drawn, where its top left corner was, and the room it is seen in.
    drawn: Option<(Paragraph, (f32, f32), Rect)>,
    /// What of the trace is picked out, from where the drag began to where it has come, in UTF-16 units; and whether it goes on.
    picked: (usize, usize),
    picking: bool,
}

impl CrashScreen {
    /// The report of `trace`, in the app called `name`.
    pub fn new(name: &'static str, trace: String) -> Self {
        let mut fonts = FontCollection::new();
        fonts.set_default_font_manager(FontMgr::new(), None);
        CrashScreen {
            name,
            fonts,
            trace,
            down: 0.0,
            furthest: 0.0,
            verbs: Vec::new(),
            pressed: None,
            drawn: None,
            picked: (0, 0),
            picking: false,
        }
    }

    /// `words` at `size` pixels, `width` wide.
    fn set(&self, words: &str, families: &[&str], size: f32, width: f32) -> Paragraph {
        self.set_picked([words, "", ""], families, size, width)
    }

    /// The same of words the middle of which is picked out.
    fn set_picked(&self, parts: [&str; 3], families: &[&str], size: f32, width: f32) -> Paragraph {
        let mut style = TextStyle::new();
        style.set_color(Color::BLACK).set_font_size(size).set_font_families(families);
        let mut lines = ParagraphStyle::new();
        // No face has a glyph for the tab a trace's lines begin with.
        lines.set_replace_tab_characters(true);
        let mut builder = ParagraphBuilder::new(&lines, self.fonts.clone());
        let mut picked = style.clone();
        let mut behind = Paint::default();
        behind.set_color(PICKED);
        picked.set_background_paint(&behind);
        for (words, style) in parts.into_iter().zip([&style, &picked, &style]).filter(|(words, _)| !words.is_empty()) {
            builder.push_style(style);
            builder.add_text(words);
            builder.pop();
        }
        let mut set = builder.build();
        set.layout(width);
        set
    }

    /// Drawn on `canvas`, `size` pixels large at `density` pixels a dp.
    pub fn paint(&mut self, canvas: &Canvas, size: (f32, f32), density: f32) {
        canvas.clear(Color::WHITE);
        let dp = |n: f32| n * density;
        let (left, width) = (dp(PADDING), (size.0 - 2.0 * dp(PADDING)).max(0.0));
        let mut top = dp(PADDING);
        for (words, large) in [(&*format!("{} closed unexpectedly last time.", self.name), 20.0), (WORDS, 14.0)] {
            let set = self.set(words, &SANS, dp(large), width);
            set.paint(canvas, (left, top));
            top += set.height() + dp(GAP);
        }
        // The verbs along the bottom, and what is left between is the trace's.
        let mut across = left;
        let mut verbs = Vec::new();
        let mut foot = size.1 - dp(PADDING);
        for (verb, words) in VERBS {
            let set = self.set(words, &SANS, dp(14.0), f32::MAX);
            let (wide, tall) = (set.max_intrinsic_width().ceil(), set.height() + 2.0 * dp(VERB));
            foot = size.1 - dp(PADDING) - tall;
            set.paint(canvas, (across, foot + dp(VERB)));
            verbs.push((verb, Rect::from_xywh(across, foot, wide, tall)));
            across += wide + dp(GAP);
        }
        self.verbs = verbs;
        let within = Rect::new(left, top + dp(ROOM), left + width, (foot - dp(GAP) - dp(ROOM)).max(top + dp(ROOM)));
        let trace = self.set_picked(self.parts(), &MONO, dp(12.0), width);
        self.furthest = (trace.height() - within.height()).max(0.0);
        self.down = self.down.min(self.furthest);
        canvas.save();
        canvas.clip_rect(within, None, None);
        let corner = (left, within.top - self.down);
        trace.paint(canvas, corner);
        canvas.restore();
        self.drawn = Some((trace, corner, within));
    }

    /// The wheel turned `notches` down the page at `density`. Whether the trace moved.
    pub fn wheel(&mut self, notches: f32, density: f32) -> bool {
        let down = (self.down + notches * NOTCH * density).clamp(0.0, self.furthest);
        std::mem::replace(&mut self.down, down).total_cmp(&down).is_ne()
    }

    /// The verb at a place, as last drawn.
    fn at(&self, x: f32, y: f32) -> Option<Verb> {
        let over = |place: &Rect| x >= place.left && x < place.right && y >= place.top && y < place.bottom;
        self.verbs.iter().find(|(_, place)| over(place)).map(|(verb, _)| *verb)
    }

    /// What is picked out, the first of it first.
    fn range(&self) -> (usize, usize) {
        let (from, to) = self.picked;
        (from.min(to), from.max(to))
    }

    /// The trace before what is picked out, that, and what is after it.
    fn parts(&self) -> [&str; 3] {
        let (from, to) = self.range();
        // The byte the UTF-16 unit `at` begins at, a place inside a character its end.
        let byte = |at: usize| {
            let mut units = 0;
            let found = self.trace.char_indices().find(|(_, c)| {
                let here = units >= at;
                units += c.len_utf16();
                here
            });
            found.map_or(self.trace.len(), |(byte, _)| byte)
        };
        let (from, to) = (byte(from), byte(to));
        [&self.trace[..from], &self.trace[from..to], &self.trace[to..]]
    }

    /// The place in the trace nearest to a place of the window, as last drawn.
    fn spot(&self, x: f32, y: f32) -> Option<usize> {
        let (trace, (left, top), _) = self.drawn.as_ref()?;
        usize::try_from(trace.get_glyph_position_at_coordinate((x - left, y - top)).position).ok()
    }

    /// The button went down at a place: on the trace it begins to pick out, and anywhere else but on a verb it lets go of what was.
    /// Whether that changes what is drawn.
    pub fn down(&mut self, x: f32, y: f32) -> bool {
        self.pressed = self.at(x, y);
        if self.pressed.is_some() {
            return false;
        }
        let (from, to) = self.range();
        let inside = |within: &Rect| x >= within.left && x < within.right && y >= within.top && y < within.bottom;
        let on = self.drawn.as_ref().is_some_and(|(_, _, within)| inside(within));
        let spot = self.spot(x, y).filter(|_| on);
        self.picking = spot.is_some();
        self.picked = spot.map_or((0, 0), |at| (at, at));
        from < to
    }

    /// The pointer moved to a place: what is picked out goes as far while the button is down, no further than what is in sight.
    /// Whether that changes what is drawn.
    pub fn moved(&mut self, x: f32, y: f32) -> bool {
        let Some((_, _, within)) = self.drawn.as_ref().filter(|_| self.picking) else { return false };
        let y = y.max(within.top).min(within.bottom - 1.0);
        let Some(to) = self.spot(x, y) else { return false };
        std::mem::replace(&mut self.picked.1, to) != to
    }

    /// What is picked out of the trace; none where nothing is.
    pub fn words(&self) -> Option<String> {
        Some(self.parts()[1].to_string()).filter(|words| !words.is_empty())
    }

    /// The button came up at a place: the verb it went down on, when it comes up on the same.
    pub fn up(&mut self, x: f32, y: f32) -> Option<Verb> {
        self.picking = false;
        self.pressed.take().filter(|verb| self.at(x, y) == Some(*verb))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::{Surface, surfaces};

    const SIZE: (i32, i32) = (900, 640);

    fn drawn(screen: &mut CrashScreen, size: (i32, i32), density: f32) -> Surface {
        let mut surface = surfaces::raster_n32_premul(size).expect("a surface");
        screen.paint(surface.canvas(), (size.0 as f32, size.1 as f32), density);
        surface
    }

    fn trace(lines: usize) -> String {
        let line = |n: usize| format!("\tat com.kaiharimoto.rs.neue_app.main(main.rs:{n})\n");
        (0..lines).map(line).collect::<Vec<String>>().concat()
    }

    /// The theme's own law (`theCrashReportIsThemeFree`): what draws the report of a broken theme is not the theme.
    #[test]
    fn the_report_names_neither_the_kit_nor_the_pages_nor_a_look() {
        let source = include_str!("crash_screen.rs");
        let code = source.split("#[cfg(test)]").next().expect("the code");
        for line in code.lines().filter(|line| !line.trim_ascii_start().starts_with("//")) {
            for word in ["neue_kit", "neue_pages", "neue_core", "tokens", "Look", "Kit", "crate::", "super::"] {
                assert!(!line.contains(word), "{word}: {line}");
            }
        }
        let used: Vec<&str> = code.lines().filter(|line| line.starts_with("use ")).collect();
        assert!(used.iter().all(|line| line.starts_with("use skia_safe::")), "{used:?}");
    }

    #[test]
    fn each_verb_answers_a_press_that_comes_up_on_it_and_nothing_else_does() {
        for density in [1.0, 2.0] {
            let mut screen = CrashScreen::new("Neue", trace(3));
            let size = (SIZE.0 * density as i32, SIZE.1 * density as i32);
            drawn(&mut screen, size, density);
            let places = screen.verbs.clone();
            assert_eq!(
                places.iter().map(|(verb, _)| *verb).collect::<Vec<_>>(),
                [Verb::Copy, Verb::Report, Verb::Continue]
            );
            for (verb, place) in &places {
                assert!(place.right <= size.0 as f32 && place.bottom <= size.1 as f32 - 31.0 * density, "{place:?}");
                let middle = (place.center_x(), place.center_y());
                screen.down(middle.0, middle.1);
                assert_eq!(screen.up(middle.0, middle.1), Some(*verb));
                assert_eq!(screen.up(middle.0, middle.1), None, "a press is answered once");
                screen.down(middle.0, middle.1);
                assert_eq!(screen.up(middle.0, place.top - 4.0), None, "let go of beside it");
                screen.down(middle.0, place.top - 4.0);
                assert_eq!(screen.up(middle.0, middle.1), None, "begun beside it");
            }
            let between = (places[0].1.right + 4.0, places[0].1.center_y());
            screen.down(between.0, between.1);
            assert_eq!(screen.up(between.0, between.1), None);
        }
    }

    /// What a drag picks out of the trace is what its keys copy, forwards or back, and after the wheel; a press beside it lets go.
    #[test]
    fn a_drag_over_the_trace_picks_out_its_words() {
        for density in [1.0, 2.0] {
            let long: String = (0..200).map(|n| format!("line {n} \u{1f3ee} of it\n")).collect::<Vec<_>>().concat();
            let mut screen = CrashScreen::new("Neue", long.clone());
            let size = (SIZE.0 * density as i32, SIZE.1 * density as i32);
            let pixels = |screen: &mut CrashScreen| {
                let mut surface = drawn(screen, size, density);
                surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec()
            };
            let plain = pixels(&mut screen);
            // This system may have no face to set a trace in: then there is nothing to pick out.
            if screen.furthest <= 0.0 {
                return;
            }
            let within = screen.drawn.as_ref().expect("drawn").2;
            let (first, last) = ((within.left + 1.0, within.top + 3.0), (within.right - 1.0, within.bottom + 900.0));
            assert!(!screen.moved(last.0, last.1) && screen.words().is_none(), "no button is down");
            assert!(!screen.down(first.0, first.1), "a press alone picks out nothing");
            assert!(screen.words().is_none() && screen.moved(last.0, last.1) && !screen.moved(last.0, last.1));
            assert_eq!(screen.up(last.0, last.1), None);
            let words = screen.words().expect("picked out");
            assert!(long.starts_with(&words) && words.starts_with("line 0 \u{1f3ee} of it\nline 1 "), "{words:?}");
            assert!(words.len() < long.len() / 2, "no further than what is in sight");
            assert!(!screen.moved(first.0, first.1), "it is let go of");
            assert!(pixels(&mut screen) != plain, "it is seen to be");
            // The other way, further down the trace.
            assert!(screen.wheel(1.0e6, density));
            drawn(&mut screen, size, density);
            assert!(screen.down(last.0, within.bottom - 1.0) && screen.moved(first.0, within.top - 40.0));
            let end = screen.words().expect("picked out");
            assert!(long.ends_with(&end) || long.trim_ascii_end().ends_with(&end), "{end:?}");
            screen.up(first.0, first.1);
            // A verb leaves it as it is, and a press anywhere else lets it go.
            let copy = screen.verbs[0].1;
            assert!(!screen.down(copy.center_x(), copy.center_y()) && screen.words().is_some());
            assert_eq!(screen.up(copy.center_x(), copy.center_y()), Some(Verb::Copy));
            assert!(screen.down(2.0, 2.0) && screen.words().is_none());
        }
    }

    /// A trace's lines begin with a tab, which no face has a glyph for.
    #[test]
    fn a_tab_in_a_trace_is_a_space_and_never_an_empty_box() {
        let pixels = |words: &str| {
            let mut surface = drawn(&mut CrashScreen::new("Neue", words.into()), SIZE, 1.0);
            surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec()
        };
        assert!(pixels("\tat a line") == pixels(" at a line"), "a tab is drawn otherwise than a space");
    }

    #[test]
    fn a_long_trace_moves_under_the_wheel_to_its_end_and_no_further_and_a_short_one_does_not() {
        let mut long = CrashScreen::new("Neue", trace(400));
        drawn(&mut long, SIZE, 1.0);
        assert!(!long.wheel(-1.0, 1.0), "at the top already");
        // The furthest is the faces' to say, and this system may have none: then nothing is long.
        if long.furthest > 0.0 {
            assert!(long.wheel(2.0, 1.0));
            assert!((long.down - 128.0).abs() < 0.01);
            assert!(long.wheel(1.0e6, 1.0));
            assert!((long.down - long.furthest).abs() < 0.01 && !long.wheel(1.0, 1.0), "the end is the end");
            // A taller window shows more: never past the end.
            drawn(&mut long, (900, 2_000), 1.0);
            assert!((long.down - long.furthest).abs() < 0.01);
        }
        // A notch is as long to the eye on a finer screen, and what is off the trace's place is not drawn over the rest.
        let mut fine = CrashScreen::new("Neue", trace(400));
        drawn(&mut fine, (1_800, 1_280), 2.0);
        assert_eq!(fine.wheel(2.0, 2.0), fine.furthest > 0.0);
        assert!(fine.furthest <= 0.0 || (fine.down - 256.0).abs() < 0.01);
        let foot = fine.verbs[0].1.top as i32;
        let mut surface = drawn(&mut fine, (1_800, 1_280), 2.0);
        let image = surface.image_snapshot();
        let pixels = image.peek_pixels().expect("pixels");
        let row = |y: i32| &pixels.bytes().expect("bytes")[y as usize * pixels.row_bytes()..][..1_800 * 4];
        assert!((foot - 20..foot).all(|y| row(y).iter().all(|&n| n == 255)), "nothing between the trace and the verbs");
        let mut short = CrashScreen::new("Neue", trace(2));
        drawn(&mut short, SIZE, 1.0);
        assert!(!short.wheel(3.0, 1.0));
    }

    #[test]
    fn a_window_too_small_for_it_is_drawn_and_nothing_breaks() {
        for size in [(1, 1), (40, 60), (200, 120), (900, 150)] {
            let mut screen = CrashScreen::new("Neue", trace(40));
            drawn(&mut screen, size, 1.5);
            assert!(screen.down.is_finite() && screen.furthest >= 0.0, "{size:?}");
        }
    }

    #[test]
    fn it_is_black_on_white() {
        let mut screen = CrashScreen::new("Neue", trace(8));
        let mut surface = drawn(&mut screen, SIZE, 1.0);
        let image = surface.image_snapshot();
        let pixels = image.peek_pixels().expect("pixels");
        let bytes = pixels.bytes().expect("bytes");
        for px in bytes.chunks_exact(4) {
            assert!(px[0].abs_diff(px[1]) < 90 && px[3] == 255, "no colour: {px:?}");
        }
        assert_eq!(&bytes[..4], &[255; 4], "a white ground");
    }
}
