//! The builder's menus and what they ask of the window: Import, a file or a deck's QR code (`CardActions.importMenu`); what
//! is played (`playMenu`); and the rows a narrower bar gives up to its More (`builderMore`), which a phone's More holds too
//! (`phoneMenu`, [`crate::shell`]).
//!
//! What only the window can do is an [`Ask`], left on the app for it: a system's pickers and its camera, the Duel
//! Companion, and the way the screen turns.

use std::path::PathBuf;

use neue_core::ai::evidence::ledger::fingerprint;
use neue_core::deck::deck_versions::{self, DeckVersion};
use neue_core::deck::play_choice::PlayChoice;
use neue_core::input::desk_shortcuts::DeskAction;

use crate::deck_files::{self, Which};
use crate::edits::Hand;
use crate::library;
use crate::rules;
use crate::shell::{App, Menu, PageId, Row};

/// The builder's things to press, by what they do: `action:import`, `action:more`.
pub const ACTION: &str = "action:";
/// The Import action.
pub const IMPORT: &str = "action:import";
/// The More action, a narrower bar's and a phone's.
pub const MORE: &str = "action:more";

/// Where a deck for a web is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// A file, from the system's picker.
    File,
    /// Its QR code, with the camera.
    Camera,
    /// A picture of its code, from the system's picker.
    Picture,
}

/// What was asked of the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// A `.ydk` or `.ydkx` file, from the system's picker (`importFile`).
    ImportFile,
    /// A web, or a deck for one (`openFile`, `scanInto`): handed back to [`crate::webs::file`] or [`crate::webs::code`].
    Web {
        /// The web a deck goes into; none for a web alone.
        into: Option<String>,
        /// Where it is read from.
        from: From,
    },
    /// A deck's QR code, with the camera (`scan(QrSource.CAMERA)`).
    ScanCamera,
    /// A picture of a deck's QR code, from the system's picker (`scan(QrSource.PICTURE)`).
    ScanPicture,
    /// A picture for a card, from the system's picker (`Platform.pick`): handed back to [`crate::shell::App::given`].
    ChoosePicture,
    /// A talk's outline or its travel copy, from the system's picker (`importFile` of Present): handed back the same.
    ChooseTalk,
    /// The picture on the clipboard (`pastedPicture`), handed back the same.
    PastePicture,
    /// The words on the clipboard, typed where the keys are.
    PasteWords,
    /// The deck in the words on the clipboard: handed to [`crate::imports::pasted`], or typed as words where the keys are.
    PasteDeck,
    /// The picture on the clipboard for Ai's message, or its words where there is none.
    PasteForAi,
    /// A photo taken with the device's own camera, for Ai to see (`takePhoto`).
    TakePhoto,
    /// The deck's picture kept where the person says (`DeckShots.export`).
    KeepPicture {
        /// Its name.
        name: String,
        /// The picture, a PNG.
        png: Vec<u8>,
        /// How many of its cards had no picture to put in it.
        missing: usize,
    },
    /// An installer fetched and checked, `<data>/updates/`'s of this name, opened by the system.
    OpenInstaller(String),
    /// A file kept where the person says (`exportDeck`), called `name` until they say otherwise.
    Keep {
        /// Its name.
        name: String,
        /// What it holds.
        text: String,
    },
    /// A document kept where the person says (`deliverFile`), called `name` until they say otherwise.
    KeepDocument {
        /// Its name.
        name: String,
        /// What it holds.
        bytes: Vec<u8>,
        /// How many cards it draws that had no picture: said once it is kept.
        missing: usize,
    },
    /// A copy of a file of the app's own kept where the person says, called `name` until they say otherwise (`deliverCopy`): for
    /// one too large to be held whole.
    KeepFile {
        /// Its name.
        name: String,
        /// The app's own.
        from: PathBuf,
    },
    /// A video or a folder of the app's own opened by the system (`Platform.open`): a desk's alone.
    Show(PathBuf),
    /// Words put on the clipboard (`copy`), and what is said once they are.
    Copy {
        /// The words.
        text: String,
        /// The note.
        said: String,
    },
    /// Words handed to the system's share sheet (`shareText`).
    ShareText {
        /// The words.
        text: String,
        /// What they are.
        name: String,
    },
    /// A file handed to it (`shareDeck`).
    ShareFile {
        /// Its name.
        name: String,
        /// What it holds.
        text: String,
    },
    /// A backup, from the system's picker (`importFile(".nmtbackup")`): handed back to [`crate::backups::restore`].
    ChooseBackup,
    /// A folder another app keeps in sync, from the system's chooser (`SyncPlatform.pickFolder`): handed back to
    /// [`crate::sync::folder_chosen`].
    ChooseFolder,
    /// Artwork for a guide's home, from the system's picker: a picture, a page or a pack of them, handed back to
    /// [`crate::reader::shelf::Books::picked`].
    ChooseArt,
    /// A review's findings, a JSON file, handed back the same way.
    ChooseFindings,
    /// A day, from Android's own calendar (`Platform.pickDay`): handed back to [`crate::legality::day_picked`].
    PickDay {
        /// The day it opens on, `yyyy-MM-dd`; nothing for today.
        opens_on: String,
        /// Whether it is drawn on ink, as the app is.
        ink: bool,
    },
    /// A guide's page, whole, opened in the system's browser (`presentGuideHome`).
    OpenGuide {
        /// The page.
        html: String,
        /// Its artwork's tuner, a page beside it.
        finish: Option<String>,
        /// Whether the tuner is the one opened.
        tuner: bool,
    },
    /// Who wrote what the app is built with, each licence in full, opened as a guide's page is.
    Notices,
    /// The app's own folder shown in the system's file manager (`Platform.openFolder`); on a phone or tablet the Files
    /// app, which it is lent to.
    DataFolder,
    /// An address opened in the system's browser (`Platform.browse`).
    Browse(String),
    /// The Duel Companion opened over the builder (`openCompanion`): the host's to do.
    Companion,
    /// The next of the three ways the screen may turn (`rotate`): the host's to do.
    Rotate,
}

/// What is played, the one in force in medium, each with what it is when `hints` says so (`playMenu`; the bar's own choices
/// are the words alone).
pub fn play_menu(app: &App, at: (f32, f32), hints: bool) -> Menu {
    let now = rules::played(app);
    let rows = PlayChoice::ENTRIES.into_iter().map(|choice| {
        let label = choice.label();
        let row =
            Row::new(label.to_lowercase(), label, move |app: &mut App| rules::play(app, choice)).chosen(choice == now);
        if hints && choice.genesys() { row.hint("Points, no list") } else { row }
    });
    Menu::new("play", at, rows.collect())
}

/// The row that brings in what was copied.
fn paste_row() -> Row {
    Row::new("paste", "Paste a deck", |app: &mut App| app.asked.push(Ask::PasteDeck)).hint("A code, or a list")
}

/// Import on a desk: a file, or what was copied. Kotlin's desk opens the file window at once, and so has no way in for a
/// code (`docs/usability/first-deck.md`).
pub(crate) fn desk_import_menu(at: (f32, f32)) -> Menu {
    let file = Row::new("file", "Open a deck file\u{2026}", |app: &mut App| {
        app.asked.push(Ask::ImportFile);
        app.go(PageId::Builder, None);
    });
    Menu::new("import", at, vec![file.hint(".ydk, .ydkx"), paste_row()])
}

/// Import on a touch screen: what was copied, a file, the camera, or a picture of a code (`importMenu`).
pub(crate) fn import_menu(at: (f32, f32)) -> Menu {
    let ask = |key: &str, label: &str, ask: Ask| Row::new(key, label, move |app: &mut App| app.asked.push(ask.clone()));
    // A file is picked on the builder, as on a desk (`importFile`); a code turns to it once it is read.
    let file = Row::new("file", "A .ydk or .ydkx file", |app: &mut App| {
        app.asked.push(Ask::ImportFile);
        app.go(PageId::Builder, None);
    });
    Menu::new(
        "import",
        at,
        vec![
            paste_row(),
            file,
            ask("camera", "Scan a QR code", Ask::ScanCamera).hint("Camera").apart(true),
            ask("picture", "A picture of a QR code", Ask::ScanPicture),
        ],
    )
}

/// Undo and Redo (`undoRedoEntries`).
pub(crate) fn undo_redo(app: &App) -> [Row; 2] {
    let history = &app.builder.history;
    [
        Row::new("undo", "Undo", |app: &mut App| app.builder.undo()).unless(!history.can_undo(), "Nothing to undo"),
        Row::new("redo", "Redo", |app: &mut App| app.builder.redo()).unless(!history.can_redo(), "Nothing to redo"),
    ]
}

/// Whether the deck has a history to show (`historyEntry`).
pub(crate) fn changed(app: &App) -> bool {
    let state = &app.builder;
    state.history.can_undo() || state.history.can_redo() || state.deck_id.is_some()
}

/// Every change made, opening `at` the same place (`historyEntry`).
pub(crate) fn history(app: &App, at: (f32, f32)) -> Row {
    Row::new("history", "History\u{2026}", move |app: &mut App| app.menu = Some(history_menu(app, at)))
        .unless(!changed(app), "Nothing changed yet")
}

/// How many steps the history says before it says how many more there are, and how many saved versions.
const STEPS_SHOWN: usize = 14;
const VERSIONS_SHOWN: usize = 6;

/// Who made a step that is not the person's own, as they know them.
pub(crate) fn whose(app: &App, by: Hand) -> Option<String> {
    match by {
        Hand::Person => None,
        Hand::Ai => Some(app.assistant().to_string()),
        Hand::Claude => Some("Claude".to_string()),
    }
}

/// The steps in words, those that are not the person's own under the name of who made them: undo takes back whichever is last.
fn history_told(app: &App) -> (Vec<String>, Vec<String>) {
    let ((done, undone), (did, undid)) = (app.builder.told(), app.builder.hands());
    let named =
        |(words, by): (String, Hand)| whose(app, by).map_or_else(|| words.clone(), |who| format!("{who}: {words}"));
    let all = |words: Vec<String>, hands: Vec<Hand>| words.into_iter().zip(hands).map(named).collect();
    (all(done, did), all(undone, undid))
}

/// The history (`historyMenu`): the steps redo would put back, then those undo would take back, the newest first, each in
/// words, and a press on one goes to the deck as it was just after it; then the deck's saved versions, each put back as one
/// step of undo.
pub fn history_menu(app: &App, at: (f32, f32)) -> Menu {
    let state = &app.builder;
    let (done, undone) = history_told(app);
    let to =
        |key: String, words: &str, steps: i32| Row::new(key, words, move |app: &mut App| app.builder.travel(steps));
    let still = |key: &str, words: String| Row::new(key, words, |_: &mut App| {}).unless(true, "");
    let mut rows = Vec::new();
    // To a finger the step it reaches for is the mistake, and says so.
    let mistake = done.first().filter(|_| state.form.touch());
    rows.extend(mistake.map(|last| to("undo".into(), &format!("Undo: {last}"), 1)));
    if !undone.is_empty() {
        rows.push(Row::head("Undone"));
        rows.extend(
            (1..)
                .zip(undone.iter().take(STEPS_SHOWN))
                .map(|(i, words)| to(format!("redo-{i}"), words, -i).hint(format!("Redo {i}"))),
        );
    }
    rows.push(Row::head("Done").apart(!undone.is_empty() || mistake.is_some()));
    if done.is_empty() {
        rows.push(still("nothing", "Nothing yet".into()));
    }
    rows.extend((0..).zip(done.iter().take(STEPS_SHOWN)).map(|(i, words)| {
        // The newest is the deck as it is: going back to it is going nowhere.
        let hint = if i == 0 { "Now".to_string() } else { format!("Undo {i}") };
        to(format!("done-{i}"), words, i).hint(hint).unless(i == 0, "")
    }));
    if done.len() > STEPS_SHOWN {
        rows.push(still("earlier", format!("{} earlier", done.len() - STEPS_SHOWN)));
    }
    rows.extend(saved_versions(app));
    Menu::new("history", at, rows)
}

/// The deck's saved versions, the newest first, when there is another than the deck as it is.
fn saved_versions(app: &App) -> Vec<Row> {
    let state = &app.builder;
    let (Some(root), Some(id)) = (&app.folder, &state.deck_id) else { return Vec::new() };
    let kept = library::versions(root, id);
    let find = |id| state.cards.by_id(id);
    let known: Option<deck_versions::Cards<'_, '_>> = if state.cards.cards().is_empty() { None } else { Some(&find) };
    let now = fingerprint(&state.deck, known);
    let saved: Vec<_> = deck_versions::numbered(&kept).into_iter().rev().take(VERSIONS_SHOWN).collect();
    if saved.len() < 2 && saved.iter().all(|(_, version)| version.print == now) {
        return Vec::new();
    }
    let row = |(n, version): (usize, &DeckVersion)| {
        let (deck, current) = (version.deck(), version.print == now);
        let back = move |app: &mut App| {
            app.builder.set_cards(deck.clone(), &format!("Put v{n} back. Save to keep it."));
        };
        Row::new(format!("v{n}"), format!("v{n} \u{b7} {}", library::day_of(version.at, app.zone)), back)
            .hint(if current { "Now" } else { "Put back" })
            .unless(current, "")
    };
    std::iter::once(Row::head("Saved versions").apart(true)).chain(saved.into_iter().map(row)).collect()
}

/// What is played, opening its choices `at` the same place (`playEntry`).
pub(crate) fn played(app: &App, at: (f32, f32)) -> Row {
    Row::new("play", format!("Play: {}", rules::played(app).label()), move |app: &mut App| {
        app.menu = Some(play_menu(app, at, true));
    })
    .hint("The region, or Genesys")
}

/// Whether the deck may be played, and the way to the reasons (`legalityEntry`).
pub(crate) fn legality(app: &App) -> Row {
    let state = &app.builder;
    let hint = match state.failing() {
        _ if state.unjudged().is_some() => state.unjudged().unwrap_or_default().to_string(),
        (1, _) => "1 issue".to_string(),
        (0, 0) => state.rules().short(None),
        (0, 1) => "1 note".to_string(),
        (0, notes) => format!("{notes} notes"),
        (issues, _) => format!("{issues} issues"),
    };
    Row::new("legality", "Legality", |app: &mut App| app.run(DeskAction::Issues)).hint(hint)
}

/// Save, or that it is saved (`saveEntry`).
pub(crate) fn save(app: &App) -> Row {
    let state = &app.builder;
    Row::new("save", if state.dirty { "Save" } else { "Saved" }, |app: &mut App| app.run(DeskAction::Save))
        .unless(!state.dirty && state.prefs.auto_save, "")
        .apart(true)
}

/// Whether every change saves itself (`autoSaveEntry`).
pub(crate) fn auto_save(app: &App) -> Row {
    let on = app.builder.prefs.auto_save;
    let (now, turn) = if on { ("on", "off") } else { ("off", "on") };
    Row::new("auto-save", format!("Auto save: {now}"), |app: &mut App| {
        app.update_settings(|s| s.auto_save_on = !s.auto_save_on);
    })
    .hint(format!("Turn {turn}"))
}

/// Import and Export, and the deck's picture on a desk (`fileEntries`), a second menu opening `at` the same place.
pub(crate) fn files(app: &App, at: (f32, f32)) -> Vec<Row> {
    let touch = app.builder.form.touch();
    let import = if touch {
        Row::new("import", "Import", move |app: &mut App| app.menu = Some(import_menu(at))).hint("Code, file, QR code")
    } else {
        Row::new("import", "Import", move |app: &mut App| app.menu = Some(desk_import_menu(at)))
            .hint("File, code, list")
    };
    let export = Row::new("export", "Export", move |app: &mut App| {
        app.menu = Some(deck_files::export_menu(app, &Which::Builder, &Which::Builder, at));
    })
    .hint("File, code, text, QR");
    let mut rows = vec![import, export];
    if !touch {
        rows.push(
            Row::new("picture", "Picture", |app: &mut App| app.run(DeskAction::Screenshot))
                .hint("A picture of the deck"),
        );
    }
    rows
}

/// What a bar without the room for it all says under More, `minimal` below 540 dp (`builderMore`).
pub(crate) fn builder_more(app: &App, at: (f32, f32), minimal: bool) -> Menu {
    let mut rows = vec![Row::new("new", "New deck", |app: &mut App| app.run(DeskAction::NewDeck))];
    if minimal {
        rows.extend(undo_redo(app));
    }
    rows.push(history(app, at));
    if minimal {
        rows.push(played(app, at));
        rows.push(legality(app));
    }
    rows.extend(files(app, at));
    if minimal {
        rows.push(save(app));
    }
    rows.push(auto_save(app));
    Menu::new("more", at, rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::{BuilderState, Form};
    use crate::faces::Faces;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;

    fn app(form: Form) -> App {
        let mut builder = BuilderState::new(Vec::new(), Deck::default(), "deck", StoredGroups::default(), "2026-12-21");
        builder.form = form;
        App::new(builder, Faces::new())
    }

    fn words(menu: &Menu) -> Vec<&str> {
        menu.rows.iter().map(|row| row.entry.label.as_str()).collect()
    }

    /// The row called `key` of the menu open, chosen as the window chooses it.
    fn choose(app: &mut App, menu: &Menu, key: &str) {
        let does = menu.rows.iter().find(|row| row.key == key).and_then(|row| row.does.clone()).expect("the row");
        app.menu = None;
        does(app);
    }

    #[test]
    fn import_offers_a_file_the_camera_and_a_picture_and_asks_the_window() {
        let mut app = app(Form::Tablet);
        let menu = import_menu((100.0, 66.0));
        assert_eq!(words(&menu), ["Paste a deck", "A .ydk or .ydkx file", "Scan a QR code", "A picture of a QR code"]);
        for (key, asked) in [("file", Ask::ImportFile), ("camera", Ask::ScanCamera), ("picture", Ask::ScanPicture)] {
            choose(&mut app, &menu, key);
            assert_eq!(app.asked, [asked]);
            app.asked.clear();
        }
    }

    #[test]
    fn a_narrow_bar_s_more_holds_what_the_bar_gave_up_and_a_second_menu_opens_where_it_stood() {
        let mut app = app(Form::Tablet);
        let at = (12.0, 34.0);
        assert_eq!(
            words(&builder_more(&app, at, false)),
            ["New deck", "History\u{2026}", "Import", "Export", "Auto save: on"]
        );
        let menu = builder_more(&app, at, true);
        let all = [
            "New deck",
            "Undo",
            "Redo",
            "History\u{2026}",
            "Play: TCG",
            "Legality",
            "Import",
            "Export",
            "Saved",
            "Auto save: on",
        ];
        assert_eq!(words(&menu), all);
        choose(&mut app, &menu, "import");
        assert_eq!(app.menu.as_ref().map(|m| (m.name.as_str(), m.at)), Some(("import", at)));
        choose(&mut app, &menu, "play");
        let play = app.menu.take().expect("what is played");
        assert_eq!((play.name.as_str(), play.at, play.rows[0].entry.chosen), ("play", at, true));
        choose(&mut app, &play, "ocg");
        assert_eq!(app.builder.format, neue_core::model::card::Format::Ocg);
        choose(&mut app, &menu, "auto-save");
        assert!(!app.settings().auto_save_on && !app.builder.prefs.auto_save);
        app.builder.form = Form::Desk;
        assert_eq!(words(&builder_more(&app, at, false))[2..5], ["Import", "Export", "Picture"]);
    }
}
