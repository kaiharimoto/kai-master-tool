//! What the builder asks of the platform through the Java layer, and what comes back (R5.2): the system's document
//! picker for a deck file or a picture of a code, the camera's scanner, a document made to export into, and the share
//! sheet, a picture chosen or pasted, words copied and a backup's file, each one of `NeueActivity.ask`'s numbers (a file
//! of bytes goes out by `NeueActivity.give`); Java answers through `Rust.answered`, `Rust.codesRead` and `Rust.picked`, kept here
//! until the app's thread takes them. A camera's scan collects the parts of a split code here too (`Rust.scanOffer`), as
//! Kotlin's `ScanActivity` does with `DeckQrParts`, so the scanner says "2 of 3" from the same rule.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use android_activity::AndroidApp;
use neue_core::deck::deck_groups_codec;
use neue_core::files::data_tree;
use neue_core::ydk::deck_exports;
use neue_core::ydk::deck_qr::{DeckQrParts, Offer};
use neue_core::ydk::file_names;
use neue_core::ydk::ydk_codec;
use neue_host::Host;
use neue_host::system::Opens;
use neue_pages::feel::Haptic;
use neue_pages::imports::{self, Reading};
use neue_pages::menus::{Ask, From};
use neue_pages::{brought, installers, study, sync, webs};

use neue_profile::DataRoot;

use crate::limits;
use crate::log::{ASK, given, say};
use crate::platform;
use crate::remote;
use crate::whose::Whose;

/// `NeueActivity.ask`'s numbers: what Rust asks of Java.
pub mod what {
    /// A deck file, from the system's document picker.
    pub const OPEN_DOCUMENT: i32 = 1;
    /// A deck's code, with the camera's scanner.
    pub const SCAN_CAMERA: i32 = 2;
    /// A picture of a deck's code, from the system's document picker.
    pub const SCAN_PICTURE: i32 = 3;
    /// A document made to write the deck into (`CreateDocument`).
    pub const CREATE_DOCUMENT: i32 = 4;
    /// Words to the share sheet.
    pub const SHARE_TEXT: i32 = 5;
    /// A file to the share sheet.
    pub const SHARE_FILE: i32 = 6;
    /// Not asked: a deck file another app opened with this one (`ACTION_VIEW`), answered as a picker's is.
    pub const HANDED: i32 = 7;
    /// The companion's shortcut pinned to the launcher (`requestPinShortcut`).
    pub const PIN: i32 = 8;
    /// The sensors listened to, or let go of: `on` or `off`.
    pub const TILT: i32 = 9;
    /// How the screen may turn, its bars' ink, its pace and whether it stays on ([`crate::handed::Screen::words`]).
    pub const SCREEN: i32 = 10;
    /// A page in the browser.
    pub const BROWSE: i32 = 11;
    /// A picture for a card, from the system's document picker.
    pub const PICTURE: i32 = 12;
    /// The picture on the clipboard.
    pub const PASTE: i32 = 13;
    /// Words to the clipboard; the second are the note said once they are there.
    pub const COPY: i32 = 14;
    /// A backup's file, from the system's document picker.
    pub const BACKUP: i32 = 15;
    /// A file of bytes to the share sheet (`deliverFile`), by `NeueActivity.give`.
    pub const GIVE: i32 = 16;
    /// The words on the clipboard, for the field that has the keys. They are never said in the log.
    pub const WORDS: i32 = 17;
    /// A folder to sync with, from the system's picker, its grant kept.
    pub const CHOOSE_FOLDER: i32 = 18;
    /// A photo taken with the device's own camera, for Ai to see.
    pub const PHOTO: i32 = 19;
    /// A take's camera, microphone or encoder, after `voice::what`'s: what `neue_takes::phone` asks.
    pub const TAKES: i32 = 25;
    /// A video to the share sheet: its name, and where it is.
    pub const SHARE_VIDEO: i32 = 26;
    /// A newer version's APK to the system's installer: its name, and where it is.
    pub const INSTALL: i32 = 27;
    /// A presentation's outline or its travel copy, from the system's document picker.
    pub const TALK: i32 = 28;
    /// Artwork for a guide's home, from the system's document picker.
    pub const ART: i32 = 29;
    /// What a review of a guide found, from the system's document picker.
    pub const FINDINGS: i32 = 30;
    /// A guide's page, in a window of the app's own: the folder it is in, and which page of it.
    pub const GUIDE: i32 = 31;
    /// A day, from the system's own calendar: the one it opens on, and `ink` or `paper`.
    pub const DAY: i32 = 32;
    /// The data folder in the system's Files app, which it is lent to (`DataFolderProvider.java`).
    pub const DATA_FOLDER: i32 = 33;
    /// A small tap under the finger, by its name ([`neue_pages::feel::Haptic`]). Nothing answers.
    pub const FEEL: i32 = 34;
    /// Why the app does not open, in a window of the system's; closing it closes the app. Nothing answers.
    pub const STOPPED: i32 = 35;
    /// Whether Back has something of the app's to close, `on` or `off`, told as it changes: Android 16 hands over no key for Back,
    /// and asks beforehand who takes it. Nothing answers.
    pub const BACK: i32 = 36;
    /// The page is drawn on the surface Android asked for it on, which it waits for before it shows the window. Nothing answers.
    pub const DRAWN: i32 = 37;
    /// Words said aloud by whatever reads the screen, over a page it is told nothing of. Nothing answers.
    pub const ANNOUNCE: i32 = 38;
    /// What the field that has the keys holds, for the input method: its words, then the telling's number and what is chosen, and for
    /// a field that has just taken them its editor's kind, its own key and its options ([`crate::typing`]). Never said by its words.
    pub const TELLS: i32 = 39;
    /// The soft keyboard put away. Nothing answers.
    pub const HUSHED: i32 = 40;
    /// A video in the player the person chooses: where it is.
    pub const PLAY: i32 = 41;
    /// Not asked: a picture another app beside this one let go of over the page, read as the clipboard's is.
    pub const DROPPED: i32 = 42;
    /// A mouse's pointer over the page: `arrow`, the system's own, or `none`; the app's triangle goes by `NeueActivity.give`, its side and its
    /// tip in place of a file's name. Nothing answers.
    pub const POINTER: i32 = 43;
    /// Not asked: a picture that a browser let go of over the page by its address alone. Done is that it is being fetched.
    pub const LINKED: i32 = 44;
    /// Android's own page of what this app may tell of. Nothing answers, unless it does not open.
    pub const NOTICES: i32 = 45;
}

/// How an ask ended, as `Rust.answered` numbers it.
pub mod outcome {
    /// Done: a document's name and words, or a document written.
    pub const DONE: i32 = 0;
    /// Put away: the picker or the scanner closed with nothing.
    pub const CANCELLED: i32 = 1;
    /// The camera could not be opened, or was refused.
    pub const NO_CAMERA: i32 = 2;
    /// A picture held no code.
    pub const NOT_FOUND: i32 = 3;
    /// It failed, said why in the words.
    pub const FAILED: i32 = 4;
    /// The file is larger than its kind may be ([`crate::limits`]).
    pub const TOO_LARGE: i32 = 5;
}

/// What the file `ask` brings is for.
pub fn opens(ask: i32) -> Opens {
    match ask {
        what::SCAN_PICTURE | what::PICTURE | what::PASTE | what::PHOTO | what::DROPPED | what::LINKED => Opens::Picture,
        what::BACKUP => Opens::Backup,
        what::TALK => Opens::Talk,
        what::ART => Opens::Art,
        what::FINDINGS => Opens::Findings,
        _ => Opens::Deck,
    }
}

/// What Java said, waiting for the app's thread.
#[derive(Debug)]
enum Answer {
    /// `Rust.answered`.
    Ended { ask: i32, outcome: i32, name: String, text: String },
    /// `Rust.codesRead`.
    Codes { ask: i32, texts: Vec<String> },
    /// `Rust.picked`.
    Picked { ask: i32, name: String, bytes: Vec<u8> },
}

static ANSWERS: Mutex<Vec<Answer>> = Mutex::new(Vec::new());

/// A camera's scan's parts, between `Rust.scanBegin` and the scan's end.
static SCAN: Mutex<Option<DeckQrParts>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The taps a finger is owed, until the app's thread has done with its event.
static FELT: Mutex<Vec<Haptic>> = Mutex::new(Vec::new());

/// `rememberFeel`: a tap for what a finger did.
pub fn feel(tap: Haptic) {
    lock(&FELT).push(tap);
}

/// `Rust.answered`.
pub fn answered(ask: i32, outcome: i32, name: String, text: String) {
    lock(&ANSWERS).push(Answer::Ended { ask, outcome, name, text });
}

/// `Rust.codesRead`.
pub fn codes_read(ask: i32, texts: Vec<String>) {
    lock(&ANSWERS).push(Answer::Codes { ask, texts });
}

/// `Rust.picked`: a file the person chose, or the picture on the clipboard.
pub fn picked(ask: i32, name: String, bytes: Vec<u8>) {
    lock(&ANSWERS).push(Answer::Picked { ask, name, bytes });
}

/// `Rust.scanBegin`: a scan with no part read.
pub fn scan_begin() {
    *lock(&SCAN) = Some(DeckQrParts::default());
    say(ASK, "scan: the camera's scanner opened");
}

/// `Rust.scanOffer`: what the scan's parts made of a code the camera met: `whole`, then the code's whole text, on its
/// own line; or `part <have> <of> <new>`.
pub fn scan_offer(text: &str) -> String {
    let mut scan = lock(&SCAN);
    match scan.get_or_insert_with(DeckQrParts::default).offer(text) {
        Offer::Whole(whole) => format!("whole\n{whole}"),
        Offer::Part { have, of, new } => {
            if new {
                say(ASK, &format!("scan: part {have} of {of} read"));
            }
            format!("part {have} {of} {}", u8::from(new))
        }
    }
}

/// The asks in flight and the codes read so far.
pub struct Asks {
    /// A picture's reading, across the pictures a split deck takes.
    reading: Option<Reading>,
    whose: Whose,
    /// What is said once a file is on the share sheet: nothing for one whose sheet says it all.
    given: String,
    /// Whether the clipboard's words are to be pasted where it holds no picture: into Ai's message.
    or_words: bool,
    /// Whether the clipboard's words were asked for as a deck.
    for_deck: bool,
    /// The name of the file an export was asked for by, to be said of how it ended; none in an app made again meanwhile.
    exporting: String,
}

/// What is said of a file handed to another app: `missing` of its cards had no picture yet.
fn ready(what: &str, missing: usize) -> String {
    match missing {
        0 => format!("The {what} is ready"),
        n => format!("The {what} is ready \u{b7} {n} without a picture"),
    }
}

impl Asks {
    /// Nothing asked by this process yet; and who asked the one before it, whose answer may be on its way.
    pub fn after(root: Option<&DataRoot>) -> Self {
        Asks {
            reading: None,
            whose: Whose::kept(root),
            given: String::new(),
            or_words: false,
            for_deck: false,
            exporting: String::new(),
        }
    }

    /// Who asks now, kept for the app Android may make in this one's place.
    fn asked_by(&mut self, host: &Host, whose: Whose) {
        whose.keep(host.app.folder.as_ref());
        self.whose = whose;
    }

    /// The clipboard's words asked for, as a deck or for the field that has the keys.
    fn asks_for_words(&mut self, app: &AndroidApp, deck: bool) {
        self.for_deck = deck;
        ask(app, what::WORDS, "", "");
    }

    /// After each batch of events: what a finger asked of the platform, asked; what Java answered, made the builder's.
    /// Whether the page changed.
    pub fn after_events(&mut self, app: &AndroidApp, host: &mut Host) -> bool {
        taps(app);
        for asked in host.take_window_asks() {
            // What a web asked for is read as the builder's is, and goes to the web.
            let asked = match asked {
                Ask::Web { into, from } => {
                    self.asked_by(host, into.map_or(Whose::WebFile, Whose::Web));
                    match from {
                        From::File => Ask::ImportFile,
                        From::Camera => Ask::ScanCamera,
                        From::Picture => Ask::ScanPicture,
                    }
                }
                other => {
                    if matches!(other, Ask::ImportFile | Ask::ScanCamera | Ask::ScanPicture) {
                        self.asked_by(host, Whose::Builder);
                    }
                    other
                }
            };
            match asked {
                Ask::ImportFile => ask(app, what::OPEN_DOCUMENT, "", ""),
                Ask::ScanCamera => ask(app, what::SCAN_CAMERA, "", ""),
                Ask::ScanPicture => {
                    self.reading = Some(Reading::default());
                    ask(app, what::SCAN_PICTURE, "", "");
                }
                Ask::Keep { name, text } => {
                    ask(app, what::CREATE_DOCUMENT, &name, &text);
                    self.exporting = name;
                }
                Ask::ShareText { text, name } => ask(app, what::SHARE_TEXT, &text, &name),
                Ask::ShareFile { name, text } => ask(app, what::SHARE_FILE, &file_names::safe(&name), &text),
                Ask::Copy { text, said } => copies(app, host, &text, &said),
                Ask::NoticeLeave => ask(app, what::NOTICES, "", ""),
                Ask::KeepFile { name, from } => match from.to_str() {
                    Some(from) => ask(app, what::SHARE_VIDEO, &name, from),
                    None => host.app.note(format!("{name} could not be shared")),
                },
                pasting @ (Ask::PasteWords | Ask::PasteDeck) => self.asks_for_words(app, pasting == Ask::PasteDeck),
                Ask::ChoosePicture => chooses(app, host, what::PICTURE),
                paste @ (Ask::PastePicture | Ask::PasteForAi) => {
                    self.or_words = paste == Ask::PasteForAi;
                    brought::opened(&mut host.app, true);
                    ask(app, what::PASTE, "", "");
                }
                Ask::TakePhoto => chooses(app, host, what::PHOTO),
                Ask::ChooseBackup => ask(app, what::BACKUP, "", ""),
                Ask::KeepPicture { name, png, missing } => {
                    self.given = ready("picture", missing);
                    give(app, &name, "image/png", &png);
                }
                Ask::KeepDocument { name, bytes, missing } => {
                    // What another app does with it nobody tells, but what it lacks is known.
                    self.given = if missing == 0 { String::new() } else { ready("guide", missing) };
                    give(app, &name, kind(&name), &bytes);
                    // Nobody tells what another app did with a course's copy.
                    if study::copies(&host.app, &name) {
                        study::copied(&mut host.app, None);
                    }
                }
                Ask::ChooseTalk => chooses(app, host, what::TALK),
                Ask::ChooseArt => chooses(app, host, what::ART),
                Ask::ChooseFindings => chooses(app, host, what::FINDINGS),
                Ask::OpenGuide { html, finish, tuner } => guide(app, host, &html, finish.as_deref(), tuner),
                Ask::Notices => guide(app, host, &neue_host::notices::page(), None, false),
                Ask::PickDay { opens_on, ink } => ask(app, what::DAY, &opens_on, if ink { "ink" } else { "paper" }),
                Ask::ChooseFolder => ask(app, what::CHOOSE_FOLDER, "", ""),
                // An address of the app's own making: no other is opened.
                Ask::Browse(url) if neue_host::system::is_page(&url) => ask(app, what::BROWSE, &url, ""),
                Ask::Browse(url) => say(ASK, &format!("page: not opened: {url}")),
                Ask::DataFolder => ask(app, what::DATA_FOLDER, data_tree::ROOT, ""),
                // The host's own, done as they were asked.
                // The soft keyboard pastes by itself.
                Ask::Companion | Ask::Rotate | Ask::Web { .. } => {}
                Ask::Show(path) => plays(app, host, &path),
                Ask::OpenInstaller(name) => {
                    let place = host.app.folder.as_ref().and_then(|root| root.file_path(&installers::file(&name)).ok());
                    match place.as_deref().and_then(Path::to_str) {
                        Some(from) => {
                            host.before_the_installer();
                            ask(app, what::INSTALL, &name, from);
                        }
                        None => host.app.note(format!("{name} could not be opened")),
                    }
                }
            }
        }
        // The remote's own scan, which reads a desk's code and no deck.
        if let Some(camera) = remote::asked() {
            self.asked_by(host, Whose::Remote);
            self.reading = None;
            ask(app, if camera { what::SCAN_CAMERA } else { what::SCAN_PICTURE }, "", "");
        }
        let answers = std::mem::take(&mut *lock(&ANSWERS));
        let changed = !answers.is_empty();
        for answer in answers {
            match answer {
                Answer::Ended { ask, outcome: outcome::TOO_LARGE, text, .. } => self.too_large(host, ask, &text),
                other => self.take(app, host, other),
            }
        }
        changed
    }

    /// A file the person chose, or the picture on the clipboard, to whoever its kind is for.
    fn picked(&mut self, host: &mut Host, from: i32, name: String, bytes: Vec<u8>) {
        say(ASK, &format!("{}: {}, {} bytes", source(from), given(&name, "a file"), bytes.len()));
        if from == what::LINKED {
            brought::fetched(&mut host.app, &name, &bytes);
            return;
        }
        if from == what::DROPPED {
            brought::dropped(&mut host.app, &name, &bytes);
            return;
        }
        self.or_words = false;
        if from == what::PASTE {
            brought::picture(&mut host.app, true, &name, &bytes);
            return;
        }
        host.answered(neue_host::system::Answer::Opened(opens(from), name, Ok(bytes)));
    }

    /// What is said once `from` ended, where anything is: a picture, a backup or the share sheet.
    fn ended(&mut self, from: i32, ended: i32, name: &str, text: String) -> Option<String> {
        let done = ended == outcome::DONE;
        let said = match from {
            what::GIVE if done => std::mem::take(&mut self.given),
            // Java says why in the words Kotlin has for it (`deliverFile`).
            what::GIVE => text,
            // Refused, now or for good, when Android asks no more: Photo would do nothing at all (B791).
            what::PHOTO if ended == outcome::NO_CAMERA => imports::NO_CAMERA.to_string(),
            what::PHOTO if ended == outcome::FAILED && name.is_empty() => NO_CAMERA_APP.to_string(),
            what::PASTE if ended == outcome::NOT_FOUND => "There is no picture on the clipboard.".to_string(),
            what::DROPPED if ended == outcome::NOT_FOUND => {
                "No picture could be read from what was dropped.".to_string()
            }
            what::LINKED if ended == outcome::NOT_FOUND => brought::UNFETCHED.to_string(),
            what::DATA_FOLDER if ended == outcome::FAILED => {
                "No Files app on this device would show the data folder.".to_string()
            }
            _ if ended == outcome::FAILED && name.is_empty() => format!("The file could not be read: {text}"),
            _ if ended == outcome::FAILED => format!("{name} could not be read: {text}"),
            _ => String::new(),
        };
        Some(said).filter(|said| !said.is_empty())
    }

    /// A file larger than its kind may be. Whoever handed it over, the person chose it, and is told.
    fn too_large(&mut self, host: &mut Host, from: i32, why: &str) {
        if from == what::SCAN_PICTURE {
            self.reading = None;
        }
        // A picture, a talk or a guide's file was asked for by no deck's import, so what one waits for stays.
        if matches!(from, what::OPEN_DOCUMENT | what::SCAN_PICTURE) {
            self.whose.taken(host.app.folder.as_ref());
        }
        if from == what::HANDED {
            host.uncovers();
        }
        say(ASK, &format!("{}: too large", source(from)));
        host.app.note(limits::refused(&opens(from), why));
        host.invalidate();
    }

    /// Codes read by the camera or out of a picture: the deck they make once every part of it is there.
    fn codes(&mut self, app: &AndroidApp, host: &mut Host, from: i32, texts: &[String]) {
        say(ASK, &format!("codes: {} read from the {}", texts.len(), source(from)));
        let reading = self.reading.get_or_insert_with(Reading::default);
        if let Some(whole) = reading.read(texts) {
            self.reading = None;
            if let Whose::Web(into) = self.whose.taken(host.app.folder.as_ref()) {
                say(ASK, "codes: a whole deck's code, for a web");
                webs::code(&mut host.app, &into, &whole);
                host.invalidate();
                return;
            }
            let said = imports::scanned(&mut host.app, &whole);
            let said = given(&said, "read");
            say(ASK, &format!("codes: a whole deck's code from the {}: {said} {}", source(from), counts(host)));
            host.edited(neue_pages::desk::Outcome { edited: true, ..Default::default() });
        } else {
            let more = reading.more();
            say(ASK, &format!("codes: {more}"));
            host.app.note_lasting(more, 12_000);
            // A picture holds what a camera sweeps: another is asked for until the parts are whole.
            if from == what::SCAN_PICTURE {
                ask(app, what::SCAN_PICTURE, "", "");
            }
        }
    }

    fn take(&mut self, app: &AndroidApp, host: &mut Host, answer: Answer) {
        match answer {
            Answer::Ended { ask: what::PIN, outcome: ended, text, .. } => pinned(host, ended == outcome::DONE, &text),
            Answer::Ended { ask: what::SHARE_VIDEO, outcome: ended, name, text } => {
                video_shared(host, ended == outcome::DONE, &name, &text);
            }
            Answer::Ended { ask: what::PLAY, outcome: ended, name, text } => {
                played(host, ended == outcome::DONE, &name, &text);
            }
            Answer::Ended { ask: what::INSTALL, outcome: ended, text, .. } => installed(host, ended, &text),
            // Said as at a desk: that it was written, or why not (B513).
            Answer::Ended {
                ask: what::CREATE_DOCUMENT,
                outcome: ended @ (outcome::DONE | outcome::FAILED),
                name: document,
                text,
            } => {
                // The name the document has, which the person may have changed in the picker, is the log's.
                let done = ended == outcome::DONE;
                let how = if done {
                    format!("done: {} ({})", given(&document, "a file"), given(&text, "written"))
                } else {
                    format!("failed: {text}")
                };
                say(ASK, &format!("{}: {how}", source(what::CREATE_DOCUMENT)));
                let name = Some(std::mem::take(&mut self.exporting)).filter(|name| !name.is_empty());
                let name = name.unwrap_or_else(|| "The deck".to_string());
                let wrote = if done { Ok(()) } else { Err(text) };
                host.answered(neue_host::system::Answer::Saved(neue_host::system::Saves::Deck, name, wrote));
            }
            Answer::Ended { ask: from @ (what::COPY | what::WORDS), outcome: ended, name, text } => {
                // A copy's answer, come between, is none for the deck asked for.
                let deck = from == what::WORDS && std::mem::take(&mut self.for_deck);
                clipboard(host, (from, deck), ended, (name, text));
            }
            Answer::Ended { ask: what::OPEN_DOCUMENT, outcome: outcome::DONE, name, text }
                if !matches!(self.whose, Whose::Builder) =>
            {
                let into = match self.whose.taken(host.app.folder.as_ref()) {
                    Whose::Web(id) => Some(id),
                    Whose::Builder | Whose::WebFile | Whose::Remote => None,
                };
                let what = given(&name, "a file");
                say(ASK, &format!("document: {what} read for a web, {} characters", text.chars().count()));
                webs::file(&mut host.app, into.as_deref(), &name, &text);
            }
            Answer::Ended { ask: from @ (what::OPEN_DOCUMENT | what::HANDED), outcome: outcome::DONE, name, text } => {
                document(host, from, &name, &text);
            }
            Answer::Codes { ask: from, texts } if matches!(self.whose, Whose::Remote) => {
                self.whose.taken(host.app.folder.as_ref());
                remote_codes(host, from, &texts);
            }
            Answer::Ended { ask: from @ (what::SCAN_CAMERA | what::SCAN_PICTURE), outcome: ended, .. }
                if matches!(self.whose, Whose::Remote) =>
            {
                self.whose.taken(host.app.folder.as_ref());
                no_code(host, from, ended);
            }
            // It is being fetched: what is there now is what it is for.
            Answer::Ended { ask: what::LINKED, outcome: outcome::DONE, .. } => brought::fetching(&mut host.app),
            Answer::Codes { ask: from, texts } => self.codes(app, host, from, &texts),
            Answer::Picked { ask: from, name, bytes } => self.picked(host, from, name, bytes),
            Answer::Ended {
                ask:
                    from @ (what::PICTURE
                    | what::PASTE
                    | what::PHOTO
                    | what::DROPPED
                    | what::LINKED
                    | what::BACKUP
                    | what::TALK
                    | what::ART
                    | what::FINDINGS
                    | what::GIVE),
                outcome: ended,
                name,
                text,
            } => {
                say(ASK, &format!("{}: {ended} {text}", source(from)));
                if from == what::PASTE && std::mem::take(&mut self.or_words) {
                    ask(app, what::WORDS, "", "");
                    return;
                }
                if let Some(said) = self.ended(from, ended, &name, text) {
                    host.app.note(said);
                }
            }
            Answer::Ended { ask: from @ (what::GUIDE | what::DAY), outcome: ended, name, text } => {
                shown(host, from, ended, &name, &text);
            }
            // A chooser put away is no news.
            Answer::Ended { ask: what::CHOOSE_FOLDER, outcome: outcome::CANCELLED, .. } => say(ASK, "folder: put away"),
            // Its address may name a folder of the person's: the log says that one was chosen and no more.
            Answer::Ended { ask: what::CHOOSE_FOLDER, outcome: outcome::DONE, name, .. } => {
                say(ASK, "folder: chosen");
                sync::folder_chosen(&mut host.app, &name);
            }
            Answer::Ended { ask: what::HANDED, outcome: ended, text, .. } => unread(host, ended, &text),
            Answer::Ended { ask: from, outcome: ended, name, text } => self.other(host, from, ended, (&name, &text)),
        }
        host.invalidate();
    }

    /// How any other ask ended, said in a line: `answer` is its name and its text.
    fn other(&mut self, host: &mut Host, from: i32, ended: i32, (name, text): (&str, &str)) {
        let said = match ended {
            outcome::DONE => format!("done: {name} ({text})"),
            outcome::CANCELLED => match self.reading.take().and_then(|r| r.put_away()) {
                Some(note) => format!("put away: {note}"),
                None => "put away, nothing read".to_string(),
            },
            outcome::NO_CAMERA => imports::NO_CAMERA.to_string(),
            outcome::NOT_FOUND => {
                self.reading = None;
                imports::NOT_FOUND.to_string()
            }
            outcome::FAILED => format!("failed: {text}"),
            other => format!("ended as {other}: {text}"),
        };
        if matches!(from, what::OPEN_DOCUMENT | what::SCAN_CAMERA | what::SCAN_PICTURE) {
            self.whose.taken(host.app.folder.as_ref());
        }
        // An export put away is nothing to say.
        if from != what::CREATE_DOCUMENT && ended != outcome::DONE {
            host.app.builder.say(said.clone());
        }
        say(ASK, &format!("{}: {said}", source(from)));
    }
}

/// What is said of a file another app opened with this one that could not be read (`HandedFile.UNREAD`).
const UNREAD: &str = "That file could not be read. Open it again, or keep a copy on this device first.";

/// A deck's file, or a web's, chosen for the builder or opened with this app from another.
fn document(host: &mut Host, from: i32, name: &str, text: &str) {
    host.uncovers();
    let said = imports::document(&mut host.app, name, text);
    say(
        ASK,
        &format!(
            "{}: {} read, {} characters: {} {}",
            source(from),
            given(name, "a file"),
            text.chars().count(),
            given(&said, "done"),
            counts(host)
        ),
    );
    host.edited(neue_pages::desk::Outcome { edited: true, ..Default::default() });
}

/// Whoever opened a file with this app that cannot be read is told, wherever they are in it (B1319).
fn unread(host: &mut Host, ended: i32, text: &str) {
    say(ASK, &format!("handed over: not read: {text}"));
    if ended == outcome::FAILED {
        host.uncovers();
        host.app.note(UNREAD);
    }
}

/// A file or a photo asked of Android for whoever asked for it here.
fn chooses(app: &AndroidApp, host: &mut Host, what: i32) {
    brought::opened(&mut host.app, false);
    ask(app, what, "", "");
}

/// A guide's page kept in the preview's folder, and shown in a window of the app's own (`GuidePreviewActivity`).
fn guide(app: &AndroidApp, host: &mut Host, html: &str, finish: Option<&str>, tuner: bool) {
    let kept = host.keep_guide(html, finish, tuner).and_then(|(root, page)| {
        let file = root.file_path(&page).map_err(|why| why.to_string())?;
        file.to_str().map(str::to_string).ok_or_else(|| "its folder is not text".to_string())
    });
    match kept {
        Ok(file) => ask(app, what::GUIDE, &file, ""),
        Err(why) => answered(what::GUIDE, outcome::FAILED, String::new(), why),
    }
}

/// How a guide's page or the calendar was shown, and the day chosen in it.
fn shown(host: &mut Host, from: i32, ended: i32, name: &str, why: &str) {
    say(ASK, &format!("{}: {ended} {}{why}", source(from), given(name, "")));
    match (from, ended) {
        (what::DAY, outcome::DONE) => neue_pages::legality::day_picked(&mut host.app, name),
        (what::GUIDE, outcome::FAILED) => host.app.note(format!("The page could not be opened: {why}")),
        _ => {}
    }
}

/// What was read for the remote. Never what it says: a desk's code is a secret while it is good.
fn remote_codes(host: &mut Host, from: i32, texts: &[String]) {
    say(ASK, &format!("codes: {} read from the {} for the remote", texts.len(), source(from)));
    neue_pages::remote::code_read(&mut host.app, texts);
}

/// A scan for the remote that read no code, and why.
fn no_code(host: &mut Host, from: i32, ended: i32) {
    let how = match ended {
        outcome::CANCELLED => remote::Ended::PutAway,
        outcome::NO_CAMERA => remote::Ended::NoCamera,
        _ => remote::Ended::NotFound,
    };
    say(ASK, &format!("{}: for the remote: {how:?}", source(from)));
    remote::ended(&mut host.app, how);
}

/// Android's installer took the newer version, or why it did not.
fn installed(host: &mut Host, ended: i32, text: &str) {
    match ended {
        outcome::DONE => {}
        outcome::CANCELLED => neue_pages::updates::asks_leave(&mut host.app),
        _ => host.app.note(format!("The update could not be installed: {text}")),
    }
}

/// How a video's sharing ended: Android's own sheet shows that it did, and that it did not is said.
fn video_shared(host: &mut Host, shared: bool, name: &str, why: &str) {
    say(ASK, &format!("video: {}", if shared { "to the share sheet" } else { why }));
    if !shared {
        host.app.note(format!("{name} could not be shared: {why}"));
    }
}

/// A video of the app's own in the player the person chooses (`Platform.opens`). What shows a folder is a desk's alone.
fn plays(app: &AndroidApp, host: &mut Host, path: &Path) {
    if path.is_dir() {
        return say(ASK, "play: a folder, which a desk alone shows");
    }
    match path.to_str() {
        Some(from) => ask(app, what::PLAY, from, ""),
        None => played(host, false, "the video", "its place is no text"),
    }
}

/// How a video's opening ended: Android's own sheet shows that it did, and that it did not is said in Kotlin's words (`notOpened`).
fn played(host: &mut Host, shown: bool, name: &str, why: &str) {
    say(ASK, &format!("play: {}", if shown { "the players were shown" } else { why }));
    if !shown {
        host.app.note(format!("Nothing on this device opens {name}"));
    }
}

/// Whether the launcher was asked for the shortcut, and what it said of it.
fn pinned(host: &mut Host, asked: bool, text: &str) {
    say(ASK, &format!("shortcut: {}", if asked { "the launcher was asked" } else { "not asked" }));
    if !text.is_empty() {
        say(ASK, &format!("shortcut: {text}"));
    }
    host.pinned(asked);
}

/// Words put on the clipboard, with the note to say of them, or read from it for the field that has the keys, or as a `deck`.
fn clipboard(host: &mut Host, (from, deck): (i32, bool), ended: i32, (name, text): (String, String)) {
    if from == what::WORDS {
        say(ASK, &format!("the clipboard's words: {} characters", text.chars().count()));
        match ended {
            outcome::DONE if deck => host.pasted_deck(&text),
            outcome::CANCELLED if deck => host.pasted_deck(""),
            outcome::DONE => host.pasted(&text),
            // Why is in the log, in Java's words (`NeueActivity.ask`).
            outcome::FAILED => host.app.note("The clipboard could not be read. Try again."),
            _ => {}
        }
        return;
    }
    let copied = ended == outcome::DONE;
    say(ASK, if copied { "copied" } else { "not copied" });
    match copied {
        true if name.is_empty() => {}
        true => host.app.note(name),
        false if text.contains("TransactionTooLarge") => host.app.note(limits::NOT_COPIED),
        false => host.app.note("It could not be copied. Try again."),
    }
}

/// What is said where no app of the device takes a photo.
const NO_CAMERA_APP: &str = "No camera app could be opened on this device. Choose a picture instead.";

/// What a finger is owed.
fn taps(app: &AndroidApp) {
    for tap in std::mem::take(&mut *lock(&FELT)) {
        ask(app, what::FEEL, tap.name(), "");
    }
}

/// `text` to the clipboard, and `said` once it is there; where it is too long for it, that alone.
fn copies(app: &AndroidApp, host: &mut Host, text: &str, said: &str) {
    if limits::copies(text) {
        ask(app, what::COPY, text, said);
    } else {
        host.app.note(limits::NOT_COPIED);
    }
}

/// What an ask is, in a word for the log.
fn source(what: i32) -> &'static str {
    match what {
        what::OPEN_DOCUMENT => "document",
        what::SCAN_CAMERA => "camera",
        what::SCAN_PICTURE => "picture",
        what::CREATE_DOCUMENT => "export",
        what::SHARE_TEXT => "share text",
        what::SHARE_FILE => "share file",
        what::HANDED => "handed over",
        what::PIN => "shortcut",
        what::TILT => "tilt",
        what::SCREEN => "screen",
        what::BROWSE => "page",
        what::PICTURE => "a card's picture",
        what::PASTE => "the clipboard's picture",
        what::PHOTO => "a photo",
        what::DROPPED => "a dropped picture",
        what::LINKED => "a dropped picture's address",
        what::CHOOSE_FOLDER => "folder",
        what::COPY => "copy",
        what::BACKUP => "backup",
        what::GIVE => "give",
        what::WORDS => "clipboard",
        what::TAKES => "a take's",
        what::SHARE_VIDEO => "video",
        what::PLAY => "play",
        what::INSTALL => "update",
        what::TALK => "a presentation's file",
        what::ART => "artwork",
        what::FINDINGS => "findings",
        what::GUIDE => "guide",
        what::DAY => "day",
        what::FEEL => "a tap",
        what::STOPPED => "why it does not open",
        what::BACK => "back",
        what::DRAWN => "drawn",
        what::ANNOUNCE => "said aloud",
        crate::voice::what::LISTEN => "listen",
        crate::voice::what::STOP => "stop listening",
        crate::voice::what::LET_GO => "let go of the microphone",
        crate::voice::what::READ => "read aloud",
        crate::voice::what::HUSH => "hush",
        _ => "an ask",
    }
}

/// The builder's deck, by its sections, for the log.
fn counts(host: &Host) -> String {
    let s = &host.app.builder;
    format!(
        "deck {:?} main {} extra {} side {}",
        given(&s.name, ""),
        s.deck.main.len(),
        s.deck.extra.len(),
        s.deck.side.len()
    )
}

/// `what` asked of Java, said in the log.
pub fn ask(app: &AndroidApp, what: i32, first: &str, second: &str) {
    match platform::ask(app, what, first, second) {
        Ok(()) => say(ASK, &format!("{}: asked", source(what))),
        Err(why) => say(ASK, &format!("{}: not asked: {why}", source(what))),
    }
}

/// `bytes` handed to the share sheet as a file called `name` (`deliverFile`), said in the log.
fn give(app: &AndroidApp, name: &str, mime: &str, bytes: &[u8]) {
    match platform::give(app, what::GIVE, (&file_names::safe(name), mime), bytes) {
        Ok(()) => say(ASK, &format!("give: {}, {} bytes", given(name, "a file"), bytes.len())),
        Err(why) => answered(what::GIVE, outcome::FAILED, name.to_string(), why),
    }
}

/// What a document's name says it is, for the apps that may take it.
fn kind(name: &str) -> &'static str {
    match name.rsplit_once('.').map_or("", |(_, kind)| kind) {
        "pdf" => "application/pdf",
        "html" => "text/html",
        _ => "application/zip",
    }
}

/// The deck as its `.ydkx` (`exportFile(withGroups = true)`): its cards and every key of its payload, and its name.
fn ydkx(host: &Host) -> (String, String) {
    let s = &host.app.builder;
    let payload = deck_groups_codec::write(s.extended.as_ref(), &s.stored_groups());
    let text = ydk_codec::write(&s.deck, Some("kai's master tool"), payload.as_ref()).unwrap_or_default();
    let base = if neue_core::kotlin::is_blank(&s.name) { "deck" } else { s.name.as_str() };
    let extension = if payload.is_some() { "ydkx" } else { "ydk" };
    (format!("{base}.{extension}"), text)
}

/// The deck exported as the menu does it, for the walk: asked of the window, so what comes after is what comes after a press.
pub fn export(host: &mut Host) {
    let (name, text) = ydkx(host);
    host.app.asked.push(Ask::Keep { name, text });
}

/// Sharing's seams (`shareEntries`): the deck's `ydke://` code, or its `.ydkx` file, to the share sheet.
pub fn share(app: &AndroidApp, host: &Host, file: bool) {
    if file {
        let (name, text) = ydkx(host);
        ask(app, what::SHARE_FILE, &file_names::safe(&name), &text);
    } else {
        let name =
            if neue_core::kotlin::is_blank(&host.app.builder.name) { "Deck" } else { host.app.builder.name.as_str() };
        ask(app, what::SHARE_TEXT, &deck_exports::ydke_encode(&host.app.builder.deck), name);
    }
}
