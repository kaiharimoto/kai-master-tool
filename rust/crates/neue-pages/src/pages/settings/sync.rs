//! Settings › Device sync (`sync/SyncSettings.kt`): where the devices meet, this one's name, and what the last sync did.

use neue_core::kotlin;
use neue_core::sync::synced_prefs::GOOGLE_DRIVE;
use neue_core::sync::web_dav_store::PRESETS;
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::forms::{Forms, LINE, Line, PLAIN};
use super::rows::{Sheet, Switch, at};
use crate::desk::Outcome;
use crate::menus::Ask;
use crate::shell::App;
use crate::start;
use crate::sync::{self, FOLDER, OFF, WEB_DAV};

const PLACE: &str = "settings:sync:place:";
const CHOOSE: &str = "settings:sync:folder";
const PRESET: &str = "settings:sync:preset:";
const CONNECT: &str = "settings:sync:connect";
const RENAME: &str = "settings:sync:rename";
const NOW: &str = "settings:sync:now";
const SIGN_IN: &str = "settings:sync:in";
const SIGN_OUT: &str = "settings:sync:out";
const FINISH: &str = "settings:sync:finish";
/// The boxes that scroll sideways where they do not fit.
const PLACES: &str = "sync:places";
const SERVERS: &str = "sync:servers";

/// Where a sync can be, and what each is called.
const WAYS: [(&str, &str); 4] = [(OFF, "Off"), (FOLDER, "Folder"), (WEB_DAV, "WebDAV"), (GOOGLE_DRIVE, "Google Drive")];

/// Said of Google Drive in a build that has no registration to sign in with (`CloudClients`).
const NO_DRIVE: &str = "This build cannot sign in to Google Drive. A folder or WebDAV syncs.";

pub(super) static URL: Line = Line { name: "settings:sync:url", kept: |app| &app.settings().sync.webdav_url, ..LINE };
pub(super) static USER: Line =
    Line { name: "settings:sync:user", kept: |app| &app.settings().sync.webdav_user, ..LINE };
pub(super) static WORD: Line = Line { name: "settings:sync:word", secret: true, ..LINE };
pub(super) static NAME: Line = Line {
    name: "settings:sync:name",
    most: 40,
    kept: |app| &app.settings().sync.device_name,
    done: |app, forms| rename(app, forms),
    ..LINE
};
pub(super) static ADDRESS: Line = Line { name: "settings:sync:address", done: |app, forms| finish(app, forms), ..LINE };

/// A quiet sync a little after a save, and now and then (`prefs.auto`).
pub(super) const AUTO: Switch = Switch {
    name: "settings:sync:auto:",
    read: |app| app.settings().sync.auto,
    write: |app, on| app.update_settings(|s| s.sync.auto = on),
};

/// The place looked at: the one synced with, until another is chosen (`choice`).
fn place<'a>(app: &'a App, forms: &'a Forms) -> &'a str {
    let service = &app.settings().sync.service;
    match &forms.place {
        Some((looked, of)) if of == service => looked,
        _ if WAYS.iter().any(|(id, _)| id == service) => service,
        _ => OFF,
    }
}

/// `sync.update { it.copy(deviceName = name.trim()) }`.
fn rename(app: &mut App, forms: &mut Forms) {
    let name = kotlin::trim(forms.says(app, &NAME)).to_string();
    app.update_settings(|s| s.sync.device_name = name);
    forms.forget(app, &NAME);
}

fn finish(app: &mut App, forms: &mut Forms) {
    let address = forms.says(app, &ADDRESS).to_string();
    forms.refused = !sync::paste(app, &address);
}

/// Whether a server tried from here has just signed in, and its password is no longer the page's to hold.
fn signed(app: &App, forms: &Forms) -> bool {
    let (busy, refused) = sync::connecting(app);
    forms.trying && !busy && refused.is_none()
}

/// The fields on the page, down it.
pub(super) fn lines(app: &App, forms: &Forms) -> Vec<&'static Line> {
    match place(app, forms) {
        OFF => Vec::new(),
        WEB_DAV => vec![&URL, &USER, &WORD, &NAME],
        GOOGLE_DRIVE if sync::signing_in(app) => vec![&ADDRESS, &NAME],
        _ => vec![&NAME],
    }
}

/// What pressing `name` does, where it is something here.
pub(super) fn chose(app: &mut App, forms: &mut Forms, name: &str) -> Option<Outcome> {
    if let Some((way, _)) = at(name, PLACE).and_then(|at| WAYS.get(at)) {
        forms.place = Some(((*way).to_string(), app.settings().sync.service.clone()));
        // Its fields were another place's (`WebDav` is made again).
        for line in [&URL, &USER, &WORD] {
            forms.forget(app, line);
        }
        forms.tried = false;
        if *way == OFF {
            sync::turn_off(app);
            forms.place = None;
        }
    } else if let Some((_, address)) = at(name, PRESET).and_then(|at| PRESETS.get(at)) {
        forms.say(&URL, address);
    } else {
        match name {
            CHOOSE => app.asked.push(Ask::ChooseFolder),
            CONNECT => {
                let [url, user, word] = [&URL, &USER, &WORD].map(|line| forms.says(app, line).to_string());
                sync::connect(app, &url, &user, &word);
                (forms.tried, forms.trying) = (true, true);
            }
            RENAME => rename(app, forms),
            NOW => sync::sync_now(app),
            SIGN_IN => sync::sign_in(app),
            SIGN_OUT => sync::sign_out(app),
            FINISH => finish(app, forms),
            _ => return None,
        }
    }
    Some(Outcome::done())
}

/// A server tried from here answered: signed in to, its password is no longer the page's to hold. Whether one had.
pub(super) fn settle(app: &App, forms: &mut Forms) -> bool {
    if !forms.trying || sync::connecting(app).0 {
        return false;
    }
    if signed(app, forms) {
        forms.forget(app, &WORD);
    }
    forms.trying = false;
    true
}

impl Sheet<'_> {
    /// `SyncSection`.
    pub(super) fn sync(&mut self) {
        let (kit, app, forms) = (self.kit, self.app, self.forms);
        let chosen = place(app, forms).to_string();
        let words = WAYS.map(|(_, said)| said);
        let on = WAYS.iter().position(|(id, _)| *id == chosen);
        let one = |(at, word): (usize, &&str)| {
            let (on, never) = (on == Some(at), at == 3 && !sync::has_drive(app));
            let press = Press::new(format!("{PLACE}{at}")).unless(never, Some(NO_DRIVE));
            kit.chosen_word(word, on, on).pressing(press)
        };
        let places = kit.across(0, words.iter().enumerate().map(one).collect());
        let help = format!(
            "Decks, webs, Prep, settings, {}'s notes and your own pictures on every device, through a place you already \
             have.",
            app.settings().ai.name
        );
        let places = self.sideways(PLACES, places);
        self.row("Sync", &help, None, places);
        match chosen.as_str() {
            FOLDER => self.folder(),
            WEB_DAV => self.web_dav(),
            GOOGLE_DRIVE => self.drive(),
            _ => return,
        }
        let mut named = vec![
            forms
                .draw(kit, app, &NAME, &app.device, false)
                .outside(vec![Modifier::WidthIn(self.px(160.0), self.px(240.0))]),
        ];
        if kotlin::trim(forms.says(app, &NAME)) != app.settings().sync.device_name {
            named.push(self.action(RENAME, "Rename", PLAIN, None));
        }
        let named = self.beside(named);
        self.row(
            "This device",
            "Your other devices show this name, for example on a second copy of a deck that was changed on both.",
            None,
            named,
        );
        let running = sync::running(app);
        let off = match () {
            () if running => Some("Syncing"),
            () if !sync::on(app) => Some("Choose where to sync first"),
            () => None,
        };
        let does = vec![
            self.action(NOW, if running { "Syncing" } else { "Sync now" }, PLAIN, off),
            kit.words("By itself", false, false),
            self.toggle(&AUTO).outside(vec![Modifier::Describes("Sync by itself".to_string())]),
        ];
        let does = self.beside(does);
        self.row("Status", &sync::status(app), Some(&AUTO), does);
    }

    /// One after another, 12 dp apart.
    pub(super) fn beside(&self, nodes: Vec<Node>) -> Node {
        Node::row(self.px(12.0), Bias::CENTER, nodes)
    }

    /// `node` in a box of its own that scrolls sideways where it does not fit. The window goes by the name: it runs across, and in the setup,
    /// which stands over the page, it is the dialog's. A finger that came down on a box by another name moved neither it nor the page.
    fn sideways(&self, name: &str, node: Node) -> Node {
        let name = format!("scroll:{}across:{name}", if start::open(self.app) { "dialog:" } else { "" });
        node.outside(vec![Modifier::HorizontalScrolled(self.app.scrolled(&name))]).named(name)
    }

    fn folder(&mut self) {
        let (kit, app) = (self.kit, self.app);
        let prefs = &app.settings().sync;
        let folder = prefs.folder.as_deref().filter(|_| prefs.service == FOLDER);
        let mut said = Vec::new();
        if let Some(folder) = folder {
            let words = kit.words_line(&sync::folder_label(app, folder), false, TextAlign::Left);
            // Change has its room first: beside a long path it was given none (B552).
            said.push(words.outside(vec![Modifier::WidthIn(0, self.px(320.0))]).weighted(1.0, false));
        }
        let words = if folder.is_some() { "Change" } else { "Choose folder" };
        said.push(self.action(CHOOSE, words, ActionStyle { opens: true, ..PLAIN }, None));
        let said = self.beside(said);
        self.row(
            "Folder",
            "A folder another app keeps in sync: iCloud Drive, Dropbox, OneDrive, Google Drive or Syncthing.",
            None,
            said,
        );
    }

    fn web_dav(&mut self) {
        let (kit, app, forms) = (self.kit, self.app, self.forms);
        let prefs = &app.settings().sync;
        let connected = prefs.service == WEB_DAV && sync::on(app);
        let (busy, refused) = sync::connecting(app);
        let presets = PRESETS.iter().enumerate().map(|(at, (label, _))| {
            let fills = Press::new(format!("{PRESET}{at}")).caption(format!("Fill in {label}'s address"));
            kit.action(label, PLAIN).pressing(fills)
        });
        let presets = Node::row(0, Bias::START, presets.collect());
        let presets = self.sideways(SERVERS, presets).outside(vec![kit.flush_start()]);
        let blank = |line: &Line| kotlin::is_blank(forms.says(app, line));
        let off = match () {
            () if busy => Some("Connecting"),
            () if blank(&URL) || blank(&USER) || blank(&WORD) => Some("Fill in the address, user name and password"),
            () => None,
        };
        let words = match () {
            () if busy => "Connecting",
            () if connected => "Connect again",
            () => "Connect",
        };
        let mut does = vec![self.action(CONNECT, words, ActionStyle { primary: true, ..PLAIN }, off)];
        if let Some(why) = refused.filter(|_| forms.tried && !busy) {
            does.push(kit.words(why, true, false).weighted(1.0, false));
        } else if connected && !sync::refuses(app) {
            does.push(kit.words(&format!("Connected as {}.", prefs.webdav_user), false, true).weighted(1.0, false));
        }
        let word = if connected && !sync::refuses(app) { "Password kept" } else { "App password" };
        let who = [(&USER, "User name"), (&WORD, word)]
            .map(|(line, placeholder)| forms.draw(kit, app, line, placeholder, false).weighted(1.0, true));
        let address = "https://cloud.example.com/remote.php/dav/files/you/";
        let form = vec![
            presets,
            forms.draw(kit, app, &URL, address, false).outside(vec![Modifier::FillMaxWidth]),
            Node::row(self.px(12.0), Bias::START, who.into()),
            self.beside(does).outside(vec![kit.flush_start()]),
        ];
        let form = Node::column(self.px(8.0), Bias::START, form).with(Modifier::FillMaxWidth);
        self.row(
            "WebDAV",
            "Nextcloud, ownCloud, pCloud, Koofr, Synology or any WebDAV server: a folder's address, your user name and an \
             app password.",
            None,
            form,
        );
    }

    /// `CloudRow`, and `PasteAddress` while the browser is out.
    fn drive(&mut self) {
        let (kit, app, forms) = (self.kit, self.app, self.forms);
        let waiting = sync::signing_in(app);
        let help = if waiting {
            "Finish signing in in the browser, then come back."
        } else {
            "Your own account. The app sees only its own folder: a hidden app folder in your Drive."
        };
        if !sync::has_drive(app) {
            let later = kit.words(NO_DRIVE, false, true);
            self.row("Google Drive", help, None, later);
            return;
        }
        let prefs = &app.settings().sync;
        let mut said = if prefs.service == GOOGLE_DRIVE && sync::on(app) {
            let of = if kotlin::is_blank(&prefs.account) { String::new() } else { format!(" as {}", prefs.account) };
            let first = if sync::refuses(app) {
                let words = if waiting { "Waiting for the browser" } else { "Sign in again" };
                let style = ActionStyle { primary: true, goes: !waiting, ..PLAIN };
                self.action(SIGN_IN, words, style, waiting.then_some("Signing in"))
            } else {
                kit.words(&format!("Signed in{of}"), false, false)
            };
            vec![self.beside(vec![first, self.action(SIGN_OUT, "Sign out", PLAIN, None)])]
        } else {
            let words = if waiting { "Waiting for the browser" } else { "Sign in with Google Drive" };
            let style = ActionStyle { primary: true, goes: !waiting, ..PLAIN };
            vec![self.action(SIGN_IN, words, style, waiting.then_some("Signing in")).outside(vec![kit.flush_start()])]
        };
        if waiting {
            let off = kotlin::is_blank(forms.says(app, &ADDRESS)).then_some("Paste the address first");
            let field = forms.draw(kit, app, &ADDRESS, "http://localhost:53682/?state=\u{2026}", false);
            let mut paste = vec![
                kit.words(
                    "Stuck on a page that will not load? Copy its whole address from the browser and paste it here.",
                    false,
                    false,
                ),
                self.beside(vec![field.weighted(1.0, true), self.action(FINISH, "Finish", PLAIN, off)]),
            ];
            if forms.refused {
                let words = "That address has no sign-in in it. It starts with http://localhost:53682/?state=";
                paste.push(kit.words(words, true, false));
            }
            said.push(Node::column(self.px(6.0), Bias::START, paste).with(Modifier::FillMaxWidth));
        }
        let said = Node::column(self.px(10.0), Bias::START, said);
        self.row("Google Drive", help, None, said);
    }
}
