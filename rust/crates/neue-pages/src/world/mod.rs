//! Ai World for the app's lifetime (`Worlds.kt`): the worlds in `world/<id>/` of the app's folder, the one open, and what a
//! person watches there: the editor's text, the terminal as a run prints, the boards, the log. The page
//! ([`crate::pages`]) draws it and presses it. What Ai does in a world comes in here too, by the methods that take who does
//! it.
//!
//! A run goes on a thread of its own, one at a time, and what it prints comes back in order. A world or a desk that is there
//! and cannot be read is left as it is, said, and never written over.

mod apps;
mod browser;
pub mod desk;
mod files;
mod known;
mod mount;
mod opening;
pub mod reading;
mod runs;
mod snapshot;
mod talk;
mod ui_words;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use neue_core::ai::text::chat_chart::Unread;
use neue_core::backup::paths::named;
use neue_core::kotlin;
use neue_core::world::apps::app_codec;
use neue_core::world::desk::app_ref::{BuiltInApp, is_slug};
use neue_core::world::desk::avatar_pilot::AiDoes;
use neue_core::world::world::{AI, Board, EventKind, MAX_BOARDS, SCOPE_DECK, World, WorldEvent, YOU};
use neue_core::world::world_api::Shown;
use neue_core::world::world_codec::{self, LANG_PY, lang, safe};
use neue_core::world::world_limits::MAX_FILE;
use neue_core::world::{world, world_show};
use neue_script::Host;
use neue_script::store::AppStore;

pub(crate) use crate::library::written_day as day;
pub use apps::{AppHost, Apps};
pub use browser::Browser;
pub use desk::WorldDesk;
pub use files::Stamp;
use files::{Kept, WorldFiles};
pub use known::{Library, Opened};
pub use mount::WorldMount;
pub use opening::opens_as_page;
pub use runs::{RunOutcome, Running};
use snapshot::{Mounted, Reaches, SharedPool};
pub use talk::{Talk, WorldAi};

use crate::effects::Effects;
use crate::library::{self, base36};
use crate::shell::{App, Held, Note};
use crate::tools::code::DeckCode;

/// `Worlds.MAX_TERMINAL`: the lines the terminal keeps.
const MAX_TERMINAL: usize = 2_000;
/// `Worlds.MAX_ACTIVITY`: the events of the log held.
const MAX_ACTIVITY: usize = 500;
/// `Worlds.MAX_TYPING_MS`: Ai's text is typed in at most this long, whatever its length.
const MAX_TYPING_MS: f64 = 6_000.0;
/// How often its typing is looked at.
const TYPING_FRAME: i64 = 16;

/// `TermLine.Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// What was asked for.
    Command,
    /// What it printed.
    Out,
    /// What went wrong.
    Err,
    /// The app's own word.
    Note,
}

/// `TermLine`: a line of the terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermLine {
    /// Whose it is.
    pub kind: LineKind,
    /// The words.
    pub text: String,
}

impl TermLine {
    /// A line.
    pub fn new(kind: LineKind, text: impl Into<String>) -> Self {
        TermLine { kind, text: text.into() }
    }
}

/// Ai's text on its way into the editor (`typeOut`).
#[derive(Debug, Clone)]
struct Typing {
    path: String,
    text: String,
    /// The end of each step, in bytes: the text is shown a few letters more each time.
    per_frame: usize,
    shown: usize,
    next: i64,
    /// Begun with the first look at the clock.
    begun: bool,
    /// It is shown and no more: what becomes of it is not the file's.
    shown_only: bool,
}

/// What became of a write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// It is in the file, and what is said of it.
    Done(String),
    /// Ai's text is being typed into the editor, and is written when that ends ([`Worlds::typed`]).
    Typing,
}

/// `Worlds`.
#[allow(clippy::struct_excessive_bools)] // What the editor and the hands on it are doing, each read alone.
pub struct Worlds {
    /// Every world that reads, the last changed first.
    pub list: Vec<World>,
    /// The one open.
    pub open: Option<World>,
    /// Its files, and what the app's own folders list in it.
    pub files: Vec<String>,
    /// The file in the editor.
    pub editor_path: Option<String>,
    /// What the editor shows: the file, or as much of Ai's text as has been typed.
    pub editor_text: String,
    /// The editor's text is the person's own edit, not yet saved.
    pub edited: bool,
    /// The person's edit would not be saved: it stays, with a way to let it go (`letGo`).
    pub refused: bool,
    /// The person took the editor over while Ai typed.
    pub taken_over: bool,
    /// The terminal.
    pub terminal: Vec<TermLine>,
    /// How many of its first lines were let go of.
    pub forgotten: u64,
    /// What happened in the world open.
    pub activity: Vec<WorldEvent>,
    /// The file picked out in Files.
    pub picked: Option<String>,
    /// The board shown last.
    pub selected_board: Option<String>,
    /// The desktop.
    pub desk: WorldDesk,
    /// The apps Ai made in it.
    pub apps: Apps,
    /// The app's folders every world sees.
    pub mounts: Vec<Box<dyn WorldMount>>,
    /// The wall's clock, in milliseconds.
    pub clock: fn() -> i64,
    /// The app a script asks, in place of the app itself: a test's.
    pub host: Option<Host>,
    /// What could not be read, still to be said.
    pub unsaid: Vec<String>,
    /// The worlds whose last change the disk refused, by id: what is here alone holds that.
    owed: BTreeSet<String>,
    /// What a run came to, for whoever asked for it (Ai).
    pub outcome: Option<Result<RunOutcome, String>>,
    /// What Ai's last write came to, once it was typed.
    pub typed: Option<Result<String, String>>,
    /// What the Browser shows besides the page in view.
    pub browser: Browser,
    /// Ai's conversation.
    pub talk: Talk,
    /// Who answers what is asked here.
    pub ai: Option<Box<dyn WorldAi>>,
    /// What was chosen in a menu of the page's, for the page to take.
    pub chosen_in_menu: Option<String>,
    /// The Library: everything Ai knows.
    pub library: Library,
    /// What runs now may not have the banlists read again.
    pub(crate) kept_lists: bool,
    disk: WorldFiles,
    running: Option<Running>,
    typing: Option<Typing>,
    /// Files the person took over or changed: Ai's next write to one waits until it has read it again.
    yours: HashSet<String>,
    /// What each file held when Ai last read or wrote it.
    ai_saw: HashMap<String, u64>,
    pool: SharedPool,
}

/// The worlds, with the app beside them, and what follows from what was done: what could not be read is said, the taskbar's pins
/// are this device's, and the world open is opened again next time.
pub(crate) fn on_worlds<R>(app: &mut App, change: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    // The library of effects first, whose place in every world a world is made with.
    if app.held::<Worlds>().is_none() {
        app.with(|_: &mut Effects, _| ());
    }
    app.with(|w: &mut Worlds, app| {
        w.mounts.iter().for_each(|m| m.follow(app));
        let done = change(w, app);
        w.follow(app);
        done
    })
}

/// What the World did while another page was on show, or this one (`Shell`'s tick). Whether anything did.
pub(crate) fn hear(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if app.held::<Worlds>().is_none() {
        return false;
    }
    on_worlds(app, Worlds::hear)
}

/// Python is allowed here no longer: what of it runs is stopped, and a script of the app's own goes on.
pub(crate) fn python_off(app: &mut App) {
    if !crate::GUESTS_ALONE && app.held::<Worlds>().is_some() {
        on_worlds(app, |worlds, _| worlds.python_off());
    }
}

/// What waits to be written, written before the app closes: the editor's text and the desktop. Whether the disk took it all.
pub fn keep(app: &mut App) -> bool {
    app.held::<Worlds>().is_none()
        || on_worlds(app, |w, app| {
            // Each is tried, whatever became of the one before it.
            let kept = [w.keep_editor(app), w.desk.flush(), w.keep_apps(), w.keeps_refused()];
            kept.iter().all(|kept| *kept)
        })
}

/// What the disk refused of a world let go of, as a restore puts its files in place: written once the disk takes it, it would lie over what was put
/// back.
pub(crate) fn lets_go_of_refused(app: &mut App) {
    if app.held::<Worlds>().is_some() {
        on_worlds(app, |w, _| w.lets_go_of_refused());
    }
}

/// Whether anything of a world waits to be written.
pub fn owes(app: &App) -> bool {
    app.held::<Worlds>().is_some_and(|w| {
        (w.edited && w.editor_path.is_some()) || w.desk.keeps_at().is_some() || w.apps.waits() || !w.owed.is_empty()
    })
}

/// Whether anything of a world waits that the app writes unasked. What is typed in the editor does only once the disk refused it: until then
/// it is the person's to save, and is kept at the close.
pub fn waits(app: &App) -> bool {
    let editor = |w: &Worlds| w.refused && w.edited && w.editor_path.is_some();
    app.held::<Worlds>()
        .is_some_and(|w| editor(w) || w.desk.keeps_at().is_some() || w.apps.waits() || !w.owed.is_empty())
}

/// Whether the disk refused a world itself, which nothing but this writes again: its next change, [`tries_again`] or the close.
pub fn refused(app: &App) -> bool {
    app.held::<Worlds>().is_some_and(|w| !w.owed.is_empty())
}

/// What waits written once more, whichever page is open: the World's own looks at it only there. Nothing is said of it again.
pub fn tries_again(app: &mut App) {
    if waits(app) {
        on_worlds(app, |w, app| {
            let typed = w.editor_path.clone().filter(|_| w.refused && w.edited && !w.is_typing());
            if let Some(path) = typed {
                let text = w.editor_text.clone();
                w.refused = w.write(app, &path, &text, YOU).is_err();
            }
            w.desk.flush();
            w.keep_apps();
            w.keeps_refused();
        });
    }
}

impl Held for Worlds {
    /// The worlds there are, and the one open last (`Worlds.load`).
    fn make(app: &App) -> Self {
        let mut worlds = Worlds::new(app);
        // The library of effects is every world's, where the app reads it.
        worlds.mounts.extend(app.held::<Effects>().map(Effects::mount));
        let read = reading::taken(app).unwrap_or_else(|| reading::read(&worlds.disk));
        worlds.load(app, read);
        worlds
    }
}

fn seen(text: &str) -> u64 {
    let mut hash = DefaultHasher::new();
    text.hash(&mut hash);
    hash.finish()
}

fn event(t: i64, kind: EventKind, by: &str, text: String) -> WorldEvent {
    WorldEvent { t, kind, by: by.to_string(), path: None, board: None, text, run: None, app: None }
}

/// The app whose code `path` is (`WorldApps.slugOfCode`): `apps/<slug>/main.js`.
fn slug_of_code(path: &str) -> Option<&str> {
    let slug = path.strip_prefix(app_codec::ROOT)?.strip_prefix('/')?.strip_suffix(app_codec::CODE_FILE)?;
    slug.strip_suffix('/').filter(|s| is_slug(s))
}

fn lines(text: &str) -> usize {
    kotlin::lines(text).len()
}

/// What a note and the Editor's bar call [`Worlds::let_go`].
pub const LET_GO: &str = "Discard my edit";

const NO_WORLD: &str = "No world is open: world_new makes one.";

impl Worlds {
    fn new(app: &App) -> Self {
        Worlds {
            list: Vec::new(),
            open: None,
            files: Vec::new(),
            editor_path: None,
            editor_text: String::new(),
            edited: false,
            refused: false,
            taken_over: false,
            terminal: Vec::new(),
            forgotten: 0,
            activity: Vec::new(),
            picked: None,
            selected_board: None,
            desk: WorldDesk::new(app.folder.clone()),
            apps: Apps::default(),
            mounts: vec![Box::new(DeckCode::of(app))],
            clock: library::now,
            host: None,
            unsaid: Vec::new(),
            owed: BTreeSet::new(),
            outcome: None,
            typed: None,
            browser: Browser::default(),
            talk: Talk::default(),
            ai: None,
            chosen_in_menu: None,
            library: Library::new(app.folder.clone()),
            kept_lists: false,
            disk: WorldFiles::new(app.folder.clone()),
            running: None,
            typing: None,
            yours: HashSet::new(),
            ai_saw: HashMap::new(),
            pool: SharedPool::default(),
        }
    }

    /// `now()`.
    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    fn follow(&mut self, app: &mut App) {
        for words in self.unsaid.drain(..) {
            app.note(words);
        }
        self.desk.pin(&app.settings().world.pinned);
        let open = self.open.as_ref().map(|w| &w.id);
        if open.is_some() && open != app.settings().world.open.as_ref() {
            let open = open.cloned();
            app.update_settings(|s| s.world.open = open);
        }
        self.follow_apps(app);
        self.follow_library(app);
    }

    // ---- Loading, making and opening ----

    /// The worlds read from the folder, and the one open last opened when none is.
    fn load(&mut self, app: &App, from: reading::Read) {
        let mut read = Vec::new();
        for (id, kept) in from {
            match kept {
                Kept::Read(w) => read.push(w),
                Kept::None => {}
                Kept::Unread => {
                    self.unsaid
                        .push(format!("The world in world/{id} cannot be read by this version, and is left as it is."));
                }
            }
        }
        read.sort_by_key(|w| std::cmp::Reverse(w.updated));
        self.list = read;
        let last = app.settings().world.open.as_ref();
        if self.open.is_none()
            && let Some(w) = last.and_then(|id| self.list.iter().find(|w| w.id == *id)).cloned()
        {
            self.open_now(app, w);
        }
    }

    /// The same, of these: the desk, and what the apps of any world hold.
    pub fn lets_go_of_refused(&mut self) {
        self.desk.lets_go();
        self.apps.lets_go_of_refused();
    }

    /// `reload(restored = true)`: what is kept is what a world is, whatever had been refused, once it is read again.
    pub(crate) fn owes_nothing(&mut self) {
        self.owed.clear();
    }

    /// `reload()`: read again after a sync or a restore, the open world's desk with them.
    /// A change the disk refused stays.
    pub fn reload(&mut self, app: &App) {
        let held: Vec<World> = self.list.iter().filter(|w| self.owed.contains(&w.id)).cloned().collect();
        self.load(app, reading::read(&self.disk));
        for w in held {
            if let Some(place) = self.list.iter_mut().find(|there| there.id == w.id) {
                *place = w;
            }
        }
        if let Some(id) = self.open.as_ref().map(|w| w.id.clone()) {
            if let Some(fresh) = self.list.iter().find(|w| w.id == id) {
                self.open = Some(fresh.clone());
            }
            self.refresh(app);
            self.load_desk(app, &id);
            self.reload_apps();
            // The file in the editor as it is now, unless the person's own words or Ai's typing are in it.
            if !self.edited && !self.is_typing() {
                self.show_file(self.editor_path.clone());
            }
        }
    }

    /// `cameElsewhere(target, text)`: what another device wrote is about to be put in `path`, of the app's folder: a world's record is the
    /// one this device writes on from, and the file in the editor, a world's own, an app's code or a written effect, is shown as it
    /// came. False while either holds what is not saved, and where the open world's cannot be read.
    pub(crate) fn came_elsewhere(&mut self, path: &str, text: &str) -> bool {
        let of = |w: &World| format!("{}/world.json", WorldFiles::folder(&w.id));
        if let Some(at) = self.list.iter().position(|w| of(w) == path) {
            let id = self.list[at].id.clone();
            if self.owed.contains(&id) {
                return false;
            }
            let open = self.open.as_ref().filter(|w| w.id == id);
            let fresh = world_codec::decode(Some(text)).filter(|w| w.id == id);
            let Some(fresh) = fresh else { return open.is_none() };
            if open.is_some() {
                self.open = Some(fresh.clone());
            }
            self.list[at] = fresh;
            return true;
        }
        let shown = self.editor_path.as_deref().and_then(safe).and_then(|own| match slug_of_code(&own) {
            Some(_) => self.open.as_ref().map(|w| format!("{}/{own}", WorldFiles::folder(&w.id))),
            None => self.place(&own),
        });
        if shown.as_deref() != Some(path) {
            return true;
        }
        if self.edited || self.is_typing() {
            return false;
        }
        self.editor_text = text.to_string();
        true
    }

    /// `create(title, scope, by)`. Whether it was made: not while the file in the editor cannot be saved.
    pub fn create(&mut self, app: &mut App, title: &str, scope: Option<String>, by: &str) -> bool {
        if !self.keep_editor(app) {
            return false;
        }
        let now = self.now();
        let title = Some(kotlin::trim(title)).filter(|t| !t.is_empty()).unwrap_or("World");
        let title: String = title.chars().take(80).collect();
        let mut id = format!("w{}", base36(now.unsigned_abs()));
        // Two made within a millisecond are two. Of so many names one is free, but where the folder will not say so of any: the write is
        // refused too, and says why.
        for _ in 0..100 {
            if !self.list.iter().any(|w| w.id == id) && !self.disk.there(&id) {
                break;
            }
            id.push('a');
        }
        let w = World { title, scope, created: now, updated: now, ..World::new(&id, "") };
        let readme = format!("# {}\n\nWhat this world is for, and what each file answers.\n", w.title);
        let written = self.disk.write_file(&id, "README.md", &readme).and_then(|()| self.disk.save(&w));
        if written.is_err() {
            self.owed.insert(id.clone());
        }
        self.tell(app, written);
        self.list.insert(0, w.clone());
        let said = format!("Made \u{201c}{}\u{201d}", w.title);
        self.open_now(app, w);
        self.log(app, event(now, EventKind::New, by, said));
        true
    }

    /// `openWorld(id)`. Whether it is open: there is one, and the file in the editor could be saved first.
    pub fn open_world(&mut self, app: &mut App, id: &str) -> bool {
        let Some(w) = self.list.iter().find(|w| w.id == id).cloned() else { return false };
        if !self.keep_editor(app) {
            return false;
        }
        self.open_now(app, w);
        true
    }

    fn open_now(&mut self, app: &App, w: World) {
        // Another world's run is not this one's to go on with, and Ai's typing is not into its files.
        self.stop();
        self.running = None;
        self.typing = None;
        let id = w.id.clone();
        self.open = Some(w.clone());
        self.refresh(app);
        self.clear_terminal();
        self.selected_board = None;
        self.picked = None;
        self.activity = self.disk.log(&id);
        let over = self.activity.len().saturating_sub(MAX_ACTIVITY);
        self.activity.drain(..over);
        self.yours = HashSet::new();
        self.ai_saw = HashMap::new();
        let runs = self.files.iter().find(|f| lang(f).is_some());
        let first = w.open.or_else(|| runs.or(self.files.first()).cloned());
        self.show_file(first);
        self.apps.load(self.disk.root(), &id, (self.clock)());
        self.load_desk(app, &id);
    }

    fn load_desk(&mut self, app: &App, id: &str) {
        let pinned = app.settings().world.pinned.clone();
        self.unsaid.extend(self.desk.load(id, &pinned));
    }

    /// `refresh()`: the files listed again.
    pub fn refresh(&mut self, app: &App) {
        let Some(w) = &self.open else {
            self.files = Vec::new();
            return;
        };
        let mounted =
            |path: &String| self.mounts.iter().any(|m| path.strip_prefix(m.prefix()).is_some_and(|r| !r.is_empty()));
        let mut files: Vec<String> = self.disk.files(&w.id).into_iter().filter(|f| !mounted(f)).collect();
        for m in &self.mounts {
            files.extend(m.listed(app).into_iter().map(|rel| format!("{}{rel}", m.prefix())));
        }
        self.files = files;
    }

    /// `showFile(path)`: a file put in the editor.
    pub fn show_file(&mut self, path: Option<String>) {
        self.editor_text = path.as_deref().and_then(|p| self.peek(p)).unwrap_or_default();
        self.editor_path = path;
        (self.edited, self.refused) = (false, false);
    }

    /// `readOnly`: why the file in the editor is one the person only reads, as the app's own are.
    pub fn read_only(&self) -> Option<String> {
        let path = safe(self.editor_path.as_deref()?)?;
        let (i, rel) = self.mount_of(&path)?;
        let m = &self.mounts[i];
        if m.writable(rel) {
            return m.refuse(rel, YOU);
        }
        Some("The app's own file: it is only read here".to_string())
    }

    /// `letGo()`: the person's own word that an edit which would not be saved may go. The file is read again as it is.
    pub fn let_go(&mut self) {
        if self.refused {
            self.show_file(self.editor_path.clone());
        }
    }

    // ---- Reading ----

    /// The app's own folder `path` lies in, and the path under it.
    /// `shared(path)`: whether `path` is in one of the app's folders that every world sees.
    pub(crate) fn shared(&self, path: &str) -> bool {
        safe(path).is_some_and(|path| self.mount_of(&path).is_some())
    }

    /// `holdsOutside`: whether a world may hold words from outside: a program ran in it, which can reach the network and write any
    /// of its files, or somebody who had read outside changed it. A program's folder is there from the moment one begins; the log
    /// and the mark say so on the person's other devices too.
    pub(crate) fn holds_outside(&self, id: &str) -> bool {
        self.disk.ran_programs(id)
            || self.marked_outside(id)
            || self.disk.log(id).iter().any(|e| e.run.as_ref().is_some_and(|r| r.lang == LANG_PY))
    }

    /// `markOutside`: whatever is read of a world from now on counts as outside: the whole of it and not a file, since a script may
    /// copy one into another.
    ///
    /// # Errors
    ///
    /// It could not be written.
    pub(crate) fn mark_outside(&self, id: &str) -> Result<(), String> {
        if self.marked_outside(id) { Ok(()) } else { self.disk.mark_outside(id) }
    }

    /// `markedOutside`.
    pub(crate) fn marked_outside(&self, id: &str) -> bool {
        self.disk.marked_outside(id)
    }

    fn mount_of<'p>(&self, path: &'p str) -> Option<(usize, &'p str)> {
        self.mounts.iter().enumerate().find_map(|(i, m)| {
            let rel = path.strip_prefix(m.prefix()).filter(|rel| !rel.is_empty())?;
            Some((i, rel))
        })
    }

    /// Where `path`, a safe one, is in the app's folder; none for a file a world may not read.
    fn place(&self, path: &str) -> Option<String> {
        if let Some((i, rel)) = self.mount_of(path) {
            let m = &self.mounts[i];
            return m.readable(rel).then(|| format!("{}/{rel}", m.dir()));
        }
        Some(WorldFiles::file(&self.open.as_ref()?.id, path))
    }

    /// `peek(path)`: a file as the person reads it.
    pub fn peek(&self, path: &str) -> Option<String> {
        let w = self.open.as_ref()?;
        let safe = safe(path)?;
        if let Some(slug) = slug_of_code(&safe) {
            return self.disk.root().and_then(|root| AppStore::new(root, &WorldFiles::folder(&w.id)).code(slug));
        }
        self.disk.text(&self.place(&safe)?)
    }

    /// `read(path)`: a file as Ai reads it: what it saw is remembered, so its next write is let through.
    pub fn read(&mut self, path: &str) -> Option<String> {
        let text = self.peek(path)?;
        if let Some(safe) = safe(path) {
            self.ai_saw.insert(safe, seen(&text));
        }
        Some(text)
    }

    /// `sizeOf(path)`: a file's bytes.
    pub fn size_of(&self, path: &str) -> Option<u64> {
        self.disk.size(&self.place(&safe(path)?)?)
    }

    /// What tells the file at `path` from what it was when it was last read.
    pub fn stamp(&self, path: &str) -> Option<files::Stamp> {
        self.disk.stamp(&self.place(&safe(path)?)?)
    }

    /// The bytes of a file of the world open: a picture a run saved.
    pub fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        self.disk.root()?.read(&self.place(&safe(path)?)?).ok()
    }

    // ---- Writing ----

    /// Refuses a name that Windows has no files of, here or not: the world may be opened there next.
    fn nameable(path: &str) -> Result<(), String> {
        if named(path, true) {
            return Ok(());
        }
        Err(format!(
            "Windows has no files named \u{201c}{path}\u{201d}, and this world may be opened there: choose another name."
        ))
    }

    /// Why `path` cannot be written by `by`, or the path as it is kept and the app's own folder it lies in.
    fn may_write(&self, path: &str, by: &str) -> Result<(String, Option<(usize, String)>), String> {
        let safe = safe(path).ok_or_else(|| {
            format!("\u{201c}{path}\u{201d} is not a path inside the world: relative, plain letters, no ..")
        })?;
        let Some((i, rel)) = self.mount_of(&safe) else { return Ok((safe, None)) };
        let (m, rel) = (&self.mounts[i], rel.to_string());
        if !m.writable(&rel) {
            let prefix = m.prefix();
            return Err(format!(
                "{prefix} holds the app's own files: write {safe} as one of them, or somewhere else in the world."
            ));
        }
        match m.refuse(&rel, by) {
            Some(why) => Err(why),
            None => Ok((safe, Some((i, rel)))),
        }
    }

    /// `write(path, text, by)`. Ai's text is typed into the editor first, and written when that ends.
    ///
    /// # Errors
    ///
    /// Why it was not written.
    pub fn write(&mut self, app: &mut App, path: &str, text: &str, by: &str) -> Result<Written, String> {
        self.open.as_ref().ok_or(NO_WORLD)?;
        if kotlin::length(text) > MAX_FILE {
            return Err(format!("a file holds at most {}k characters", MAX_FILE / 1000));
        }
        // One that is here already goes on being written.
        if let Some(safe) = safe(path).filter(|safe| self.size_of(safe).is_none()) {
            Self::nameable(&safe)?;
        }
        if let Some(slug) = safe(path).as_deref().and_then(slug_of_code) {
            return self.write_app(app, slug, text, by);
        }
        let (safe, _) = self.may_write(path, by)?;
        if by != AI {
            return self.put(app, &safe, text, by).map(Written::Done);
        }
        let unsaved = self.editor_path.as_deref() == Some(safe.as_str()) && self.edited;
        let now_there = self.peek(&safe).map(|t| seen(&t));
        let changed = self.yours.contains(&safe) && now_there != self.ai_saw.get(&safe).copied();
        if unsaved || changed {
            return Err(format!("The person is editing {safe}: read it again with world_read and send edits."));
        }
        self.arrive(app, BuiltInApp::Editor, &AiDoes::Write(safe.clone()));
        if let Some(theirs) = self.editor_path.clone().filter(|_| self.edited) {
            // The person is writing in another file, which stays in the editor with what they typed.
            let said = self.put(app, &safe, text, AI)?;
            let stays = format!("The Editor stays on {theirs}, which the person is writing and has not saved.");
            return Ok(Written::Done(format!("{said}\n{stays}")));
        }
        if self.types_out(app, &safe, text, false) {
            return Ok(Written::Typing);
        }
        self.put(app, &safe, text, AI).map(Written::Done)
    }

    /// `typeIn(slug, code)`: an app's code typed into the editor for whoever watches, before it is tried; nothing is written by
    /// it. While the person writes there it stays theirs. What it came to is in [`Worlds::typed`].
    pub(crate) fn type_in_app(&mut self, app: &mut App, slug: &str, code: &str) {
        self.typed = Some(Ok(String::new()));
        if self.edited {
            return;
        }
        let path = app_codec::code_path(slug);
        self.arrive(app, BuiltInApp::Editor, &AiDoes::Write(path.clone()));
        if self.types_out(app, &path, code, true) {
            self.typed = None;
        }
    }

    /// `typeOut(path, text)`: `text` in the editor, a few letters at a time. Whether it is on its way, or there at once.
    fn types_out(&mut self, app: &App, path: &str, text: &str, shown_only: bool) -> bool {
        let a_second = f64::from(app.settings().world.typing);
        self.editor_path = Some(path.to_string());
        self.edited = false;
        self.taken_over = false;
        if a_second <= 0.0 || text.is_empty() {
            self.editor_text = text.to_string();
            return false;
        }
        let frame = TYPING_FRAME as f64;
        let letters = text.chars().count();
        let per_frame = (a_second * frame / 1000.0).max(letters as f64 / (MAX_TYPING_MS / frame));
        self.editor_text = String::new();
        self.typing = Some(Typing {
            path: path.to_string(),
            text: text.to_string(),
            per_frame: (per_frame as usize).max(1),
            shown: 0,
            next: i64::MIN,
            begun: false,
            shown_only,
        });
        true
    }

    /// An app's code saved from the editor is a new version of the app.
    fn write_app(&mut self, app: &App, slug: &str, text: &str, by: &str) -> Result<Written, String> {
        if by != YOU {
            return Err("an app's code changes through world_app change, not world_write".to_string());
        }
        let m = self.put_app(app, slug, text, None, by)?;
        self.editor_path = Some(app_codec::code_path(slug));
        self.editor_text = text.to_string();
        self.edited = false;
        Ok(Written::Done(format!("Saved {} as v{}.", m.title(), m.version)))
    }

    /// The text in its file, the log and the editor.
    fn put(&mut self, app: &mut App, path: &str, text: &str, by: &str) -> Result<String, String> {
        let w = self.open.clone().ok_or(NO_WORLD)?;
        let (safe, mounted) = self.may_write(path, by)?;
        match &mounted {
            Some((i, rel)) => self.disk.write(&format!("{}/{rel}", self.mounts[*i].dir()), text)?,
            None => self.disk.write_file(&w.id, &safe, text)?,
        }
        self.refresh(app);
        let here = self.editor_path.as_deref() == Some(safe.as_str());
        // Nothing of Ai's takes the place of what the person has typed and not saved.
        let shows = here || by == AI && !self.edited;
        if shows {
            self.editor_path = Some(safe.clone());
            self.editor_text = text.to_string();
            self.edited = false;
        }
        if by == AI {
            self.ai_saw.insert(safe.clone(), seen(text));
        } else {
            self.yours.insert(safe.clone());
        }
        let open = if shows || by != AI { Some(safe.clone()) } else { w.open.clone() };
        self.touch(app, World { open, ..w });
        let n = lines(text);
        let told = WorldEvent {
            path: Some(safe.clone()),
            ..event(self.now(), EventKind::Write, by, format!("Wrote {safe} ({n} lines)"))
        };
        self.log(app, told);
        let mut said = format!("Wrote {safe}: {n} lines.");
        if let Some(heard) = mounted.and_then(|(i, rel)| self.mounts[i].changed(app, &rel, by, false)) {
            self.line(LineKind::Note, heard.clone());
            said.push('\n');
            said.push_str(&heard);
        }
        Ok(said)
    }

    /// `newFile(path)`: an empty file of the person's, and its path to be opened. One that is there already stays as it is and is
    /// the one opened, which is said (B326).
    ///
    /// # Errors
    ///
    /// Why there is none.
    pub fn new_file(&mut self, app: &mut App, path: &str) -> Result<String, String> {
        let path = kotlin::trim(path);
        if let Some(there) = safe(path).filter(|safe| self.size_of(safe).is_some()) {
            app.note(format!("{there} is there already, so it is opened as it is."));
            return Ok(there);
        }
        self.write(app, path, "", YOU).map(|_| path.to_string())
    }

    /// Whether Ai is typing into the editor, which is read only until it ends.
    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// Ai's typing taken as far as `now` has it. Whether anything drawn changed.
    pub fn type_on(&mut self, app: &mut App, now: i64) -> bool {
        let over = self.taken_over;
        let Some(t) = &mut self.typing else { return false };
        if !t.begun {
            t.begun = true;
            t.next = now;
        }
        if now < t.next && !over {
            return false;
        }
        // A window that slept catches up, and then goes on at the same pace.
        let frames = (now - t.next).max(0) / TYPING_FRAME + 1;
        t.next += frames * TYPING_FRAME;
        let frames = usize::try_from(frames).unwrap_or(usize::MAX);
        let more = t.text[t.shown..].char_indices().nth(frames.saturating_mul(t.per_frame)).map(|(at, _)| at);
        match more.filter(|_| !over) {
            Some(more) => {
                t.shown += more;
                self.editor_text = t.text[..t.shown].to_string();
            }
            None => self.finish_typing(app),
        }
        true
    }

    /// When Ai's typing next wants to go on.
    pub fn types_at(&self) -> Option<i64> {
        self.typing.as_ref().map(|t| t.next)
    }

    fn finish_typing(&mut self, app: &mut App) {
        if let Some(t) = self.typing.take() {
            if t.shown_only {
                (self.editor_text, self.edited) = (t.text, false);
                self.typed = Some(Ok(String::new()));
                return;
            }
            self.typed = Some(self.put(app, &t.path, &t.text, AI));
            // What the person took over is theirs from here, Ai's text and all.
            if self.taken_over {
                self.yours.insert(t.path);
            }
        }
    }

    /// `takeOver()`: the editor is the person's: Ai's typing ends at once, and the file is theirs until it reads it again.
    pub fn take_over(&mut self, app: &mut App) {
        self.taken_over = true;
        self.finish_typing(app);
        if let Some(path) = &self.editor_path {
            self.ai_saw.remove(path);
        }
    }

    /// `skip()`: Ai's typing ends at once, and its avatar goes straight to where it is going. Ai is not stopped.
    pub fn skip(&mut self, app: &mut App) {
        self.finish_typing(app);
        self.desk.avatar.skip();
    }

    /// `personEdited(text)`: the file is the person's until Ai reads it again.
    pub fn person_edited(&mut self, text: String) {
        if self.is_typing() || self.read_only().is_some() {
            return;
        }
        self.editor_text = text;
        self.edited = true;
        self.yours.extend(self.editor_path.clone());
    }

    /// `saveEditor()`.
    pub fn save_editor(&mut self, app: &mut App) {
        self.keep_editor(app);
    }

    /// `keepEditor()`: what the person typed saved before another file takes its place (B324). Whether one may: not where it could
    /// not be saved, which is said.
    pub fn keep_editor(&mut self, app: &mut App) -> bool {
        let Some(path) = self.editor_path.clone().filter(|_| self.edited && !self.is_typing()) else { return true };
        let text = self.editor_text.clone();
        let saved = self.write(app, &path, &text, YOU);
        self.refused = saved.is_err();
        let Err(why) = saved else { return true };
        let goes = |app: &mut App| on_worlds(app, |w, _| w.let_go());
        app.notes.say(Note::failed(format!("{path} was not saved: {why}")).with(LET_GO, goes));
        self.line(LineKind::Err, why);
        false
    }

    /// `delete(path, by)`.
    ///
    /// # Errors
    ///
    /// Why it was not.
    pub fn delete(&mut self, app: &mut App, path: &str, by: &str) -> Result<String, String> {
        let w = self.open.clone().ok_or("No world is open.")?;
        let safe = safe(path).ok_or_else(|| format!("\u{201c}{path}\u{201d} is not a path inside the world"))?;
        let mounted = self.mount_of(&safe).map(|(i, rel)| (i, rel.to_string()));
        if let Some((i, rel)) = &mounted {
            let m = &self.mounts[*i];
            if !m.writable(rel) {
                let prefix = m.prefix();
                return Err(format!("{prefix} holds the app's own files: {safe} is not one a world deletes."));
            }
            if let Some(why) = m.refuse(rel, by) {
                return Err(why);
            }
        }
        let place = match &mounted {
            Some((i, rel)) => format!("{}/{rel}", self.mounts[*i].dir()),
            None => WorldFiles::file(&w.id, &safe),
        };
        if self.disk.size(&place).is_none() {
            return Err(format!("There is no {safe}."));
        }
        if by == AI && self.edited && self.editor_path.as_deref() == Some(safe.as_str()) {
            return Err(format!("The person is editing {safe}: it stays."));
        }
        self.disk.remove(&place)?;
        self.refresh(app);
        if self.editor_path.as_deref() == Some(safe.as_str()) {
            self.show_file(self.files.first().cloned());
        }
        let told = event(self.now(), EventKind::Delete, by, format!("Deleted {safe}"));
        self.log(app, WorldEvent { path: Some(safe.clone()), ..told });
        let heard = mounted.and_then(|(i, rel)| self.mounts[i].changed(app, &rel, by, true));
        Ok(format!("Deleted {safe}.{}", heard.map(|h| format!("\n{h}")).unwrap_or_default()))
    }

    /// `rename(path, to)`.
    ///
    /// # Errors
    ///
    /// Why it was not.
    pub fn rename(&mut self, app: &mut App, path: &str, to: &str) -> Result<String, String> {
        let w = self.open.clone().ok_or("No world is open.")?;
        let from = safe(path).ok_or_else(|| format!("\u{201c}{path}\u{201d} is not a path inside the world"))?;
        let dest = safe(to).ok_or_else(|| {
            format!("\u{201c}{to}\u{201d} is not a path inside the world: relative, plain letters, no ..")
        })?;
        Self::nameable(&dest)?;
        if self.files.contains(&dest) || !self.disk.is_none(&WorldFiles::file(&w.id, &dest)) {
            return Err(format!("There is a {dest} already."));
        }
        if self.mount_of(&from).is_some() || self.mount_of(&dest).is_some() {
            return Err("The app's own files keep their names.".to_string());
        }
        let (here, there) = (WorldFiles::file(&w.id, &from), WorldFiles::file(&w.id, &dest));
        if self.disk.size(&here).is_none() {
            return Err(format!("There is no {from}."));
        }
        self.disk.renamed(&here, &there)?;
        self.refresh(app);
        if self.editor_path.as_deref() == Some(from.as_str()) {
            let kept = self.edited.then(|| self.editor_text.clone());
            self.show_file(Some(dest.clone()));
            // What was typed and not yet saved goes with the file.
            if let Some(text) = kept {
                self.person_edited(text);
            }
        }
        let told = event(self.now(), EventKind::Write, YOU, format!("Renamed {from} to {dest}"));
        self.log(app, WorldEvent { path: Some(dest.clone()), ..told });
        Ok(format!("Renamed {from} to {dest}."))
    }

    // ---- Boards ----

    /// `pin(shown, source, by, tab)`: a board with an id that is there takes its place; a new one a free slot.
    pub fn pin(&mut self, app: &mut App, shown: &[Shown], source: Option<&str>, by: &str, tab: bool) -> Vec<Board> {
        let Some(mut w) = self.open.clone() else { return Vec::new() };
        let mut placed: Vec<Board> = Vec::new();
        for s in shown {
            let now = self.now();
            let stamp = base36(now.unsigned_abs());
            let tail = &stamp[stamp.len().saturating_sub(4)..];
            let id = s.id.clone().unwrap_or_else(|| format!("b{}-{tail}", w.boards.len() + 1));
            let old = w.board(&id);
            let (x, y) = old.map_or_else(|| world::free(&w.boards), |o| (o.x, o.y));
            let b = Board {
                title: s.title.clone(),
                kind: s.kind.serial_name().to_string(),
                payload: s.payload.clone(),
                x,
                y,
                w: old.map_or(world::WIDTH, |o| o.w),
                h: old.map_or(world::HEIGHT, |o| o.h),
                source: source.map(str::to_string),
                updated: now,
                note: s.note.clone(),
                id: id.clone(),
            };
            w = w.put(&b);
            let over = w.boards.len().saturating_sub(MAX_BOARDS);
            w.boards.drain(..over);
            let told = event(now, EventKind::Show, by, format!("Pinned \u{201c}{}\u{201d}", b.title));
            self.log(app, WorldEvent { board: Some(id), ..told });
            placed.push(b);
        }
        if let Some(last) = placed.last() {
            self.selected_board = Some(last.id.clone());
            self.touch(app, w);
            if tab {
                let group = format!("{}@{}", source.unwrap_or("show"), self.now());
                self.showed(app, &placed, by, &group);
            }
        }
        placed
    }

    /// `putBoard(…)`: a board put straight up (`world_show`).
    ///
    /// # Errors
    ///
    /// What its body did not say right.
    pub fn put_board(
        &mut self,
        app: &mut App,
        asked: &Shown,
        kind: &str,
        by: &str,
        tab: bool,
    ) -> Result<Board, String> {
        if self.open.is_none() {
            return Err(NO_WORLD.to_string());
        }
        let (kind, payload) = world_show::parse(kind, &asked.payload).map_err(|e| match e {
            Unread::Said(words) => words,
            Unread::Json => "the board is not JSON".to_string(),
        })?;
        let plain = |id: &str| -> String {
            id.chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_')).take(40).collect()
        };
        let id = asked.id.as_deref().map(plain).filter(|id| !id.is_empty());
        let title = if asked.title.is_empty() { kind.serial_name().to_string() } else { asked.title.clone() };
        let shown = Shown { id, title, kind, payload, note: asked.note.clone() };
        self.pin(app, &[shown], None, by, tab).pop().ok_or_else(|| NO_WORLD.to_string())
    }

    /// `removeBoard(id, by)`.
    ///
    /// # Errors
    ///
    /// There is none of that name.
    pub fn remove_board(&mut self, app: &App, id: &str, by: &str) -> Result<String, String> {
        let w = self.open.clone().ok_or("No world is open.")?;
        if w.board(id).is_none() {
            return Err(format!("There is no board {id}."));
        }
        self.touch(app, w.without(id));
        let told = event(self.now(), EventKind::Unshow, by, format!("Took down {id}"));
        self.log(app, WorldEvent { board: Some(id.to_string()), ..told });
        Ok(format!("Took down {id}."))
    }

    // ---- Keeping it ----

    /// The terminal's lines let go of: what comes after them are others, wherever they stand.
    pub fn clear_terminal(&mut self) {
        self.forgotten += self.terminal.len() as u64;
        self.terminal = Vec::new();
    }

    /// Every line the Terminal was given, those it let go of too.
    pub fn printed(&self) -> usize {
        usize::try_from(self.forgotten).unwrap_or(usize::MAX).saturating_add(self.terminal.len())
    }

    /// A line in the terminal.
    pub fn line(&mut self, kind: LineKind, text: impl Into<String>) {
        self.terminal.push(TermLine::new(kind, text));
        let over = self.terminal.len().saturating_sub(MAX_TERMINAL);
        self.terminal.drain(..over);
        self.forgotten += over as u64;
    }

    fn touch(&mut self, app: &App, w: World) {
        let next = World { updated: self.now(), ..w };
        self.list.retain(|x| x.id != next.id);
        self.list.insert(0, next.clone());
        let saved = self.disk.save(&next);
        if saved.is_ok() {
            self.owed.remove(&next.id);
        } else {
            self.owed.insert(next.id.clone());
        }
        self.open = Some(next);
        self.tell(app, saved);
    }

    /// The worlds whose last change the disk refused written as they stand here; whether it took them all.
    fn keeps_refused(&mut self) -> bool {
        for id in std::mem::take(&mut self.owed) {
            // One that is gone meanwhile is not made again.
            let Some(w) = self.list.iter().find(|w| w.id == id) else { continue };
            if self.disk.save(w).is_err() {
                self.owed.insert(id);
            }
        }
        self.owed.is_empty()
    }

    /// What was not kept is said, once a kind of trouble.
    fn tell(&mut self, _app: &App, kept: Result<(), String>) {
        if let Err(why) = kept {
            let said = format!("The world was not kept: {why}");
            if !self.unsaid.contains(&said) {
                self.unsaid.push(said);
            }
        }
    }

    fn log(&mut self, app: &App, e: WorldEvent) {
        let Some(id) = self.open.as_ref().map(|w| w.id.clone()) else { return };
        let kept = self.disk.append_log(&id, &e);
        self.activity.push(e);
        let over = self.activity.len().saturating_sub(MAX_ACTIVITY);
        self.activity.drain(..over);
        self.tell(app, kept);
    }

    /// `seed(…)`: a world put on screen at once, as the studio's photographs have it. No typing, no runs.
    pub fn seed(
        &mut self,
        app: &App,
        w: World,
        files: &[(&str, &str)],
        terminal: Vec<TermLine>,
        events: Vec<WorldEvent>,
        editor: Option<&str>,
    ) {
        let written = files.iter().try_for_each(|(path, text)| self.disk.write_file(&w.id, path, text));
        let kept = written.and_then(|()| self.disk.save(&w));
        self.tell(app, kept);
        self.list.retain(|x| x.id != w.id);
        self.list.insert(0, w.clone());
        let id = w.id.clone();
        self.open = Some(w);
        self.refresh(app);
        self.terminal = terminal;
        self.activity = events;
        self.show_file(editor.map(str::to_string));
        self.apps.load(self.disk.root(), &id, (self.clock)());
        self.load_desk(app, &id);
    }

    /// The world's scope in the bar's words (`scopeWords`): `deck: Paper`.
    pub fn scope_words(&self, app: &App) -> Option<String> {
        let scope = self.open.as_ref()?.scope.as_deref()?;
        if let Some(deck) = scope.strip_prefix(SCOPE_DECK) {
            let mine = app.builder.deck_id.as_deref() == Some(deck);
            return Some(format!("deck: {}", if mine { app.builder.name.as_str() } else { "a deck" }));
        }
        scope.starts_with(world::SCOPE_WEB).then(|| "web".to_string())
    }

    /// What the app's own folders let a script read.
    fn mounted(&self, app: &App) -> Vec<Mounted> {
        let of = |m: &dyn WorldMount| Mounted {
            prefix: m.prefix().to_string(),
            dir: m.dir(),
            listed: m.listed(app).into_iter().filter(|rel| m.readable(rel)).collect(),
        };
        self.mounts.iter().map(AsRef::as_ref).map(of).collect()
    }

    /// The app as the open world's code reads it (`hostIn`).
    pub(crate) fn host_now(&mut self, app: &mut App) -> Host {
        if let Some(host) = &self.host {
            return Host::clone(host);
        }
        let files = self.open.as_ref().map(|w| WorldFiles::files_folder(&w.id));
        let mounts = self.mounted(app);
        let known = self.library.ready.then(|| std::sync::Arc::clone(&self.library.catalog));
        snapshot::take(app, &mut self.pool, Reaches { files, mounts, known }, self.kept_lists)
    }
}
