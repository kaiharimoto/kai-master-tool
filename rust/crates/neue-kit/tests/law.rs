//! Neue UI's law (`docs/neue-ui/NEUE-UI.md` §13), held on the kit's own sources before it draws any chrome, as
//! `NeueUiLawTest` holds the Kotlin kit: no boxes or lines, no fills but the grounds, one family, two weights, three
//! sizes, no colour but the tokens, no radius, shadow, blur or gradient, no capitals for emphasis, no spring, no raw
//! thread; and every look's ink and quiet readable over its paper. A file that draws content, not chrome, is named
//! here with the laws its drawing needs, and a named allowance it no longer needs fails.

use std::fs;
use std::path::{Path, PathBuf};

use neue_kit::tokens::{Look, tokens};
use skia_safe::Color;

#[path = "../../../shipped.rs"]
mod sources_own;

/// What a law refuses, and the words that break it.
struct Law {
    name: &'static str,
    refuses: &'static [&'static str],
}

const LAWS: &[Law] = &[
    Law {
        name: "no boxes or lines",
        refuses: &[
            "draw_rect(",
            "draw_irect(",
            "draw_line(",
            "draw_path(",
            "draw_rrect(",
            "draw_drrect(",
            "draw_round_rect(",
            "draw_circle(",
            "draw_arc(",
            "draw_oval(",
            "draw_points(",
        ],
    },
    Law { name: "no fills but the grounds", refuses: &["draw_paint(", ".clear("] },
    Law { name: "no radius", refuses: &["RRect", "round_rect", "corner_path_effect"] },
    Law { name: "no shadow or blur", refuses: &["image_filters", "MaskFilter", "drop_shadow", "blur("] },
    Law { name: "no gradient", refuses: &["gradient", "Shader::"] },
    Law { name: "no colour but the tokens", refuses: &["Color::", "Color4f", "from_argb", "from_rgb"] },
    Law { name: "one family", refuses: &["set_font_families(", "include_bytes!(", "FontMgr::"] },
    Law { name: "two weights", refuses: &["Weight::"] },
    Law { name: "three sizes", refuses: &["set_font_size("] },
    Law { name: "no capitals for emphasis", refuses: &["to_uppercase", "to_ascii_uppercase"] },
    Law { name: "no spring", refuses: &["spring"] },
    Law { name: "no raw thread", refuses: &["thread::spawn", "Builder::new().spawn"] },
];

/// The files that may break a law, each with the laws its drawing needs and why: the tokens are where colour is
/// read, the fonts where the family is carried, the ground where the one fill is drawn, the text where the role's
/// family, weight and size are set.
const NAMED: &[(&str, &[&str])] = &[
    ("src/tokens.rs", &["no colour but the tokens"]),
    ("src/fonts.rs", &["one family"]),
    // The fills: the paper and the veil behind what stands over the page (`Grounds.kt`), a filled box; and on Material the
    // soft edge of what is held (`MaterialGround.kt`), two gradients of black that fade its ground out, never a colour.
    ("src/grounds.rs", &["no boxes or lines", "no fills but the grounds", "no gradient", "no colour but the tokens"]),
    ("src/text.rs", &["one family", "two weights", "three sizes"]),
    // A card's face (`NeueCard.kt`, content): the faint ink behind its picture and the copy count's paper block and ink
    // edge.
    ("../neue-pages/src/faces.rs", &["no boxes or lines"]),
    // A card's foil and its lean (`Holo.kt`, `PrismaticFoil.kt`, content): the border and the art frame shaded, the classic
    // band's two hues, the ink round a stamped name: colour that is the card's own.
    ("../neue-pages/src/foil.rs", &["no boxes or lines", "no gradient", "no colour but the tokens"]),
    // Ai's face (`AiAvatar.kt`, content on kai's word): the reference's own five colours, its net, its eyes and its marks.
    ("../neue-pages/src/ai_face.rs", &["no boxes or lines", "no colour but the tokens"]),
    // Chessy's pictures (`ChessyAssets`), read from the folder Kotlin keeps them in, and her marks (`ChessyInk.kt`): content
    // on kai's word, her violet, her pink and the cards' foil.
    ("../neue-pages/src/chessy/pictures.rs", &["one family"]),
    ("../neue-pages/src/chessy/ink.rs", &["no boxes or lines", "no radius", "no gradient", "no colour but the tokens"]),
    // Her own box, round as she is, and the glow her aura is (`ChessyInk.kt`): kai's word, and hers alone. Her name in it is
    // set as the takeover sets it.
    ("../neue-pages/src/chessy/say.rs", &["no capitals for emphasis"]),
    // What her toys, her room and her gifts are drawn with: every line and shape of them, in ink and paper.
    ("../neue-pages/src/chessy/pen.rs", &["no boxes or lines"]),
    ("../neue-pages/src/chessy/toys.rs", &["no boxes or lines"]),
    // Her room (`ChessyAmieLayer.kt`): its floor, its rug, a slot's marks, a gift's New.
    ("../neue-pages/src/chessy/room.rs", &["no boxes or lines"]),
    // Her gifts, each a solid in its own colours (`GiftInk.kt`), the pictures on them, and the drawer they are kept in.
    ("../neue-pages/src/chessy/gifts.rs", &["no colour but the tokens"]),
    ("../neue-pages/src/chessy/prints.rs", &["no boxes or lines", "no colour but the tokens"]),
    ("../neue-pages/src/chessy/drawer.rs", &["no boxes or lines"]),
    // The takeover (`TakeoverInk.kt`, kai's word): the one moment the app breaks its look on purpose, so its red, its glow and
    // its glitches are here and nowhere else; and Ai's bar and boxes over it, in the look's own ink.
    ("../neue-pages/src/chessy/takeover_ink.rs", &["no boxes or lines", "no gradient", "no colour but the tokens"]),
    // Her copies: the marks round what each works on, the line to it, and the box of her words (`ChessyCrew.kt`).
    ("../neue-pages/src/chessy/crew.rs", &["no boxes or lines"]),
    ("../neue-pages/src/chessy/mesh.rs", &["no colour but the tokens"]),
    // The deck's own markers (`GroupMarkers.kt`, `Pieces.kt`, content on kai's word): the groups' palettes and the
    // lettering on a tab, black or white; the outlines round a group's pieces, its name tab and its square.
    ("../neue-pages/src/markers.rs", &["no boxes or lines", "no colour but the tokens"]),
    // Deep zen's shadows and the light round its groups (`ZenShadows.kt`), kai's one exception to "no shadows".
    ("../neue-pages/src/zen_shadows.rs", &["no boxes or lines", "no shadow or blur"]),
    // A QR code (`QrCode.kt`, content): black modules on white in every look, since a scanner reads black on white.
    ("../neue-pages/src/qr.rs", &["no boxes or lines", "no colour but the tokens"]),
    // The picture a deck is shared as (`ShotDesigns.kt`, `NeueMark.kt`, content): its paper, its rule, its groups' bars and
    // the app's mark, in the look's own ink and paper and the groups' colours.
    ("../neue-pages/src/shot.rs", &["no boxes or lines", "no fills but the grounds"]),
    // The crop box over a person's picture (`CropMarks.kt`, content): its veil, its edge and its handles.
    ("../neue-pages/src/crop_marks.rs", &["no boxes or lines"]),
    // A guide's pictures (`DrawingView.kt`, content): their marks in greys between the look's ink and paper, a thumbnail's
    // bands and a visual's palette.
    ("../neue-pages/src/reader/drawing.rs", &["no boxes or lines", "no colour but the tokens", "two weights"]),
    // The guide's own type (`ReaderLayout.kt`): what its pictures measure their words by.
    ("../neue-pages/src/reader/layout.rs", &["two weights"]),
    // A guide kept as a file (`AiDocs.kt`, content): its fonts by the weights its document has.
    ("../neue-pages/src/reader/exports.rs", &["two weights"]),
    // Shootout's charts (`ShootoutCharts.kt`, content): the rule at zero, an estimate's ranges and squares, and the agreement
    // bar, in the two inks words have.
    ("../neue-pages/src/pages/shootout/charts.rs", &["no boxes or lines"]),
    // A slide (`SlidePaint.kt`, content on kai's word: "slides are content: full colour"): its colours, gradients, outlines,
    // round corners and shadows; the seven families it may be set in; and its words, each run's own.
    (
        "../neue-pages/src/present/paint/shapes.rs",
        &["no boxes or lines", "no radius", "no shadow or blur", "no gradient", "no colour but the tokens"],
    ),
    ("../neue-pages/src/present/paint/faces.rs", &["one family"]),
    // Colours and looks to choose from (`SlideColors.kt`, `StyleDiagram`, content): a swatch, a theme in small, the shades of a
    // hue, and a style as blocks.
    ("../neue-pages/src/present/paint/looks.rs", &["no boxes or lines", "no gradient", "no colour but the tokens"]),
    // The editor's marks over a slide (`SlideMarks.kt`, content): its edge, what is selected with its handles, the guides and
    // the caret, in ink and paper.
    ("../neue-pages/src/present/marks.rs", &["no boxes or lines"]),
    // It draws none: "Radial gradient" is what a slide's own ground is called.
    ("../neue-pages/src/pages/present/props/slide.rs", &["no gradient"]),
    // The colours a slide may be given (`ColorPanel`): `hsb::from_rgb` reads a slide's own stored colour as its hue, its
    // saturation and its brightness, numbers alone, which this law takes for a colour made.
    ("../neue-pages/src/pages/present/colour.rs", &["no colour but the tokens"]),
    ("../neue-pages/src/present/paint/pictures.rs", &["no boxes or lines"]),
    ("../neue-pages/src/present/paint/cards.rs", &["no boxes or lines", "no colour but the tokens"]),
    ("../neue-pages/src/present/paint/figures.rs", &["no boxes or lines", "no colour but the tokens"]),
    ("../neue-pages/src/present/paint/camera.rs", &["no boxes or lines", "no colour but the tokens"]),
    // The ground a show stands on, and a screen blanked black or white.
    ("../neue-pages/src/present/paint/show.rs", &["no boxes or lines", "no colour but the tokens"]),
    ("../neue-pages/src/present/paint/mod.rs", &["no boxes or lines", "no colour but the tokens"]),
    ("../neue-pages/src/present/paint/words.rs", &["no boxes or lines", "one family", "two weights", "three sizes"]),
    // A chart Ai writes in an answer, and an empty zone of a board it draws (`ChartMarks.kt`, `EmptyZone`, content).
    ("../neue-pages/src/ai/chart.rs", &["no boxes or lines"]),
    // The decklists Test scores asks a model to read (`EvalPictures.kt`, content): pictures in the system's own faces, black
    // and white in every look, as somebody's notes, post, phone or form would be.
    (
        "../neue-pages/src/ai/eval_pictures.rs",
        &[
            "no boxes or lines",
            "no fills but the grounds",
            "no colour but the tokens",
            "one family",
            "two weights",
            "three sizes",
        ],
    ),
    // The decklist handed in at an event (`DecklistPdf.kt`, content): a document in Inter and JetBrains Mono, its own two
    // families, which are embedded in it and never drawn with here.
    ("../neue-pages/src/decklist_pdf.rs", &["one family"]),
    // The back of a card (`CardBackArt.kt`, content): the app's own artwork, read from the folder Kotlin keeps it in.
    ("../neue-pages/src/card_back.rs", &["one family"]),
    // The guide's page embeds the family by its weights, and the site's own icons go up beside it.
    ("../neue-pages/src/guide_page.rs", &["two weights"]),
    ("../neue-pages/src/site.rs", &["one family"]),
    // What stands on the cards of the duel's table (`CardMarks.kt`, content): the plate of a monster's numbers, a token's
    // face and the word on a set card; the zones' outlines, the arrows between cards and the ring on what the keys are at.
    ("../neue-pages/src/pages/duel/marks.rs", &["no boxes or lines"]),
    // The dice and the coins of the duel's table (`OpeningDice.kt`, `TableChance.kt`, content): each a small solid in paper,
    // its edges, pips and rings in ink.
    ("../neue-pages/src/pages/duel/dice.rs", &["no boxes or lines"]),
    // A replay's timeline and the misplays by month (`ReplayCharts.kt`, content): ticks, marks and bars in ink and quiet.
    ("../neue-pages/src/pages/duel/charts.rs", &["no boxes or lines"]),
    // The Mapper's charts (`MapperCharts.kt`, content): the map's squares and the training's curves, in ink.
    ("../neue-pages/src/pages/mapper/charts.rs", &["no boxes or lines"]),
    // The World's icons (`IconPaint.kt`, content): core's shapes in ink, and the letters of an app Ai made in JetBrains Mono.
    ("../neue-pages/src/pages/world/icons.rs", &["no boxes or lines", "one family"]),
    // What Ai pins to a world's boards (`WorldPaint.kt`, content on kai's word): its charts, webs and tables, with colour.
    ("../neue-pages/src/pages/world/boards.rs", &["no boxes or lines", "no colour but the tokens"]),
    // A window's own marks (`WindowFrame.kt`, `DeskAvatar.kt`, NEUE-UI §12): its ink bar, the line round it, the dashes where
    // it will land, and the square round Ai while it waits on the person.
    ("../neue-pages/src/pages/world/marks.rs", &["no boxes or lines"]),
    // The triangle cursor (`NeueCursor.kt`'s `CursorLayer`, NEUE-UI §8): the pointer's triangle, paper edged in ink, drawn
    // where the platform cannot show it as its own pointer.
    ("../neue-pages/src/cursor.rs", &["no boxes or lines"]),
    // The window's pointer (`CursorImages`): the triangle's pixels handed to the system by `CustomCursor::from_rgba`,
    // whose name holds the law's word for a colour literal; no colour is made here.
    ("../neue-app/src/pointer.rs", &["no colour but the tokens"]),
    // The window's icon (`WindowIcons.kt`): the app's own picture, read from the folder Kotlin keeps it in, and handed to the
    // system by `Icon::from_rgba`, whose name holds the law's word as the pointer's does.
    ("../neue-app/src/icon.rs", &["no colour but the tokens", "one family"]),
    // The Mac's menu bar (`MacChrome.kt`): a key is told to the system by its code, `KeyA` for the table's `a`. No word
    // anybody reads is put in capitals.
    ("../neue-app/src/menu.rs", &["no capitals for emphasis"]),
    // The desk's dialogs: a file's ending in capitals, for Linux, whose dialogs tell `.YDK` from `.ydk`. No word is drawn so.
    ("../neue-app/src/system.rs", &["no capitals for emphasis"]),
    // The crash report (`CrashReport.kt`), shown when what broke may be the theme: black on white in the system's own
    // faces. `the_crash_report_is_theme_free` holds it to nothing of the kit, the pages and the tokens.
    (CRASH_REPORT, &["no fills but the grounds", "no colour but the tokens", "one family", "three sizes"]),
    // The soak, a test beside the window: a made-up picture for every card, each of a shade of its own.
    ("../neue-app/src/soak.rs", &["no fills but the grounds", "no colour but the tokens"]),
    // The page over the first start's copy, before there is a shell to lay a ground: its own paper, and the kit's words on it.
    ("../neue-host/src/waiting.rs", &["no fills but the grounds"]),
    // And the question a start may have to ask there, which stands in a window of the same kind.
    ("../neue-host/src/question.rs", &["no fills but the grounds"]),
];

/// What draws the crash report.
const CRASH_REPORT: &str = "../neue-host/src/crash_screen.rs";

/// Every source under `dir`, a module's tests passed over, a file or a folder of them: nothing of it is shipped.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a source folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            if !path.to_string_lossy().ends_with("_tests") {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") && !path.to_string_lossy().ends_with("_tests.rs") {
            out.push(path);
        }
    }
}

/// A file's shipped code: everything but its tests, with comments taken out, so a law's word in a sentence about
/// it does not count; and with lists emptied taken out, which a canvas never is without a colour.
fn shipped(text: &str) -> String {
    let code = sources_own::own(text);
    let code = code.lines().map(|line| line.split("//").next().unwrap_or_default()).collect::<Vec<_>>().join("\n");
    code.replace(".clear()", "")
}

#[test]
fn the_kit_keeps_neue_ui_s_law() {
    // The kit's sources, the pages' and the windows': the pages draw what the kit draws, and content only in the files
    // named for it; the host and the two windows (the desktop's and Android's) draw nothing of their own.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    sources(&root.join("../neue-pages/src"), &mut files);
    sources(&root.join("../neue-host/src"), &mut files);
    sources(&root.join("../neue-app/src"), &mut files);
    sources(&root.join("../neue-runs/src"), &mut files);
    sources(&root.join("../neue-android/src"), &mut files);
    files.sort();
    assert!(files.len() >= 4, "the kit's sources were not found: {files:?}");
    let mut broken = Vec::new();
    let mut used: Vec<(&str, &str)> = Vec::new();
    for file in &files {
        let relative = file.strip_prefix(&root).unwrap_or(file).to_string_lossy().replace('\\', "/");
        let code = shipped(&fs::read_to_string(file).expect("a source"));
        let allowed = NAMED.iter().find(|(name, _)| *name == relative).map_or(&[][..], |(_, laws)| *laws);
        for law in LAWS {
            let found: Vec<&str> = law.refuses.iter().copied().filter(|word| code.contains(word)).collect();
            if found.is_empty() {
                continue;
            }
            if allowed.contains(&law.name) {
                used.push((NAMED.iter().find(|(n, _)| *n == relative).expect("named").0, law.name));
            } else {
                broken.push(format!("{relative}: {} ({})", law.name, found.join(", ")));
            }
        }
    }
    assert!(broken.is_empty(), "Neue UI's law is broken:\n  {}", broken.join("\n  "));
    // An allowance no longer needed is taken out, so the list says only what is true.
    for (file, laws) in NAMED {
        for law in *laws {
            assert!(
                used.contains(&(file, law)),
                "{file} is allowed to break \"{law}\" and no longer does: take it out"
            );
        }
    }
}

/// What `code` takes of the app's look: every crate and module of its own it names, and the words for a look.
fn of_the_look(code: &str) -> Vec<&'static str> {
    const LOOK: &[&str] = &[
        "neue_",
        "crate::",
        "super::",
        "tokens",
        "Kit",
        "Look",
        "Grounds",
        "Role::",
        "include_str!(",
        "include_bytes!(",
    ];
    LOOK.iter().copied().filter(|word| code.contains(word)).collect()
}

/// The files that make a painter which says that it draws from nothing but what it was made with ([`neue_kit::layout::Painter::still`]):
/// each was read for anything it looks up as it draws, a cell, a cache, a clock or a light, since a page is not painted again for that.
/// One that does tells of it. A new file is read so, and named here.
const STILL: &[&str] = &[
    "ai/chart.rs",
    "ai/pictures.rs",
    "art_crop.rs",
    "cursor.rs",
    "faces.rs",
    "foil.rs",
    "markers.rs",
    "pages/duel/charts.rs",
    "pages/duel/dice.rs",
    "pages/duel/online.rs",
    "pages/mapper/charts.rs",
    "pages/present/canvas.rs",
    "pages/present/picture.rs",
    "pages/settings/remote.rs",
    "pages/shootout/charts.rs",
    "pages/world/boards.rs",
    "pages/world/icons.rs",
    "pages/world/marks.rs",
    "present/marks.rs",
    "present/paint/looks.rs",
    "present/stand.rs",
    "qr_dialog.rs",
    "reader/drawing.rs",
    "reader/home.rs",
];

#[test]
fn a_painter_that_says_it_is_still_is_in_a_file_that_was_read_for_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../neue-pages/src");
    let mut found = Vec::new();
    let mut folders = vec![root.clone()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if fs::read_to_string(&path).is_ok_and(|text| text.contains("Painter::still(")) {
                found.push(path.strip_prefix(&root).expect("inside").to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    assert_eq!(found, STILL);
}

/// `theCrashReportIsThemeFree`: the report must stand when the theme cannot, so it is drawn with Skia and nothing of ours.
#[test]
fn the_crash_report_is_theme_free() {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(CRASH_REPORT);
    let code = shipped(&fs::read_to_string(file).expect("the crash report's source"));
    assert!(code.contains("impl CrashScreen") && code.contains(".paint("), "it is what draws the report");
    assert_eq!(of_the_look(&code), Vec::<&str>::new());
    let used: Vec<&str> = code.lines().map(str::trim_ascii_start).filter(|line| line.starts_with("use ")).collect();
    assert!(!used.is_empty() && used.iter().all(|line| line.starts_with("use skia_safe::")), "{used:?}");
    // And one that reached for the look is noticed.
    assert_eq!(of_the_look("use neue_kit::kit::Kit;"), ["neue_", "Kit"]);
    assert_eq!(of_the_look("let ink = tokens().colors(Look::Light, false).ink;"), ["tokens", "Look"]);
}

#[test]
fn a_law_is_noticed_where_it_is_broken() {
    let wrong = "fn f(canvas: &Canvas) { canvas.draw_rect(r, &p); let c = Color::from_argb(1, 2, 3, 4); }";
    let code = shipped(wrong);
    let broken: Vec<&str> =
        LAWS.iter().filter(|law| law.refuses.iter().any(|word| code.contains(word))).map(|law| law.name).collect();
    assert_eq!(broken, ["no boxes or lines", "no colour but the tokens"]);
    assert!(!shipped("// draw_rect( in a comment").contains("draw_rect("));
    assert!(shipped("canvas.clear(paper); list.clear();").contains(".clear("));
    assert!(!shipped("list.clear();").contains(".clear("));
    assert!(!shipped("fn f() {}\n#[cfg(test)]\nmod tests { fn t() { draw_rect(); } }").contains("draw_rect("));
    assert!(
        shipped("#[cfg(test)]\nmod tests;\nfn f() { draw_rect(); }").contains("draw_rect("),
        "what stands after them"
    );
}

#[test]
fn the_type_is_one_family_two_weights_three_sizes() {
    let roles = &tokens().types;
    for role in [&roles.label, &roles.text, &roles.text_medium, &roles.title] {
        assert!(role.weight == 400 || role.weight == 500, "{role:?}");
        assert!([12.0, 14.0, 20.0].iter().any(|size| (role.size - size).abs() < f32::EPSILON), "{role:?}");
        assert!(role.font.starts_with("guide_instrumentsans_"), "{role:?}");
    }
}

/// A colour's relative luminance, as WCAG 2 has it.
fn luminance(colour: Color) -> f64 {
    let linear = |channel: u8| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.039_28 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(colour.r()) + 0.7152 * linear(colour.g()) + 0.0722 * linear(colour.b())
}

/// `top` laid over `ground` with its alpha, as the page shows it.
fn over(top: Color, ground: Color) -> Color {
    let a = f64::from(top.a()) / 255.0;
    let mix = |t: u8, g: u8| (f64::from(t) * a + f64::from(g) * (1.0 - a)).round() as u8;
    Color::from_rgb(mix(top.r(), ground.r()), mix(top.g(), ground.g()), mix(top.b(), ground.b()))
}

fn contrast(a: Color, b: Color) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn every_look_s_words_are_readable_over_its_paper() {
    for look in Look::ALL {
        for high in [false, true] {
            let c = tokens().colors(look, high);
            let ink = contrast(over(c.ink, c.paper), c.paper);
            let quiet = contrast(over(c.quiet, c.paper), c.paper);
            assert!(ink >= 7.0, "{}: ink {ink:.2} : 1", look.key(high));
            assert!(quiet >= 4.5, "{}: quiet {quiet:.2} : 1", look.key(high));
        }
    }
}
