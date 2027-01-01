//! `08 World` (`WorldPage.kt`, `desk/WorldDeskPage.kt`, `docs/world/DESKTOP.md`): Ai's own small computer. A desktop with icons,
//! a taskbar and windows that open one at a time, Ai moving about it; on a phone, one app at a time over a dock. Its worlds,
//! their files, their runs and the desktop itself are [`Worlds`]', which outlives the page; what is here is how they are
//! drawn, and what a hand and a key do.
//!
//! Every press the page is handed is [`hands`]', and everything that moves a window is a [`DeskOp`]. A page at rest asks for no
//! frame but the taskbar's clock, one a minute.

mod aloud;
mod app_hands;
mod app_window;
mod apps;
mod avatar;
pub(crate) use avatar::wears;
pub(crate) use phone::face_home;
pub mod boards;
mod browser;
mod desktop;
mod editor;
mod files;
mod hands;
mod icons;
mod launcher;
mod lazy;
mod library;
mod marks;
pub mod pages;
mod phone;
mod studies;
mod study_own;
mod tabs;
mod taskbar;
mod terminal;
mod thoughts;
mod view;
mod windows;
mod words;

use std::cell::Cell;
use std::collections::HashMap;

use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::input::desk_shortcuts::{DeskAction, DeskContext};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::avatar_status;
use neue_core::world::desk::avatar_target::Anchor;
use neue_core::world::desk::browser_tabs::Opening;
use neue_core::world::desk::desk_model::{DeskOp, Direction};
use neue_core::world::desk::geometry::DeskRect;
use neue_core::world::desk::world_address::{self, WorldAddress};
use neue_core::world::desk::world_notices::WorldNotices;
use neue_core::world::world::{SCOPE_DECK, YOU};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

pub use editor::{language_of, summary as editor_summary};
pub use files::{TreeRow, rows as files_rows, tree};
pub use launcher::{Found, Opens, delete as ask_delete, found, new_file as ask_new_file, rename as ask_rename};
pub use library::size_words;
pub use phone::on_screen;
pub use taskbar::{cells as taskbar_cells, clock_words, run_words};
pub use terminal::summary as terminal_summary;

use super::effects::{self, Program};
use crate::desk::{Input, Outcome, Wheel};
use crate::effects::Tab;
use crate::fingers::FingerPhase;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{App, Bar, Command, Drawn, Field, Menu, More, Note, Page, PageId, Room, Row, WALL, keys};
use crate::world::desk::STRIP_AFTER_MS;
use crate::world::{Worlds, on_worlds, reading};
use hands::{Hands, Place};
use view::View;

/// The page's own box, whose corner everything on it is measured from.
const PAGE: &str = "world:page";
const DESKTOP: &str = "world:desktop";
const ICON: &str = "world:icon:";
const NEW: &str = "world:new";
const WHAT: &str = "world:what";
const SUGGEST: &str = "world:suggest:";
const WINDOW: &str = "world:win:";
const TITLE: &str = "world:title:";
/// An edge of a window: its name, a colon, and the app.
const EDGE: &str = "world:edge:";
const MINIMISE: &str = "world:minimise:";
const MAXIMISE: &str = "world:maximise:";
const CLOSE: &str = "world:close:";
const APPS: &str = "world:apps";
const CELL: &str = "world:cell:";
const RAN: &str = "world:ran";
const STOP: &str = "world:stop";
const NOTICES: &str = "world:notices";
const AI_CELL: &str = "world:ai";
/// Where Ai stands when it is at home.
const HOME: &str = "world:home";
const FOLLOW: &str = "world:follow";
const SKIP: &str = "world:skip";
/// Asks what the field named after it says.
const ASK: &str = "world:asks:";
const VEIL: &str = "world:veil";
const ALL_WORLDS: &str = "world:worlds:all";
/// Opens an app: which list it stands in, a colon, and its key.
const OPEN: &str = "world:open:";
/// Opens a world, by its id.
const SHOW: &str = "world:show:";
const FOUND: &str = "world:found:";
const SETTINGS: &str = "world:settings";
const WALKED: &str = "world:walked:";
const TOAST: &str = "world:toast";
/// A card on a board, by its passcode, which a press opens large.
const CARD: &str = "world:card:";
/// What a notice offers: where it stands, a colon, and its number.
const NAMED: &str = "world:notice:";
const CLEAR: &str = "world:tray:clear";
const DOCK: &str = "world:dock:";
/// A row of the phone's switcher, and what closes it.
const ROW: &str = "world:row:";
const LEAVE: &str = "world:leave:";
const AVATAR: &str = crate::ai::face::IN_THE_WORLD;
const FILE: &str = "world:file:";
const NEW_FILE: &str = "world:files:new";
const RUN: &str = "world:editor:run";
const SAVE: &str = "world:editor:save";
const LETS_GO: &str = "world:editor:let-go";
const TAKE_OVER: &str = "world:editor:take";
const AS_PAGE: &str = "world:editor:page";
const EDITED_FILES: &str = "world:editor:files";
const CLEAR_LINES: &str = "world:terminal:clear";
/// The Terminal's last line.
const LINE_HERE: &str = "world:line";
/// The bar's picker of worlds, and its New world.
const PICK: &str = "world:bar:worlds";
const BAR_NEW: &str = "world:bar:new";

// The fields.
const SEARCH: &str = "world:field:search";
const PLATE_ASK: &str = "world:field:plate";
const ASK_FIELD: &str = "world:field:ask";
const CODE: &str = "world:field:code";
const PROMPT: &str = "world:field:prompt";

/// What stands on the page while its worlds are read from a slow disk.
const READING: &str = "Reading your worlds\u{2026}";

/// What the page is asked to open with to make a world.
const ASK_NEW: &str = "new";
/// Under this many dp the bar's words take less room (`narrow`).
const NARROW: f32 = 1500.0;
const MINUTE: i64 = 60_000;
/// The breath is stepped this often, ms.
const BREATH_STEP: i64 = 50;

/// The page.
#[allow(clippy::struct_excessive_bools)] // What it is doing, each read alone.
pub(super) struct World {
    /// It is the page on show.
    on: bool,
    /// The worlds are still read, and what the page is asked to open with once they are; empty for nothing.
    waits: Option<String>,
    /// How far the window's clock is ahead of the wall's.
    ahead: Option<i64>,
    /// The wall's clock when it was last looked at.
    seen: i64,
    hands: Hands,
    /// The field that has the keys.
    writing: Option<Writing>,
    /// How far whoever listens has been told.
    told: aloud::Told,
    /// The window a key brought to the front, or put away: the keys go into it, or to its icon, once it is laid out (B1616).
    wants: Option<String>,
    /// What each field but the editor's says.
    drafts: HashMap<&'static str, String>,
    /// The launcher shows every world.
    all_worlds: bool,
    /// The launcher was open when the page was last looked at.
    launching: bool,
    /// The windows that were drawn.
    framed: Vec<String>,
    /// How far the ring is breathed out, how long it has breathed, and when it was last stepped.
    breath: f32,
    breathed: i64,
    stepped: Option<i64>,
    /// Whether the Terminal keeps up with its last line, and Thoughts with what is said last.
    lines: thoughts::FollowEnd,
    said: thoughts::FollowEnd,
    /// What the Browser holds of its own.
    surf: browser::Surf,
    /// What Thoughts holds while it is open.
    stream: thoughts::Stream,
    /// How many lines the editor held when Ai's typing was last kept in view.
    typed: usize,
    /// The caret is to be brought into view.
    chase: bool,
    /// The editor as it was last laid out, for where it is to be next; none while it is not.
    code_stood: Option<CodeStood>,
    /// How wide the editor's last line is, in pixels: where Ai's own caret stands.
    caret: Cell<i32>,
    /// How wide a long text of the editor's is, with which text that was.
    code_wide: Cell<(u64, i32)>,
    /// What the widgets of the apps Ai made hold.
    held: app_hands::Held,
    /// The pictures of the world's boards.
    pictures: boards::Pictures,
    /// How tall the rows of the long lists are.
    lazy: lazy::Lazy,
    /// What the Effects window holds.
    effects: Program,
    /// The form of Instruments.
    study: studies::Study,
    /// The document of the Library's whose contents stand over it, by its path.
    contents: Option<String>,
    /// The row of the document open that is to be brought to its top.
    goes_to: Option<usize>,
    /// The Terminal's last line within its words' box, in pixels: how wide it is, its top and its bottom.
    line: Cell<(f32, f32, f32)>,
}

impl Default for World {
    fn default() -> Self {
        World {
            on: false,
            waits: None,
            ahead: None,
            seen: 0,
            hands: Hands::default(),
            writing: None,
            told: aloud::Told::default(),
            wants: None,
            drafts: HashMap::new(),
            all_worlds: false,
            launching: false,
            framed: Vec::new(),
            breath: 0.0,
            breathed: 0,
            stepped: None,
            lines: thoughts::FollowEnd::from_end(),
            said: thoughts::FollowEnd::default(),
            surf: browser::Surf::default(),
            stream: thoughts::Stream::default(),
            typed: 0,
            chase: false,
            code_stood: None,
            caret: Cell::new(0),
            code_wide: Cell::new((0, 0)),
            held: app_hands::Held::default(),
            pictures: boards::Pictures::default(),
            lazy: lazy::Lazy::default(),
            effects: Program::default(),
            study: studies::Study::default(),
            contents: None,
            goes_to: None,
            line: Cell::new((0.0, 0.0, 0.0)),
        }
    }
}

/// `newWorld`: about the builder's deck when one is open.
fn new_world(app: &mut App) {
    on_worlds(app, |w, app| make_new(app, w));
}

fn make_new(app: &mut App, w: &mut Worlds) {
    let deck = app.builder.deck_id.clone();
    let title = match deck {
        Some(_) => format!("{} study", app.builder.name),
        None => format!("World {}", w.list.len() + 1),
    };
    w.create(app, &title, deck.map(|deck| format!("{SCOPE_DECK}{deck}")), YOU);
}

/// `toggleFollow`.
fn toggle_follow(app: &mut App) {
    let on = !app.settings().world.follow;
    app.update_settings(|s| s.world.follow = on);
    app.notes.say(Note::new(if on {
        "Following Ai: its window comes forward as it arrives"
    } else {
        "The desktop stays where you leave it"
    }));
}

/// `pin(key, on)`: to this device's taskbar, or off it.
fn pin(app: &mut App, key: &str, on: bool) {
    app.update_settings(|s| {
        let there = s.world.pinned.iter().any(|k| k == key);
        if on && !there {
            s.world.pinned.push(key.to_string());
        } else if !on {
            s.world.pinned.retain(|k| k != key);
        }
    });
    on_worlds(app, |_, _| {});
}

fn thoughts(app: &mut App) {
    on_worlds(app, |w, _| w.desk.open(&BuiltInApp::Thoughts.app()));
}

/// `worldMenu`: the worlds, the last changed first, and New world.
fn world_menu(w: &Worlds) -> Vec<Row> {
    let mut rows = Vec::new();
    if w.list.is_empty() {
        rows.push(Row::new("none", "No worlds yet", |_: &mut App| {}));
    }
    for world in &w.list {
        let id = world.id.clone();
        let open = w.open.as_ref().is_some_and(|o| o.id == id);
        let opens = move |app: &mut App| {
            on_worlds(app, |w, app| w.open_world(app, &id));
        };
        rows.push(
            Row::new(world.id.clone(), world.title.clone(), opens)
                .hint(format!("{} pages", world.boards.len()))
                .unless(open, "Open now"),
        );
    }
    rows.push(Row::new("new", "New world", new_world).hint("Alt N").apart(true));
    rows
}

/// The app an `Alt` number names (`appKey`).
fn app_of(action: DeskAction) -> Option<BuiltInApp> {
    BuiltInApp::ENTRIES.into_iter().find(|app| view::key_of(*app) == action)
}

/// `Ctrl 1` to `Ctrl 9`'s tab, 1 to 9 (`tabNumber`).
fn tab_of(action: DeskAction) -> Option<i32> {
    const TABS: [DeskAction; 9] = [
        DeskAction::WorldTab1,
        DeskAction::WorldTab2,
        DeskAction::WorldTab3,
        DeskAction::WorldTab4,
        DeskAction::WorldTab5,
        DeskAction::WorldTab6,
        DeskAction::WorldTab7,
        DeskAction::WorldTab8,
        DeskAction::WorldTab9,
    ];
    TABS.into_iter().zip(1..).find(|(tab, _)| *tab == action).map(|(_, n)| n)
}

/// Where the keys go as the window of `key` comes to the front by a key: the line the Terminal is typed in, else the first control past
/// the window's own bar. One that is put away, and none left, has them on its icon.
fn goes_into(drawn: &Drawn<'_>, key: &str, front: bool) -> Option<(String, bool)> {
    let presses = drawn.placed.presses();
    let icon = || {
        presses.iter().find(|(press, _)| press.name == format!("{ICON}{key}")).map(|_| (format!("{ICON}{key}"), false))
    };
    if !front {
        return icon();
    }
    let window = presses.iter().position(|(press, _)| press.name == format!("{WINDOW}{key}"))?;
    let (_, room) = presses[window];
    let bar = drawn.placed.whole(&format!("world:bar:{key}")).map_or(room[1], |bar| bar[3]);
    let held = presses[window + 1..].iter().filter(|(press, at)| {
        let inside = at[0] >= room[0] && at[2] <= room[2] && at[1] >= bar - 1.0 && at[3] <= room[3];
        inside && !press.holds() && !press.off && !press.dragged && !press.hands
    });
    let held: Vec<(&str, bool)> = held.map(|(press, _)| (press.name.as_str(), press.text)).collect();
    let line = held.iter().find(|(name, _)| *name == PROMPT).or(held.first());
    line.map(|(name, text)| ((*name).to_string(), *text))
}

/// `runWorld`: the World's own actions, from its keys, the palette and the menus alike; `held` while the key that walks the
/// windows is still down. Whether it was one of them.
fn act(app: &mut App, w: &mut Worlds, action: DeskAction, held: bool) -> bool {
    let front = w.desk.desk.front.clone();
    let in_browser = front.as_deref() == Some(BuiltInApp::Browser.id());
    let now = w.now();
    let snap = |w: &mut Worlds, direction: Direction| {
        if let Some(front) = &front {
            w.snap(front, direction);
        }
    };
    let tabs = w.desk.desk.tabs.clone();
    let on_tabs = |w: &mut Worlds, next| w.desk.apply(&DeskOp::Tabs(next));
    if let Some(to) = app_of(action) {
        w.desk.toggle(&to.app());
        return true;
    }
    if let Some(n) = tab_of(action) {
        w.desk.touched();
        w.browser.overview = false;
        on_tabs(w, tabs.jump(n));
        if !in_browser {
            w.desk.open(&BuiltInApp::Browser.app());
        }
        return true;
    }
    let before = w.desk.last_input;
    let broken = w.desk.recede_broken;
    w.desk.touched();
    match action {
        DeskAction::WorldRun => match w.run_blocked() {
            Some(why) => app.note(why),
            None => w.run_editor(app),
        },
        DeskAction::WorldStop => w.stop(),
        DeskAction::WorldFollow => toggle_follow(app),
        DeskAction::WorldSkip => w.skip(app),
        DeskAction::WorldLauncher => {
            w.desk.phone_switcher = false;
            w.desk.launcher_open = !w.desk.launcher_open;
        }
        DeskAction::WorldNextWindow => w.desk.cycle(true, held),
        DeskAction::WorldPreviousWindow => w.desk.cycle(false, held),
        DeskAction::WorldClose => match (&tabs.selected, &front) {
            (Some(tab), _) if in_browser => on_tabs(w, tabs.close(tab)),
            (_, Some(front)) => w.desk.close(front),
            _ => {}
        },
        DeskAction::WorldMinimise => front.iter().for_each(|front| w.desk.apply(&DeskOp::Minimise(front.clone()))),
        DeskAction::WorldSnapUp => snap(w, Direction::Up),
        DeskAction::WorldSnapLeft => snap(w, Direction::Left),
        DeskAction::WorldSnapRight => snap(w, Direction::Right),
        DeskAction::WorldSnapDown => snap(w, Direction::Down),
        DeskAction::WorldTabNew => {
            let how = Opening { at: now, by: YOU, turn: 0, select: true, group: None };
            on_tabs(w, tabs.open(world_address::HOME, &how));
            w.desk.open(&BuiltInApp::Browser.app());
        }
        DeskAction::WorldTabNext if in_browser => on_tabs(w, tabs.step(1)),
        DeskAction::WorldTabPrevious if in_browser => on_tabs(w, tabs.step(-1)),
        DeskAction::WorldTabBack | DeskAction::WorldTabForward if in_browser => {
            let back = action == DeskAction::WorldTabBack;
            if let Some(tab) = &tabs.selected {
                on_tabs(w, if back { tabs.back(tab) } else { tabs.forward(tab) });
            }
        }
        DeskAction::WorldTabAddress if in_browser => w.browser.address_asked = true,
        DeskAction::WorldTabAddress
        | DeskAction::WorldTabNext
        | DeskAction::WorldTabPrevious
        | DeskAction::WorldTabBack
        | DeskAction::WorldTabForward => {}
        _ => {
            (w.desk.last_input, w.desk.recede_broken) = (before, broken);
            return false;
        }
    }
    true
}

/// Whether anything of the desktop's own is over it for Esc to close (`dismissWorld`): never a window.
fn dismissable(w: &Worlds) -> bool {
    let d = &w.desk;
    d.switching.is_some() || d.launcher_open || d.phone_switcher || d.tray_open || d.notices.toast.is_some()
}

fn dismiss(w: &mut Worlds) {
    let d = &mut w.desk;
    if d.switching.take().is_some() {
    } else if d.launcher_open {
        d.launcher_open = false;
    } else if d.phone_switcher {
        d.phone_switcher = false;
    } else if d.tray_open {
        d.tray_open = false;
    } else {
        d.notices = d.notices.dismiss();
    }
}

impl World {
    /// The field that has the keys, the desktop's or a program's.
    fn written(&self) -> Option<&Writing> {
        self.writing.as_ref().or(self.effects.writing.as_ref())
    }

    /// Something is asked while the worlds are still read: a new one is made once they are, and nothing else is here to be asked of.
    fn asked_early(&mut self, new: bool) -> Outcome {
        if new {
            self.waits = Some(ASK_NEW.into());
        }
        Outcome::default()
    }

    /// The page with the worlds beside it, then what follows from either.
    fn with<R>(&mut self, app: &mut App, change: impl FnOnce(&mut World, &mut App, &mut Worlds) -> R) -> R {
        // One that is opened while something is written leaves the keys there. An empty line is nothing written: the Terminal's has
        // the keys as it opens. And the launcher's search has done its work by then.
        let own = self.writing.as_ref().is_some_and(|w| w.name != SEARCH && !w.field.text().is_empty());
        let typing = own || crate::ai::hands::field(app).is_some();
        let done = on_worlds(app, |w, app| {
            let before = w.desk.desk.front.clone();
            let done = change(self, app, w);
            self.follows(app, w);
            let now = &w.desk.desk.front;
            if app.by_key && !typing && *now != before {
                self.wants = now.as_ref().or(before.as_ref()).cloned();
            }
            done
        });
        self.on = true;
        done
    }

    /// What the launcher's coming and going does to its fields.
    fn follows(&mut self, app: &mut App, w: &mut Worlds) -> bool {
        let launching = w.desk.launcher_open || app.builder.form.phone() && phone::launching(w);
        if launching == self.launching {
            return false;
        }
        self.launching = launching;
        self.drafts.remove(SEARCH);
        self.all_worlds = false;
        if launching && !app.builder.form.phone() {
            // The keys are in its search as it opens.
            self.write(app, w, Some(Writing::new(SEARCH, "", false)));
        } else if self.writes(SEARCH) || self.writes(ASK_FIELD) {
            self.writing = None;
        }
        true
    }

    fn writes(&self, name: &str) -> bool {
        self.writing.as_ref().is_some_and(|w| w.name == name)
    }

    /// The keys given to another field, or to none: the editor's text is saved as it lets go of them.
    fn write(&mut self, app: &mut App, w: &mut Worlds, next: Option<Writing>) {
        if self.writes(CODE) && next.as_ref().is_none_or(|n| n.name != CODE) {
            w.save_editor(app);
        }
        let left = self.writing.as_ref().filter(|was| next.as_ref().is_none_or(|n| n.name != was.name));
        if let Some(name) = left.map(|was| was.name.clone()).filter(|name| app_hands::is_field(name)) {
            self.commit_made(app, w, &name);
        }
        self.writing = next;
    }

    /// The keys put in the field called `name`, the caret at its end until the window puts it where the press was.
    fn begin(&mut self, app: &mut App, w: &mut Worlds, name: &str) -> bool {
        if self.writes(name) {
            // It has them, and what is typed in it stands: an address is kept nowhere else until it is gone to.
            return true;
        }
        let fields = [SEARCH, PLATE_ASK, ASK_FIELD, PROMPT, thoughts::ASK_HERE, tabs::FIND];
        let writing = if name == CODE {
            Some(Writing::new(name, &w.editor_text, true))
        } else if name == library::SEARCH {
            Some(Writing::new(name, &w.library.query, false))
        } else if app_hands::is_field(name) {
            self.begin_made(app, w, name)
        } else if name.starts_with(studies::FIELD) {
            self.begin_study(name)
        } else if name == browser::ADDRESS || name == pages::FILTER {
            self.begin_browser(w, name)
        } else {
            let kept = self.drafts.get(name).map_or("", String::as_str);
            fields.contains(&name).then(|| Writing::new(name, kept, false))
        };
        let Some(writing) = writing else { return false };
        self.write(app, w, Some(writing));
        true
    }

    /// What was asked in the field called `name`: with nobody to answer it, the words stay there.
    fn ask(&mut self, app: &mut App, w: &mut Worlds, name: &str) {
        let words = self.drafts.get(name).cloned().unwrap_or_default();
        if !kotlin::is_blank(&words) && Self::asks(app, w, &words, name != thoughts::ASK_HERE) {
            self.drafts.remove(name);
            if let Some(writing) = self.writing.as_mut().filter(|w| w.name == name) {
                writing.field = Field::new("");
            }
        }
    }

    /// `askAi`: `words` put to Ai, in a conversation of its own when it is `fresh`, which is read in Thoughts. Whether there
    /// was anybody to ask.
    fn asks(app: &mut App, w: &mut Worlds, words: &str, fresh: bool) -> bool {
        if !w.ask_ai(words, fresh) {
            asks(app);
            return false;
        }
        if fresh {
            w.desk.open(&BuiltInApp::Thoughts.app());
        }
        true
    }

    /// Typing, and the editing keys, in the field that has them. None when it was for none.
    fn typing(&mut self, app: &mut App, w: &mut Worlds, input: &Input<'_>) -> Option<bool> {
        let writing = self.writing.as_mut()?;
        let name = writing.name.clone();
        if name == PROMPT
            && let Input::Key(key @ ("enter" | "up" | "down" | "tab"), false, _, false)
            | Input::Again(key @ ("up" | "down"), false, _, false) = input
        {
            match *key {
                "enter" => {
                    let line = writing.field.text().to_string();
                    writing.field = Field::new("");
                    self.drafts.remove(PROMPT);
                    w.type_line(app, &line);
                }
                "tab" => terminal::complete(w, &mut writing.field),
                key => {
                    let back = if key == "up" { w.desk.history.up() } else { w.desk.history.down() };
                    if let Some(line) = back {
                        writing.field = Field::new(line);
                    }
                }
            }
            self.keep_draft();
            return Some(true);
        }
        if name == CODE && (w.is_typing() || w.read_only().is_some()) {
            // Ai has it, or it is only read: what is typed is nobody's.
            return Some(false);
        }
        let wrote = writing.takes(input);
        match wrote {
            Wrote::Nothing => return None,
            Wrote::Moved => {}
            Wrote::Changed if name == CODE => {
                let text = writing.field.text().to_string();
                w.person_edited(text);
            }
            Wrote::Changed if name == library::SEARCH => {
                let query = writing.field.text().to_string();
                w.library.search(app, &query);
            }
            Wrote::Done if name == library::SEARCH || name.starts_with(studies::FIELD) => {}
            Wrote::Done if name == pages::FILTER || name == tabs::FIND => {}
            Wrote::Changed | Wrote::Done if name == browser::ADDRESS || name == pages::FILTER => {
                self.wrote_browser(w, &name, matches!(wrote, Wrote::Done));
            }
            Wrote::Changed if name.starts_with(studies::FIELD) => self.wrote_study(&name),
            Wrote::Changed if app_hands::is_field(&name) => self.wrote_made(app, w, &name),
            Wrote::Done if app_hands::is_field(&name) => self.done_made(app, w, &name),
            Wrote::Changed => self.keep_draft(),
            Wrote::Done if name == SEARCH => {
                let query = self.drafts.get(SEARCH).cloned().unwrap_or_default();
                if let Some(first) = found(w, &query).first() {
                    w.desk.launcher_open = false;
                    launcher::open_found(app, w, first);
                }
            }
            Wrote::Done => self.ask(app, w, &name),
        }
        self.chase = true;
        Some(true)
    }

    /// What the field being written says, kept.
    fn keep_draft(&mut self) {
        let Some(writing) = &self.writing else { return };
        for name in [SEARCH, PLATE_ASK, ASK_FIELD, PROMPT, thoughts::ASK_HERE, tabs::FIND] {
            if writing.name == name {
                self.drafts.insert(name, writing.field.text().to_string());
            }
        }
    }

    /// `worldDeskKey`: with nothing in front and no field with the keys, the arrows walk the icons and Enter opens the one
    /// picked. Whether it was the desktop's.
    fn desk_key(&self, app: &App, w: &mut Worlds, input: &Input<'_>) -> bool {
        let (Input::Key(key, false, false, false) | Input::Again(key, false, false, false)) = *input else {
            return false;
        };
        if self.writing.is_some() || app.builder.form.phone() {
            return false;
        }
        desk_key(w, key)
    }

    /// Time passed: what the World does by itself. Whether anything drawn changed.
    fn tick(&mut self, app: &mut App, w: &mut Worlds, time: i64) -> bool {
        let (was, now) = (self.seen, w.now());
        let crossed = |at: i64| was < at && at <= now;
        let mut changed = w.type_on(app, now) | w.desk.arrived();
        let notices = w.desk.notices.tick(now);
        changed |= notices != w.desk.notices;
        w.desk.notices = notices;
        if w.desk.keeps_at().is_some_and(|at| at <= now) {
            w.desk.flush();
        }
        let step = if w.desk.turn_since > 0 { 1_000 } else { MINUTE };
        changed |= was.div_euclid(step) != now.div_euclid(step);
        changed |= w.runs().is_some_and(|(_, since)| (was - since).div_euclid(100) != (now - since).div_euclid(100));
        changed |= w.apps.became_busy(was, now);
        changed |= w.desk.switching.as_ref().is_some_and(|s| crossed(s.since + STRIP_AFTER_MS));
        changed |= self.rests(w);
        let avatar = &w.desk.avatar;
        changed |= avatar_status::expires(avatar.outcome.as_ref(), avatar.outcome_at).is_some_and(crossed);
        changed |= w.desk.avatar.tick(time, now);
        changed | self.breathe(app, w, time)
    }

    /// The ring's breath, a step of it: ticks for it come only while somebody is there, and it breathes on from where it held.
    fn breathe(&mut self, app: &App, w: &Worlds, time: i64) -> bool {
        let prefs = &app.settings().world;
        if w.desk.avatar.reduced || !avatar::breathes(w, (prefs.avatar, prefs.recede)) {
            (self.breath, self.breathed, self.stepped) = (0.0, 0, None);
            return false;
        }
        let last = *self.stepped.get_or_insert(time);
        if time - last < BREATH_STEP || !app.ambient.awake(time) {
            return false;
        }
        self.breathed += (time - last).min(2 * BREATH_STEP);
        self.stepped = Some(time);
        self.breath = avatar_status::breath(self.breathed);
        true
    }

    /// Where everything Ai may go to stands, and the desktop's own measure, from the page as laid out.
    fn measured(&mut self, app: &mut App, w: &mut Worlds, drawn: &Drawn<'_>) {
        let Some(place) = place(drawn) else { return };
        let d = place.density;
        let rect = |r: [f32; 4]| {
            let dp = |px: f32| f64::from(px / d);
            DeskRect::new(dp(r[0] - place.corner.0), dp(r[1] - place.corner.1), dp(r[2] - r[0]), dp(r[3] - r[1]))
        };
        let one = |name: &str| drawn.placed.targets(name).into_iter().find(|(n, _)| n == name).map(|(_, r)| r);
        let Some(page) = one(PAGE).map(rect) else { return };
        let avatar = &mut w.desk.avatar;
        avatar.bounds = Some(page);
        let phone = app.builder.form.phone();
        if phone {
            // Home is the face in the bar, over the page's right end.
            avatar.report(None, Anchor::Home, DeskRect::new(page.w - 78.0, -38.0, 28.0, 28.0), None);
            if let Some(cell) = drawn.placed.press_at(&format!("{DOCK}switch")).map(rect) {
                for app in w.desk.desk.windows.iter().map(|w| w.app.clone()) {
                    avatar.report(Some(&app), Anchor::Cell, cell, None);
                }
            }
        } else if let Some(home) = one(HOME) {
            avatar.report(None, Anchor::Home, rect(home), None);
        }
        for (press, r) in drawn.placed.presses() {
            let (app, anchor) = if let Some(app) = press.name.strip_prefix(ICON) {
                (app, Anchor::Icon)
            } else if let Some(app) = press.name.strip_prefix(CELL) {
                (app, Anchor::Cell)
            } else {
                continue;
            };
            avatar.report(Some(app), anchor, rect(r), None);
        }
        let mut framed = Vec::new();
        for (prefix, anchor) in [("world:bar:", Anchor::Title), ("world:body:", Anchor::Body)] {
            for (name, r) in drawn.placed.targets(prefix) {
                let app = &name[prefix.len()..];
                avatar.report(Some(app), anchor, rect(r), None);
                if anchor == Anchor::Body {
                    framed.push(app.to_string());
                }
                if anchor == Anchor::Body && phone {
                    // Its title is the window's bar; its top strip stands for it.
                    let strip = DeskRect { h: 32.0, ..rect(r) };
                    avatar.report(Some(app), Anchor::Title, strip, None);
                }
            }
        }
        Self::measured_tabs(avatar, drawn, rect);
        for (name, r) in drawn.placed.targets(app_window::WIDGET) {
            if let Some((app, id)) = name[app_window::WIDGET.len()..].split_once('|') {
                avatar.report(Some(app), Anchor::Widget, rect(r), Some(id));
            }
        }
        if framed.iter().any(|app| !self.framed.contains(app)) {
            self.held.read_decks(app);
        }
        let went: Vec<String> = self.framed.iter().filter(|app| !framed.contains(app)).cloned().collect();
        for gone in &went {
            avatar.targets.forget(gone);
            self.put_away(app, gone);
        }
        w.picked = w.picked.take().filter(|_| !went.iter().any(|app| app == BuiltInApp::Files.id()));
        self.framed = framed;
        if let Some(r) = one(CODE) {
            let line = 20.0 * d;
            let lines = w.editor_text.matches('\n').count() as f32;
            let (x, y) = (r[0] + self.caret.get() as f32, r[1] + lines * line);
            let caret = rect([x, y, x + 2.0 * d, y + line]);
            avatar.report(Some(BuiltInApp::Editor.id()), Anchor::Caret, caret, None);
        }
        if let Some(r) = one(LINE_HERE).filter(|r| r[3] > r[1]) {
            let (wide, top, foot) = self.line.get();
            let last = rect([r[0], r[1] + top, r[0] + wide, r[1] + foot]);
            avatar.report(Some(BuiltInApp::Terminal.id()), Anchor::Line, last, None);
        }
        if let Some(r) = one(DESKTOP) {
            let size = ((r[2] - r[0]).round() as i32, (r[3] - r[1]).round() as i32);
            w.desk.area = view::area(size, d, w.desk.apps.len());
        }
    }

    /// What the window of `gone` held of its own let go of, as the window is: put away, or the page turned from.
    fn put_away(&mut self, app: &mut App, gone: &str) {
        // A window put away and brought back is read from its top again.
        for list in lists_of(gone) {
            app.scrolls.remove(*list);
        }
        if gone == BuiltInApp::Instruments.id() {
            // A form put away is at its defaults when it is opened again.
            self.study = studies::Study::default();
        }
        if gone == BuiltInApp::Browser.id() {
            self.forget_browser();
        }
        if gone == BuiltInApp::Terminal.id() {
            self.drafts.remove(PROMPT);
        }
        if gone == BuiltInApp::Thoughts.id() {
            self.stream = thoughts::Stream::default();
            self.drafts.remove(thoughts::ASK_HERE);
        }
        if let Some(AppRef::Made(slug)) = AppRef::parse(gone) {
            app.scrolls.remove(&app_window::scroll(&slug));
            self.held.forget(&slug);
        }
    }

    /// Where Ai may go to in the Browser: its tabs, one of them, and the head of the page.
    fn measured_tabs(avatar: &mut crate::world::desk::Avatar, drawn: &Drawn<'_>, rect: impl Fn([f32; 4]) -> DeskRect) {
        let one = |name: &str| drawn.placed.targets(name).into_iter().find(|(n, _)| n == name).map(|(_, r)| r);
        let browser = Some(BuiltInApp::Browser.id());
        for (name, anchor) in [(tabs::STRIP, Anchor::Tabs), (pages::HEAD, Anchor::Head)] {
            if let Some(r) = one(name) {
                avatar.report(browser, anchor, rect(r), None);
            }
        }
        for (press, r) in drawn.placed.presses() {
            if let Some(id) = press.name.strip_prefix(tabs::TAB) {
                avatar.report(browser, Anchor::Tab, rect(r), Some(id));
            }
        }
    }

    /// Before the page is laid out: what [`World::scrolls`] would have it laid out again for, where how much there is says it
    /// already. The Terminal at its end goes on to its new one, as the editor does while Ai types into it, and a line the
    /// caret went to comes into view.
    fn goes_ahead(&mut self, app: &mut App, w: &Worlds) {
        let printed = (w.open.as_ref().map(|w| w.id.clone()), w.printed());
        self.lines.ahead(app, terminal::SCROLL, &printed);
        let Some(stood) = &mut self.code_stood else { return };
        let lines = w.editor_text.matches('\n').count() + 1;
        if w.is_typing() && lines != self.typed {
            app.scrolls.insert(editor::SCROLL.into(), THE_END);
            stood.ahead = true;
        } else if self.chase
            && let Some(writing) = self.writing.as_ref().filter(|w| w.name == CODE)
        {
            let grown = (lines as f32 - stood.lines as f32) * stood.line;
            let at = app.scrolled(editor::SCROLL) as f32;
            let to = in_sight(writing, at, (stood.most + grown).max(0.0), stood);
            stood.ahead |= scrolled_to(app, editor::SCROLL, at, to);
        }
    }

    /// The lists that follow their end: the Terminal's and Thoughts' while their reader is there, and the editor's while Ai types into it. The
    /// caret brought into view after a key. Whether any moved.
    fn scrolls(&mut self, app: &mut App, w: &Worlds, drawn: &Drawn<'_>) -> bool {
        // Counted with those it let go of: one that holds its most lines grows no more, and still has new ones.
        let printed = (w.open.as_ref().map(|w| w.id.clone()), w.printed());
        let mut moved = self.lines.keep(app, drawn, terminal::SCROLL, printed);
        let tail = self.tail(w);
        moved |= self.said.keep(app, drawn, thoughts::SCROLL, tail);
        let ahead = self.code_stood.take().is_some_and(|stood| stood.ahead);
        if let Some((at, most)) = drawn.placed.scroll(editor::SCROLL)
            && let Some(room) = drawn.placed.targets(editor::SCROLL).first().map(|(_, r)| r[3] - r[1])
        {
            let lines = w.editor_text.matches('\n').count() + 1;
            let line = 20.0 * drawn.density * app.text_scale();
            let edge = 10.0 * drawn.density;
            let stood = CodeStood { most: most as f32, lines, room, line, edge, ahead: false };
            if ahead {
                // It is where it was thought to be, or as near as there is of it.
                app.scrolls.insert(editor::SCROLL.into(), at as f32);
            }
            if w.is_typing() && lines != self.typed {
                self.typed = lines;
                moved |= scrolled_to(app, editor::SCROLL, at as f32, most as f32);
            }
            if std::mem::take(&mut self.chase)
                && let Some(writing) = self.writing.as_ref().filter(|w| w.name == CODE)
            {
                let to = in_sight(writing, at as f32, most as f32, &stood);
                moved |= scrolled_to(app, editor::SCROLL, at as f32, to);
            }
            self.code_stood = Some(stood);
        }
        moved
    }
}

/// Further down than any list goes: a box scrolled so far is laid out at its end.
const THE_END: f32 = 1e9;

/// The editor's text as it was laid out, in pixels.
struct CodeStood {
    /// How far down it goes, and of how many lines.
    most: f32,
    lines: usize,
    /// How much of it is seen at once, how high a line is, and the paper over the first and under the last.
    room: f32,
    line: f32,
    edge: f32,
    /// It was scrolled before it was laid out.
    ahead: bool,
}

/// Where the editor, `at` pixels down and going `most` at the most, is to be for its caret's line to be seen.
fn in_sight(writing: &Writing, at: f32, most: f32, code: &CodeStood) -> f32 {
    let above = writing.field.text()[..writing.field.caret().at].matches('\n').count() as f32;
    let top = above * code.line;
    at.min(top).max(top + code.line + 2.0 * code.edge - code.room).clamp(0.0, most)
}

/// The box called `list`, which stands `at` pixels down, put `to` pixels down. Whether that is another place, so that the page is
/// to be laid out again.
fn scrolled_to(app: &mut App, list: &str, at: f32, to: f32) -> bool {
    let moves = (to - at).abs() >= 1.0;
    if moves {
        app.scrolls.insert(list.into(), to);
    }
    moves
}

/// Says that the window was given nobody to ask.
fn asks(app: &mut App) {
    app.note(format!("{} cannot be asked from this window.", crate::pages::duel::ai_name(app)));
}

/// The keys only the desktop itself hears, with nothing in front: the arrows walk its icons, Enter opens the one picked. Whether
/// `key` was one of them.
pub fn desk_key(w: &mut Worlds, key: &str) -> bool {
    let desk = &mut w.desk;
    if desk.desk.front.is_some() || desk.launcher_open {
        return false;
    }
    let built_in = BuiltInApp::ENTRIES.into_iter().map(|app| app.id().to_string());
    let order: Vec<String> = built_in.chain(desk.apps.iter().map(|a| AppRef::Made(a.slug.clone()).key())).collect();
    let at = desk.selected_icon.as_ref().and_then(|picked| order.iter().position(|app| app == picked));
    match key {
        "down" | "right" => {
            let next = at.map_or(0, |at| (at + 1).min(order.len() - 1));
            desk.selected_icon = Some(order[next].clone());
        }
        "up" | "left" => {
            let next = at.map_or(0, |at| at.saturating_sub(1));
            desk.selected_icon = Some(order[next].clone());
        }
        "enter" => {
            let Some(app) = desk.selected_icon.as_deref().and_then(AppRef::parse) else { return false };
            desk.open(&app);
        }
        _ => return false,
    }
    true
}

/// The boxes a window's own lists scroll in.
fn lists_of(app: &str) -> &'static [&'static str] {
    match BuiltInApp::of(app) {
        Some(BuiltInApp::Files) => &[files::SCROLL],
        Some(BuiltInApp::Editor) => &[editor::SCROLL, editor::ACROSS, editor::LARGE],
        Some(BuiltInApp::Terminal) => &[terminal::SCROLL],
        Some(BuiltInApp::Effects) => &[effects::BODY],
        Some(BuiltInApp::Instruments) => &[studies::LIST, studies::FORM],
        Some(BuiltInApp::Browser) => browser::LISTS,
        Some(BuiltInApp::Thoughts) => &[thoughts::SCROLL],
        Some(BuiltInApp::Library) => &[library::SHELVES, library::PAGE, library::HITS, library::PARTS],
        _ => &[],
    }
}

/// Where the page's corner is in the window.
fn place(drawn: &Drawn<'_>) -> Option<Place> {
    let (_, r) = drawn.placed.targets(PAGE).into_iter().find(|(name, _)| name == PAGE)?;
    Some(Place { corner: (r[0], r[1]), density: drawn.density })
}

impl World {
    /// Whether something is typed on a phone lying down: the window's bar and the dock give up their room for it, since the soft
    /// keyboard leaves some 160 dp there and they are near a hundred (B1298).
    pub(super) fn typed_low(&self, app: &App) -> bool {
        parts::lying(app) && app.ime > 0 && self.written().is_some()
    }
}

impl Page for World {
    fn id(&self) -> PageId {
        PageId::World
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let Some(worlds) = app.held::<Worlds>() else {
            let words = if self.waits.is_some() { kit.label(READING, true) } else { Node::space() };
            return Node::stack((Bias::CENTER, Bias::CENTER), vec![words]).with(Modifier::FillMaxSize);
        };
        let view = View { kit, app, page: self, worlds };
        let page = if app.builder.form.phone() { view.phone_page(room) } else { view.desk(room) };
        page.outside(vec![Modifier::Width(room.width), Modifier::Height(room.height)]).named(PAGE)
    }

    /// `WorldBarItems`: the world's name, which opens the others, its scope, and New world.
    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        let narrow = ((room.left + room.width) as f32) / kit.density < NARROW;
        let items = Box::new(move |_: f32| {
            let worlds = app.held::<Worlds>();
            let title = worlds.and_then(|w| w.open.as_ref()).map_or("No world", |w| w.title.as_str());
            let most = kit.px(if narrow { 240.0 } else { 420.0 });
            let opens = ActionStyle { opens: true, ..ActionStyle::default() };
            let pick = Press::new(PICK).caption("Switch");
            let mut row =
                vec![kit.action(title, opens).outside(vec![Modifier::WidthIn(0, most), Modifier::Press(pick)])];
            row.extend(worlds.and_then(|w| w.scope_words(app)).map(|scope| kit.label(&scope, true)));
            row.push(Node::space().weighted(1.0, true));
            let tip = keys(DeskAction::WorldNew);
            let new = Press::new(BAR_NEW).tip("A new world: a folder of Ai's own", tip.as_deref());
            row.push(kit.action("New world", ActionStyle::default()).pressing(new));
            Node::row(kit.px(tokens().grid.gutter as f32), Bias::CENTER, row).with(Modifier::FillMaxWidth)
        });
        Bar::Own { edge: None, items, switches: true }
    }

    fn phone_bar(&self, kit: &Kit, app: &App, _room: f32) -> Option<Node> {
        let worlds = app.held::<Worlds>()?;
        Some(View { kit, app, page: self, worlds }.phone_title())
    }

    fn more(&self, app: &App, at: (f32, f32)) -> More {
        let first = app.held::<Worlds>().map(|w| phone::more(app, w, at)).unwrap_or_default();
        More { first, apart: true, ..More::default() }
    }

    fn commands(&self, app: &App, here: bool) -> Vec<Command> {
        let title = PageId::World.title();
        let goldfish = "Goldfish: how often the open deck reaches an end board";
        let mut rows = vec![
            Command::new(title, "New world", |app: &mut App| app.go(PageId::World, Some(ASK_NEW.into()))),
            Command::new(title, goldfish, |app: &mut App| effects::show(app, Tab::Goldfish)),
        ];
        if here {
            let follow = if app.settings().world.follow {
                "Stay put: stop following Ai"
            } else {
                "Follow Ai to the window it works in"
            };
            let own = [
                ("Run the file in the editor", DeskAction::WorldRun),
                ("Stop the run", DeskAction::WorldStop),
                (follow, DeskAction::WorldFollow),
                ("Skip ahead: Ai's typing and travel finish at once", DeskAction::WorldSkip),
                ("The launcher: apps and worlds", DeskAction::WorldLauncher),
                ("Files", DeskAction::WorldAppFiles),
                ("Editor", DeskAction::WorldAppEditor),
                ("Terminal", DeskAction::WorldAppTerminal),
                ("Browser", DeskAction::WorldAppBrowser),
                ("Thoughts", DeskAction::WorldAppThoughts),
                ("Instruments", DeskAction::WorldAppInstruments),
                ("Library: everything Ai knows", DeskAction::WorldAppLibrary),
                ("Effects: the written effects, and asking for more", DeskAction::WorldAppEffects),
                ("The next window", DeskAction::WorldNextWindow),
                ("Close the tab, else the window", DeskAction::WorldClose),
                ("Minimise the window", DeskAction::WorldMinimise),
                ("Maximise the window, or restore it", DeskAction::WorldSnapUp),
                ("Snap the window left", DeskAction::WorldSnapLeft),
                ("Snap the window right", DeskAction::WorldSnapRight),
            ];
            rows.extend(own.map(|(words, action)| Command::action(title, words, action)));
        }
        rows
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        if self.waits.is_some() {
            return self.asked_early(name == BAR_NEW);
        }
        self.effects.writing = None;
        if effects::owns(name) {
            self.with(app, |page, app, w| page.write(app, w, None));
            self.effects.chose(app, drawn, name);
            return Outcome::done();
        }
        self.with(app, |page, app, w| page.pressed(app, w, drawn, name));
        Outcome::done()
    }

    fn menu(&mut self, app: &mut App, _drawn: &Drawn<'_>, name: &str, at: (f32, f32)) -> Outcome {
        if self.waits.is_some() {
            return Outcome::default();
        }
        self.with(app, |page, app, w| {
            page.hands.cancel(w);
            let app_named = |prefix: &str| name.strip_prefix(prefix).and_then(AppRef::parse);
            if let Some(key) = name.strip_prefix(ICON) {
                w.desk.selected_icon = Some(key.to_string());
            } else if let Some(path) = name.strip_prefix(FILE) {
                w.picked = Some(path.to_string());
            } else if let Some(id) = name.strip_prefix(tabs::TAB) {
                // A finger held on a tab, which rests on nothing, has its page shown so.
                w.browser.peek = Some(id.to_string());
            }
            // The menus read the page; none of them draws with the kit.
            let rows = if name == DESKTOP {
                desktop::menu(w)
            } else if let Some(to) = app_named(ICON) {
                desktop::icon_menu(app, &to)
            } else if let Some(to) = app_named(CELL) {
                taskbar::cell_menu(app, w, &to)
            } else if name == AI_CELL {
                taskbar::ai_menu(app, w)
            } else if let Some(window) = name.strip_prefix(TITLE).and_then(|key| w.desk.desk.window(key)) {
                windows::menu(window)
            } else if let Some(path) = name.strip_prefix(FILE) {
                files::menu(w, path)
            } else {
                Vec::new()
            };
            if !rows.is_empty() {
                app.menu = Some(Menu::new("world", at, rows));
            }
        });
        Outcome::done()
    }

    fn middle(&mut self, app: &mut App, name: &str) -> Outcome {
        if self.waits.is_some() {
            return Outcome::default();
        }
        let did = self.with(app, |_, _, w| match name.strip_prefix(CELL) {
            Some(key) => {
                w.desk.close(key);
                true
            }
            None => Self::middle_browser(w, name),
        });
        if did { Outcome::done() } else { Outcome::default() }
    }

    fn touched(&mut self, app: &mut App, drawn: &Drawn<'_>, on: Option<&str>, at: (f32, f32)) -> Outcome {
        let Some(on) = on.filter(|on| (on.starts_with("world:") || effects::owns(on)) && *on != AVATAR) else {
            return Outcome::default();
        };
        if self.waits.is_some() {
            return Outcome::default();
        }
        let phone = app.builder.form.phone();
        let window = drawn.placed.hit(WALL, at.0, at.1);
        self.with(app, |page, app, w| {
            if on == DESKTOP {
                page.write(app, w, None);
                page.effects.writing = None;
            }
            if phone {
                if drawn.placed.hit("world:body:", at.0, at.1).is_some() {
                    w.desk.touched();
                }
            } else if let Some(key) = window.as_deref().and_then(|wall| wall.strip_prefix(windows::wall("").as_str())) {
                w.desk.focus(key);
            }
        });
        Outcome { redraw: true, ..Outcome::default() }
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        if self.waits.is_some() && reading::ready(app) {
            let about = self.waits.take().filter(|about| !about.is_empty());
            self.open(app, about.as_deref());
            return Outcome::done();
        }
        if app.held::<Worlds>().is_none() {
            return Outcome::default();
        }
        self.with(app, |page, app, w| {
            let mut outcome = Outcome::default();
            page.ahead = Some(time - w.now());
            let place = place(drawn);
            match input {
                Input::Tick => outcome.redraw = page.tick(app, w, time),
                Input::Key(..) | Input::Again(..) | Input::Typed(_) | Input::Query(_) => {
                    if page.effects.typed(app, &input) {
                        return Outcome::done();
                    }
                    let took = page.typing(app, w, &input);
                    if took.unwrap_or_else(|| page.desk_key(app, w, &input)) {
                        w.desk.touched();
                        outcome = Outcome::done();
                    } else if took.is_some() {
                        outcome = Outcome::taken();
                    }
                }
                Input::Holding(held) => {
                    // The key that walks the windows let go: the one chosen comes forward.
                    if !held.ctrl && w.desk.switching.is_some() {
                        w.desk.commit_switch();
                        outcome = Outcome::done();
                    }
                }
                Input::Moved(..) | Input::Left => {
                    let at = if let Input::Moved(x, y) = input { Some((x, y)) } else { None };
                    Self::hovers(w, drawn, at);
                    outcome.redraw |= page.over_tabs(w, drawn, at);
                    if let (Some(at), Some(place)) = (at, place) {
                        outcome.redraw |= page.hands.moved(w, place, at, None);
                        page.scrubs(app, w, drawn);
                    }
                }
                Input::Lost => {
                    page.hands.cancel(w);
                    outcome.redraw = true;
                }
                Input::Pressed(x, y, _, _) => {
                    page.hands.down(w, drawn, ((x, y), None, time));
                    outcome = Outcome::done();
                }
                Input::Released(x, y, _) => {
                    page.let_go(app, w);
                    if let Some(place) = place {
                        outcome = page.hands.up(app, w, place, ((x, y), None, time));
                    }
                }
                Input::Finger(f) => {
                    let (at, id) = ((f.x, f.y), Some(f.id));
                    match (f.phase, place) {
                        (FingerPhase::Down, _) => page.hands.down(w, drawn, (at, id, f.time)),
                        (FingerPhase::Moved, Some(place)) => {
                            outcome.redraw = page.hands.moved(w, place, at, id);
                            page.scrubs(app, w, drawn);
                            return outcome;
                        }
                        (FingerPhase::Up, Some(place)) => {
                            page.let_go(app, w);
                            outcome = page.hands.up(app, w, place, (at, id, f.time));
                        }
                        _ => {
                            page.hands.cancel(w);
                            page.held.stop();
                        }
                    }
                    outcome.redraw = true;
                }
                Input::Wheel(Wheel { .. }) | Input::Chosen(_) | Input::LetGo(_) | Input::Asked(..) => {}
            }
            page.seen = w.now();
            outcome
        })
    }

    fn prepare(&mut self, app: &mut App) {
        if self.on && app.held::<Worlds>().is_some() {
            app.with(|w: &mut Worlds, app| {
                self.follows(app, w);
                self.settles_study(app, w);
                self.settles_thoughts(app, w);
                self.settles_browser(app, w);
                self.goes_ahead(app, w);
            });
        }
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        if !self.on || app.held::<Worlds>().is_none() {
            return false;
        }
        let framed = self.framed.clone();
        let mut told = false;
        let changed = app.with(|w: &mut Worlds, app| {
            let mut changed = self.follows(app, w);
            if let Some(writing) = &self.writing {
                if drawn.placed.press_at(&writing.name).is_none() && !changed {
                    // Its field is gone, and the keys with it: a line of an app's goes with its window, half typed as it is.
                    if app_hands::is_field(&writing.name) {
                        self.writing = None;
                    } else {
                        self.write(app, w, None);
                    }
                    changed = true;
                } else if writing.name == CODE && writing.field.text() != w.editor_text {
                    self.writing = Some(Writing::new(CODE, &w.editor_text, true));
                    changed = true;
                }
                changed |= self.follow_made(app, w);
            }
            // The place of a window put away is let go of, which is another picture too.
            let places = app.scrolls.len();
            self.measured(app, w, drawn);
            changed |= app.scrolls.len() != places;
            changed |= self.settles_library(app, w);
            changed |= self.settles_study(app, w);
            changed |= self.shows_answer(app, drawn);
            changed |= self.settles_thoughts(app, w);
            changed |= self.settles_browser(app, w);
            aloud::follow(app, w, &mut self.told);
            if let Some(key) = self.wants.take() {
                app.keys_on = goes_into(drawn, &key, w.desk.desk.front.as_ref() == Some(&key));
            }
            changed | self.scrolls(app, w, drawn)
        });
        let of_effects = |framed: &[String]| framed.iter().any(|app| app == BuiltInApp::Effects.id());
        if of_effects(&self.framed) {
            if !of_effects(&framed) {
                self.effects.open(app);
            }
            told = self.effects.settle(app, drawn);
        } else {
            self.effects.writing = None;
        }
        changed | told
    }

    fn wakes(&self, app: &App) -> Option<i64> {
        let w = app.held::<Worlds>().filter(|_| self.on)?;
        let Some(ahead) = self.ahead else { return Some(i64::MIN) };
        let next = |step: i64, from: i64| from + ((self.seen - from).div_euclid(step) + 1) * step;
        let clock = next(if w.desk.turn_since > 0 { 1_000 } else { MINUTE }, 0);
        let avatar = &w.desk.avatar;
        let ends = avatar_status::expires(avatar.outcome.as_ref(), avatar.outcome_at).filter(|at| *at > self.seen);
        let wall = [
            // A phone has no clock of its own.
            (!app.builder.form.phone()).then_some(clock),
            w.runs().map(|(_, since)| next(100, since)),
            w.desk.wakes(),
            w.apps.wakes(self.seen),
            w.types_at(),
            self.peeks_at(),
            ends,
        ];
        let wall = wall.into_iter().flatten().min().map(|at| at + ahead);
        [wall, w.desk.avatar.wakes()].into_iter().flatten().min()
    }

    fn ambient(&self, app: &App) -> Option<i64> {
        let w = app.held::<Worlds>().filter(|_| self.on)?;
        let prefs = &app.settings().world;
        let breathes = !w.desk.avatar.reduced && avatar::breathes(w, (prefs.avatar, prefs.recede));
        breathes.then(|| self.stepped.map_or(i64::MIN, |at| at + BREATH_STEP))
    }

    fn takes_the_bar(&self, app: &App) -> bool {
        self.typed_low(app)
    }

    fn typing<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
        self.written().map(|w| w.name.as_str())
    }

    fn many_lines(&self) -> bool {
        self.written().is_some_and(Writing::many_lines)
    }

    fn edits(&mut self, _app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
        if self.effects.writing.is_some() {
            return parts::edits(&mut self.effects.writing, change);
        }
        let caret = |writing: &Option<Writing>| writing.as_ref().map(|w| w.field.caret());
        let was = caret(&self.writing);
        let had = parts::edits(&mut self.writing, change);
        // A caret that moved is brought into view, as one typed at is.
        self.chase |= caret(&self.writing) != was;
        had
    }

    fn field<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
        self.written().map(|w| w.field.text())
    }

    fn scope(&self, app: &App, context: &mut DeskContext) {
        context.on_world = true;
        let front = app.held::<Worlds>().and_then(|w| w.desk.desk.front.as_deref());
        context.browser_in_front = !app.builder.form.phone() && front == Some(BuiltInApp::Browser.id());
    }

    fn unwinds(&self, app: &App, flags: &mut BackFlags) {
        flags.siding = app.held::<Worlds>().is_some_and(dismissable);
        // What stands over the desktop closes first, its field with it.
        flags.focus = self.written().is_some() && !flags.siding;
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        if self.waits.is_some() {
            return;
        }
        self.with(app, |page, app, w| match what {
            Unwind::Focus => {
                page.effects.writing = None;
                page.write(app, w, None);
            }
            _ => dismiss(w),
        });
    }

    fn run(&mut self, app: &mut App, _drawn: &Drawn<'_>, action: DeskAction) -> Outcome {
        if self.waits.is_some() {
            return self.asked_early(action == DeskAction::WorldNew);
        }
        if action == DeskAction::WorldNew {
            new_world(app);
            return Outcome::done();
        }
        // Here it is the editor's: the person's edit to the file, saved.
        if action == DeskAction::Save && self.on {
            self.with(app, |_, app, w| w.save_editor(app));
            return Outcome::done();
        }
        if app_of(action).is_none() && tab_of(action).is_none() && !action.name().starts_with("WORLD_") {
            return Outcome::default();
        }
        // The key that walks the windows is held while Ctrl is; from the palette or a menu nothing is.
        let held = app.holding.ctrl;
        let ran = self.with(app, |_, app, w| act(app, w, action, held));
        if ran { Outcome::done() } else { Outcome::default() }
    }

    fn open(&mut self, app: &mut App, about: Option<&str>) {
        self.on = true;
        (self.ahead, self.stepped) = (None, None);
        if !reading::ready(app) {
            self.waits = Some(about.unwrap_or_default().to_string());
            return;
        }
        self.with(app, |_, _, w| w.desk.avatar.shown = true);
        if about == Some(ASK_NEW) {
            new_world(app);
        }
    }

    fn close(&mut self, app: &mut App) {
        if self.waits.take().is_some() {
            self.on = false;
            return;
        }
        self.with(app, |page, app, w| {
            if !page.writes(CODE) {
                // What could not be saved as the keys left it is tried again.
                w.save_editor(app);
            }
            page.write(app, w, None);
            // What the page and its windows held of their own goes with them (B948).
            for gone in std::mem::take(&mut page.framed) {
                page.put_away(app, &gone);
            }
            page.drafts.clear();
            page.all_worlds = false;
            w.picked = None;
            page.effects.writing = None;
            page.hands.cancel(w);
            w.desk.avatar.shown = false;
            w.desk.switching = None;
            w.desk.flush();
            w.keep_apps();
        });
        self.on = false;
    }
}

impl World {
    /// The pointer on the notice over the desktop holds it there; off it, it goes in its time.
    fn hovers(w: &mut Worlds, drawn: &Drawn<'_>, at: Option<(f32, f32)>) {
        let over = at.is_some_and(|(x, y)| {
            w.desk.notices.toast.is_some() && drawn.placed.hit(WALL, x, y).is_some_and(|wall| wall.ends_with("toast"))
        });
        if over != w.desk.notices.held {
            w.desk.notices = w.desk.notices.hold(over, w.now());
        }
    }

    /// An amount follows the hand on it.
    fn scrubs(&mut self, app: &mut App, w: &mut Worlds, drawn: &Drawn<'_>) {
        let on = self.hands.amount().and_then(|(name, by)| Some((name.to_string(), by?)));
        if let Some((name, by)) = on {
            self.slides(app, w, drawn, &name, by);
        }
    }

    /// The hand on an amount comes up.
    fn let_go(&mut self, app: &mut App, w: &mut Worlds) {
        if let Some(name) = self.hands.amount().map(|(name, _)| name.to_string()) {
            self.slid(app, w, &name);
        }
    }

    /// Something on the page was pressed, by its name.
    fn pressed(&mut self, app: &mut App, w: &mut Worlds, drawn: &Drawn<'_>, name: &str) {
        if self.begin(app, w, name) {
            return;
        }
        if name.starts_with(app_hands::MADE) {
            return self.pressed_made(app, w, drawn, name);
        }
        if name.starts_with(studies::STUDY) {
            return self.pressed_study(app, w, drawn, name);
        }
        if name.starts_with(browser::BROWSER) {
            return self.pressed_browser(app, w, drawn, name);
        }
        if name.starts_with(thoughts::THOUGHT) {
            return self.pressed_thought(app, w, name);
        }
        if name.starts_with(library::LIBRARY) {
            return self.pressed_library(app, w, drawn, name);
        }
        let of = |prefix: &str| name.strip_prefix(prefix);
        let now = w.now();
        if let Some(key) = of(MINIMISE) {
            w.desk.touched();
            w.desk.apply(&DeskOp::Minimise(key.into()));
        } else if let Some(key) = of(MAXIMISE) {
            w.desk.touched();
            w.desk.apply(&DeskOp::ToggleMaximise { app: key.into(), at: now });
        } else if let Some(key) = of(CLOSE).or(of(LEAVE)) {
            w.desk.close(key);
        } else if let Some(to) = of(CELL).and_then(AppRef::parse) {
            w.desk.toggle(&to);
        } else if let Some(to) = of(OPEN).and_then(|rest| rest.split_once(':')).and_then(|(_, key)| AppRef::parse(key))
        {
            w.desk.launcher_open = false;
            w.desk.open(&to);
        } else if let Some(id) = of(SHOW) {
            w.desk.launcher_open = false;
            w.open_world(app, id);
        } else if let Some(at) = of(FOUND).and_then(|at| at.parse::<usize>().ok()) {
            let query = self.drafts.get(SEARCH).cloned().unwrap_or_default();
            w.desk.launcher_open = false;
            if let Some(found) = found(w, &query).get(at) {
                launcher::open_found(app, w, found);
            }
        } else if let Some(at) = of(WALKED).and_then(|at| at.parse().ok()) {
            if let Some(walk) = &mut w.desk.switching {
                walk.at = at;
            }
            w.desk.commit_switch();
        } else if let Some(id) = of(NAMED).and_then(|rest| rest.split_once(':')).and_then(|(_, id)| id.parse().ok()) {
            launcher::act_on(w, id);
        } else if let Some(field) = of(ASK) {
            self.ask(app, w, field);
        } else if let Some(words) = of(SUGGEST).and_then(|i| desktop::SUGGESTIONS.get(i.parse::<usize>().ok()?)) {
            Self::asks(app, w, words, true);
        } else if let Some(cell) = of(DOCK) {
            phone::dock(w, cell);
        } else if let Some(card) = of(CARD).and_then(|card| card.parse().ok()) {
            app.desk.viewing = Some(CardId(card));
        } else if let Some(to) = of(ROW).and_then(AppRef::parse) {
            w.desk.phone_switcher = false;
            w.desk.open(&to);
        } else {
            self.pressed_one(app, w, drawn, name);
        }
    }

    fn pressed_one(&mut self, app: &mut App, w: &mut Worlds, drawn: &Drawn<'_>, name: &str) {
        match name {
            PICK => app.menu = Some(Menu::new("worlds", drawn.below(PICK), world_menu(w))),
            BAR_NEW | NEW => {
                w.desk.launcher_open = false;
                make_new(app, w);
            }
            WHAT | AI_CELL => w.desk.open(&BuiltInApp::Thoughts.app()),
            RAN => w.desk.open(&BuiltInApp::Terminal.app()),
            desktop::BROWSER => w.open_address(&WorldAddress::Home(None)),
            APPS => {
                w.desk.touched();
                w.desk.launcher_open = !w.desk.launcher_open;
            }
            VEIL => w.desk.launcher_open = false,
            ALL_WORLDS => self.all_worlds = true,
            SETTINGS => {
                w.desk.launcher_open = false;
                app.go_to_setting(SettingsTopic::Runs, "Typing");
            }
            STOP => w.stop(),
            NOTICES => {
                w.desk.tray_open = !w.desk.tray_open;
                if w.desk.tray_open {
                    w.desk.notices = w.desk.notices.read_all();
                }
            }
            CLEAR => {
                w.desk.notices = WorldNotices::clear(&w.desk.notices);
                w.desk.tray_open = false;
            }
            FOLLOW => toggle_follow(app),
            SKIP => w.skip(app),
            NEW_FILE => launcher::new_file(app),
            RUN => w.run_editor(app),
            SAVE => w.save_editor(app),
            LETS_GO => w.let_go(),
            TAKE_OVER => w.take_over(app),
            CLEAR_LINES => w.clear_terminal(),
            AS_PAGE => {
                if let Some(path) = w.editor_path.clone() {
                    w.open_address(&WorldAddress::File(path));
                }
            }
            EDITED_FILES => {
                let rows = w.files.iter().map(|path| {
                    let (to, here) = (path.clone(), w.editor_path.as_ref() == Some(path));
                    let open = move |app: &mut App| on_worlds(app, |w, app| w.open_file(app, &to));
                    Row::new(path.replace(' ', "_"), path.clone(), open).unless(here, "Open now")
                });
                app.menu = Some(Menu::new("files", drawn.below(EDITED_FILES), rows.collect()));
            }
            _ => {}
        }
    }
}

impl View<'_> {
    /// `WorldDesk`: the desktop, the taskbar at its foot, what stands over them, and Ai.
    fn desk(&self, room: Room) -> Node {
        let (size, bar) = ((room.width, room.height), self.px(view::taskbar_height(self.finger())));
        let taskbar = self.taskbar(size.0);
        let over = self.overlays(size, bar, &taskbar);
        let desktop = self.desktop((size.0, (size.1 - bar).max(0)));
        let mut layers = vec![Node::column(0, Bias::START, vec![desktop, taskbar])];
        layers.extend(over);
        layers.extend(self.avatar(size));
        Node::stack((Bias::START, Bias::START), layers)
    }
}
