//! What the builder asks of the platform through the Java layer, and what comes back (R5.2): the system's document
//! picker for a deck file or a picture of a code, the camera's scanner, a document made to export into, and the share
//! sheet, each one of `NeueActivity.ask`'s numbers; Java answers through `Rust.answered` and `Rust.codesRead`, kept here
//! until the app's thread takes them. A camera's scan collects the parts of a split code here too (`Rust.scanOffer`), as
//! Kotlin's `ScanActivity` does with `DeckQrParts`, so the scanner says "2 of 3" from the same rule.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use android_activity::AndroidApp;
use neue_core::deck::deck_groups_codec;
use neue_core::ydk::deck_exports;
use neue_core::ydk::deck_qr::{DeckQrParts, Offer};
use neue_core::ydk::ydk_codec;
use neue_host::Host;
use neue_pages::imports::{self, Reading};
use neue_pages::menus::{Ask, From};
use neue_pages::{sync, webs};
use neue_profile::DataRoot;

use crate::limits;
use crate::log::{ASK, say};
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
    /// How the screen may turn, its bars' ink and whether it stays on ([`crate::handed::Screen::words`]).
    pub const SCREEN: i32 = 10;
    /// A page in the browser.
    pub const BROWSE: i32 = 11;
    /// Words to the clipboard; the second are the note said once they are there.
    pub const COPY: i32 = 12;
    /// The words on the clipboard, for the field that has the keys. They are never said in the log.
    pub const WORDS: i32 = 13;
    /// A folder to sync with, from the system's picker, its grant kept.
    pub const CHOOSE_FOLDER: i32 = 14;
    /// A take's camera, microphone or encoder, after `voice::what`'s: what `neue_takes::phone` asks.
    pub const TAKES: i32 = 20;
    /// A video to the share sheet: its name, and where it is.
    pub const SHARE_VIDEO: i32 = 21;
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

/// What Java said, waiting for the app's thread.
#[derive(Debug)]
enum Answer {
    /// `Rust.answered`.
    Ended { ask: i32, outcome: i32, name: String, text: String },
    /// `Rust.codesRead`.
    Codes { ask: i32, texts: Vec<String> },
}

static ANSWERS: Mutex<Vec<Answer>> = Mutex::new(Vec::new());

/// A camera's scan's parts, between `Rust.scanBegin` and the scan's end.
static SCAN: Mutex<Option<DeckQrParts>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `Rust.answered`.
pub fn answered(ask: i32, outcome: i32, name: String, text: String) {
    lock(&ANSWERS).push(Answer::Ended { ask, outcome, name, text });
}

/// `Rust.codesRead`.
pub fn codes_read(ask: i32, texts: Vec<String>) {
    lock(&ANSWERS).push(Answer::Codes { ask, texts });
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
}

impl Asks {
    /// Nothing asked by this process yet; and who asked the one before it, whose answer may be on its way.
    pub fn after(root: Option<&DataRoot>) -> Self {
        Asks { reading: None, whose: Whose::kept(root) }
    }

    /// Who asks now, kept for the app Android may make in this one's place.
    fn asked_by(&mut self, host: &Host, whose: Whose) {
        whose.keep(host.app.folder.as_ref());
        self.whose = whose;
    }

    /// After each batch of events: what a finger asked of the platform, asked; what Java answered, made the builder's.
    /// Whether the page changed.
    pub fn after_events(&mut self, app: &AndroidApp, host: &mut Host) -> bool {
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
                Ask::Keep { name, text } => ask(app, what::CREATE_DOCUMENT, &name, &text),
                Ask::ShareText { text, name } => ask(app, what::SHARE_TEXT, &text, &name),
                Ask::ShareFile { name, text } => ask(app, what::SHARE_FILE, &name, &text),
                Ask::Copy { text, said } => ask(app, what::COPY, &text, &said),
                Ask::KeepFile { name, from } => match from.to_str() {
                    Some(from) => ask(app, what::SHARE_VIDEO, &name, from),
                    None => host.app.note(format!("{name} could not be shared")),
                },
                Ask::PasteWords => ask(app, what::WORDS, "", ""),
                // A picture's bytes have no way through Java yet: words alone do.
                Ask::ChoosePicture
                | Ask::PastePicture
                | Ask::KeepPicture { .. }
                | Ask::KeepDocument { .. }
                | Ask::ChooseTalk
                | Ask::ChooseBackup
                | Ask::ChooseArt
                | Ask::ChooseFindings
                | Ask::OpenGuide { .. } => {
                    host.app.missing(match &asked {
                        Ask::KeepPicture { .. } => "Sharing the deck's picture",
                        Ask::KeepDocument { name, .. } if name.ends_with(neue_core::backup::EXTENSION) => {
                            "Saving a backup elsewhere"
                        }
                        Ask::KeepDocument { name, .. } if name.starts_with("neue-diagnostics-") => {
                            "Saving the diagnostics file"
                        }
                        Ask::KeepDocument { name, .. }
                            if Path::new(name).extension().is_none_or(|kind| kind != "pdf") =>
                        {
                            "Saving a file elsewhere"
                        }
                        Ask::KeepDocument { .. } => "Saving a document",
                        Ask::ChooseTalk => "Choosing a presentation's file",
                        Ask::ChooseBackup => "Choosing a backup's file",
                        Ask::ChooseFindings => "Choosing a file of findings",
                        Ask::ChooseArt => "Choosing artwork",
                        Ask::OpenGuide { .. } => "Opening the guide's page",
                        _ => "Choosing a picture",
                    });
                    host.invalidate();
                }
                Ask::ChooseFolder => ask(app, what::CHOOSE_FOLDER, "", ""),
                // An address of the app's own making: no other is opened.
                Ask::Browse(url) if neue_host::system::is_page(&url) => ask(app, what::BROWSE, &url, ""),
                Ask::Browse(url) => say(ASK, &format!("page: not opened: {url}")),
                // The host's own, done as they were asked; and the app's own files, which no file manager here may show:
                // Settings has no such row on Android. Nor does the app fetch an installer here yet.
                // The soft keyboard pastes by itself.
                Ask::Companion
                | Ask::Rotate
                | Ask::Web { .. }
                | Ask::DataFolder
                | Ask::Show(_)
                | Ask::OpenInstaller(_) => {}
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
                Answer::Ended { ask, outcome: outcome::TOO_LARGE, .. } => self.too_large(host, ask),
                other => self.take(app, host, other),
            }
        }
        changed
    }

    /// A file larger than its kind may be. Whoever handed it over, the person chose it, and is told.
    fn too_large(&mut self, host: &mut Host, from: i32) {
        let picture = from == what::SCAN_PICTURE;
        if picture {
            self.reading = None;
        }
        if from != what::HANDED {
            self.whose.taken(host.app.folder.as_ref());
        }
        say(ASK, &format!("{}: too large", source(from)));
        host.app.note(limits::refused(picture));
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
            say(ASK, &format!("codes: a whole deck's code from the {}: {said} {}", source(from), counts(host)));
            host.edited(neue_pages::desk::Outcome { edited: true, ..Default::default() });
        } else {
            let more = reading.more();
            say(ASK, &format!("codes: {more}"));
            host.app.builder.say(more);
            // A picture holds what a camera sweeps: another is asked for until the parts are whole.
            if from == what::SCAN_PICTURE {
                ask(app, what::SCAN_PICTURE, "", "");
            }
        }
    }

    fn take(&mut self, app: &AndroidApp, host: &mut Host, answer: Answer) {
        match answer {
            Answer::Ended { ask: what::PIN, outcome: ended, text, .. } => {
                let asked = ended == outcome::DONE;
                say(ASK, &format!("shortcut: {} {text}", if asked { "the launcher was asked" } else { "not asked" }));
                host.pinned(asked);
            }
            Answer::Ended { ask: what::COPY, outcome: ended, name, text } => {
                let copied = ended == outcome::DONE;
                say(ASK, if copied { "copied" } else { "not copied" });
                match copied {
                    true if name.is_empty() => {}
                    true => host.app.note(name),
                    false => host.app.note(format!("It could not be copied: {text}")),
                }
            }
            Answer::Ended { ask: what::SHARE_VIDEO, outcome: ended, name, text } => {
                video_shared(host, ended == outcome::DONE, &name, &text);
            }
            Answer::Ended { ask: what::WORDS, outcome: ended, text, .. } => {
                say(ASK, &format!("the clipboard's words: {} characters", text.chars().count()));
                match ended {
                    outcome::DONE => host.pasted(&text),
                    outcome::FAILED => host.app.note(format!("The clipboard could not be read: {text}")),
                    _ => {}
                }
            }
            Answer::Ended { ask: what::OPEN_DOCUMENT, outcome: outcome::DONE, name, text }
                if !matches!(self.whose, Whose::Builder) =>
            {
                let into = match self.whose.taken(host.app.folder.as_ref()) {
                    Whose::Web(id) => Some(id),
                    Whose::Builder | Whose::WebFile | Whose::Remote => None,
                };
                say(ASK, &format!("document: {name} read for a web, {} characters", text.chars().count()));
                webs::file(&mut host.app, into.as_deref(), &name, &text);
            }
            Answer::Ended { ask: from @ (what::OPEN_DOCUMENT | what::HANDED), outcome: outcome::DONE, name, text } => {
                let said = imports::document(&mut host.app, &name, &text);
                say(
                    ASK,
                    &format!(
                        "{}: {name} read, {} characters: {said} {}",
                        source(from),
                        text.chars().count(),
                        counts(host)
                    ),
                );
                host.edited(neue_pages::desk::Outcome { edited: true, ..Default::default() });
            }
            Answer::Codes { ask: from, texts } if matches!(self.whose, Whose::Remote) => {
                self.whose.taken(host.app.folder.as_ref());
                // Never what it says: a desk's code is a secret while it is good.
                say(ASK, &format!("codes: {} read from the {} for the remote", texts.len(), source(from)));
                neue_pages::remote::code_read(&mut host.app, &texts);
            }
            Answer::Ended { ask: from @ (what::SCAN_CAMERA | what::SCAN_PICTURE), outcome: ended, .. }
                if matches!(self.whose, Whose::Remote) =>
            {
                self.whose.taken(host.app.folder.as_ref());
                let how = match ended {
                    outcome::CANCELLED => remote::Ended::PutAway,
                    outcome::NO_CAMERA => remote::Ended::NoCamera,
                    _ => remote::Ended::NotFound,
                };
                say(ASK, &format!("{}: for the remote: {how:?}", source(from)));
                remote::ended(&mut host.app, how);
            }
            Answer::Codes { ask: from, texts } => self.codes(app, host, from, &texts),
            // A chooser put away is no news.
            Answer::Ended { ask: what::CHOOSE_FOLDER, outcome: outcome::CANCELLED, .. } => say(ASK, "folder: put away"),
            // Its address may name a folder of the person's: the log says that one was chosen and no more.
            Answer::Ended { ask: what::CHOOSE_FOLDER, outcome: outcome::DONE, name, .. } => {
                say(ASK, "folder: chosen");
                sync::folder_chosen(&mut host.app, &name);
            }
            // A file another app handed over that does not read is passed by without a word, as Kotlin passes it.
            Answer::Ended { ask: what::HANDED, text, .. } => say(ASK, &format!("handed over: not read: {text}")),
            Answer::Ended { ask: from, outcome: ended, name, text } => {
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
                if from != what::CREATE_DOCUMENT && ended != outcome::DONE {
                    host.app.builder.say(said.clone());
                }
                say(ASK, &format!("{}: {said}", source(from)));
            }
        }
        host.invalidate();
    }
}

/// How a video's sharing ended: Android's own sheet shows that it did, and that it did not is said.
fn video_shared(host: &mut Host, shared: bool, name: &str, why: &str) {
    say(ASK, &format!("video: {}", if shared { "to the share sheet" } else { why }));
    if !shared {
        host.app.note(format!("{name} could not be shared: {why}"));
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
        what::CHOOSE_FOLDER => "folder",
        what::COPY => "copy",
        what::WORDS => "clipboard",
        what::TAKES => "a take's",
        what::SHARE_VIDEO => "video",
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
    format!("deck {:?} main {} extra {} side {}", s.name, s.deck.main.len(), s.deck.extra.len(), s.deck.side.len())
}

/// `what` asked of Java, said in the log.
pub fn ask(app: &AndroidApp, what: i32, first: &str, second: &str) {
    match platform::ask(app, what, first, second) {
        Ok(()) => say(ASK, &format!("{}: asked", source(what))),
        Err(why) => say(ASK, &format!("{}: not asked: {why}", source(what))),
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

/// Export's seam (R7's menu calls it): the deck written to a document the platform makes.
pub fn export(app: &AndroidApp, host: &Host) {
    let (name, text) = ydkx(host);
    ask(app, what::CREATE_DOCUMENT, &name, &text);
}

/// Sharing's seams (`shareEntries`): the deck's `ydke://` code, or its `.ydkx` file, to the share sheet.
pub fn share(app: &AndroidApp, host: &Host, file: bool) {
    if file {
        let (name, text) = ydkx(host);
        ask(app, what::SHARE_FILE, &name, &text);
    } else {
        let name =
            if neue_core::kotlin::is_blank(&host.app.builder.name) { "Deck" } else { host.app.builder.name.as_str() };
        ask(app, what::SHARE_TEXT, &deck_exports::ydke_encode(&host.app.builder.deck), name);
    }
}
