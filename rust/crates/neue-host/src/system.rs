//! What a page asks of a desk's system: its file dialogs and its clipboard (`SystemDialogs`, `Files.kt`, `Platform.copy`,
//! `pastedPicture`). The window gives the host a [`System`]; the host answers what was asked from it, and says what
//! Kotlin's says. Android's are Java's, and it asks for them itself.
//!
//! A dialog runs the system's own loop until it closes, so one is never opened inside a frame, nor waited for in one: it is
//! asked for between two events ([`Host::answer_asks`]) and what it ended with arrives as an event of its own
//! ([`Host::answered`]).

use std::path::{Path, PathBuf};

use neue_core::ydk::deck_file;
use neue_kit::text::Caret;
use neue_pages::menus::{Ask, From};
use neue_pages::reader::shelf::Books;
use neue_pages::shell::{App, LASTS_MS, Note, pasting};
use neue_pages::{backups, brought, imports, installers, study, sync, updates, webs};
use neue_profile::DataRoot;
use skia_safe::{AlphaType, ColorType, Data, EncodedImageFormat, ImageInfo, images};

use crate::{Host, Leaves, guard, notices};

/// What a file is opened for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opens {
    /// A deck, for the builder.
    Deck,
    /// A web, or a deck for the one with this id.
    Web(Option<String>),
    /// A picture, for a card.
    Picture,
    /// A talk: its outline, or a travel copy.
    Talk,
    /// A backup, to restore from.
    Backup,
    /// Artwork for a guide's home.
    Art,
    /// What a review of a guide found.
    Findings,
}

impl Opens {
    /// The dialog's title.
    pub fn title(&self) -> &'static str {
        match self {
            Opens::Deck | Opens::Web(_) => "Import deck",
            Opens::Picture => "Choose a picture for this card",
            Opens::Talk => "Open a profile or travel copy",
            Opens::Backup => "Choose a backup to restore",
            Opens::Findings => "Import review findings",
            Opens::Art => "Choose artwork, HTML or an art pack",
        }
    }

    /// The kinds of file it offers, by their extensions.
    pub fn kinds(&self) -> &'static [&'static str] {
        match self {
            Opens::Deck => &["ydk", "ydkx", "ydkw", neue_core::backup::EXTENSION],
            Opens::Web(_) => &["ydk", "ydkx", "ydkw"],
            Opens::Picture => &neue_pages::own_art::EXTENSIONS,
            Opens::Talk => &["json", "zip", neue_pages::present::archive::EXT],
            Opens::Backup => &[neue_core::backup::EXTENSION, "zip"],
            Opens::Findings => &["json"],
            Opens::Art => &["png", "webp", "jpg", "jpeg", "html", "zip"],
        }
    }

    /// The most a file opened for it may hold, in bytes: no deck and no picture is as large, but a backup holds every
    /// picture and every note there is.
    pub fn most(&self) -> u64 {
        const MEGABYTE: u64 = 1024 * 1024;
        match self {
            Opens::Deck | Opens::Web(_) | Opens::Picture | Opens::Findings => 64 * MEGABYTE,
            Opens::Talk => 96 * MEGABYTE,
            Opens::Art => 128 * MEGABYTE,
            Opens::Backup => 4 * 1024 * MEGABYTE,
        }
    }

    /// The same of a file called `name`: a backup may come wherever a deck is looked for, and is asked about there.
    pub fn most_of(&self, name: &str) -> u64 {
        let backup = name.to_lowercase().ends_with(&format!(".{}", neue_core::backup::EXTENSION));
        if backup && matches!(self, Opens::Deck | Opens::Web(_)) { Opens::Backup.most() } else { self.most() }
    }
}

/// What a course's copy says that was kept nowhere.
const NOT_SAVED: &str = "Not saved.";

/// What a file is saved for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saves {
    /// A deck's file.
    Deck,
    /// The deck's picture, so many of whose cards had none to put in it.
    Picture(usize),
    /// A document made from a deck: the sheet handed in at an event, a guide with so many cards that had no picture.
    Document(usize),
}

impl Saves {
    /// The dialog's title, over a file offered as `name`.
    pub fn title(self, name: &str) -> String {
        match self {
            Saves::Deck => "Export deck".to_string(),
            Saves::Picture(_) => "Save a picture of the deck".to_string(),
            Saves::Document(_) => format!("Save {name}"),
        }
    }

    /// The name a file is written under where the person chose `chosen` for one offered as `offered`: a picture and a
    /// document keep their kind where it was left out (`DeckShots.ask`, `deliverFile`). The dialog asked about the name as it was
    /// typed, so one completed here never falls on a file that is there: it takes a number (B88). `taken` says which are.
    pub fn named(self, offered: &str, chosen: &str, taken: impl Fn(&str) -> bool) -> String {
        let kind = match self {
            Saves::Deck => return chosen.to_string(),
            Saves::Picture(_) => "png",
            Saves::Document(_) => offered.rsplit_once('.').map_or("", |(_, kind)| kind),
        };
        let has = chosen.rsplit_once('.').is_some_and(|(_, own)| own.eq_ignore_ascii_case(kind));
        if has || kind.is_empty() {
            return chosen.to_string();
        }
        let mut name = format!("{chosen}.{kind}");
        let mut n = 2;
        while taken(&name) {
            name = format!("{chosen} ({n}).{kind}");
            n += 1;
        }
        name
    }
}

/// How a dialog ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// It was put away with nothing chosen.
    Closed,
    /// None ever stood: the system has nothing to choose a file with.
    Nowhere,
    /// A file was chosen: what for, its name and what it holds, or why it could not be read.
    Opened(Opens, String, Result<Vec<u8>, String>),
    /// A folder was chosen.
    Folder(std::path::PathBuf),
    /// The file or the folder at this place was not opened: what opens one here started, and failed.
    Unopened(std::path::PathBuf),
    /// A file was written: what for, the name it was given, or why it could not be.
    Saved(Saves, String, Result<(), String>),
    /// The same of one written into this folder, which its note opens.
    SavedIn(Saves, String, std::path::PathBuf),
}

/// A picture found on the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pasted {
    /// A picture's file that was copied, whole.
    File(Vec<u8>),
    /// A picture itself: its width and height, and its pixels, red, green, blue and alpha, not multiplied.
    Pixels(usize, usize, Vec<u8>),
}

/// How an installer the app fetched goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installs {
    /// A script waits for this app to go, puts the new version over it and opens that.
    ByItself,
    /// It is open, and the person goes on in it.
    ByHand,
}

/// A desk's dialogs and its clipboard. A dialog is opened and left: how it ended is handed to [`Host::answered`].
pub trait System {
    /// A file asked for.
    fn open(&mut self, what: Opens);

    /// A folder asked for, titled `title`.
    fn folder(&mut self, title: &str);

    /// Where to keep `bytes`, offered as `name`, asked for, and they written there.
    fn save(&mut self, what: Saves, name: &str, bytes: Vec<u8>);

    /// The same of a copy of the file at `from`, as a document's; it is copied as it is and never held whole.
    fn keep(&mut self, name: &str, from: PathBuf);

    /// The file or the folder at `path`, one of the app's own, opened by the system, or why it could not be. What starts and
    /// fails answers [`Answer::Unopened`] later, as it does for [`Self::reveal`].
    fn open_own(&mut self, path: &Path) -> Result<(), String>;

    /// Words put on the clipboard, or why they could not be.
    fn copy(&mut self, words: &str) -> Result<(), String>;

    /// The picture on the clipboard, none when there is none, or why it could not be looked at.
    fn paste(&mut self) -> Result<Option<Pasted>, String>;

    /// The words on the clipboard, none when there are none, or why it could not be looked at.
    fn words(&mut self) -> Result<Option<String>, String>;

    /// The address `url` opened in the system's browser, or why it could not be.
    fn browse(&mut self, url: &str) -> Result<(), String>;

    /// The preview's own folder shown in the system's file manager, or why it could not be.
    fn reveal(&mut self, folder: &DataRoot) -> Result<(), String>;

    /// The installer at `file`, one the app fetched and checked, put over this app or opened, or why it could not be.
    fn install(&mut self, file: &std::path::Path) -> Result<Installs, String>;
    /// The page `file` of the preview's own folder opened in the system's browser, or why it could not be.
    fn show(&mut self, folder: &DataRoot, file: &str) -> Result<(), String>;
}

/// Whether `url` is one a browser may be handed: a page on the web, over an encrypted connection. What a release or a
/// record says is an address is somebody else's words, and a system opens a file or a program by one as readily.
pub fn is_page(url: &str) -> bool {
    url.strip_prefix("https://").is_some_and(|rest| !rest.is_empty())
        && url.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '`' | '\\' | '<' | '>'))
}

impl Host {
    /// The window's own dialogs and clipboard, for [`Host::answer_asks`].
    pub fn set_system(&mut self, system: Box<dyn System>) {
        self.system = Some(system);
    }

    /// What was asked of the window, answered from its system: called between two events, never while a frame is drawn. With
    /// no system, what is written out goes to the preview's own folder.
    pub fn answer_asks(&mut self) {
        let mut system = self.system.take();
        for asked in self.take_window_asks() {
            self.answer(asked, system.as_deref_mut());
            self.invalidate();
        }
        self.system = system;
    }

    fn answer(&mut self, asked: Ask, system: Option<&mut (dyn System + 'static)>) {
        let Some(system) = system else { return self.unanswered(asked) };
        match asked {
            // One dialog at a time, as Kotlin's hold the window while they stand.
            Ask::ImportFile
            | Ask::ChoosePicture
            | Ask::ChooseTalk
            | Ask::ChooseBackup
            | Ask::ChooseFolder
            | Ask::ChooseArt
            | Ask::ChooseFindings
            | Ask::Keep { .. }
            | Ask::KeepPicture { .. }
            | Ask::KeepDocument { .. }
            | Ask::KeepFile { .. }
            | Ask::Web { from: From::File, .. }
                if self.dialog =>
            {
                brought::refused(&mut self.app);
                self.not_opened(&asked);
            }
            Ask::ImportFile => self.opening(system, Opens::Deck),
            Ask::Web { into, from: From::File } => self.opening(system, Opens::Web(into)),
            Ask::ChoosePicture => self.opening(system, Opens::Picture),
            Ask::ChooseTalk => self.opening(system, Opens::Talk),
            Ask::ChooseBackup => self.opening(system, Opens::Backup),
            Ask::ChooseFolder => {
                self.dialog = true;
                system.folder("Choose the folder to sync with");
            }
            Ask::ChooseArt => self.opening(system, Opens::Art),
            Ask::ChooseFindings => self.opening(system, Opens::Findings),
            Ask::OpenGuide { html, finish, tuner } => self.show_page(system, "guide", &html, finish.as_deref(), tuner),
            Ask::Notices => self.show_page(system, "licences", &notices::page(), None, false),
            Ask::DataFolder => {
                let folder = self.app.folder.clone();
                if let Some(folder) = folder.filter(|folder| system.reveal(folder).is_err()) {
                    self.unopened(Path::new(&folder.describe()));
                }
            }
            Ask::OpenInstaller(name) => self.installs(system, &name),
            Ask::Browse(url) => {
                let opened = if is_page(&url) { system.browse(&url) } else { Err("it is no web page".to_string()) };
                if let Err(why) = opened {
                    self.app.note(format!("The page could not be opened: {why}"));
                }
            }
            Ask::Keep { name, text } => {
                self.dialog = true;
                system.save(Saves::Deck, &name, text.into_bytes());
            }
            Ask::KeepPicture { name, png, missing } => {
                self.dialog = true;
                system.save(Saves::Picture(missing), &name, png);
            }
            Ask::KeepDocument { name, bytes, missing } => self.keeps(system, &name, bytes, missing),
            Ask::KeepFile { name, from } => {
                self.dialog = true;
                system.keep(&name, from);
            }
            Ask::Show(path) => {
                if system.open_own(&path).is_err() {
                    self.unopened(&path);
                }
            }
            Ask::Copy { text, said } => match system.copy(&text) {
                Ok(()) if said.is_empty() => {}
                Ok(()) => self.app.note(said),
                Err(why) => self.app.note(format!("That could not be copied: {why}")),
            },
            Ask::PasteForAi => {
                if !self.pastes(system, true) {
                    self.answer(Ask::PasteWords, Some(system));
                }
            }
            Ask::PastePicture => {
                self.pastes(system, false);
            }
            asked @ (Ask::PasteWords | Ask::PasteDeck) => match system.words() {
                Ok(words) if asked == Ask::PasteDeck => self.pasted_deck(&words.unwrap_or_default()),
                Ok(words) => self.pasted(&words.unwrap_or_default()),
                Err(why) => self.app.note(format!("The clipboard could not be read: {why}")),
            },
            // A finger's: a desk offers none of them.
            Ask::ScanCamera | Ask::ScanPicture | Ask::ShareText { .. } | Ask::ShareFile { .. } | Ask::Web { .. } => {
                self.app.note("That is a phone's to do");
            }
            Ask::Companion | Ask::Rotate | Ask::TakePhoto | Ask::PickDay { .. } => {}
        }
    }

    /// The installer the app fetched as `name`, put over it or opened. What a close would cut short is said first, and waits for another
    /// press; a sync goes on again by itself.
    fn installs(&mut self, system: &mut (dyn System + 'static), name: &str) {
        let mut busy = guard::blockers(&self.app);
        busy.retain(|one| one != guard::SYNC);
        if updates::waits(&mut self.app, &busy) {
            return;
        }
        let file = self.app.folder.as_ref().map(|folder| folder.file_path(&installers::file(name)));
        // Before anything is begun that ends this app.
        updates::leaves(&self.app);
        let opened = match file {
            Some(Ok(file)) => system.install(&file),
            Some(Err(why)) => Err(why.to_string()),
            None => Err("this window has no folder of its own".to_string()),
        };
        if !matches!(opened, Ok(Installs::ByItself)) {
            updates::stays(&self.app);
        }
        match opened {
            Ok(Installs::ByItself) => self.leaves = Some(Leaves::HandedOver),
            Ok(Installs::ByHand) => {
                self.app.note("The installer is open. Close Neue, then go on in it.".to_string());
            }
            Err(why) => self.app.note(format!("Could not start the installer: {why}")),
        }
    }

    /// The clipboard's picture handed to whoever asked for it; whether there was one. Where there is none it is said, but where
    /// `quietly`.
    fn pastes(&mut self, system: &mut (dyn System + 'static), quietly: bool) -> bool {
        brought::opened(&mut self.app, true);
        let none = match system.paste() {
            Ok(pasted) => match pasted.and_then(Pasted::file) {
                Some(bytes) => {
                    brought::picture(&mut self.app, true, "pasted.png", &bytes);
                    return true;
                }
                None => "There is no picture on the clipboard.".to_string(),
            },
            Err(why) => format!("The clipboard could not be read: {why}"),
        };
        if !quietly {
            self.app.note(none);
        }
        false
    }

    fn keeps(&mut self, system: &mut (dyn System + 'static), name: &str, bytes: Vec<u8>, missing: usize) {
        (self.dialog, self.copying) = (true, study::copies(&self.app, name));
        system.save(Saves::Document(missing), name, bytes);
    }

    /// A dialog that does not open because another stands: a course's copy says it was kept nowhere.
    fn not_opened(&mut self, asked: &Ask) {
        if let Ask::KeepDocument { name, .. } = asked
            && study::copies(&self.app, name)
        {
            study::copied(&mut self.app, Some(NOT_SAVED.into()));
        }
    }

    /// What was asked with no system to ask: what is written out goes to the preview's own folder, and the rest is said.
    fn unanswered(&mut self, asked: Ask) {
        match asked {
            Ask::Keep { name, text } => self.export(&name, text.as_bytes()),
            Ask::KeepPicture { name, png: bytes, .. } | Ask::KeepDocument { name, bytes, .. } => {
                self.export(&name, &bytes);
                if study::copies(&self.app, &name) {
                    // The note says where, or why not.
                    study::copied(&mut self.app, None);
                }
            }
            Ask::OpenGuide { html, .. } => self.export("guide.html", html.as_bytes()),
            Ask::ImportFile
            | Ask::ChoosePicture
            | Ask::ChooseTalk
            | Ask::ChooseBackup
            | Ask::ChooseArt
            | Ask::ChooseFindings
            | Ask::Web { from: From::File, .. } => {
                self.app.note("Drop the file on the window: there is no file dialog here");
            }
            Ask::Browse(url) => self.app.note(url),
            _ => self.app.note("There is no system here to do that"),
        }
    }

    /// What the field that has the keys says now, as an input method holds it: all of it, and its caret in it, as byte offsets.
    pub fn written(&mut self, words: &str, caret: Caret) {
        self.dispatch(neue_pages::desk::Input::Query(words));
        if self.shell.put_caret(&mut self.app, caret) {
            self.invalidate();
        }
    }

    /// Where the caret of the field that has the keys stands (`Shell::caret`).
    pub fn caret(&mut self) -> Option<Caret> {
        self.shell.caret(&mut self.app)
    }

    /// Words from the clipboard typed where the keys are.
    pub fn pasted(&mut self, words: &str) {
        // Ai's message is sent by Enter: a line of it begins with Shift held.
        let message = neue_pages::ai::hands::in_the_box(&self.app);
        for part in pasting(words, (message || self.shell.many_lines()) && !self.app.covered()) {
            self.dispatch(part.input_with(message));
        }
    }

    /// The deck in words from the clipboard made the builder's; words that are none typed where the keys are, or said to be none.
    pub fn pasted_deck(&mut self, words: &str) {
        if imports::pasted(&mut self.app, words).is_some() {
            self.edited(neue_pages::desk::Outcome { edited: true, ..Default::default() });
        } else if !neue_core::kotlin::is_blank(words) && self.app.builder.search_focused && !self.app.covered() {
            self.pasted(words);
        } else {
            self.app.note(imports::NOTHING_PASTED);
        }
    }

    fn opening(&mut self, system: &mut (dyn System + 'static), what: Opens) {
        brought::opened(&mut self.app, false);
        self.dialog = true;
        system.open(what);
    }

    /// The system opened nothing at `path`: said with its place, to be copied, since it is the only way a person has to some of
    /// them (B1191).
    fn unopened(&mut self, path: &Path) {
        let place = path.display().to_string();
        let name = path.file_name().filter(|_| !path.is_dir()).map(|name| name.to_string_lossy().into_owned());
        let what = name.unwrap_or_else(|| "The folder".into());
        let words = format!("{what} could not be opened. It is at {place}");
        let copies = move |app: &mut App| app.asked.push(Ask::Copy { text: place.clone(), said: "Copied".into() });
        self.app.notes.say(Note::new(words).with("Copy", copies).lasting(12_000));
    }

    /// A page of `what`, a guide's say, written to the preview's own folder with its artwork's tuner beside it, and one of them opened
    /// in the browser. The last few have a folder each, so a later one never takes the tuner an open page links to.
    fn show_page(&mut self, system: &mut dyn System, what: &str, html: &str, finish: Option<&str>, tuner: bool) {
        if self.app.folder.is_none() {
            self.app.note("This window keeps nothing, so there is no page to open");
            return;
        }
        let kept = self.keep_guide(html, finish, tuner);
        if let Err(why) = kept.and_then(|(root, page)| system.show(&root, &page)) {
            self.app.note(format!("The {what} could not be opened: {why}"));
        }
    }

    /// `html` written to the preview's own folder with its artwork's tuner beside it: that folder, and the page to open in it.
    ///
    /// # Errors
    ///
    /// Why it could not be written.
    pub fn keep_guide(&mut self, html: &str, finish: Option<&str>, tuner: bool) -> Result<(DataRoot, String), String> {
        const FOLDER: &str = "guide-preview";
        const KEPT: usize = 8;
        let root = self.app.folder.clone().ok_or("this window keeps nothing")?;
        let folder = format!("{FOLDER}/{}", self.guides % KEPT);
        self.guides += 1;
        let (page, studio) = (format!("{folder}/guide.html"), format!("{folder}/tuner.html"));
        let written = root.create_dir(&folder).and_then(|()| root.write(&page, html.as_bytes()));
        let written = written.and_then(|()| finish.map_or(Ok(()), |finish| root.write(&studio, finish.as_bytes())));
        written.map_err(|why| why.to_string())?;
        Ok((root, if tuner && finish.is_some() { studio } else { page }))
    }

    /// How a dialog ended: the file opened made the builder's deck or a card's picture, or the one written said so.
    pub fn answered(&mut self, answer: Answer) {
        // No dialog's end: one may stand meanwhile.
        if let Answer::Unopened(path) = answer {
            self.unopened(&path);
            self.invalidate();
            return;
        }
        self.dialog = false;
        let (answer, folder) = match answer {
            Answer::SavedIn(what, name, folder) => (Answer::Saved(what, name, Ok(())), Some(folder)),
            answer => (answer, None),
        };
        // Whoever closed it is there.
        self.somebody(self.now());
        if std::mem::take(&mut self.copying) {
            let said = match &answer {
                Answer::Saved(_, name, Ok(())) => format!("Saved {name}"),
                Answer::Saved(_, name, Err(_)) => format!("{name} could not be saved there"),
                _ => NOT_SAVED.to_string(),
            };
            study::copied(&mut self.app, Some(said));
            self.invalidate();
        }
        match answer {
            Answer::Closed | Answer::Unopened(_) | Answer::SavedIn(..) => return,
            Answer::Nowhere => self.app.note(
                "This system has nothing to choose a file with. Install zenity, or your desktop's own portal \
                 (xdg-desktop-portal), and try again.",
            ),
            Answer::Opened(_, name, Err(why)) => self.app.note(format!("{name} could not be read: {why}")),
            Answer::Opened(Opens::Deck | Opens::Web(_), name, Ok(bytes))
                if backups::offered(&mut self.app, &name, &bytes) => {}
            Answer::Opened(Opens::Deck, name, Ok(bytes)) => {
                imports::document(&mut self.app, &name, &deck_file::text(&bytes));
                self.edited(neue_pages::desk::Outcome { edited: true, ..Default::default() });
            }
            Answer::Opened(Opens::Web(into), name, Ok(bytes)) => {
                webs::file(&mut self.app, into.as_deref(), &name, &deck_file::text(&bytes));
            }
            Answer::Opened(Opens::Picture, name, Ok(bytes)) => brought::picture(&mut self.app, false, &name, &bytes),
            Answer::Opened(Opens::Talk, name, Ok(bytes)) => brought::talk(&mut self.app, &name, &bytes),
            Answer::Opened(Opens::Backup, name, Ok(bytes)) => backups::restore(&mut self.app, name, bytes),
            Answer::Folder(folder) => match folder.to_str() {
                Some(folder) => sync::folder_chosen(&mut self.app, folder),
                None => self.app.note("That folder's name cannot be kept. Choose another."),
            },
            Answer::Opened(Opens::Art | Opens::Findings, name, Ok(bytes)) => {
                if brought::stands(&mut self.app) {
                    self.app.with(|books: &mut Books, _| books.picked = Some((name, bytes)));
                }
            }
            Answer::Saved(Saves::Deck, name, Ok(())) => self.app.note(format!("Exported {name}")),
            Answer::Saved(Saves::Picture(0) | Saves::Document(0), name, Ok(())) => {
                let is_backup = name.ends_with(neue_core::backup::EXTENSION);
                match backups::lacks(&mut self.app).filter(|_| is_backup) {
                    Some(lacks) => self.saved(&format!("Saved {name}. Not in it: {lacks}."), folder, 30_000),
                    None => self.saved(&format!("Saved {name}"), folder, LASTS_MS),
                }
            }
            Answer::Saved(Saves::Picture(missing) | Saves::Document(missing), name, Ok(())) => {
                self.saved(&format!("Saved {name} \u{b7} {missing} without a picture"), folder, LASTS_MS);
            }
            Answer::Saved(Saves::Deck, name, Err(why)) => self.app.note(format!("{name} could not be saved: {why}")),
            Answer::Saved(Saves::Document(_), name, Err(_)) => {
                self.app.note(format!("{name} could not be saved there"));
            }
            Answer::Saved(Saves::Picture(_), _, Err(why)) => {
                self.app.note(format!("The picture could not be saved: {why}"));
            }
        }
        self.invalidate();
    }

    /// A picture or a document is saved: said, with *Show* beside it for the folder it lies in, where that is known (B1554). Nothing is
    /// opened by itself, as Kotlin opens a document: what the system has for one may be any program.
    fn saved(&mut self, words: &str, folder: Option<std::path::PathBuf>, lasts: i64) {
        let note = Note::new(words).lasting(lasts);
        self.app.notes.say(match folder {
            Some(folder) => note.with("Show", move |app| app.asked.push(Ask::Show(folder.clone()))),
            None => note,
        });
    }

    /// A file kept in the preview's own `exports` folder under `name`, over one of the same name, and said so: what a window
    /// with no file dialog does with one. The folder is the preview's own, so nothing of the person's is written over.
    pub fn export(&mut self, name: &str, bytes: &[u8]) {
        const FOLDER: &str = "exports";
        let name = name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], " ");
        let kept = self.app.folder.as_ref().ok_or_else(|| "this window has no folder of its own".to_string());
        let kept = kept.and_then(|folder| {
            folder.create_dir(FOLDER).map_err(|why| why.to_string())?;
            folder.write(&format!("{FOLDER}/{name}"), bytes).map_err(|why| why.to_string())
        });
        self.app.note(match kept {
            Ok(()) => format!("Saved {name} in the exports folder"),
            Err(why) => format!("{name} could not be saved: {why}"),
        });
        self.invalidate();
    }
}

impl Pasted {
    /// The picture as a file, a PNG for one that was only pixels; none when it is none.
    fn file(self) -> Option<Vec<u8>> {
        let (width, height, pixels) = match self {
            Pasted::File(bytes) => return Some(bytes),
            Pasted::Pixels(width, height, pixels) => (width, height, pixels),
        };
        let size = (i32::try_from(width).ok()?, i32::try_from(height).ok()?);
        let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Unpremul, None);
        let image = images::raster_from_data(&info, Data::new_copy(&pixels), width.checked_mul(4)?)?;
        Some(image.encode(None, EncodedImageFormat::PNG, None)?.as_bytes().to_vec())
    }
}
