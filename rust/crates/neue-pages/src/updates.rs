//! What is said of a newer version (`update/NeueUpdates.kt`, `NeueApp.kt`'s `UpdateDialog`): asked for as the app opens and
//! by hand, on the preview's own track alone ([`Track::PREVIEW`]), its notes shown, and its page opened in the browser.
//!
//! Its installer is fetched and checked ([`installers`]). An installed app on Windows or a Mac puts it over itself by Kotlin's scripts
//! and opens again ([`goes_over`]); elsewhere the system opens it, and the person goes on in it. How GitHub is asked is the window's
//! to hand over ([`fetched_by`], [`installers_by`]); a scene and a test have no way to it, and it is never reached from one.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use neue_core::crash::crash_status::release_notes_book as notes_book;
use neue_core::edition::{self, NAME};
use neue_core::kotlin;
use neue_core::operator::unattended;
use neue_core::update::app_version::AppVersion;
use neue_core::update::download::Wanted;
use neue_core::update::notes_text;
use neue_core::update::release_track::{CpuArch, DesktopOs, Release, Update};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::text::{Look, Span};
use neue_profile::DataRoot;
use skia_safe::textlayout::TextAlign;

use crate::installers;
use crate::menus::Ask;
use crate::shell::{After, App, Dialog, Held, Note, choosing};

/// This repository (`REPOSITORY`).
const REPOSITORY: &str = "https://github.com/kaiharimoto/kai-master-tool";
/// Said when what went wrong has no words of its own (`GitHubReleaseApi`).
const UNREACHED: &str = "Could not reach GitHub";

/// The dialog's own names.
const LATER: &str = "update:later";
const PAGE: &str = "update:page";
const INSTALL: &str = "update:install";
const NOTES: &str = "scroll:dialog:update";
/// The version the person pressed Update for, while this app is put aside for it.
const GOES_TO: &str = "goes-to.txt";
/// How long it is said that it was not installed.
const READ_IN: i64 = 30_000;
/// How tall the notes stand before they scroll, in dp.
const NOTES_TALL: f32 = 360.0;

/// How the newest release of the preview's own is asked for, on whatever thread asks; none when it has had none.
pub type Fetch = Arc<dyn Fn() -> Result<Option<Release>, String> + Send + Sync>;

/// What GitHub answered, and whether the person asked.
type Told = (bool, Result<Option<Update>, String>);

/// How far a download is, or how it ended.
enum Came {
    /// This much of a hundred is here.
    Part(u64),
    /// It is here under this name and checked, or why it is not.
    Ended(Result<String, String>),
}

/// `NeueUpdates`.
pub struct Updates {
    /// How an installer is fetched; none for a scene and a test.
    installs: Option<Arc<installers::Fetch>>,
    /// How much of the installer is here, of a hundred, while it comes (`downloading`, `progress`).
    coming: Option<u64>,
    /// Whether this app is put aside for it and opened again by a script of its own; else the installer is opened, and the person goes on
    /// in it.
    in_place: bool,
    /// What goes on that closing for it would cut short, once the person was told: the next press goes on all the same.
    waits: Option<String>,
    /// Whether Android would not take it from this app until the person allows that.
    leave: bool,
    came: (Sender<Came>, Receiver<Came>),
    checking: bool,
    available: Option<Update>,
    /// One line for Settings: the last answer from GitHub.
    status: String,
    fetch: Option<Fetch>,
    told: (Sender<Told>, Receiver<Told>),
}

impl Held for Updates {
    fn make(_: &App) -> Self {
        let status = "Not checked yet".to_string();
        Updates {
            installs: None,
            coming: None,
            in_place: false,
            waits: None,
            leave: false,
            came: channel(),
            checking: false,
            available: None,
            status,
            fetch: None,
            told: channel(),
        }
    }
}

/// GitHub is asked with `fetch` from now on.
pub fn fetched_by(app: &mut App, fetch: Fetch) {
    app.with(|updates: &mut Updates, _| updates.fetch = Some(fetch));
}

/// An installer is fetched with `fetch` from now on.
pub fn installers_by(app: &mut App, fetch: Arc<installers::Fetch>) {
    app.with(|updates: &mut Updates, _| updates.installs = Some(fetch));
}

/// Whether a newer version is put over this one by itself from now on, and opened (`inPlace`).
pub fn goes_over(app: &mut App, by_itself: bool) {
    app.with(|updates: &mut Updates, _| updates.in_place = by_itself);
}

/// The installer is here, minutes after the press as it may be, and `busy` goes on, which closing for it would cut short: whether it waits
/// for the person's next press. They are told once, in its window or where that is closed by a note.
pub fn waits(app: &mut App, busy: &[String]) -> bool {
    // A desk's installer that is only opened closes nothing. A phone's does, with no word, once the person says yes to it.
    let closes = in_place(app) || app.android;
    if busy.is_empty() || !closes || app.with(|updates: &mut Updates, _| updates.waits.take()).is_some() {
        return false;
    }
    if asking(app) {
        app.with(|updates: &mut Updates, _| updates.waits = Some(busy.join(", ")));
    } else {
        app.note("The update is downloaded and waits, since it closes Neue. Press Update when you are ready.");
    }
    true
}

fn goes_to() -> String {
    format!("{}/{GOES_TO}", unattended::UPDATES)
}

/// This app is about to be put aside for the newer version: written down, so that an older one that opens in its place knows (LATER 75).
pub fn leaves(app: &App) {
    let (Some(root), Some(update)) = (&app.folder, available(app)) else { return };
    // Without it the update goes on all the same.
    let _ = root.create_dir(unattended::UPDATES).and_then(|()| root.write(&goes_to(), update.version_name.as_bytes()));
}

/// It is not, after all.
pub fn stays(app: &App) {
    if let Some(root) = &app.folder {
        let _ = root.remove_file(&goes_to());
    }
}

/// As the app opens, its version known: where the person's own Update was to put a newer one in its place and this is the older still, that is
/// said, once, with the way to try again.
pub fn came_back(app: &mut App) {
    let Some(asked) = app.folder.as_ref().and_then(|root| root.read(&goes_to()).ok()) else { return };
    stays(app);
    let asked = String::from_utf8_lossy(&asked).into_owned();
    if !AppVersion::is_newer(&app.version, &asked) {
        return;
    }
    let words =
        format!("{NAME} {asked} was not installed, so this is still {}. Your decks are as they were.", app.version);
    app.notes.beside(Note::new(words).with("Try again", ask).lasting(READ_IN));
}

fn in_place(app: &App) -> bool {
    app.held::<Updates>().is_some_and(|updates| updates.in_place)
}

/// What is pressed for the newer version. Once its installer is here the next press only opens it, which is where Android installs.
fn goes_on(app: &App) -> &'static str {
    let here = app.held::<Updates>().is_some_and(|updates| updates.leave || updates.waits.is_some());
    if in_place(app) || here { "Install" } else { "Download" }
}

/// How much of the newer version's installer is here, of a hundred, while it comes.
pub fn coming(app: &App) -> Option<u64> {
    app.held::<Updates>()?.coming
}

/// The installer is here, and Android has opened its page where this app is allowed to install it. The person comes back from there to
/// what to do next, however long they were away: a note alone was gone by then.
pub fn asks_leave(app: &mut App) {
    if asking(app) {
        app.with(|updates: &mut Updates, _| updates.leave = true);
    } else {
        app.note(format!("Allow installing updates for {NAME}, then press Download again"));
    }
}

/// What to fetch for the newer version, where this window can fetch it and GitHub said enough to check it by.
fn wanted(app: &App) -> Option<Wanted> {
    let updates = app.held::<Updates>().filter(|updates| updates.installs.is_some())?;
    app.folder.as_ref()?;
    Wanted::of(updates.available.as_ref()?.installer.as_ref()?).ok()
}

/// `install()`: the newer version's installer fetched and checked on a thread of its own, then opened.
fn install(app: &mut App) {
    let (Some(wanted), Some(root)) = (wanted(app), app.folder.clone()) else { return };
    let waker = app.waker.clone();
    // Claude at the desk may be installing just now: what it goes back with and what it is about to run are not this download's to clear.
    let extension = wanted.name.rsplit_once('.').map_or("", |(_, end)| end);
    let newer = available(app).map_or("", |update| &update.version_name);
    let kept = [&*app.version, newer].map(|version| installers::kept_names(version, extension));
    app.with(|updates: &mut Updates, _| {
        let Some(fetch) = updates.installs.clone().filter(|_| updates.coming.is_none()) else { return };
        updates.coming = Some(0);
        let tell = updates.came.0.clone();
        let run = move || {
            let mut last = 0;
            let mut on_bytes = |here: u64| {
                let part = here.saturating_mul(100) / wanted.size;
                if part != last {
                    last = part;
                    let _ = tell.send(Came::Part(part));
                    waker.wake();
                }
            };
            let keep: Vec<&str> = kept.iter().flatten().map(String::as_str).collect();
            let ended = installers::take(&root, &wanted, &keep, &*fetch, &mut on_bytes).map(|()| wanted.name.clone());
            // The app may have closed; then there is no one to tell.
            let _ = tell.send(Came::Ended(ended));
            waker.wake();
        };
        if let Err(why) = thread::Builder::new().name("the installer".into()).spawn(run) {
            let _ = updates.came.0.send(Came::Ended(Err(why.to_string())));
        }
    });
}

/// Whether GitHub is being asked.
pub fn checking(app: &App) -> bool {
    app.held::<Updates>().is_some_and(|updates| updates.checking)
}

/// The last answer, in a line.
pub fn status(app: &App) -> String {
    app.held::<Updates>().map_or_else(|| "Not checked yet".to_string(), |updates| updates.status.clone())
}

/// The newer version there is, if there is one.
pub fn available(app: &App) -> Option<&Update> {
    app.held::<Updates>()?.available.as_ref()
}

/// What this machine takes of a release: its system, and its processor where that tells two apart.
fn machine(app: &App) -> (DesktopOs, Option<CpuArch>) {
    let os = if app.android { DesktopOs::Android } else { DesktopOs::of(std::env::consts::OS) };
    (os, CpuArch::of(std::env::consts::ARCH))
}

/// `check(userInitiated)`: GitHub asked, on a thread of its own, unless it is being asked already. `asked`: the person did,
/// and is told whatever the answer is.
pub fn check(app: &mut App, asked: bool) {
    let (version, waker, (os, arch)) = (app.version.clone(), app.waker.clone(), machine(app));
    let root = app.folder.clone();
    let words = app.with(|updates: &mut Updates, _| {
        if updates.checking {
            return None;
        }
        let Some(fetch) = updates.fetch.clone() else {
            return asked.then(|| "This window has no releases to ask after".to_string());
        };
        let tell = updates.told.0.clone();
        updates.checking = true;
        let run = move || {
            let newest = fetch().map(|release| release.into_iter().collect::<Vec<Release>>());
            if let (Some(root), Ok(read)) = (&root, &newest) {
                keep_notes(root, read);
            }
            let newer = newest.map(|all| edition::THIS.track().newest(&all, &version, os, arch));
            // The app may have closed; then there is no one to tell.
            let _ = tell.send((asked, newer));
            waker.wake();
        };
        if let Err(why) = thread::Builder::new().name("updates".into()).spawn(run) {
            let _ = updates.told.0.send((asked, Err(why.to_string())));
        }
        None
    });
    if let Some(words) = words {
        app.note(words);
    }
}

/// `ReleaseNotesFile.keep`: the notes of `releases` put with those read before, where `desk_crashes` reads which release mended a
/// crash. A folder that cannot be written costs that alone.
fn keep_notes(root: &DataRoot, releases: &[Release]) {
    let said = |of: &Release| Some((edition::THIS.track().version_of(&of.tag_name)?, of.notes.clone()));
    let fresh: Vec<(String, String)> = releases.iter().filter_map(said).collect();
    if fresh.is_empty() {
        return;
    }
    let kept = root.read(notes_book::PATH).ok().and_then(|bytes| String::from_utf8(bytes).ok());
    let all = notes_book::encode(&notes_book::merge(&notes_book::decode(kept.as_deref()), &fresh));
    let _ = root.create_dir(unattended::UPDATES).and_then(|()| root.write(notes_book::PATH, all.as_bytes()));
}

/// The installer fetched as `name` handed on to be put over the app: by the person's Update, and once more where that stood behind a
/// question they have answered since.
pub fn hands_on(app: &mut App, name: String) {
    app.asked.push(Ask::OpenInstaller(name));
}

/// What GitHub answered since this was last asked, put where it is shown and said. Whether there was anything.
pub fn follow(app: &mut App) -> bool {
    if app.held::<Updates>().is_none() {
        return false;
    }
    let told: Vec<Told> = app.with(|updates: &mut Updates, _| updates.told.1.try_iter().collect());
    let came: Vec<Came> = app.with(|updates: &mut Updates, _| updates.came.1.try_iter().collect());
    let any = !told.is_empty() || !came.is_empty();
    for (asked, answer) in told {
        answered(app, asked, answer);
    }
    for came in came {
        let (coming, ended) = match came {
            Came::Part(part) => (Some(part), None),
            Came::Ended(ended) => (None, Some(ended)),
        };
        app.with(|updates: &mut Updates, _| updates.coming = coming);
        match ended {
            Some(Ok(name)) => {
                app.with(|updates: &mut Updates, _| updates.leave = false);
                hands_on(app, name);
            }
            Some(Err(why)) => app.failed(format!("Download failed: {why}")),
            None => {}
        }
    }
    any
}

/// One answer.
fn answered(app: &mut App, asked: bool, answer: Result<Option<Update>, String>) {
    let newer = matches!(answer, Ok(Some(_)));
    let said = app.with(|updates: &mut Updates, app| {
        updates.checking = false;
        let (status, said) = match answer {
            Ok(Some(update)) => {
                let status = format!("{} is available", update.version_name);
                app.update = Some(update.version_name.clone());
                // What was said of the one before is not so of another, which is not here yet.
                let same =
                    updates.available.as_ref().is_some_and(|had| had.release.tag_name == update.release.tag_name);
                updates.leave &= same;
                updates.waits.take_if(|_| !same);
                updates.available = Some(update);
                (status, None)
            }
            Ok(None) => {
                (updates.available, app.update) = (None, None);
                (updates.leave, updates.waits) = (false, None);
                ("Up to date".to_string(), Some("Up to date".to_string()))
            }
            // What was known to be newer stays so.
            Err(why) => {
                let why = if kotlin::is_blank(&why) { UNREACHED.to_string() } else { why };
                (format!("Could not check \u{b7} {why}"), Some(format!("Update check failed: {why}")))
            }
        };
        updates.status = status;
        said
    });
    match said {
        Some(words) if asked => app.note(words),
        None if asked && newer => open(app),
        _ => {}
    }
}

/// The newer version's notes opened; the one there is, or nothing when there is none.
pub fn open(app: &mut App) {
    if available(app).is_some() && !app.dialog_is::<Newer>() {
        app.scrolls.remove(NOTES);
        app.with(|updates: &mut Updates, _| updates.waits = None);
        app.open_dialog(Newer);
    }
}

/// Whether the newer version's notes are open.
pub fn asking(app: &App) -> bool {
    app.dialog_is::<Newer>()
}

/// `offer(update)`: the dialog opened on `update` with nobody asked, for a picture and a test.
pub fn offer(app: &mut App, update: Update) {
    answered(app, false, Ok(Some(update)));
    open(app);
}

/// What the menu and the palette do: the newer version's notes, or GitHub asked.
pub fn ask(app: &mut App) {
    if available(app).is_some() { open(app) } else { check(app, true) }
}

/// Every byte of `words` but a letter, a digit, `.`, `-`, `*` or `_` as `%` and its two digits (`URLEncoder.encode` in
/// UTF-8, whose `+` for a space Kotlin then makes `%20`).
fn encoded(words: &str) -> String {
    let mut out = String::new();
    for byte in words.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => out.push(byte as char),
            byte => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The app and the system in a line, for an issue and for the log (`Platform.systemLine`): the preview's own name, so nobody
/// reads it as the app's.
pub fn system(version: &str) -> String {
    format!("{NAME} {version} \u{b7} {} ({})", std::env::consts::OS, std::env::consts::ARCH)
}

/// `words` with each of `folders` (its path, and what is written for it) taken out, the longest first, whatever its case and
/// whichever way its separators lean: a folder's path mostly holds the person's name. One of fewer than two parts (`/`,
/// `C:\`) says nothing of anyone and stays. It is what `PathScrub` does for the diagnostics file.
fn without_folders(words: &str, folders: &[(String, &str)]) -> String {
    let mut forms: Vec<(String, &str)> = Vec::new();
    for (path, stands) in folders {
        let path = path.trim_end_matches(['/', '\\']);
        if path.split(['/', '\\']).filter(|part| !part.is_empty()).count() < 2 {
            continue;
        }
        let back = path.replace('/', "\\");
        for form in [path.to_string(), path.replace('\\', "/"), back.replace('\\', "\\\\"), back] {
            let form = form.to_ascii_lowercase();
            if !forms.iter().any(|(had, _)| *had == form) {
                forms.push((form, stands));
            }
        }
    }
    forms.sort_by_key(|(form, _)| std::cmp::Reverse(form.len()));
    let mut out = words.to_string();
    for (form, stands) in forms {
        let mut rest = 0;
        // Only ASCII changes its case here, so a place in one is the same place in the other.
        while let Some(at) = out.to_ascii_lowercase().get(rest..).and_then(|low| low.find(&form)) {
            out.replace_range(rest + at..rest + at + form.len(), stands);
            rest += at + stands.len();
        }
    }
    out
}

/// Where a new issue is written, the version and the system already in it (`Platform.reportIssue`). `trace`: a crash's, cut
/// to what an address holds. An issue is public, so the person's own `folders` are taken out of it first, which Kotlin
/// does not do.
pub fn issue(version: &str, trace: Option<&str>, folders: &[(String, &str)]) -> String {
    let mut body = "**What happened**\n\n\n**What you expected**\n\n\n---\n".to_string();
    body.push_str(&system(version));
    body.push('\n');
    if let Some(trace) = trace {
        let trace = without_folders(trace, folders);
        body.push_str(&format!("\n```\n{}\n```\n", trace.chars().take(5000).collect::<String>()));
    }
    let title = if trace.is_some() { "Neue crash" } else { "Neue: " };
    format!("{REPOSITORY}/issues/new?labels=neue&title={}&body={}", encoded(title), encoded(&body))
}

/// What the app does with what it knows, for anybody to read (`site/privacy.html`).
const PRIVACY: &str = "https://kaiharimoto.github.io/kai-master-tool/privacy.html";

/// That page, opened in the browser.
pub fn privacy(app: &mut App) {
    app.asked.push(Ask::Browse(PRIVACY.to_string()));
}

/// How a Lounge is set up, a step at a time.
const LOUNGE_STEPS: &str = "https://github.com/kaiharimoto/kai-master-tool/blob/main/docs/help/lounge.md";

/// The Lounge's steps opened in the browser.
pub fn lounge_steps(app: &mut App) {
    app.asked.push(Ask::Browse(LOUNGE_STEPS.to_string()));
}

/// An issue begun in the browser.
pub fn report(app: &mut App) {
    let url = issue(&app.version, None, &[]);
    app.asked.push(Ask::Browse(url));
}

/// `releaseWords`: a release's notes in plain words, their headings in the medium weight (B1086).
fn said(notes: &str) -> (String, Vec<Span>) {
    let lines = notes_text::lines(notes);
    if lines.is_empty() {
        return ("No notes for this release.".to_string(), Vec::new());
    }
    let (mut text, mut headings) = (String::new(), Vec::new());
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            text.push('\n');
        }
        let from = text.len();
        text.push_str(&line.text);
        if line.heading {
            headings.push(Span {
                of: from..text.len(),
                look: Look { medium: true, ..Look::default() },
                ..Span::default()
            });
        }
    }
    (text, headings)
}

/// `UpdateDialog`.
struct Newer;

impl Dialog for Newer {
    fn title(&self, app: &App) -> String {
        let version = available(app).map_or("", |update| &update.version_name);
        format!("{NAME} {version}")
    }

    fn describes(&self, app: &App) -> Option<String> {
        let has = available(app).is_some_and(|update| update.installer.is_some());
        if app.held::<Updates>().is_some_and(|updates| updates.leave) {
            let then = format!("Allow installing updates for {NAME}, then press {}.", goes_on(app));
            return Some(format!("You have {}. The new version is downloaded. {then}", app.version));
        }
        if let Some(busy) = app.held::<Updates>().and_then(|updates| updates.waits.as_ref()) {
            return Some(format!(
                "You have {}. The new version is downloaded. Installing it closes Neue and ends what goes on: {busy}. Press Install{} \
                 to go on.",
                app.version,
                if in_place(app) { " again" } else { "" }
            ));
        }
        let then = if wanted(app).is_some() && in_place(app) {
            "It installs over this one and reopens."
        } else if wanted(app).is_some() {
            "The installer downloads and opens."
        } else if has {
            "Its page has the installer."
        } else {
            "This release has no installer for this system yet."
        };
        Some(format!("You have {}. {then}", app.version))
    }

    fn width(&self) -> f32 {
        672.0
    }

    /// The notes scroll themselves, so the footer is never scrolled away.
    fn scrolls(&self) -> bool {
        false
    }

    /// Three lines of the notes, or *Download* stood under a phone's edge lying down (B1371).
    fn least(&self, _: &Kit, _: &App, _: i32) -> f32 {
        88.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let (notes, headings) = said(&available(app)?.release.notes);
        let words = kit.runs(&notes, headings, Role::Text, false, TextAlign::Left);
        let words = words
            .outside(vec![choosing::chooses(kit, app, format!("{NOTES}:words"))])
            .outside(vec![Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(NOTES))])
            .named(NOTES)
            .outside(vec![Modifier::FillMaxWidth, Modifier::HeightIn(0, kit.px(NOTES_TALL))]);
        Some(Node::stack((Bias::START, Bias::START), vec![words]).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let installs = wanted(app).is_some();
        let goes = ActionStyle { goes: true, primary: !installs, ..ActionStyle::default() };
        let mut row = vec![
            kit.action("Later", ActionStyle::default()).pressing(Press::new(LATER)),
            kit.action("Release page", goes).pressing(Press::new(PAGE)),
        ];
        if installs {
            // How far it is stands on the action itself, which Kotlin says in a line of its own under the notes.
            let here = coming(app).map(|part| format!("Downloading {part}%"));
            let style = ActionStyle { primary: true, disabled: here.is_some(), ..ActionStyle::default() };
            let press = Press::new(INSTALL).unless(here.is_some(), Some("Downloading"));
            row.push(kit.action(here.as_deref().unwrap_or(goes_on(app)), style).pressing(press));
        }
        row
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            PAGE => {
                if let Some(url) = available(app).map(|update| update.release.html_url.clone()) {
                    app.asked.push(Ask::Browse(url));
                }
                After::Stays
            }
            INSTALL => {
                install(app);
                After::Stays
            }
            _ => After::Closes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The headings alone are in the medium weight, and nothing in the notes can be pressed (B1086).
    #[test]
    fn the_headings_of_the_notes_are_medium() {
        let (text, headings) = said("## Fixes\n\n**Decks**\n\n- *Undo* brings `it` back.\n- **Two**: more.");
        let medium: Vec<&str> = headings.iter().filter(|s| s.look.medium).map(|s| &text[s.of.clone()]).collect();
        assert_eq!(medium, ["Fixes", "Decks"]);
        assert!(headings.len() == 2 && headings.iter().all(|s| s.press.is_none()));
    }

    /// Two answers' notes stand beside each other, the newer word of one version in the older's place (B359).
    #[test]
    fn the_notes_of_every_release_read_are_kept() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let release = |version: &str, notes: &str| Release {
            version_name: version.into(),
            tag_name: format!("{}{version}", edition::THIS.track().prefix),
            notes: notes.into(),
            html_url: String::new(),
            pre_release: true,
            assets: Vec::new(),
        };
        keep_notes(&root, &[]);
        assert!(root.read(notes_book::PATH).is_err(), "nothing was read");
        keep_notes(&root, &[release("0.4.1", "First"), Release { tag_name: "another-1".into(), ..release("1", "No") }]);
        keep_notes(&root, &[release("0.4.2", "Fixes crash 1a2b"), release("0.4.1", "Said again")]);
        let kept = String::from_utf8(root.read(notes_book::PATH).expect("kept")).expect("words");
        let of = |version: &str, notes: &str| (version.to_string(), notes.to_string());
        assert_eq!(notes_book::decode(Some(&kept)), [of("0.4.1", "Said again"), of("0.4.2", "Fixes crash 1a2b")]);
    }

    #[test]
    fn an_address_holds_every_letter_it_was_given() {
        assert_eq!(encoded("Neue: a+b\n\u{b7}~*_-."), "Neue%3A%20a%2Bb%0A%C2%B7%7E*_-.");
    }

    #[test]
    fn an_issue_says_the_version_and_no_trace_but_a_crash_s() {
        let plain = issue("0.4.0", None, &[]);
        assert!(plain.starts_with(&format!("{REPOSITORY}/issues/new?labels=neue&title=Neue%3A%20&body=")), "{plain}");
        assert!(plain.contains(&encoded("\n---\nNeue (Rust preview) 0.4.0 \u{b7} ")) && !plain.contains("%60"));
        let crash = issue("0.4.0", Some(&"x".repeat(6000)), &[]);
        assert!(crash.starts_with(&format!("{REPOSITORY}/issues/new?labels=neue&title=Neue%20crash&body=")), "{crash}");
        assert!(crash.ends_with(&encoded(&format!("\n\n```\n{}\n```\n", "x".repeat(5000)))), "cut to 5,000");
    }

    #[test]
    fn an_issue_names_none_of_the_person_s_folders() {
        let folders = [
            ("/home/someone".to_string(), "<home>"),
            ("/home/someone/.local/share/neue".to_string(), "<data>"),
            ("C:\\Users\\Some One\\".to_string(), "<home>"),
            ("/".to_string(), "<root>"),
            ("/etc".to_string(), "<one part>"),
            ("/srv/made up/".to_string(), "<srv>"),
            ("D:/Made Up/box".to_string(), "<box>"),
        ];
        let said = "at /home/someone/.local/share/neue/a.db, /HOME/Someone/x, C:\\Users\\Some One\\y, \
                    \"C:\\\\Users\\\\some one\\\\z\", C:/Users/Some One/w and /etc/hosts \u{b7} \u{130}";
        let told = without_folders(said, &folders);
        assert_eq!(
            told,
            "at <data>/a.db, <home>/x, <home>\\y, \"<home>\\\\z\", <home>/w and /etc/hosts \u{b7} \u{130}"
        );
        // Named with a stroke after it, or with its strokes the other way.
        assert_eq!(without_folders("/srv/made up, D:\\Made Up\\box\\q", &folders), "<srv>, <box>\\q");
        // A folder whose name is in what stands for it ends all the same.
        assert_eq!(without_folders("/a/b/a/b", &[("/a/b".to_string(), "</a/b>")]), "</a/b></a/b>");
        let crash = issue("0.4.0", Some(said), &folders).to_lowercase();
        assert!(!crash.contains("some"), "{crash}");
    }
}
