//! The Decks page and what the builder's bar opens, in each of the states the studio shoots (`fixtures/ui/decks/shots.json`),
//! over the builder's made-up scene with its deck saved in a library of its own.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::report::book::guide_book::{self, Block};
use neue_core::ai::report::book::{book_notes, book_suggestions};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::model::deck::DeckSection;
use neue_core::search::card_filter::CardFilter;
use neue_core::search::effect_kinds::EffectKind;
use neue_core::start::start_steps::StartStep;
use neue_core::stored::generated::{NeueTheme, PrepDoc, TestGame};
use neue_core::sync::http::Http;
use neue_core::sync::sha256;
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_kit::fonts::Fonts;
use neue_pages::art_crop::ArtCrop;
use neue_pages::builder::{Arrangement, Form, Selection};
use neue_pages::deck_files::{self, Format, Which};
use neue_pages::desk::{Button, Input};
use neue_pages::faces::whole;
use neue_pages::library;
use neue_pages::lists;
use neue_pages::menus;
use neue_pages::pages;
use neue_pages::prep::Prep;
use neue_pages::questions;
use neue_pages::reader::page;
use neue_pages::reader::shelf::{self, Books};
use neue_pages::shell::{App, Drawn, PageId, Shell};
use neue_pages::shootout::Shootouts;
use neue_pages::shot::{self, Model, Style};
use neue_pages::start;
use neue_pages::sync::{self, Drive, Ways};
use neue_pages::versions::Versions;
use neue_pages::webs::{self, View, Webs};
use neue_profile::DataRoot;
use neue_specimen::picture::Picture;
use neue_store::folder_place::FolderPlace;
use neue_store::secrets::Secrets;
use tempfile::TempDir;

use neue_pages::present::takes::recorded_with;

use super::demo::{self, bare};
use super::frame::Framed;
use super::shootout as made_up;
use super::takes::MadeUp;

/// The day the pictures are said to be of; the studio's say the day they are shot.
pub const DAY: i64 = 1_797_300_000_000;

/// The reader's shots where the note of the deck saved still stands once all is pressed.
const NOTED: [&str; 2] = ["contents-phone", "tools-copies-phone"];

/// A part of the window that is judged.
pub struct Part {
    /// Where the studio has it.
    pub at: [i32; 4],
    /// How far right and down of there ours is.
    pub moved: (i32, i32),
}

/// One shot: what the studio is asked for, read from the list itself so the two cannot part.
pub struct Shot {
    /// The page's folder of `fixtures/ui`.
    pub page: String,
    pub name: String,
    pub args: Vec<String>,
}

/// The window in a shot's state, and the folder its library is in.
pub struct Scene {
    pub framed: Framed,
    /// Where the mouse was left, when one was played.
    pointer: Option<(f32, f32)>,
    /// Whether it rests there, and is told what it is on.
    rests: bool,
    _dir: TempDir,
}

impl Scene {
    /// The window drawn, with the pointer where it was left.
    pub fn drawn(&self) -> Picture {
        self.framed.captioned(self.pointer, self.rests)
    }
}

/// The fixtures of the page called `page`.
pub fn folder_of(page: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui").join(page)
}

/// Every shot, in the list's order.
pub fn shots() -> Vec<Shot> {
    shots_of("decks")
}

/// Every shot of the page called `page`.
pub fn shots_of(page: &str) -> Vec<Shot> {
    let list = fs::read_to_string(folder_of(page).join("shots.json")).expect("the list");
    let list: serde_json::Value = serde_json::from_str(&list).expect("a list");
    let words = |v: &serde_json::Value| v.as_str().expect("words").to_string();
    let one = |shot: &serde_json::Value| Shot {
        page: page.to_string(),
        name: words(&shot["name"]),
        args: shot["args"].as_array().expect("arguments").iter().map(words).collect(),
    };
    list.as_array().expect("a list").iter().map(one).collect()
}

impl Shot {
    /// What `--name=` says, if it is said.
    pub fn arg(&self, name: &str) -> Option<&str> {
        self.args.iter().find_map(|arg| arg.strip_prefix("--")?.strip_prefix(name)?.strip_prefix('='))
    }

    fn says(&self, name: &str, value: &str) -> bool {
        self.arg(name) == Some(value)
    }

    /// Whether the studio's picture says `words` anywhere: one it never drew says none.
    pub fn reads(&self, words: &str) -> bool {
        let file = folder_of(&self.page).join(format!("{}.semantics.jsonl", self.name));
        file.exists() && super::semantics_at(&file).iter().any(|r| r.1 == words)
    }

    pub fn number(&self, name: &str, or: f32) -> f32 {
        self.arg(name).map_or(or, |v| v.parse().expect("a number"))
    }

    /// The studio's picture called `name`, once the lead has drawn it.
    pub fn studio(&self, name: &str) -> Option<Picture> {
        let file = folder_of(&self.page).join(format!("{name}.png"));
        let png = fs::read(super::answers::kept(&file)).ok()?;
        Some(Picture::decode(&png).expect("a picture"))
    }

    /// Whether what is judged is the picture of the deck, in both its shapes, and not the window.
    pub fn of_the_deck(&self) -> bool {
        self.arg("deckshot").is_some()
    }

    /// The only parts of the window that are judged, by their pixels, when it is not the whole of it.
    pub fn parts(&self) -> Option<Vec<Part>> {
        let still = |at: [i32; 4]| Part { at, moved: (0, 0) };
        let dialog =
            |parts: &[[i32; 4]], down: i32| Some(parts.iter().map(|at| Part { at: *at, moved: (0, down) }).collect());
        let moved = |at: [i32; 4], down: i32| Some(vec![Part { at, moved: (0, down) }]);
        match self.name.as_str() {
            // zlib is the platform's, so a code's modules are not the studio's: what is above and below
            // it is judged.
            // The studio opens the card without choosing it, so the side column behind it reads nothing: a hand's chooses it.
            "view" | "view-dark" | "view-material" | "view-list" => Some(vec![still([0, 0, 1546, 1080])]),
            // Behind these stands a finger's builder (R7.11), all of it under the pop-out's own paper; and
            // behind the card opened large on a phone, that card chosen as a hand's is.
            "studio-phone" | "studio-list-phone" | "view-phone" => Some(vec![still([0, 0, 1080, 2400])]),
            "studio-tablet" => Some(vec![still([0, 0, 2560, 1600])]),
            // As the desk's are: a hand's chooses the card, and the side column behind reads it.
            "view-tablet" => Some(vec![still([0, 0, 1800, 1600])]),
            "studio-narrow" => Some(vec![still([0, 0, 900, 800])]),
            // The tree says where each card's layer has it, and ours where it is laid out.
            "lean" | "lean-edge" | "lean-dark" | "group-chosen" | "group-new" | "group-edit" => {
                Some(vec![still([0, 0, 1920, 1080])])
            }
            // Ai's settings beside its panel, which is `ai`'s to judge: all but its mark, and the controls whose part is not
            // here yet.
            // Its switch says a line more than Kotlin's (LATER 63), so what is under that stands a line lower.
            "ai-connections" => Some(vec![
                still([0, 0, 1512, 130]),
                still([0, 162, 600, 1080]),
                still([600, 162, 1512, 208]),
                Part { at: [600, 232, 1512, 1060], moved: (0, 20) },
            ]),
            "ai-permissions" | "ai-permissions-dark" => Some(vec![still([0, 0, 1512, 1080])]),
            // All but the words of one key, which Kotlin writes "PERIOD" (LATER 66).
            "ai-teaching" => Some(vec![
                still([0, 0, 984, 408]),
                still([0, 408, 624, 508]),
                still([0, 508, 984, 1080]),
                still([984, 316, 1512, 352]),
            ]),
            // All but the words that say which keys reach the pages: Kotlin's say seven of the ten (LATER 66).
            "navigation" => Some(vec![
                still([0, 0, 1920, 256]),
                still([0, 256, 1056, 316]),
                still([1400, 256, 1920, 316]),
                still([0, 316, 1920, 1080]),
            ]),
            "ai-memory" => Some(vec![still([0, 0, 984, 1080]), still([984, 130, 1512, 632])]),
            // Its question stands over the page under the veil.
            "sets" => Some(vec![still([0, 0, 1550, 1080])]),
            "qr-phone" => Some(vec![still([0, 454, 1080, 780]), still([0, 1600, 1080, 1946])]),
            // Kotlin's siding editor puts its dialogs in the page's own column, under its bar, so they stand lower than every
            // other dialog, and one of an opponent leaves the page under it no room. Ours stand over the window as the rest
            // do: each is judged where it is.
            "opponent" => moved([616, 304, 1304, 878], -52),
            "opponent-phone" => moved([0, 505, 1080, 1900], -309),
            // The same.
            "choose" | "choose-dark" => moved([576, 292, 1344, 816], -24),
            "choose-phone" => moved([0, 330, 1080, 2050], -1),
            // The studio has no keyboard to put a phone's tabs away for: only the box over the table stands as ours does.
            // Kotlin's caret there is a window's, half as wide as a phone's: the line is judged on both sides of it.
            "spot-phone" => Some(vec![still([21, 411, 380, 908]), still([390, 411, 1059, 908])]),
            "spot-phone-empty" => Some(vec![still([21, 411, 1059, 1517])]),
            // A line longer than its room runs out at its start by the caret's width more: all round it is judged.
            "heard-phone" => Some(vec![
                still([21, 411, 1059, 550]),
                still([21, 550, 190, 640]),
                still([700, 550, 1059, 640]),
                still([21, 640, 1059, 1001]),
            ]),
            "listening-phone" => Some(vec![still([21, 411, 199, 968]), still([204, 411, 1059, 968])]),
            // The studio closes a menu before it reads the window: this is its picture as the press leaves it
            // (`menu-mouse0.png`), without the dice.
            "menu" => Some(vec![still([0, 0, 1360, 780])]),
            // The duel's own dialog stands in its page's column too, half a bar lower, and leaves the bar as it is.
            "setup" if self.page == "duel" => moved([624, 368, 1296, 762], -24),
            // The card just drawn has the last half of a pixel to go in
            // Kotlin's picture, and each hand closes round it: they are other shots'.
            "search" if self.page == "duel" => {
                let table = [[0, 48, 505, 1080], [574, 190, 1366, 938], [1300, 335, 1540, 938], [1540, 48, 1920, 1080]];
                Some(table.map(still).into())
            }
            // Over a show: the bar of a take, and the camera in its zone but for its edge. The slide is other shots'. The studio is too slow
            // for its own count-in, so that one records already.
            "countdown" | "bar" | "paused" if self.page == "takes" => {
                Some(vec![still([16, 16, 330, 48]), still([1388, 772, 1892, 1052])])
            }
            // The page behind stands as the show's end left it, its list of slides scrolled on.
            "takes" | "takes-dark" => Some(vec![still([576, 400, 1344, 680])]),
            // But for the picture of the frame just made, which the studio's own render had come to.
            "rendering" => {
                Some(vec![still([576, 275, 1344, 439]), still([924, 439, 1344, 621]), still([576, 621, 1344, 805])])
            }
            "takes-lying" => Some(vec![still([192, 124, 2208, 972])]),
            "setup" if self.page == "takes" => Some(vec![still([656, 72, 1264, 1008])]),
            "setup-lying" => Some(vec![still([402, 36, 1998, 1044])]),
            // The library of replays stands so too; and Ai's face beside its name over its games comes with Ai (R7.8a), so that
            // line is not judged.
            "records" | "records-dark" if self.page == "duel" => {
                dialog(&[[656, 242, 1264, 452], [656, 480, 1264, 886]], -24)
            }
            "solve" if self.page == "duel" => dialog(&[[656, 364, 1264, 764]], -24),
            "solve-phone" if self.page == "duel" => dialog(&[[0, 611, 1080, 1790]], -1),
            "lounge" if self.page == "duel" => dialog(&[[656, 460, 1264, 670]], -24),
            "lounge-open" | "lounge-open-dark" if self.page == "duel" => dialog(&[[560, 200, 1360, 930]], -24),
            "library" if self.page == "duel" => dialog(&[[656, 282, 1264, 860]], -24),
            "library-phone" if self.page == "duel" => dialog(&[[0, 290, 1080, 2090]], -1),
            // As [`setup`]: New duel at a table of two devices.
            "host" if self.page == "duel" => dialog(&[[644, 248, 1276, 880]], -24),
            "join" if self.page == "duel" => dialog(&[[644, 300, 1276, 830]], -24),
            "host-phone" if self.page == "duel" => dialog(&[[0, 240, 1080, 2130]], -1),
            "join-phone" if self.page == "duel" => dialog(&[[0, 270, 1080, 2110]], 0),
            "lessons" if self.page == "duel" => dialog(&[[616, 160, 1304, 960]], -24),
            "records-phone" if self.page == "duel" => dialog(&[[0, 212, 1080, 850], [0, 930, 1080, 2150]], -1),
            // Present's own dialogs stand in its page's column as well.
            "new" => dialog(&[[592, 236, 1328, 892]], -24),
            // Taller than the page has room for, so theirs shows less of its form: what both show, and what stands under it.
            "add-combo" => {
                let foot = Part { at: [1090, 1026, 1364, 1062], moved: (0, -10) };
                Some(vec![Part { at: [556, 62, 1364, 992], moved: (0, -38) }, foot])
            }
            "new-lying" => {
                let form = Part { at: [310, 200, 2240, 820], moved: (-74, -148) };
                Some(vec![form, Part { at: [1520, 910, 2240, 1000], moved: (-74, 0) }])
            }
            "add-odds-dark" => dialog(&[[556, 300, 1364, 800]], -24),
            // The studio reads the page behind the presenter's view as well, and its clocks run on while it is drawn: the first
            // shows eight seconds.
            "console" | "console-pen" => Some(vec![still([0, 0, 1750, 1080]), still([1750, 56, 1920, 1080])]),
            "console-narrow" => Some(vec![still([0, 0, 1110, 720]), still([1110, 56, 1280, 720])]),
            _ => self.mapper_parts(),
        }
    }

    /// The same of the Mapper's shots and the Effects app's.
    fn mapper_parts(&self) -> Option<Vec<Part>> {
        let dialog =
            |parts: &[[i32; 4]], down: i32| Some(parts.iter().map(|at| Part { at: *at, moved: (0, down) }).collect());
        match self.name.as_str() {
            // The Mapper's dialogs stand in its page's column too.
            "puzzle-save" => dialog(&[[676, 308, 1244, 820]], -24),
            "compare" if self.page == "mapper" => dialog(&[[576, 190, 1344, 950]], -24),
            "compare-phone" if self.page == "mapper" => dialog(&[[0, 480, 1080, 1960]], -148),
            "ratios" | "ratios-setup" if self.page == "mapper" => dialog(&[[576, 280, 1344, 840]], -24),
            "series" if self.page == "mapper" => dialog(&[[576, 351, 1344, 777]], -24),
            "stress-line-phone" => dialog(&[[0, 940, 1080, 2090]], -306),
            // Kotlin gives a card of the Effects app no height of its own, so each is as tall as the picture it was decoded
            // from, on a phone narrower than its place too: the row of cards to write is not judged, and what is under it is
            // where ours leaves it, as far as the phone's window shows it. A phone's bar has Ai's face (R7.8).
            "pane" | "pane-dark" => Some(
                [([0, 0, 1920, 252], 0), ([0, 402, 1920, 1036], -1)]
                    .map(|(at, down)| Part { at, moved: (0, down) })
                    .into(),
            ),
            "pane-phone" => Some(
                [([0, 126, 1080, 720], 0), ([0, 1680, 1080, 1860], 231)]
                    .map(|(at, down)| Part { at, moved: (0, down) })
                    .into(),
            ),
            "target-phone" => dialog(&[[0, 126, 1080, 1195], [560, 1200, 1080, 1345]], 0),
            _ => None,
        }
    }

    /// Whether Ai's panel is all there is of a shot of it on a desk, with no dialog over it: the studio's note is there yet.
    fn stands_open(&self) -> bool {
        let file = self.arg("ai-step").and_then(|step| step.rsplit('/').next()).unwrap_or_default();
        let text = fs::read_to_string(folder_of("ai").join(file)).unwrap_or_default();
        self.arg("form").is_none() && !text.contains("\n \"open\":")
    }

    /// What of the window is left out of how much of it differs, where Kotlin's own answer is not one to port.
    pub fn aside(&self) -> Vec<[i32; 4]> {
        match self.name.as_str() {
            // The findings weigh alike, and Kotlin's stand as a hash of two enums has them, which is another at each start
            // (B79).
            "coverage" | "coverage-dark" => vec![[240, 842, 1080, 1064]],
            // Four cards the builder drew just before, whose pictures came out of Coil's cache in whichever decode of theirs
            // was finished last.
            "format" | "format-dark" | "format-on-builder" => vec![[554, 250, 640, 312], [972, 250, 1060, 312]],
            // The drill's three minutes, which run for two or three seconds while the studio's picture is made.
            "drills" | "drills-dark" => vec![[1840, 132, 1904, 176]],
            "drills-phone" => vec![[920, 950, 1050, 1044]],
            "drills-lying" => vec![[2240, 855, 2370, 949]],
            // "Practise next" named a deck no game was logged against by its id when this was shot, another at each start (B89).
            "event-unplayed" => vec![[512, 350, 1900, 378]],
            // Where a control's part is not here yet, a line says so.
            "cards" => vec![[1416, 216, 1896, 240]],
            "start-art" => vec![[866, 236, 1370, 260]],
            // Its day is the one it was shot on.
            "library" if self.page == "present" => vec![[24, 364, 199, 384]],
            "editor-tablet" if self.page == "present" => vec![[1920, 1240, 2532, 1530]],
            // The still ground held under the note is another moment's of the moving one, by a few steps of 255.
            "cover-material" => vec![[1700, 990, 1920, 1080]],
            // Kotlin gives these words of the bar behind a pixel more than it does in every other picture of them.
            "profile" => [self.faces(), vec![[1522, 97, 1592, 119]]].concat(),
            // With Ai on, its cell stands after the clock; and the cards of a hand are as tall as their pictures were decoded.
            _ if self.page == "effects" && !self.says("form", "phone") => {
                let mut aside = vec![[1630, 1040, 1680, 1076]];
                aside.extend(self.name.starts_with("result").then_some([79, 178, 340, 1036]));
                aside.into_iter().chain(self.face()).collect()
            }
            _ if self.page == "effects" => self.taskbar_clock(),
            _ if self.page == "world" => {
                self.taskbar_clock().into_iter().chain(self.moments()).chain(self.pages()).collect()
            }
            // The greeting over a course's strip has less room than it takes: Kotlin's is squeezed and its last line cut through, and
            // this one scrolls (B793).
            "course-phone" => [self.faces(), vec![[42, 1755, 1038, 1967]]].concat(),
            _ if self.arg("duel-search").is_some() || self.says("ai-off", "false") => self.faces(),
            // Kotlin's counts on the far Decks are a hair wider than their room there, and are not drawn (B1376).
            "lying" if self.page == "duel" => vec![[940, 450, 990, 500], [1465, 450, 1515, 500]],
            _ if self.page == "duel" => self.unlit_caret().into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// What stands otherwise each time one of the World's is made: with Ai on its taskbar's clock and the face beside it, which
    /// stand further in, a phone's face, and when the last run was, with how many milliseconds it took.
    fn moments(&self) -> Vec<[i32; 4]> {
        match self.name.as_str() {
            "thoughts" | "thoughts-dark" | "thoughts-window" => {
                vec![[1636, 1046, 1676, 1070], [1690, 1040, 1730, 1076]]
            }
            "thoughts-tablet" => vec![[1986, 1530, 2068, 1574], [2108, 1520, 2172, 1584]],
            "thoughts-phone" => vec![[780, 25, 880, 124]],
            "study" | "study-dark" => vec![[272, 826, 1690, 848]],
            _ => Vec::new(),
        }
    }

    /// Where the caret of the line typed stands, which blinks in the studio's window and was dark as the picture was made.
    fn unlit_caret(&self) -> Option<[i32; 4]> {
        let at = match self.name.as_str() {
            "spot-line" => 717,
            "spot-dark" => 656,
            "spot-wrong" => 736,
            _ => return None,
        };
        Some([at - 1, 184, at + 3, 216])
    }

    /// The taskbar's clock, which says when each picture was made: nothing of a phone, which has none.
    fn taskbar_clock(&self) -> Vec<[i32; 4]> {
        let (width, height) = (self.number("width", 1920.0) as i32, self.number("height", 1080.0) as i32);
        let d = self.number("density", 1.0) as i32;
        if self.arg("form") == Some("phone") {
            return self.face().into_iter().collect();
        }
        // While Ai is at work it says the turn's time too.
        let clock = if self.arg("world-desk") == Some("working") { 100 } else { 60 };
        let mut aside = vec![[width - clock * d, height - 48 * d, width, height]];
        aside.extend(self.face());
        if self.name == "avatar-home" {
            // Caught on its way along what is typed, wherever the studio's machine had got it to; "avatar-caret" is judged.
            aside.push([240, 190, 560, 250]);
        }
        if self.arg("world-status") == Some("reading") {
            // What the Library holds, which is not here yet and says so (R7.6c).
            aside.push([193, 170, 1345, 985]);
        }
        if self.name == "apps-launcher" {
            // The caret in its search, between two blinks when the studio's was made.
            aside.push([22, 612, 28, 640]);
        }
        if ["several", "launcher", "switcher", "notices"].contains(&self.arg("world-desk").unwrap_or_default()) {
            // Thoughts, which is not here yet and says so: its window stands seven tenths of the way across.
            let desk = (width, height - 48 * d - if self.says("touch", "true") { 48 * d } else { 44 * d });
            let part = |of: i32, by: i32| of * by / 100;
            let top = 48 * d + part(desk.1, 4);
            let bar = 41 * d;
            aside.push([part(desk.0, 70) + d, top + bar, part(desk.0, 98) - d, top + part(desk.1, 88) - d]);
        }
        aside
    }

    /// What of the window only this app says, and is left out of what is read and of how much of it differs.
    pub fn ours_alone(&self) -> Vec<[i32; 4]> {
        match self.name.as_str() {
            // Google Drive is offered in Kotlin only by a build with its registration, which the studio's is not. Here it
            // stands among the choices, not to be chosen, and says that it comes.
            "sync" | "sync-folder" | "sync-webdav" | "sync-webdav-dark" => vec![[1588, 136, 1700, 168]],
            "sync-webdav-phone" => vec![[480, 980, 800, 1070]],
            "start-sync" => vec![[1038, 256, 1140, 288]],
            _ => Vec::new(),
        }
    }

    /// Whether what is set aside says other words each time the picture is made, or other words here than there, so only that
    /// something is said there is held.
    pub fn aside_varies(&self) -> bool {
        self.page == "ai"
            || self.page == "present"
            || self.page == "world"
            || self.page == "effects"
            || self.name.starts_with("drills")
            || ["event-unplayed", "cards", "start-art"].contains(&self.name.as_str())
    }

    /// The studio's shot of what stands behind this one, whose words are read with it and are not judged here: a phone's
    /// builder, which is not the studio's yet (R7.11).
    pub fn behind(&self) -> Option<&'static str> {
        match self.name.as_str() {
            "start-phone" => Some("phone"),
            "start-lying" => Some("phone-lying"),
            _ => None,
        }
    }

    /// Where Ai's face stands alive, as it moves by itself: the studio's was at another moment. Its marks beside its name are
    /// still, and are judged.
    fn faces(&self) -> Vec<[i32; 4]> {
        let file = folder_of(&self.page).join(format!("{}.semantics.jsonl", self.name));
        let faces =
            super::semantics_at(&file).into_iter().filter(|r| r.0 == "ContentDescription" && r.1.starts_with("Ai, "));
        faces.map(|r| super::covering(r.2)).collect()
    }

    /// Whether what it opens covers the whole page.
    pub fn says_over_all(&self) -> bool {
        self.arg("studio").is_some()
    }

    /// The first words judged, where all before them in the tree is of a page covered whole: on a phone the guide's reader
    /// stands over the phone's builder, which is not the studio's yet (R7.11).
    pub fn read_from(&self) -> Option<&'static str> {
        (self.page == "reader" && self.says("touch", "true")).then_some("Close")
    }

    /// The same without what `flag` puts over it.
    #[must_use]
    pub fn without(&self, flag: &str) -> Shot {
        let flag = format!("--{flag}=");
        let args = self.args.iter().filter(|arg| !arg.starts_with(&flag)).cloned().collect();
        Shot { page: self.page.clone(), name: self.name.clone(), args }
    }

    /// The window in the shot's state.
    #[allow(clippy::too_many_lines)] // The studio's flags, one after another.
    pub fn scene(&self) -> Scene {
        // Places in Settings as Kotlin says them, for the picture it is held to (B950).
        neue_pages::places::as_the_studio(true);
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let size = (self.number("width", 1920.0) as i32, self.number("height", 1080.0) as i32);
        let density = self.number("density", 1.0);
        let mut app =
            self.arg("scene").map_or_else(super::scene, |scene| super::scene_in(std::path::Path::new(&repo(scene))));
        super::with_ai_off(&mut app);
        app.builder.form = Form::of(size.0 as f32 / density, size.1 as f32 / density, self.says("touch", "true"));
        app.version = "studio".to_string();
        // What the machine the studio drew on is called.
        app.device = "vm".to_string();
        app.library = Some(neue_store::shelf::Shelf::new(neue_store::open(&root).expect("the database")));
        app.folder = Some(root);
        // The interface's size grows everything drawn, as a denser screen would.
        let density = density * self.number("scale", 1.0);
        let mut framed = Framed { app, shell: Shell::new(), size, density };
        drop(framed.lay_out());
        framed.app.update_settings(|s| {
            s.foil = "off".to_string();
            if self.says("theme", "ink") || self.says("look", "material") {
                s.theme = NeueTheme::Ink;
            }
            if self.says("look", "material") {
                (s.look, s.material_motion) = (Some("material".to_string()), false);
            }
            if let Some(stop) = self.arg("dock") {
                s.phone_dock_stop = stop.to_uppercase();
            }
            if let Some(size) = self.arg("phone-cards") {
                (s.phone_overview, s.phone_card_size) = (false, size.to_uppercase());
            }
            if let Some(foil) = self.arg("scene-foil") {
                s.foil = if foil == "true" { "holo" } else { foil }.to_string();
            }
            if let Some(names) = self.arg("foil-names") {
                s.foil_names = names.to_string();
            }
            s.scale = self.number("scale", 1.0);
            if self.says("contrast", "high") {
                s.contrast = "high".to_string();
            }
        });
        if self.says("save", "true") {
            library::save_builder(&mut framed.app).expect("the deck is saved");
            let id = framed.app.builder.deck_id.clone().expect("a deck of the library's");
            let main = framed.app.builder.deck.main.clone();
            let covers =
                self.arg("covers").map(|at| at.split(',').map(|at| main[at.parse::<usize>().expect("a place")].0));
            library::set_covers(&mut framed.app, &id, covers.map(Iterator::collect));
            framed.app.update_settings(|s| s.default_deck_id = Some(id));
            // The studio says so, and what is opened over the page comes once the note has gone; a dialog of Ai's too, but for
            // the look that is put on after it is said.
            framed.app.builder.toast = None;
            if self.arg("open").is_none() && (self.page != "ai" || self.arg("look").is_some() || self.stands_open()) {
                framed.app.builder.say("Saved \"deck\".");
            }
        }
        super::ai::talk(self, &mut framed.app);
        webs::start(&mut framed.app);
        self.field(&mut framed.app);
        self.prepared(&mut framed.app);
        framed.app.update_settings(|s| {
            s.genesys = self.says("genesys", "true");
            s.legal_as_of = self.arg("legal-as-of").unwrap_or_default().to_string();
        });
        let page = match self.arg("page") {
            Some("decks") => Some(PageId::Decks),
            Some("format") => Some(PageId::Format),
            Some("siding") => Some(PageId::Siding),
            Some("prep") => Some(PageId::Prep),
            Some("shootout") => Some(PageId::Shootout),
            Some("settings") => Some(PageId::Settings),
            Some("duel") => Some(PageId::Duel),
            Some("mapper") => Some(PageId::Mapper),
            Some("present") => Some(PageId::Present),
            Some("world") => Some(PageId::World),
            _ => None,
        };
        if self.says("shootout", "demo") {
            self.judged(&mut framed.app);
        }
        // The Table menu names the Lounge, to which every computer has a way.
        if self.name.starts_with("lounge") || (self.page == "duel" && self.name == "menu") {
            super::lounge::studio(&mut framed.app, self.arg("lounge"));
        }
        if self.says("mapper", "demo") {
            super::mapper::demo(&mut framed.app, self);
        }
        super::effects::demo(&mut framed.app, self);
        self.world_seeded(&mut framed.app);
        if let Some(page) = page {
            framed.app.go(page, None);
        }
        if self.name == "display-narrow" {
            // This one was drawn before the scene's own note had gone.
            framed.app.builder.say_undo("Imported 70 cards.");
        }
        framed.dispatch(Input::Tick);
        if self.says("shootout", "demo") {
            self.over_hands(&mut framed);
        }
        if let Some(name) = self.arg("opponent") {
            pages::new_opponent(&mut framed.app, name);
        }
        if self.says("side-choose", "demo") {
            practice(&mut framed.app);
            framed.dispatch(Input::Tick);
            pages::choose_side(&mut framed.app);
        }
        if self.says("drawer", "issues") {
            framed.run(DeskAction::Issues);
        }
        super::present::put(self, &mut framed);
        // Before the duel, whose dice are thrown by the clock.
        self.built(&mut framed);
        self.duelled(&mut framed);
        if self.arg("lounge").is_some() {
            // The deck the studio brings one of is the scene's own.
            library::save_builder(&mut framed.app).expect("the deck is saved");
            framed.app.builder.toast = None;
            neue_pages::lounge::open_desk(&mut framed.app);
            framed.dispatch(Input::Tick);
        }
        self.on_the_desk(&mut framed);
        self.in_the_app(&mut framed);
        self.set(&mut framed);
        self.read_by(&mut framed);
        self.offered(&mut framed);
        super::mapper::over_page(&mut framed.app, self);
        super::effects::over_page(&mut framed, self);
        settle(&mut framed);
        if self.page == "ai" || self.name.starts_with("scores") {
            all_read(&mut framed);
        }
        let pointer = self.rested(&mut framed).or_else(|| self.played(&mut framed));
        settle(&mut framed);
        if self.arg("zen").is_some() {
            super::afloat::float(self, &mut framed);
        }
        self.faced(&mut framed);
        Scene { framed, pointer, rests: self.arg("hovers").is_some(), _dir: dir }
    }

    /// Ai's faces in the look the studio's had when it was drawn: an empty conversation's wink is over in some of its shots.
    fn faced(&self, framed: &mut Framed) {
        if !framed.app.settings().ai.enabled {
            return;
        }
        framed.dispatch(Input::Tick);
        let file = folder_of(&self.page).join(format!("{}.semantics.jsonl", self.name));
        let idle = file.exists() && super::semantics_at(&file).iter().any(|r| r.1 == "Ai, idle");
        if idle && neue_pages::ai::face::worn(&framed.app) == Expression::Wink {
            framed.dispatch_at(Input::Tick, framed.app.time + 3_100);
        }
        settle(framed);
    }

    /// The setup over the page, and the page the whole window, its bar brought out.
    fn offered(&self, framed: &mut Framed) {
        if let Some(spec) = self.arg("start") {
            let new = spec.starts_with("new");
            framed.app.update_settings(|s| s.start.seen = if new { String::new() } else { "0.0.1".to_string() });
            let steps = if new {
                StartStep::ENTRIES.to_vec()
            } else {
                vec![StartStep::Play, StartStep::Sync, StartStep::Ai, StartStep::Art]
            };
            let at = spec.split_once(':').map_or(0, |(_, at)| at.parse().expect("a place"));
            if steps[at] == StartStep::Record {
                // The studio's computer has neither a camera nor a microphone.
                recorded_with(&mut framed.app, Arc::new(MadeUp { none: true, ..MadeUp::default() }));
            }
            let looks = steps[at] == StartStep::Record;
            start::show(&mut framed.app, steps, at);
            if looks {
                looked(framed);
            }
        }
        if self.says("immersive", "true") {
            framed.run(DeskAction::Immersive);
        }
        if self.says("reveal", "top") {
            framed.dispatch(Input::Moved(960.0, 0.0));
        }
    }

    /// The pointer left resting where the studio leaves it, and what leans under it come to rest.
    fn rested(&self, framed: &mut Framed) -> Option<(f32, f32)> {
        let (_, at) = self.arg("hovers")?.split_once('@')?;
        let (x, y) = at.split_once(',').expect("a place");
        let part = |part: &str, of: i32| part.parse::<f32>().expect("a part") * of as f32;
        let at = (part(x, framed.size.0) + 1.0, part(y, framed.size.1));
        framed.dispatch(Input::Moved(at.0, at.1));
        for frame in 1..=90 {
            framed.dispatch_at(Input::Tick, 1_000 + frame * 16);
        }
        settle(framed);
        Some(at)
    }

    /// The mouse played as the studio plays it: each press at its place in the window, as a part of its width and height.
    fn played(&self, framed: &mut Framed) -> Option<(f32, f32)> {
        let (width, height) = (framed.size.0 as f32, framed.size.1 as f32);
        let mut last = None;
        if let Some(at) = self.arg("showcase") {
            let id = framed.app.builder.deck.main[at.parse::<usize>().expect("a place")];
            let card = framed.app.builder.cards.by_id(id).expect("a card").clone();
            neue_pages::showcase::open(&mut framed.app, &card);
            lit(framed);
        }
        if let Some((x, y)) = self.arg("hover").and_then(|at| at.split_once(',')) {
            let at = |part: &str| part.parse::<f32>().expect("a part");
            let (x, y) = (at(x) * width, at(y) * height);
            // It arrives, and then moves.
            for x in [x, x + 1.0] {
                framed.dispatch(Input::Moved(x, y));
                drop(framed.drawn());
                framed.app.faces.lights().settle();
            }
            settle(framed);
            lit(framed);
            last = Some((x + 1.0, y));
        }
        if self.page == "reader" && self.arg("mouse").is_some() && !NOTED.contains(&&*self.name) {
            // The note of the deck saved has gone by the time the studio has pressed all it presses, but in these.
            framed.app.builder.toast = None;
        }
        for step in self.arg("mouse").into_iter().flat_map(|steps| steps.split(';')) {
            let (button, at) = step.split_once('@').expect("left@x,y or right@x,y");
            let button = if button == "right" { Button::Secondary } else { Button::Primary };
            let (x, y) = at.split_once(',').expect("a place");
            let at = |part: &str| part.parse::<f32>().expect("a part");
            let (x, y) = (at(x) * width, at(y) * height);
            framed.dispatch(Input::Moved(x, y));
            framed.dispatch(Input::Pressed(x, y, button, false));
            framed.dispatch(Input::Released(x, y, button));
            settle(framed);
            lit(framed);
            last = Some((x, y));
        }
        // A finger leaves no pointer behind it.
        last.filter(|_| self.page != "reader" || !self.says("touch", "true"))
    }

    /// The web opened, the deck of it on the builder, and what its page and the siding editor show.
    fn field(&self, app: &mut App) {
        let Some(path) = self.arg("ydkw") else { return };
        let text = fs::read_to_string(repo(path)).expect("the web");
        let ids: Vec<String> = app.with(|webs: &mut Webs, app| {
            webs.open(app, &text).expect("kept").expect("a web");
            webs.selected().expect("the web").entries.iter().map(|e| e.deck_id.clone()).collect()
        });
        let at = |name: &str| self.arg(name).and_then(|n| n.parse::<usize>().ok()).map(|n| ids[n].clone());
        if let Some(id) = at("web-deck") {
            library::step_to(app, &id);
        }
        app.update_settings(|s| {
            if let Some(view) = self.arg("siding-view") {
                s.siding_view = view.to_string();
            }
            if self.says("siding-extra", "true") {
                s.siding_extra = true;
            }
        });
        app.with(|webs: &mut Webs, app| {
            if self.says("matchups", "true") {
                webs.view = View::Matchups;
            }
            if let Some(id) = at("siding") {
                let against = at("against").or_else(|| self.arg("against").map(String::from));
                webs.side(app, &id, against.as_deref());
            }
        });
    }

    /// An event, its practice and the field last read, as the studio makes them up.
    fn prepared(&self, app: &mut App) {
        if self.says("prep-demo", "true") {
            demo::prep(app);
        }
        if let Some(name) = self.arg("prep-tab") {
            app.with(|prep: &mut Prep, _| prep.tab = demo::tab(name));
        }
        if self.says("ledger-demo", "true") {
            demo::ledger(app);
        }
        if self.says("field-demo", "true") {
            demo::lists(app);
        }
        if self.says("event", "true") {
            app.with(|webs: &mut Webs, _| webs.view = View::Event);
        }
    }

    /// The deck's guide put in its place and opened, as `--ai=reader` does.
    fn read_by(&self, framed: &mut Framed) {
        let Some(mode) = self.arg("ai").filter(|mode| mode.starts_with("reader")) else { return };
        let deck = framed.app.builder.deck_id.clone().expect("a deck of the library's");
        // The studio's connection, which these pictures are of a person with.
        framed.app.update_settings(|s| {
            let demo = r#"{"id":"anthropic-demo","provider":"anthropic","label":"Anthropic","model":""}"#;
            s.ai.connections = vec![neue_core::kotlinx::constant(demo)];
            s.ai.active = Some("anthropic-demo".into());
            s.ai.enabled = self.says("ai-off", "false");
        });
        if mode == "reader-empty" {
            page::open(&mut framed.app, Some(&deck));
            return;
        }
        let text = fs::read_to_string(folder_of("reader").join("guide.json")).expect("the made-up guide");
        shelf::write(&framed.app, &guide_book::path(&deck), &text).expect("the guide is written");
        let book = guide_book::read(Some(&text)).expect("a guide").with_ids();
        let blocks = book.chapters.iter().flat_map(|c| &c.sections).flat_map(|s| &s.blocks.0);
        let at = self.arg("reader-at").and_then(|kind| blocks.filter(|b| b.kind() == kind).map(Block::id).next());
        for (arg, path) in
            [("reader-suggest", book_suggestions::path(&deck)), ("reader-marks", book_notes::path(&deck))]
        {
            let kept = self.arg(arg).map(|kept| fs::read_to_string(repo(kept)).expect("a file beside the guide"));
            if let Some(kept) = kept {
                shelf::write(&framed.app, &path, &kept).expect("kept");
            }
        }
        framed.app.with(|books: &mut Books, _| {
            books.landing.extend(at.map(|at| (deck.clone(), at)));
            books.asked = self.arg("reader-suggest").map(|_| "reader:suggest".to_string());
        });
        page::open(&mut framed.app, Some(&deck));
        if let Some(from) = self.arg("recovered") {
            recovered(&mut framed.app, &deck, Path::new(&repo(from)));
        }
    }

    /// Shootout's hands, answered as the studio's judge answers them, and the view asked for.
    fn judged(&self, app: &mut App) {
        // The studio draws every picture with Ai turned off, but where a shot asks for it.
        app.update_settings(|s| s.ai.enabled = self.says("ai-off", "false"));
        if app.builder.deck_id.is_none() {
            library::save_builder(app).expect("the deck is saved");
            app.builder.toast = None;
        }
        let own = app.builder.deck_id.clone();
        let (deck, against) = if let Some(path) = self.arg("shootout-web") {
            let text = fs::read_to_string(repo(path)).expect("the web");
            let web = app.with(|webs: &mut Webs, app| {
                webs.open(app, &text).expect("kept").expect("a web");
                webs.selected().expect("the web").clone()
            });
            let at = self.arg("shootout-against").map_or(1, |n| n.parse::<usize>().expect("a place"));
            let mine = web.entries.iter().find(|e| e.mine).expect("the person's deck").deck_id.clone();
            (mine, Some(web.entries[at].deck_id.clone()))
        } else {
            (own.expect("a saved deck"), None)
        };
        if self.says("shootout-priors", "demo") {
            made_up::priors(app, &deck, against.as_deref());
        }
        let show = match self.arg("shootout-view") {
            Some("results") => neue_pages::shootout::View::Results,
            Some("setup") => neue_pages::shootout::View::Setup,
            _ => neue_pages::shootout::View::Trial,
        };
        let ask = made_up::Ask {
            answers: self.arg("shootout-answers").map_or(60, |n| n.parse().expect("a number")),
            show,
            teach: self.arg("shootout-teach").map(String::from),
            why: self.arg("shootout-why").map(String::from),
        };
        made_up::demo(app, &deck, against.as_deref(), &ask);
    }

    /// What of Shootout stands over its page, or is done on it once it is there.
    fn over_hands(&self, framed: &mut Framed) {
        let app = &mut framed.app;
        app.with(|s: &mut Shootouts, app| {
            if let Some((mine, theirs)) = self.arg("shootout-draws").and_then(|n| n.split_once(',')) {
                let many = |n: &str| n.parse::<usize>().expect("a number");
                (0..many(mine)).for_each(|_| s.draw(false));
                (0..many(theirs)).for_each(|_| s.draw(true));
            }
            if self.arg("shootout-versus").is_some() {
                s.open_versus(app);
                let first = s.deck_cards()[0].0;
                s.compare_card(first);
                s.versus.substitute = s.side_cards().first().copied();
            }
        });
        if self.says("shootout-behind", "all") {
            pages::list_hands(app, neue_core::shootout::bench::shootout_results::Behind::All);
        }
        if self.says("shootout-versus", "choose") {
            pages::choose_substitute(app);
        }
        if self.says("shootout-writeup", "true") {
            pages::offer_write_up(app);
        }
        if self.says("shootout-teach", "trust") {
            // The studio opens the panel itself, whether Ai is on or off.
            let on = framed.app.settings().ai.enabled;
            framed.app.update_settings(|s| s.ai.enabled = true);
            framed.run(DeskAction::ShootoutTrust);
            framed.app.update_settings(|s| s.ai.enabled = on);
        }
        framed.app.with(|s: &mut Shootouts, app| s.settle(app));
        if let Some(down) = self.arg("shootout-scroll") {
            framed.app.scrolls.insert("scroll:shootout".to_string(), down.parse().expect("pixels"));
        }
    }

    /// What stands over the page, or how the deck stands on it.
    fn set(&self, framed: &mut Framed) {
        let (width, height) = (framed.size.0 as f32, framed.size.1 as f32);
        let app = &mut framed.app;
        match self.arg("open") {
            Some("versions") => {
                let id = app.builder.deck_id.clone().expect("a saved deck");
                let dialog = Versions::open(app, &id, &app.builder.name);
                app.open_dialog(dialog);
            }
            Some("qr") => deck_files::export(app, &Which::Builder, Format::Qr),
            Some("menu") => {
                let at = (width * 0.45, height * 0.3);
                app.menu = Some(deck_files::export_menu(app, &Which::Builder, &Which::Builder, at));
            }
            _ => {}
        }
        if self.says("history", "true") {
            let of = |id| app.builder.cards.by_id(id).cloned().expect("a card");
            let (first, side) = (of(app.builder.deck.main[0]), of(app.builder.deck.side[0]));
            app.builder.add_card(&first, neue_core::model::deck::DeckSection::Main);
            app.builder.remove_at(&side, neue_core::model::deck::DeckSection::Side, 0);
            // Auto save has written the deck by the time the menu is open.
            app.builder.dirty = false;
            app.menu = Some(menus::history_menu(app, (width * 0.5, 48.0)));
        }
        if let Some(at) = self.arg("crop") {
            let id = app.builder.deck.main[at.parse::<usize>().expect("a place")];
            let card = app.builder.cards.by_id(id).cloned().expect("a card");
            let picture = self.arg("crop-picture").map(|file| fs::read(repo(file)).expect("the picture"));
            // The made-up cards have no original to fetch, in the studio as here.
            ArtCrop::open(app, &card, picture);
            app.faces.fail(whole(id.0));
        }
        if self.says("groups", "true") {
            let how = if self.says("arrange", "as_is") { Arrangement::AsIs } else { Arrangement::Fitted };
            app.builder.arrange(how);
        }
        match self.arg("layer") {
            Some("pool") => app.builder.pool_out = true,
            Some("column") => app.builder.column_out = true,
            _ => {}
        }
    }

    /// What the builder's own tools show: the pool's list and filters, a card opened large, the search pop-out, and the deck's
    /// questions, as the studio makes them up.
    fn built(&self, framed: &mut Framed) {
        let app = &mut framed.app;
        let number = |name: &str| self.arg(name).map(|n| n.parse::<usize>().expect("a number"));
        if let Some(query) = self.arg("query") {
            app.builder.query = query.to_string();
        }
        if self.says("questions", "demo") {
            demo::questions(app);
            // Auto save has written the deck by the time the picture is made.
            app.builder.dirty = false;
        }
        if let Some(at) = self.arg("select").and_then(|at| at.strip_prefix("main:")) {
            let at = at.parse().expect("a place");
            app.builder.selection = Some(Selection::InDeck(app.builder.deck.main[at], DeckSection::Main, at));
        }
        if let Some(id) = number("inspect") {
            let id = CardId(id as i32);
            app.builder.query = app.builder.cards.by_id(id).expect("the card").name.clone();
            app.builder.selection = Some(Selection::InPool(id, 0));
            app.desk.viewing = self.says("inspect-view", "true").then_some(id);
        }
        if let Some(at) = number("view") {
            let id = app.builder.deck.main[at];
            app.builder.selection = Some(Selection::InDeck(id, DeckSection::Main, at));
            app.desk.viewing = Some(id);
        }
        if let Some(n) = number("list") {
            let id = lists::new(app);
            let mut ids: Vec<i32> = Vec::new();
            for card in &app.builder.deck.main {
                if !ids.contains(&card.0) && ids.len() < n {
                    ids.push(card.0);
                }
            }
            app.update_settings(|s| s.card_lists[0].ids = ids);
            lists::show(app, Some(id));
        }
        if self.says("nopool", "true") {
            app.builder.prefs.pool_visible = false;
        }
        if self.says("noinspector", "true") {
            app.builder.prefs.inspector_visible = false;
        }
        if self.says("filters", "true") {
            app.builder.prefs.filters_open = true;
        }
        if self.says("effect", "SEARCH") {
            let filter = CardFilter { effects: vec![EffectKind::Search], ..(*app.builder.filter).clone() };
            app.builder.set_filter(filter);
        }
        if let Some(at) = self.arg("like").and_then(|at| at.strip_prefix("main:")) {
            let at = at.parse::<usize>().expect("a place");
            let id = app.builder.deck.main[at];
            app.builder.selection = Some(Selection::InDeck(id, DeckSection::Main, at));
            let card = app.builder.cards.by_id(id).cloned().expect("the card");
            lists::show_like(app, vec![card.clone()], format!("Like {}", card.name), Some(&card));
            while framed.app.builder.likeness.is_none() {
                std::thread::sleep(std::time::Duration::from_millis(2));
                framed.dispatch(Input::Tick);
            }
        }
        framed.dispatch(Input::Tick);
        if let Some(which) = self.arg("studio") {
            // The studio's caret is between two blinks: ours has none without the keys.
            let list = framed.app.settings().pool_list.clone().filter(|_| which == "list");
            lists::fill(&mut framed.app, list, false);
        }
        if self.says("goal", "true") {
            questions::write(&mut framed.app, None);
        }
        if self.says("questions-edit", "true") {
            let first = framed.app.builder.groups.goals[0].id.clone();
            questions::write(&mut framed.app, Some(&first));
        }
    }

    /// The deck's own picture in each of its shapes, by the end of its file's name.
    pub fn pictures(&self) -> Vec<(&'static str, Vec<u8>)> {
        let scene = self.scene();
        let fonts = Fonts::new().expect("the fonts");
        let drawn = |(name, style)| {
            let model = Model { style, ..Model::of(&scene.framed.app, DAY) };
            let (png, missing) = shot::draw(&fonts, &model, &scene.framed.app.faces).expect("a picture");
            assert_eq!(missing, 0, "every card has its picture");
            (name, png)
        };
        [("picture", Style::Picture), ("list", Style::List)].map(drawn).into()
    }
}

/// The studio's practice for `--side-choose=demo`: against each deck of the field sixteen games with their opening hands, one
/// Side Deck card in the first eight, nearly always won, one Main Deck card in the middle eight, mostly lost.
fn practice(app: &mut App) {
    let (mine, deck, foes) = app.with(|webs: &mut Webs, _| {
        let web = webs.selected().expect("a web").clone();
        let mine = web.entries.iter().find(|e| e.mine).expect("yours").deck_id.clone();
        let deck = webs.deck(&mine).expect("kept").entry.deck.clone();
        let named = |id: &str| (id.to_string(), webs.deck(id).expect("kept").entry.name.clone());
        let foes: Vec<_> = web.entries.iter().filter(|e| e.deck_id != mine).map(|e| named(&e.deck_id)).collect();
        (mine, deck, foes)
    });
    let distinct = |ids: &[CardId]| {
        let mut out: Vec<i32> = Vec::new();
        for id in ids {
            if !out.contains(&id.0) {
                out.push(id.0);
            }
        }
        out
    };
    let (side, main) = (distinct(&deck.side), distinct(&deck.main));
    let mut doc: PrepDoc = kotlinx::constant("{}");
    for (o, (key, name)) in foes.iter().enumerate() {
        let (good, weak) = (side[o % side.len()], main[(o * 5) % main.len()]);
        let filler: Vec<i32> = main.iter().copied().filter(|c| *c != weak).collect();
        for k in 0..16_usize {
            let mut opening: Vec<i32> = filler.iter().copied().skip((k * 2) % filler.len()).take(4).collect();
            opening.extend((k < 8).then_some(good));
            opening.extend((4..12).contains(&k).then_some(weak));
            let won = if k < 8 { k != 3 } else { k >= 12 && k % 2 == 0 };
            doc.games.push(TestGame {
                id: format!("s{o}-{k}"),
                deck_id: Some(mine.clone()),
                opponent: key.clone(),
                opponent_name: name.clone(),
                game: 2,
                result: if won { "W" } else { "L" }.to_string(),
                opening: Some(opening),
                source: Some("person".to_string()),
                ..bare()
            });
        }
    }
    app.with(|prep: &mut Prep, app| prep.commit(app, doc, false));
    app.with(|webs: &mut Webs, app| webs.side(app, &mine, None));
}

/// A file named from the repository's own folder.
fn repo(file: &str) -> String {
    file.replace("<repo>", concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
}

/// What is on its way there: painted, so that the pointer finds the cards, and ticked until the light and all else stand still.
pub fn lit(framed: &mut Framed) {
    drop(framed.drawn());
    framed.app.faces.lights().settle();
    for time in [1_000, 1_100, 1_300] {
        framed.dispatch_at(Input::Tick, time);
    }
}

/// The window laid out until nothing of it asks to be laid out again, as its first frames settle it.
pub fn settle(framed: &mut Framed) {
    for _ in 0..3 {
        let placed = framed.lay_out();
        let drawn = Drawn { placed: &placed, size: framed.size, density: framed.density };
        framed.shell.settle(&mut framed.app, &drawn);
    }
}

/// The way to a folder and to nothing else.
struct ToFolder;

impl Ways for ToFolder {
    fn folder(&self, folder: &str, device: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        Ok(Box::new(FolderPlace::new(Path::new(folder)).of(device)))
    }
    fn folder_label(&self, folder: &str) -> String {
        folder.to_string()
    }
    fn web_dav(&self, _: &str) -> Result<Box<dyn Http>, String> {
        Err("There is none.".into())
    }
    fn drive(&self) -> Option<Drive> {
        None
    }
    fn come_back(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> Result<String, SyncError> {
        Err(SyncError::said("Nobody comes back."))
    }
    fn random(&self, length: usize) -> Result<String, SyncError> {
        Ok("r".repeat(length))
    }
}

/// `--recovered=<folder>`: the originals sync kept of `deck`'s guide, and one real sync with an empty place, which is what makes
/// the reader offer them; and the guide written since, so no time of day is said.
fn recovered(app: &mut App, deck: &str, from: &Path) {
    let root = app.folder.clone().expect("a folder");
    let path = guide_book::path(deck);
    let leaf = path.rsplit('/').next().and_then(|leaf| leaf.strip_suffix("book.json")).expect("a guide's");
    for kind in ["book", "notes"] {
        let text = fs::read(from.join(format!("{kind}.json"))).expect("an original");
        let folder = format!("ai/guide-recovery/{leaf}{kind}.json");
        root.create_dir(&folder).expect("a folder");
        root.write(&format!("{folder}/{}.json", sha256::hex(&text)), &text).expect("kept");
    }
    let place = tempfile::tempdir().expect("a place");
    sync::reached_by(app, Arc::new(ToFolder), Secrets::new(root, None));
    app.update_settings(|s| s.sync.auto = false);
    sync::folder_chosen(app, place.path().to_str().expect("its name"));
    let until = Instant::now() + Duration::from_mins(1);
    while sync::guide_recoveries(app, deck).len() < 2 || sync::running(app) {
        assert!(Instant::now() < until, "{}", sync::status(app));
        sync::follow(app);
    }
    sync::book_changed(app);
}

/// The camera's step, once what there is to record with has been looked for on a thread of its own.
fn looked(framed: &mut Framed) {
    for _ in 0..12_000 {
        let said = super::ours(&framed.lay_out());
        let has = |words: &str| said.iter().any(|r| r.1.starts_with(words));
        if has("No camera was found") && has("No microphone was found") {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
        framed.dispatch(Input::Tick);
    }
    panic!("it never looked");
}

/// What is open once it is read, on a thread of its own: Test scores with its sets, the notes, the seminars, what the advisor decided.
fn all_read(framed: &mut Framed) {
    for _ in 0..12_000 {
        let said = super::ours(&framed.lay_out());
        // The replays say that there is none until they are read, and every shot of them has some.
        let waits = |words: &str| {
            (words.starts_with("Reading") && words.ends_with('\u{2026}')) || words.starts_with("No replay yet.")
        };
        if !said.iter().any(|r| waits(&r.1)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        framed.dispatch(Input::Tick);
    }
    panic!("it was never read");
}
