//! The builder hosted for any window (`docs/rust/R5.md`): what the desktop's window and Android's activity both need, and
//! nothing of either. A window hands the host its size and density and the inputs it heard, made into the builder's
//! hands' terms ([`Input`]); the host keeps the builder's state and pictures, lays the page out when something changed,
//! runs every input through the one dispatch the tests play scripts through ([`neue_pages::desk`]), saves the deck as
//! Kotlin's Auto save does, and paints the page on whatever canvas the window draws with, raster or GPU.
//!
//! What it does not do is the window's own: opening one, presenting its frames, its pointer, its keys' names, its
//! threads, and asking anyone for a card's picture. Pictures are asked for through [`Pictures`], so the desktop fetches
//! them from YGOPRODeck through `neue-net` and Android reads its own folder, and this crate never reaches a network.
//!
//! - [`builder`]: where the builder is read from (a scene, or the preview's own folder) and where its deck is saved.
//! - [`companion`]: the Duel Companion's match kept in the preview's own folder, and the saved decks it offers.
//! - [`crash`]: the crash journal written, through the preview's own folder, and what a crash last time leaves.
//! - [`crash_screen`]: the crash report shown when the app cannot open its own window, drawn without the theme.
//! - [`frames`], [`panics`]: a panic's frames named as the app's own, and its trace as the journal reads one.
//! - [`fullscreen`]: when the window is told to fill the screen, and how long a frame waits for it to.
//! - [`kept`]: where a card's picture is kept in the preview's own folder.
//! - [`log`]: what the app was doing, a line a moment, so the next launch knows how this one ended.
//! - [`pool`]: the card pool's update as the window says it.
//! - [`seed`]: the made-up studio scene put into the preview's own store, for a window with no network.
//! - [`system`]: a desk's file dialogs and its clipboard, asked for as a page asks for them.

pub mod awake;
pub mod background;
pub mod builder;
pub mod companion;
mod compose;
pub mod crash;
pub mod crash_copy;
pub mod crash_report;
pub mod crash_screen;
pub mod frames;
pub mod fullscreen;
pub mod guard;
pub mod health;
pub mod kept;
pub mod last;
#[cfg(unix)]
pub mod lent;
pub mod log;
pub mod lost;
pub mod notices;
mod pace;
pub mod panics;
pub mod pool;
#[cfg(test)]
#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;
pub mod reader;
pub mod seed;
pub mod session_end;
pub mod spare;
pub mod system;
pub mod unkept;
pub mod waiting;

use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::companion::session::RoundInstant;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::layout::form_factor::{FormFactor, ScreenOrientation};
use neue_core::model::card::{CardId, Format};
use neue_core::model::card_art;
use neue_core::motion::lean_pose::LeanPose;
use neue_core::stored::generated::WindowBounds;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Placed, measure};
use neue_kit::reader::Does;
use neue_kit::tokens::{Look, tokens};
use neue_pages::above::{self, Above};
use neue_pages::ai::nights;
use neue_pages::art_library::{self, Library, Manners, Ways};
use neue_pages::builder::Form;
use neue_pages::chessy;
use neue_pages::companion::{Ask, Companion, RoundLeft, page as companion_page};
use neue_pages::desk::{Ask as Asks, Button, Input, MOST_OF, Outcome};
use neue_pages::faces::whole;
use neue_pages::ground::WindowGround;
use neue_pages::library::{Heard, Unsaved};
use neue_pages::menus;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::phone_preview::{self, Viewport};
use neue_pages::present::holder::Presentations;
use neue_pages::present::takes;
use neue_pages::shell::{App, Beside, Drawn, Note, PageId, Pointer, SETTLES, Shell};
use neue_pages::{backups, diagnostics, operator, prep, present, sync, updates, webs, world};
use neue_profile::Cause;
use neue_store::Seen;
use neue_store::prefs::{self, SaveError};
use neue_store::shelf::{Answer, Asked};
use skia_safe::{Canvas, IRect, Image};

use crate::builder::Loaded;
use crate::companion::Matches;
use crate::last::Last;

/// Auto save (kai, 1.0.18): a changed deck is saved this long after the last change.
pub const AUTO_SAVE: Duration = Duration::from_millis(1_500);

/// A changed setting is kept this long after the last change (`NeueState.update`'s 400 ms), so a wheel turning writes once.
pub const KEEP_SETTINGS: Duration = Duration::from_millis(400);

/// What a failure told of was to save.
const THE_DECK: &str = "the deck";
const THE_SETTINGS: &str = "the settings";
/// How long after a write that failed it is tried again: a disk that was full or a database another program held may be
/// free by then, and a person who has stopped typing never makes the edit that would try it.
pub const TRY_AGAIN: Duration = Duration::from_secs(10);

/// How long a picture that no network could bring is its card's name before it is asked for once more, while somebody is there.
const MISSED_FOR_MS: i64 = 60_000;

/// How long nothing is painted before a page that was painted in part is painted whole.
const HEALS_AFTER: Duration = Duration::from_millis(1_500);
/// And how long that is put off at the most, while something on it goes on moving.
const HEALS_WITHIN: Duration = Duration::from_mins(1);

/// How often at most the library's file is looked at for what the app's own threads wrote to it.
const LOOKS_AGAIN: Duration = Duration::from_secs(30);

/// How long after a reader began a dialog that stands there already is said to have the keys. For half a second NVDA goes by its
/// first look at a new window, and takes what has the keys by Windows' older way, in which a dialog is a "window" and says none of
/// its words (B1507). It heard everything whole that was told after that.
const LOOKS_FIRST: Duration = Duration::from_secs(if cfg!(windows) { 1 } else { 0 });

/// Where a window asks for the pictures of the cards it draws.
pub trait Pictures {
    /// Whether the picture at `url` may be asked for at all. A card whose address may not be asked for has failed at
    /// once, and its face shows its name.
    fn may_ask(&self, url: &str) -> bool;

    /// The cards on screen without a picture, by passcode and address, in the order they are drawn: what waits to be
    /// fetched from now on, in place of what waited before. What arrives is handed back with [`Host::picture`]; a card's
    /// original (`ArtLibrary`'s), asked for by its own name ([`neue_pages::faces::whole`]), among them.
    fn want(&mut self, cards: Vec<(i32, String)>);

    /// The originals are `library`'s from now on: one asked for here is read from it, or fetched into it.
    fn originals(&mut self, library: Arc<Library>) {
        let _ = library;
    }
}

/// The device's clocks for a round's timer: how long since it started, sleep included, and the wall's. A window says what
/// its system's are ([`Host::keep_matches`]); the desk's is the wall's twice, as Kotlin's desktop has it.
pub type Clocks = Box<dyn Fn() -> RoundInstant>;

/// The wall's clock twice over (`CompanionPlatform.jvm.kt`): a desk's.
pub fn wall() -> RoundInstant {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = since.map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX));
    RoundInstant { elapsed: now, wall: now }
}

/// The window the page is laid out for: its size in pixels and its pixels a dp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    /// Width, in pixels.
    pub width: u32,
    /// Height, in pixels.
    pub height: u32,
    /// Pixels a dp.
    pub density: f32,
}

/// Milliseconds on the hands' clock as the ground counts them.
fn nanos(ms: i64) -> i64 {
    ms.saturating_mul(1_000_000)
}

/// The page as last laid out, for drawing and for finding what the pointer is over.
pub struct Laid {
    /// The page, placed.
    pub placed: Placed,
    /// The kit it was laid out with.
    pub kit: Kit,
    /// The size it was laid out at, in pixels.
    pub size: (u32, u32),
    /// The look on show, the companion's own while it is open.
    pub look: Look,
    /// What stood over it as it was last painted; none while it was not yet, or that is not known.
    above: Option<Above>,
}

impl Laid {
    /// As the pages read it.
    fn drawn(&self) -> Drawn<'_> {
        let size = (self.size.0 as i32, self.size.1 as i32);
        Drawn { placed: &self.placed, size, density: self.kit.density }
    }
}

/// The window that is not the one being drawn or pressed now: the phone's preview, or the main one while the preview is.
struct Other {
    /// What the preview is of.
    view: Viewport,
    own: phone_preview::Beside,
    shell: Shell,
    window: Option<Window>,
    laid: Option<Laid>,
    ground: WindowGround,
    /// Whether a screen reader listens to it, and was told of its page as it stands.
    heard: (bool, bool),
    /// What a method is making in it, and what its field said as its page was last told.
    making: Option<compose::Making>,
    written: Option<(String, (usize, usize))>,
    redraw: bool,
    /// Whether nobody can see it: one may be covered while the other is looked at.
    hidden: bool,
    companion: Option<Companion>,
    pressed: Option<String>,
    shown: Option<i64>,
    /// The same beside the round on Prep's day.
    day_round: Option<RoundLeft>,
    /// The pictures its cards wait for.
    wanted: Vec<(i32, String)>,
}

/// How the app closes by itself, everything it owes kept first and no person having quit it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaves {
    /// It opens again, as it was started.
    Again,
    /// A script waits for it to go, and starts what is to run then.
    HandedOver,
}

/// The app hosted: its state, its pictures and its hands, the page as last laid out, and when the deck is next
/// saved.
#[allow(clippy::struct_excessive_bools)] // Facts of the window and what stands on it, each read alone.
pub struct Host {
    fonts: Fonts,
    /// How the app is to close by itself; none while it is to stay.
    pub leaves: Option<Leaves>,
    /// How it was to close when the person was asked about a deck that is nowhere ([`unkept`]), and whether their yes stands now.
    goes: Option<unkept::Way>,
    anyway: bool,
    /// The person knows what is lost by closing now: they let it go.
    told_so: bool,
    /// When it is looked at whether all is saved that the person was told is not; none while they were told of nothing.
    owing: unkept::Owing,
    /// Why the library would not take the deck the last time it was asked.
    refused: Option<String>,
    /// The app: the builder's state, the cards' pictures and the hands, and what the pages share.
    pub app: App,
    /// The window's frame and its pages.
    pub shell: Shell,
    /// Where the cards' pictures are asked for; none for a scene, whose pictures are its own.
    pictures: Option<Box<dyn Pictures>>,
    /// The window, once it has a size.
    window: Option<Window>,
    /// The page as last laid out; none once something changed.
    laid: Option<Laid>,
    /// Whether a screen reader listens, and whether what it was last told is still so.
    read: bool,
    heard_whole: bool,
    /// Until when a reader that has just begun is told of what is open over the page and not that the keys are in it ([`LOOKS_FIRST`]).
    settling: Option<Instant>,
    /// What an input method is making at the caret.
    making: Option<compose::Making>,
    /// What the field with the keys said as the page was last told, and what was chosen of it, the caret last.
    written: Option<(String, (usize, usize))>,
    /// Whether nothing is to move ([`Host::keep_still`]).
    still: bool,
    /// What the window stands on.
    ground: WindowGround,
    /// When a changed deck is next saved.
    save_at: Option<Instant>,
    /// When changed settings are next kept.
    keep_at: Option<Instant>,
    /// The library's file as this window last saw it, and when it last looked.
    seen: Option<Seen>,
    looked: Instant,
    /// What the library's own thread was asked and has not said yet: how its file stands, and the settings.
    looking: Option<Asked<Option<Seen>>>,
    keeping: Option<Keeping>,
    /// What the close has still to write, for whoever looks on.
    pub last: Last,
    /// The data folder held again, where the drive it was held on went away.
    hold: Option<neue_profile::lock::Hold>,
    /// The deck copied last because nobody had saved it ([`Host::copy_unsaved`]).
    copied: Option<guard::Copied>,
    /// Its file, where that was before the library had its say ([`Host::copy_early`]).
    early: Option<guard::Early>,
    /// What this run left to be said at the next start of what could not be kept.
    word: Option<String>,
    /// What the last run left to be said ([`Host::restarted`]).
    left: Option<guard::Left>,
    /// The trace of the crash the last run ended in.
    crashed: Option<String>,
    /// The deck nobody saved, for a crash's hook, and which one was left there last ([`crash_copy`]).
    standing: crash_copy::Standing,
    stood: Option<(Option<String>, u64, String)>,
    /// What is owed then: the settings' own document, and the two choices the classic row keeps.
    owed: (bool, bool),
    /// Whether the person was told that the deck, and that the settings, could not be written, since either last was: a
    /// write tried again says nothing more.
    told: (bool, bool),
    /// The format played and whether a search reads the cards' text, as the classic row keeps them.
    classic: (Format, bool),
    /// How many guides' pages were opened in the browser.
    guides: usize,
    /// When the host started: the hands' clock.
    started: Instant,
    /// Whether something drawn changed since the window last asked.
    redraw: bool,
    /// Whether a frame was drawn yet.
    drawn: bool,
    /// What the host says when something goes wrong that the window should tell.
    say: Box<dyn Fn(&str)>,
    /// The Duel Companion while it is open, over the builder.
    pub companion: Option<Companion>,
    /// Its match, kept.
    matches: Matches,
    clocks: Clocks,
    /// Whether the launcher can pin the companion's shortcut, and how far a zone is ahead of UTC at a moment: the window's.
    pinnable: bool,
    zone: fn(i64) -> i64,
    /// What the companion asked that only the window can answer.
    asked: Vec<Ask>,
    /// A desk's dialogs and clipboard, and whether one of its dialogs stands.
    system: Option<Box<dyn system::System>>,
    dialog: bool,
    /// Whether it is where a course's copy goes.
    copying: bool,
    /// What was last pressed on the companion, by its name on the page, for the window's log.
    pressed: Option<String>,
    /// Whether the window has the focus.
    focused: bool,
    /// Whether nobody can see it.
    hidden: bool,
    /// The round's end came, and is still to be said.
    round_over: bool,
    /// The second the round clock last showed.
    shown: Option<i64>,
    /// The same beside the round on Prep's day.
    day_round: Option<RoundLeft>,
    /// How long the screen shows a frame, for the frame meter, and when the meter next wants one.
    frame: Duration,
    /// Whether the system said how long that is.
    told_frames: bool,
    /// When what moves on the page takes its steps.
    pace: pace::Pace,
    metered: Option<Instant>,
    /// When the first picture failed for want of a network since they were last asked for, on the hands' clock.
    missed_at: Option<i64>,
    /// The page that was last painted, once another is to be laid out in its place ([`Host::unlays`]).
    was: Option<Laid>,
    /// Since when no page was painted whole; none while the last was.
    parted_since: Option<Instant>,
    /// When a page last painted in part is painted whole ([`Host::heals`]).
    heals_at: Option<Instant>,
    /// What the device is by its own size, where the system says it: its window may be narrower (B794).
    device: Option<FormFactor>,
    /// The pictures this window's cards wait for.
    wanted: Vec<(i32, String)>,
    /// The other window, while the phone's preview is open.
    other: Option<Box<Other>>,
}

/// The settings on their way to the library: which of the two documents, and why each was not kept, then the file after them.
struct Keeping {
    owed: (bool, bool),
    asked: Asked<Kept>,
}

/// What came of the settings' two documents, the settings' own first; the library's file after them; and whether the library went
/// away with its drive.
struct Kept {
    failed: (Option<SaveError>, Option<SaveError>),
    seen: Option<Seen>,
    gone: bool,
}

/// What became of a library that could not be written.
enum Back {
    /// It is away, or could be written but for something else.
    Away,
    /// It is back as it was.
    Same,
    /// It is back, and another app wrote to it meanwhile.
    Other,
}

/// Whether the builder's deck has changes a library would take: one never saved, that nobody named and with nothing in it, has
/// none.
pub(crate) fn owes_deck(app: &App) -> bool {
    app.builder.unkept()
}

impl Host {
    /// The builder as `loaded` opened it, asking `pictures` for its cards' pictures, and saying what goes wrong
    /// through `say`.
    pub fn new(fonts: Fonts, loaded: Loaded, pictures: Option<Box<dyn Pictures>>, say: Box<dyn Fn(&str)>) -> Self {
        let state = &loaded.app.builder;
        let classic = (state.format, state.prefs.search_effects);
        let mut ground = WindowGround::default();
        ground.on_a_thread(loaded.app.waker.clone());
        let mut host = Host {
            fonts,
            leaves: None,
            goes: None,
            anyway: false,
            told_so: false,
            owing: unkept::Owing::default(),
            refused: None,
            app: loaded.app,
            shell: Shell::new(),
            pictures,
            window: None,
            laid: None,
            read: false,
            heard_whole: false,
            settling: None,
            making: None,
            written: None,
            still: false,
            ground,
            save_at: None,
            keep_at: None,
            seen: None,
            looked: Instant::now(),
            looking: None,
            keeping: None,
            last: Last::default(),
            hold: None,
            copied: None,
            early: None,
            word: None,
            left: None,
            crashed: None,
            standing: crash_copy::Standing::default(),
            stood: None,
            owed: (false, false),
            told: (false, false),
            classic,
            guides: 0,
            started: Instant::now(),
            redraw: true,
            drawn: false,
            say,
            companion: None,
            matches: Matches::in_memory(companion::UNREAD),
            clocks: Box::new(wall),
            pinnable: false,
            zone: |_| 0,
            asked: Vec::new(),
            system: None,
            dialog: false,
            copying: false,
            pressed: None,
            focused: true,
            round_over: false,
            hidden: false,
            shown: None,
            day_round: None,
            frame: Duration::from_secs_f64(1.0 / 60.0),
            told_frames: false,
            pace: pace::Pace::default(),
            metered: None,
            missed_at: None,
            was: None,
            parted_since: None,
            heals_at: None,
            device: None,
            wanted: Vec::new(),
            other: None,
        };
        host.sees();
        host.waits_for_no_disk();
        host
    }

    /// The other window made the one that is drawn and pressed, and this one the other; asked again, back. Whether there is
    /// another.
    pub fn swap_windows(&mut self) -> bool {
        let Some(mut other) = self.other.take() else { return false };
        other.own.swap(&mut self.app);
        std::mem::swap(&mut self.shell, &mut other.shell);
        std::mem::swap(&mut self.window, &mut other.window);
        std::mem::swap(&mut self.laid, &mut other.laid);
        self.was = None;
        std::mem::swap(&mut self.ground, &mut other.ground);
        std::mem::swap(&mut self.read, &mut other.heard.0);
        std::mem::swap(&mut self.heard_whole, &mut other.heard.1);
        std::mem::swap(&mut self.making, &mut other.making);
        std::mem::swap(&mut self.written, &mut other.written);
        std::mem::swap(&mut self.redraw, &mut other.redraw);
        std::mem::swap(&mut self.hidden, &mut other.hidden);
        std::mem::swap(&mut self.companion, &mut other.companion);
        std::mem::swap(&mut self.pressed, &mut other.pressed);
        std::mem::swap(&mut self.shown, &mut other.shown);
        std::mem::swap(&mut self.day_round, &mut other.day_round);
        std::mem::swap(&mut self.wanted, &mut other.wanted);
        self.other = Some(other);
        true
    }

    /// `does` done in the phone's preview, while it is open.
    pub fn in_preview<T>(&mut self, does: impl FnOnce(&mut Self) -> T) -> Option<T> {
        self.swap_windows().then(|| {
            let out = does(self);
            self.swap_windows();
            out
        })
    }

    /// The preview made what the app says of it: opened, turned or closed (`PhonePreview`). What it is of now.
    pub fn follow_preview(&mut self) -> Option<Viewport> {
        let wanted = self.app.preview;
        match (wanted, &self.other) {
            (Some(view), None) => {
                let mut ground = WindowGround::default();
                ground.on_a_thread(self.app.waker.clone());
                self.other = Some(Box::new(Other {
                    view,
                    own: phone_preview::Beside::preview(view),
                    shell: Shell::new(),
                    window: None,
                    laid: None,
                    ground,
                    heard: (false, false),
                    making: None,
                    written: None,
                    redraw: true,
                    hidden: false,
                    companion: None,
                    pressed: None,
                    shown: None,
                    day_round: None,
                    wanted: Vec::new(),
                }));
            }
            (Some(view), Some(other)) if other.view != view => {
                self.in_preview(|phone| {
                    phone_preview::turned_to(&mut phone.app.builder, view);
                    phone.window = None;
                    phone.invalidate_own();
                });
                if let Some(other) = &mut self.other {
                    other.view = view;
                }
            }
            (None, Some(_)) => {
                // Whatever is open in it is put away as by hand, and nothing of it is kept.
                self.in_preview(|phone| {
                    phone.app.put_all_away();
                    phone.shell.go(&mut phone.app, PageId::Builder, None);
                });
                self.other = None;
                if self.hidden {
                    self.app.ambient.gone();
                }
                self.app.faces.alone();
                self.invalidate();
            }
            _ => {}
        }
        wanted
    }

    /// The companion's match kept as `matches` keeps it, by `clocks`; whether the launcher pins a shortcut (`pinnable`),
    /// and how many milliseconds a zone is ahead of UTC at a moment.
    pub fn keep_matches(&mut self, matches: Matches, clocks: Clocks, pinnable: bool, zone: fn(i64) -> i64) {
        (self.matches, self.clocks, self.pinnable, self.zone) = (matches, clocks, pinnable, zone);
        self.app.zone = zone;
    }

    /// The Duel Companion opened over the builder on the match as it stands (`openCompanion`): the menu put away, and the
    /// search let go of. Open already, it stays as it is.
    pub fn open_companion(&mut self) {
        self.app.menu = None;
        self.app.builder.let_go_of_search();
        self.hears_of_the_round();
        if self.companion.is_none() {
            let foil = self.app.builder.prefs.foil && self.app.builder.prefs.foil_tilt;
            let mut opened = Companion::new(Some(self.matches.session.clone()), (self.clocks)(), foil);
            opened.problem.clone_from(&self.matches.problem);
            (opened.before, opened.logged) = (self.matches.before.clone(), self.matches.logged);
            opened.pinnable = self.pinnable;
            opened.zone = self.zone;
            self.companion = Some(opened);
        }
        self.invalidate();
    }

    /// A round logged on Prep puts the match that was of it away.
    fn hears_of_the_round(&mut self) {
        if std::mem::take(&mut self.app.round_logged) {
            self.matches.round_logged((self.clocks)());
        }
    }

    /// Somebody is at the app at `time`: what moves by itself may, and a night's play lets them have the computer.
    fn somebody(&mut self, time: i64) {
        self.app.ambient.input(time);
        nights::somebody(&self.app);
    }

    /// The window has the focus, or lost it: what moves by itself rests at once (`NeueApp.kt:212`), and a finger's round
    /// clock ticks only while it is looked at, and shows the time as it is the moment it is looked at again.
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        sync::looked_at(&mut self.app, focused);
        if focused {
            let now = self.now();
            neue_pages::offline::looked_at(&mut self.app, now);
            self.shown = None;
            self.somebody(self.now());
        } else {
            // No key down now will be heard to come up.
            self.dispatch(Input::LetGo(None));
            self.app.ambient.rest();
            // Nothing is left held in a hand that is somewhere else now.
            if self.app.zen.held() {
                self.app.zen.let_go();
                self.invalidate();
            }
        }
    }

    /// Nobody can see the window, or somebody can again. While nobody can nothing is drawn, whatever asks; everything else goes
    /// on, and the first frame back holds all that changed meanwhile.
    pub fn set_hidden(&mut self, hidden: bool) {
        if std::mem::replace(&mut self.hidden, hidden) == hidden {
            return;
        }
        if hidden {
            // What moves by itself keeps one clock for both windows: it stops when neither can be seen.
            if self.other.as_ref().is_none_or(|other| other.hidden) {
                self.app.ambient.gone();
            }
        } else {
            self.somebody(self.now());
            self.redraw = true;
        }
    }

    /// Something was done to the companion: a match that changed is kept, what it asks of the library answered and the
    /// rest left for the window ([`Host::take_asked`]), and a companion that closed is let go of.
    fn after_companion(&mut self) {
        let Some(open) = &mut self.companion else { return };
        if open.unsaved
            && let Some(session) = &open.session
        {
            self.matches.keep(session);
            open.unsaved = false;
        }
        self.matches.before.clone_from(&open.before);
        self.matches.logged = open.logged;
        for ask in std::mem::take(&mut open.asked) {
            match ask {
                Ask::Decks => open.decks = companion::decks(self.app.library.as_deref()),
                other => self.asked.push(other),
            }
        }
        if open.closed {
            self.companion = None;
        }
    }

    /// What covers the whole window put away for what another app opened with this one: a deck came in under it unseen, and so did
    /// the question of the unsaved one it replaces (B1318). The companion's match goes on, as when it is closed.
    pub fn uncovers(&mut self) {
        if let Some(open) = &mut self.companion {
            open.closed = true;
            self.after_companion();
        }
        self.app.uncover();
        self.invalidate();
    }

    /// What the companion asked that only the window can answer, since this was last asked.
    pub fn take_asked(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asked)
    }

    /// What was pressed on the companion since this was last asked, by its name on the page.
    pub fn take_pressed(&mut self) -> Option<String> {
        self.pressed.take()
    }

    /// Whether the screen stays on past the system's timeout (`MainActivity.keepsScreenOn`): while a presentation is shown, and
    /// never for the companion, which lets it sleep, in Standby most of all. Deep zen keeps it on, a card shown full
    /// screen, a decklist shown alone, a duel with another device (`tableHoldsTheScreen`), and a take's video being made, which a phone gone to sleep
    /// would stop.
    pub fn keeps_screen_on(&self) -> bool {
        let shows = self.app.held::<Presentations>().is_some_and(|present| present.playing.is_some());
        let rests = self.app.zen.deep() || neue_pages::showcase::is_open(&self.app);
        let reads = neue_pages::pages::prep_list_is_alone(&self.app);
        let renders = present::takes::renders(&self.app);
        let duels = self.app.held::<Duels>().is_some_and(Duels::holds_the_screen);
        self.companion.is_none() && (shows || rests || reads || renders || duels)
    }

    /// Whether 60 frames a second are enough (`MainActivity`'s `calm`): deep zen drifts slowly and is only looked at, and on a screen of 90 or
    /// 120 half the work is for a picture nobody can tell apart. A card held up in the hand turns with it, and has all there are.
    pub fn is_calm(&self) -> bool {
        self.companion.is_none() && self.app.zen.deep() && !neue_pages::showcase::is_open(&self.app)
    }

    /// The pointer over the window.
    pub fn pointer(&self) -> Pointer {
        if self.companion.is_some() { Pointer::Triangle } else { self.shell.wears(&self.app) }
    }

    /// The window the page on show has beside this one, while it wants one: the slides of a presentation.
    pub fn beside(&self) -> Option<Beside> {
        if self.companion.is_some() { None } else { self.shell.beside(&self.app) }
    }

    /// Whether that window is to be drawn again, since this was last asked.
    pub fn take_beside_redraw(&mut self) -> bool {
        std::mem::take(&mut self.app.beside_changed)
    }

    /// That window painted at `size` pixels and the system's `density`.
    pub fn paint_beside(&self, canvas: &Canvas, size: (u32, u32), density: f32) {
        let (look, high) = self.app.look();
        let density = density * self.app.settings().scale;
        let kit = Kit::new(self.fonts.clone(), *tokens().colors(look, high), density);
        self.shell.lay_out_beside(&kit, &self.app, (size.0 as i32, size.1 as i32)).paint(canvas);
    }

    /// One input on that window, `size` pixels large, or (`None`) it was closed by the person. A key there is this window's.
    pub fn dispatch_beside(&mut self, input: Option<Input<'_>>, size: (u32, u32)) {
        let time = self.now();
        self.somebody(time);
        if self.lay_out().is_none() {
            return;
        }
        let Some(laid) = &self.laid else { return };
        let given = (input, (size.0 as i32, size.1 as i32));
        if self.shell.beside_input(&mut self.app, &laid.drawn(), given, time).redraw {
            self.invalidate();
        }
        self.follow();
    }

    /// What became of asking the launcher to pin the shortcut.
    pub fn pinned(&mut self, asked: bool) {
        if let Some(open) = &mut self.companion {
            open.pinned = Some(asked);
            self.invalidate();
        }
    }

    /// The face turned with the phone: drawn again, leaning so.
    pub fn leaned(&mut self, pose: LeanPose) {
        if let Some(open) = &mut self.companion
            && open.pose != pose
        {
            open.pose = pose;
            self.invalidate();
        }
    }

    /// The soft keyboard now stands `ime` pixels over the page's bottom edge (`imePadding`): what the page being
    /// typed in, the dialogs and the companion's fields keep clear of.
    pub fn set_ime(&mut self, ime: i32) {
        if self.app.ime != ime {
            self.app.ime = ime;
            self.invalidate();
        }
        if let Some(open) = &mut self.companion
            && open.ime != ime
        {
            open.ime = ime;
            self.invalidate();
        }
    }

    /// Back while the companion is open: one thing closed, said for the log; none while it is not.
    pub fn companion_back(&mut self) -> Option<&'static str> {
        let closed = self.companion.as_mut()?.back();
        self.after_companion();
        self.invalidate();
        Some(closed)
    }

    /// The companion's field as an input method holds it now: its whole text, the caret and what is composing, as byte
    /// offsets. Whether the field took it; where it did not, the window tells the input method what the field holds.
    pub fn companion_typed(&mut self, text: &str, caret: usize, composing: Option<(usize, usize)>) -> bool {
        let time = self.now();
        let Some(open) = &mut self.companion else { return true };
        open.now = (self.clocks)();
        let took = open.typed(text, caret, composing, time);
        self.after_companion();
        self.invalidate();
        took
    }

    /// One input while the companion is open: a finger's, a mouse's click, or Escape, and nothing of the builder's.
    fn companion_input(&mut self, input: Input<'_>) -> Outcome {
        let time = self.now();
        let handled = Outcome { handled: true, ..Outcome::default() };
        if let Input::Key(name, ..) = input {
            return if name == "escape" && self.companion_back().is_some() {
                Outcome { redraw: true, ..handled }
            } else {
                handled
            };
        }
        if self.lay_out().is_none() {
            return Outcome::default();
        }
        let (Some(open), Some(laid)) = (&mut self.companion, &self.laid) else { return Outcome::default() };
        open.now = (self.clocks)();
        let did = match input {
            Input::Finger(finger) => open.finger(finger, &laid.placed, &self.app.builder, laid.kit.density, time),
            Input::Released(x, y, Button::Primary) => open.click((x, y), &laid.placed, &self.app.builder, time),
            _ => return handled,
        };
        if did.tapped.is_some() {
            self.pressed = did.tapped;
        }
        if did.redraw {
            self.after_companion();
            self.shown = None;
            self.invalidate();
        }
        Outcome { redraw: did.redraw, ..handled }
    }

    /// The companion's own time: the round clock's next second shown, and a search made once the typing stops. When it
    /// should next be looked at, if it should: never while nothing on it moves.
    fn companion_tick(&mut self) -> Option<Instant> {
        if self.matches.written()
            && let Some(open) = &mut self.companion
        {
            open.problem.clone_from(&self.matches.problem);
            self.invalidate();
        }
        let time = self.now();
        let open = self.companion.as_mut()?;
        let mut next = None;
        let mut changed = open.search(&self.app.builder.cards, time);
        // `DuelCompanion`'s `visible`: a desk's window is looked at beside another.
        let visible = self.focused || self.app.builder.form == Form::Desk;
        if let Some(at) = open.search_at {
            next = Some(Instant::now() + Duration::from_millis(u64::try_from(at - time).unwrap_or(0)));
        }
        if open.ticks() && visible {
            open.now = (self.clocks)();
            if let Some(session) = &open.session {
                let second = session.timer.seconds_at(open.now);
                changed |= self.shown != Some(second);
                self.shown = Some(second);
                let wait = u64::try_from(session.timer.next_second(open.now)).unwrap_or(1).max(1);
                let at = Instant::now() + Duration::from_millis(wait);
                next = Some(next.map_or(at, |n: Instant| n.min(at)));
            }
        }
        if changed {
            self.invalidate();
        }
        next
    }

    /// The match's round clock beside the round on Prep's day, by the companion's own time; and its end said once, on whatever page.
    /// When it should next be looked at: each second while it is on show and runs, else as the round ends. Nobody looking, it waits,
    /// and an end that came meanwhile is said when somebody looks again.
    fn round_tick(&mut self) -> Option<Instant> {
        if self.hidden || !(self.focused || self.app.builder.form == Form::Desk) {
            return None;
        }
        self.hears_of_the_round();
        let (timer, now) = (self.matches.session.timer, (self.clocks)());
        let left = (!timer.fresh()).then(|| RoundLeft { seconds: timer.seconds_at(now), running: timer.running() });
        let was = std::mem::replace(&mut self.app.round, left);
        let seen = self.companion.is_none() && prep::day_on_show(&self.app);
        if seen && self.day_round != left {
            self.day_round = left;
            self.invalidate();
        }
        let left = left?;
        self.round_over |= left.seconds <= 0 && was.is_some_and(|was| was.seconds > 0) && self.companion.is_none();
        // A desk's window that is not looked at shows the time, and says the end once it is.
        if self.focused && std::mem::take(&mut self.round_over) {
            self.app.note("The round's time is over");
            self.invalidate();
        }
        // Under the companion nothing of it is on show, and the companion says itself that the time is over.
        if self.companion.is_some() || !left.running || !seen && left.seconds <= 0 {
            return None;
        }
        // The end is as many whole seconds after the next one.
        let whole = if seen { 0 } else { (left.seconds - 1) * 1000 };
        let wait = u64::try_from(timer.next_second(now).saturating_add(whole)).unwrap_or(1).max(1);
        Some(Instant::now() + Duration::from_millis(wait))
    }

    /// How the screen may turn (`MainActivity.applyOrientation`): lying down on Present and while a show stands, whose slides are
    /// 16:9, else as [`Host::chosen_way`] has it.
    pub fn orientation(&self) -> ScreenOrientation {
        self.way(self.lies_down())
    }

    /// What asks the screen to turn: the stored choice, whether what is on it lies down whatever was chosen, and what the device
    /// is, where that is known.
    pub fn turn_asked(&self) -> (Option<String>, bool, Option<FormFactor>) {
        (self.app.builder.prefs.orientation.clone(), self.lies_down(), self.device)
    }

    /// What the device is by its own size, whatever its window's is.
    pub fn set_device(&mut self, device: FormFactor) {
        self.device = Some(device);
    }

    fn lies_down(&self) -> bool {
        let shows = self.app.held::<Presentations>().is_some_and(|present| present.playing.is_some());
        self.companion.is_none() && (self.shell.page() == PageId::Present || shows)
    }

    /// `NeueState.orientation`: what the settings say, else the form's own way.
    fn chosen_way(&self) -> ScreenOrientation {
        self.way(false)
    }

    fn way(&self, lying: bool) -> ScreenOrientation {
        let window = if self.app.builder.form.phone() { FormFactor::Phone } else { FormFactor::Tablet };
        let form = self.device.unwrap_or(window);
        ScreenOrientation::resolve(self.app.builder.prefs.orientation.as_deref(), form, lying)
    }

    /// The next of the three ways the screen may turn (`NeueState.rotate`), kept in the settings.
    fn rotate(&mut self) {
        let next = self.chosen_way().next();
        self.app.update_settings(|settings| settings.orientation = Some(next.key().to_string()));
        self.app.note(format!("Screen: {}", next.label()));
    }

    /// The window is now `width` × `height` pixels at `density`: the page is laid out again when either changed.
    pub fn set_window(&mut self, width: u32, height: u32, density: f32) {
        let window = Window { width, height, density };
        if self.window != Some(window) {
            self.window = Some(window);
            self.invalidate_own();
        }
    }

    /// The window, once it has a size.
    pub fn window(&self) -> Option<Window> {
        self.window
    }

    /// Something drawn changed: the page is laid out again before it is next drawn or hit, in both windows where there are two.
    pub fn invalidate(&mut self) {
        self.invalidate_own();
        self.invalidate_other();
    }

    fn invalidate_own(&mut self) {
        self.unlays();
        self.heard_whole = false;
        self.redraw = true;
        // What changed here may stand there too.
        self.app.beside_changed = true;
    }

    /// The page is to be laid out again. One that was painted is kept until the next is, to be held to it.
    fn unlays(&mut self) {
        if let Some(laid) = self.laid.take().filter(|laid| laid.above.is_some()) {
            self.was = Some(laid);
        }
    }

    fn invalidate_other(&mut self) {
        if let Some(other) = &mut self.other {
            (other.laid, other.redraw) = (None, true);
        }
    }

    /// Whether something drawn changed since this was last asked: the window draws a frame when it did. Never while nobody can
    /// see it; what changed is still owed when somebody can.
    pub fn take_redraw(&mut self) -> bool {
        !self.hidden && std::mem::take(&mut self.redraw)
    }

    /// A screen reader began to listen to the window, or no longer does. While one does, the page is told as it changes
    /// ([`Host::telling`]), and zen comes only when it is asked for: a page that fades is a page that says nothing.
    pub fn listens(&mut self, on: bool) {
        self.listens_from(on, Instant::now() + LOOKS_FIRST);
    }

    /// The same, a reader's first look at the window over at `settled`.
    pub fn listens_from(&mut self, on: bool, settled: Instant) {
        self.app.listened = on;
        self.settling = Some(settled).filter(|at| on && *at > Instant::now());
        self.tells(on);
    }

    /// The page told as it changes, or no longer, whether or not a person listens to it: on Android a keeper of passwords asks for it as
    /// a screen reader does, and whoever has one goes on by eye.
    pub fn tells(&mut self, on: bool) {
        (self.read, self.heard_whole) = (on, false);
        self.invalidate();
    }

    /// The name of the field the caret is in, on the page as it stands: two of one dialog are told apart by it.
    pub fn field_name(&mut self) -> Option<String> {
        self.lay_out()?;
        self.laid.as_ref()?.placed.caret_name()
    }

    /// Whether what was just pressed, by its name, is the field that has the keys: its soft keyboard is asked for again where it is not up.
    /// Ai's message, the setup of Ai and a dialog keep the keys as their keyboard is put away, and nothing changes as they are pressed (B1447).
    pub fn pressed_its_field(&mut self, pressed: &str) -> bool {
        self.field_name().is_some_and(|name| name == pressed)
    }

    /// The page for a screen reader, when one listens and it was not told of this one yet.
    pub fn telling(&mut self) -> Option<accesskit::TreeUpdate> {
        if self.settling.take_if(|at| *at <= Instant::now()).is_some() {
            self.heard_whole = false;
        }
        if !self.read || self.heard_whole {
            return None;
        }
        self.lay_out()?;
        self.heard_whole = true;
        self.written = self.shell.written(&mut self.app).map(|(text, caret)| (text, (caret.from, caret.at)));
        Some(self.tell())
    }

    /// The whole page as it stands, for a reader that has just begun; empty while nothing is laid out.
    pub fn tell(&self) -> accesskit::TreeUpdate {
        let mut page = self.said();
        if let Some(words) = self.app.aloud.reads_step(&page) {
            let had = self.app.aloud.said().len();
            self.app.says(&words);
            page.inside.extend(self.app.aloud.said().into_iter().skip(had));
        }
        if let Some(open) = &self.companion {
            let on = open.field.and_then(|field| reader::handled(&page, field.name()));
            return reader::tree(&page, on, "Duel Companion", None);
        }
        let on = self.laid.as_ref().and_then(|laid| self.shell.reads_on(&self.app, &laid.placed));
        // A dialog's field goes on showing its caret as the keys go on to its buttons, so it has them only where nothing else does.
        let field = self.laid.as_ref().and_then(|laid| laid.placed.caret_name());
        let on = on.as_deref().or(field.as_deref());
        let on = if on.is_none() && self.settling.is_some() { None } else { page.focused(on) };
        let written = on.zip(self.written.clone()).map(|(id, (text, chosen))| reader::Written { id, text, chosen });
        let mut tree = reader::tree(&page, on, self.shell.on().title(), written.as_ref());
        // The field keeps the keys, and a listener follows the row the arrows are at.
        let among = self.shell.reads_among(&self.app).and_then(|name| page.focused(Some(&name)));
        if let (Some(field), Some(row)) = (on, among.filter(|row| Some(*row) != on)) {
            reader::follows(&mut tree, field, row);
        }
        tree
    }

    /// The page as it is laid out, in the kit's words for a reader.
    fn said(&self) -> neue_kit::reader::Said {
        let Some(laid) = &self.laid else { return reader::nothing() };
        if self.companion.is_some() {
            return laid.placed.said_of(neue_pages::companion::TAP);
        }
        let mut page = laid.placed.said();
        page.inside.extend(self.app.aloud.said());
        page
    }

    /// Something a screen reader asked of the page: done as the hand it stands for would do it.
    pub fn asked_by_reader(&mut self, request: &accesskit::ActionRequest) -> Outcome {
        let asked = reader::asked(&self.said(), request);
        if self.companion.is_some() {
            return asked.map_or_else(Outcome::default, |asked| self.companion_asked(asked));
        }
        match asked {
            Some(reader::Asked::Of(does, ask)) => self.dispatch(Input::Asked(&does, ask)),
            Some(reader::Asked::Write(does, words)) => {
                self.dispatch(Input::Asked(&does, neue_pages::desk::Ask::Focus));
                self.dispatch(Input::Query(&words))
            }
            None => Outcome::default(),
        }
    }

    /// The same of the companion, which has hands of its own.
    fn companion_asked(&mut self, asked: reader::Asked) -> Outcome {
        let (does, words) = match asked {
            reader::Asked::Write(does, words) => (does, Some(words)),
            reader::Asked::Of(does @ Does::Hands(_), Asks::Press | Asks::Focus) => (does, None),
            reader::Asked::Of(Does::Scrolls(name), ask @ (Asks::On | Asks::Back)) => {
                let (Some(open), Some(laid)) = (&mut self.companion, &self.laid) else { return Outcome::default() };
                let Some(r) = laid.placed.whole(&name) else { return Outcome::default() };
                let by = (r[3] - r[1]) * if ask == Asks::On { MOST_OF } else { -MOST_OF };
                if !open.scroll(&name, by, &laid.placed) {
                    return Outcome::taken();
                }
                self.invalidate();
                return Outcome::done();
            }
            reader::Asked::Of(..) => return Outcome::default(),
        };
        let Does::Hands(name) = does else { return Outcome::default() };
        let at =
            self.laid.as_ref().and_then(|laid| laid.placed.targets(&name).into_iter().find(|(own, _)| *own == name));
        let Some((_, r)) = at else { return Outcome::default() };
        let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        let outcome = self.companion_input(Input::Released(x, y, Button::Primary));
        if let Some(words) = words {
            self.companion_typed(&words, words.len(), None);
            return Outcome::done();
        }
        outcome
    }

    /// Whether Material's ground moves at `time`: the person lets it (*Motion*, and the device's own switch), somebody is
    /// there, and nothing a hand moves has the window's frames.
    fn ground_moves(&self, time: i64) -> bool {
        self.companion.is_none()
            && self.app.settings().material_motion
            && !self.still
            && self.app.ambient.awake(time)
            && !self.shell.moves_something(&self.app)
    }

    /// Whether the device was asked for no motion (Android's *Remove animations*): what would glide or fade is there at once,
    /// and what moves by itself does not.
    pub fn keep_still(&mut self, still: bool) {
        if std::mem::replace(&mut self.still, still) != still {
            neue_pages::motion::stand_still(still);
            self.invalidate();
        }
    }

    /// Milliseconds on the hands' clock.
    pub fn now(&self) -> i64 {
        i64::try_from(self.started.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    /// The page laid out at the window's size and density, unless it is laid out already; none while the window has
    /// no size.
    pub fn lay_out(&mut self) -> Option<&Laid> {
        let window = self.window?;
        if window.width == 0 || window.height == 0 {
            return None;
        }
        if self.laid.is_none() {
            // The whole interface at the size chosen for it (`LocalDensity`, `NeueApp.kt`).
            let density = window.density * self.app.settings().scale;
            let (look, high) = self.app.look();
            let look = self.companion.as_ref().map_or(look, |open| open.look(look));
            let kit = Kit::new(self.fonts.clone(), *tokens().colors(look, high), density);
            let kit = Kit { making: self.making.as_ref().map(|making| making.words.clone()), ..kit };
            let (width, height) = (window.width as i32, window.height as i32);
            if self.companion.is_none() {
                self.shell.prepare(&mut self.app, (width, height));
            }
            let mut placed = self.placed(&kit, width, height);
            // A card with no address to ask is a failed picture at once; drawn again, it shows its name.
            let failed = self.ask_pictures();
            if self.companion.as_mut().is_some_and(|open| open.picture_failed(&self.app.faces)) || failed {
                placed = self.placed(&kit, width, height);
                self.app.faces.settle();
            }
            let mut laid = Laid { placed, kit, size: (window.width, window.height), look, above: None };
            // What is under a pointer that did not move, and the caret a field follows, whatever changed the page: an input,
            // the other player, or something a thread brought.
            for _ in 0..SETTLES {
                if self.companion.is_some() || !self.shell.settle(&mut self.app, &laid.drawn()) {
                    break;
                }
                laid.placed = self.placed(&laid.kit, width, height);
                self.ask_pictures();
            }
            self.laid = Some(laid);
        }
        self.laid.as_ref()
    }

    /// The page on show, placed in a window `width` × `height` pixels: the companion while it is open, else the builder.
    fn placed(&self, kit: &Kit, width: i32, height: i32) -> Placed {
        let Some(open) = &self.companion else { return self.shell.lay_out(kit, &self.app, width, height) };
        self.app.faces.frame();
        let kit = kit.clone().for_touch(self.app.builder.form.touch());
        let page = companion_page(&kit, open, &self.app.builder, &self.app.faces, width, height);
        measure(&page, Constraints::fixed(width, height))
    }

    /// The page as last laid out, if it is.
    pub fn laid(&self) -> Option<&Laid> {
        self.laid.as_ref()
    }

    /// The pictures of the cards just drawn that are not here, asked for in the order they were drawn, in place of
    /// what was asked before; whether a card drawn has no address to ask, and so failed now.
    fn ask_pictures(&mut self) -> bool {
        let drawn = self.app.faces.settle();
        self.app.faces.fetch(self.pictures.is_some());
        let Some(pictures) = &mut self.pictures else {
            // A scene has its own pictures and no originals.
            if let Some(passcode) = self.app.faces.wanted_whole() {
                self.app.faces.fail(whole(passcode));
                return true;
            }
            return false;
        };
        let mut wanted = Vec::new();
        let mut failed = false;
        // What something being made waits for comes after what is on screen.
        for passcode in drawn.into_iter().chain(self.app.faces.owed()) {
            if self.app.faces.has(passcode) || self.app.faces.given_up(passcode) || self.app.faces.has_sharp(passcode) {
                continue;
            }
            // `card.imageUrlSmall ?: card.imageUrl` (`NeueCard.kt:399`); none, or one the preview may not ask, fails.
            // An alternate artwork's is its own (`CardArt.show`).
            let card =
                self.app.builder.cards.by_id(CardId(passcode)).map(|c| card_art::show(c, Some(CardId(passcode))));
            match card.and_then(|c| c.image_url_small.or(c.image_url)) {
                Some(url) if pictures.may_ask(&url) => wanted.push((passcode, url)),
                _ => {
                    self.app.faces.fail(passcode);
                    failed = true;
                }
            }
        }
        // The card shown alone is drawn from its whole original, once it is here (`ArtLibrary.want`).
        let alone = self.companion.as_ref().filter(|open| !open.words).and_then(|open| open.reading);
        // On a phone it waits, as the library of them does, for a network that costs nothing (`ArtLibrary.enable`).
        if let Some(id) = alone
            && !self.app.faces.has_whole(id.0)
            && !self.app.faces.failed(whole(id.0))
            && (self.app.faces.whole_kept(id.0) || self.app.on_free_network())
            && let Some(url) = self.app.builder.cards.by_id(id).and_then(|card| card.image_url.as_ref())
            && pictures.may_ask(url)
        {
            wanted.push((whole(id.0), url.clone()));
        }
        // So is one shown full screen, which waits as well; and the one whose frame is kept round the person's own art,
        // which does not (`ArtCropDialog.kt`: `library.ensure`). Whichever of its artworks that is.
        if let Some(passcode) = self.app.faces.wanted_whole()
            && (!self.app.faces.whole_waits() || self.app.faces.whole_kept(passcode) || self.app.on_free_network())
        {
            let card =
                self.app.builder.cards.by_id(CardId(passcode)).map(|c| card_art::show(c, Some(CardId(passcode))));
            if let Some(url) = card.and_then(|c| c.image_url).filter(|url| pictures.may_ask(url)) {
                wanted.push((whole(passcode), url));
            } else {
                self.app.faces.fail(whole(passcode));
                failed = true;
            }
        }
        self.wanted = wanted;
        // Both windows' are asked for, this one's first.
        let beside = self.other.iter().flat_map(|other| &other.wanted);
        pictures.want(self.wanted.iter().chain(beside).cloned().collect());
        failed
    }

    /// The library of every card's original opened, fetched by `ways`; there is none where the folder cannot be used.
    pub fn opens_art(&mut self, ways: Arc<dyn Ways>) {
        if let Some(library) = art_library::opened_by(&mut self.app, ways, Manners::default())
            && let Some(pictures) = &mut self.pictures
        {
            pictures.originals(library);
        }
    }

    /// A card's picture arrived, or (`None`) could not be had: the page is laid out again with it.
    pub fn picture(&mut self, passcode: i32, image: Option<Image>) {
        match image {
            Some(image) if passcode < 0 => self.app.faces.put_whole(whole(passcode), image),
            Some(image) => self.app.faces.put(passcode, image),
            None => self.app.faces.fail(passcode),
        }
        self.invalidate();
    }

    /// A card's picture could not be asked for: there is no network. It is asked for once more in a while (B792).
    pub fn picture_missed(&mut self, passcode: i32) {
        self.app.faces.miss(passcode);
        self.missed_at = self.missed_at.or(Some(self.now()));
        self.invalidate();
    }

    /// The device is on a network again: what could not be had for want of one is asked for as soon as somebody is there.
    pub fn network_back(&mut self) {
        if self.app.faces.missing() {
            self.missed_at = Some(self.now() - MISSED_FOR_MS);
        }
    }

    /// Whether a card on screen is its name for want of a network, and somebody is there to see it.
    pub fn misses_pictures(&self) -> bool {
        self.app.faces.missing() && self.app.ambient.awake(self.now())
    }

    /// The pictures on screen that failed for want of a network asked for once more, when it is time and somebody is there; else
    /// when that is. None while nothing on screen failed so, or nobody will be there then: whoever comes back asks for them.
    fn asks_again(&mut self) -> Option<Instant> {
        if !self.app.faces.missing() {
            self.missed_at = None;
            return None;
        }
        // One that failed while it was off the screen, and is back on it, counts from now.
        let now = self.now();
        let at = *self.missed_at.get_or_insert(now) + MISSED_FOR_MS;
        if !self.app.ambient.awake(now.max(at)) {
            return None;
        }
        if now < at {
            return Some(Instant::now() + Duration::from_millis((at - now).unsigned_abs()));
        }
        self.missed_at = None;
        self.app.faces.ask_again();
        self.invalidate();
        None
    }

    /// The page painted on `canvas`, as last laid out: its paper, the page, and the cursor's caption over everything.
    /// Nothing while it is not laid out.
    pub fn paint(&mut self, canvas: &Canvas) {
        let Some(laid) = &mut self.laid else { return };
        let size = (laid.size.0 as i32, laid.size.1 as i32);
        let material = (laid.look == Look::Material).then(|| &self.app.settings().material);
        // What stood on it is not known by this one: whoever asks next is told all of it.
        (laid.above, self.was) = (None, None);
        self.app.faces.lights().is_not_told();
        self.app.faces.lights().paints(canvas);
        self.ground.paint(canvas, &laid.kit, material, size, &mut laid.placed);
        self.painted(canvas);
    }

    /// Where the page, as last laid out, is another than when this was last asked, in the window's pixels, which is then to be painted by
    /// [`Self::paint_changed`]; none where all of it may be (`docs/rust/handoff/painted-in-part.md`).
    pub fn changed(&mut self) -> Option<Vec<IRect>> {
        let laid = self.laid.as_mut()?;
        let size = (laid.size.0 as i32, laid.size.1 as i32);
        let material = (laid.look == Look::Material).then(|| &self.app.settings().material);
        let of = (&self.shell, &self.app);
        // The page before it, where it was laid out by the same kit.
        let mut was =
            self.was.take().filter(|was| was.size == laid.size && was.look == laid.look && was.kit.is_as(&laid.kit));
        let before = was.as_mut().and_then(|was| Some((&was.placed, was.above.take()?)));
        let placed = (&laid.placed, before);
        let changed = above::changed(&mut self.ground, &mut laid.above, (&laid.kit, material), of, placed, size);
        // Two windows light the same cards, so neither knows how the other left them.
        changed.filter(|_| self.other.is_none())
    }

    /// The page painted as [`Self::changed`] just found it: `boxes` of it, and whatever else that takes outside them, which is not to
    /// be shown; all of it where there are none.
    pub fn paint_changed(&mut self, canvas: &Canvas, boxes: Option<&[IRect]>) {
        let Some(laid) = &mut self.laid else { return };
        let lights = self.app.faces.lights();
        // Something that never rests, Ai's face, does not put it off for ever.
        let now = Instant::now();
        self.parted_since = boxes.and(self.parted_since.or(Some(now)));
        self.heals_at = self.parted_since.map(|since| (now + HEALS_AFTER).min(since + HEALS_WITHIN));
        if let Some(boxes) = boxes {
            lights.paints_in(boxes);
            self.ground.paint_in(canvas, &laid.kit, &mut laid.placed, boxes);
            lights.painted_in();
        } else {
            lights.paints(canvas);
            self.ground.paint_again(canvas, &laid.kit, &mut laid.placed);
        }
        self.painted(canvas);
    }

    /// What stands over the page painted, and what follows from a frame.
    fn painted(&mut self, canvas: &Canvas) {
        let Some(laid) = &self.laid else { return };
        let size = (laid.size.0 as i32, laid.size.1 as i32);
        // The cursor's caption over everything; the triangle is the system's own pointer.
        above::draw(canvas, &laid.kit, (&self.shell, &self.app), &laid.placed, size);
        // Another card may be under a pointer that did not move.
        self.app.faces.lights().settle();
        chessy::stage::painted(&self.app, self.now());
        self.shine();
        if !self.drawn {
            // What waited for the first frame is begun.
            self.drawn = true;
            self.app.waker.wake();
        }
        let now = i64::try_from(self.started.elapsed().as_nanos()).unwrap_or(i64::MAX).max(1);
        if self.app.meter.as_mut().is_some_and(|meter| meter.drew(now)) {
            // Its line is set anew with the frame it asks for next.
            self.unlays();
        }
    }

    /// The screen shows so many frames a second: neither the frame meter nor what moves asks for more.
    pub fn set_frames(&mut self, a_second: f64) {
        if a_second >= 1.0 {
            self.frame = Duration::from_secs_f64(1.0 / a_second);
            self.told_frames = true;
        }
    }

    /// What moves on the page takes no more steps than the screen shows frames: sixty a second where the system does not say how many that is.
    pub fn paces(&mut self) {
        self.pace.keep();
    }

    /// How many frames a second the screen shows, where the system said.
    pub fn screen(&self) -> Option<f64> {
        self.told_frames.then(|| 1.0 / self.frame.as_secs_f64())
    }

    /// Once a page that was painted in part has stood still a moment it is painted whole, once: a point that was left as it was, by a part
    /// that says nothing of a change, does not stay on the screen. When that is, where it is still to be.
    fn heals(&mut self) -> Option<Instant> {
        let at = self.heals_at?;
        if Instant::now() < at {
            return Some(at);
        }
        self.heals_at = None;
        self.was = None;
        if let Some(laid) = &mut self.laid {
            laid.above = None;
            self.redraw = true;
        }
        None
    }

    /// The next frame for the frame meter, which has to see every one while it is shown; none while it is not.
    fn meter_tick(&mut self) -> Option<Instant> {
        if self.app.meter.is_none() || self.hidden {
            self.metered = None;
            return None;
        }
        let now = Instant::now();
        match self.metered {
            Some(at) if now < at => {}
            // One late by more than a frame is not made up for.
            at => {
                self.redraw = true;
                self.metered =
                    Some(at.map(|at| at + self.frame).filter(|next| *next > now).unwrap_or(now + self.frame));
            }
        }
        self.metered
    }

    /// One input to the builder's hands, against the page as it is drawn; then the page laid out again if it changed,
    /// and the deck's save put off until the edits stop.
    pub fn dispatch(&mut self, input: Input<'_>) -> Outcome {
        let time = self.now();
        if !matches!(input, Input::Tick) {
            self.somebody(time);
        }
        if let Input::LetGo(key) = input {
            // Heard whatever stands over the window, and while it is too small for a page: a key is not down for ever.
            let outcome = self.shell.let_go(&mut self.app, key);
            if outcome.redraw {
                self.invalidate();
            }
            return outcome;
        }
        if self.companion.is_some() {
            return self.companion_input(input);
        }
        if self.lay_out().is_none() {
            return Outcome::default();
        }
        let Some(laid) = &self.laid else { return Outcome::default() };
        let filled = self.app.immersive();
        let outcome = self.shell.input(&mut self.app, &laid.drawn(), input, time);
        // A tick says itself whether the window beside this one moved: the presenter's clock is not on it.
        let beside = !matches!(input, Input::Tick) || self.app.beside_changed;
        match input {
            Input::Moved(x, y) => self.ground.points(Some((x, y)), nanos(time)),
            Input::Finger(finger) => self.ground.points(Some((finger.x, finger.y)), nanos(time)),
            Input::Left => self.ground.points(None, nanos(time)),
            _ => {}
        }
        self.after(outcome, filled, beside)
    }

    /// One of the desk's actions done for Claude at the desk (`OperatorActing.asOperator { h.run(action) }`), as its key does it;
    /// none while there is no window for it to be done in.
    pub fn act(&mut self, action: DeskAction) -> Option<Outcome> {
        self.acts(&|app: &mut App| app.run(action))
    }

    /// The same of the palette's command that says `words`, where `refused` has nothing against it (improvement 28).
    ///
    /// # Errors
    ///
    /// There is none, and the nearest are said; or why it is not done.
    pub fn command(
        &mut self,
        words: &str,
        refused: impl Fn(&App, &neue_pages::shell::Command) -> Option<String>,
    ) -> Result<String, String> {
        const NEAR: usize = 12;
        let found = self.shell.command(&self.app, words).map_err(|near| {
            let near: Vec<String> = near.into_iter().take(NEAR).map(|row| format!("\u{201c}{row}\u{201d}")).collect();
            if near.is_empty() { String::new() } else { format!(" The palette has {}.", near.join(", ")) }
        });
        let row = found.map_err(|near| {
            format!("No action named {words}, and no command of the palette with those words.{near} Names are DeskShortcuts' (SAVE, UNDO, GO_DUEL\u{2026}).")
        })?;
        if let Some(why) = refused(&self.app, &row) {
            return Err(why);
        }
        self.acts(&*row.does).ok_or("No window is open, so nothing was done.")?;
        Ok(row.label)
    }

    fn acts(&mut self, deed: &dyn Fn(&mut App)) -> Option<Outcome> {
        let time = self.now();
        self.lay_out()?;
        let laid = self.laid.as_ref()?;
        let filled = self.app.immersive();
        self.app.at_desk = true;
        let outcome = self.shell.does(&mut self.app, &laid.drawn(), deed, time);
        self.app.at_desk = false;
        Some(self.after(outcome, filled, true))
    }

    /// What an input or an action came to: the page laid out again if it changed, and its edits kept a moment later. `filled` is
    /// whether the page filled the screen before it, `beside` whether the window beside this one is to be drawn again.
    fn after(&mut self, outcome: Outcome, filled: bool, beside: bool) -> Outcome {
        if outcome.redraw && self.app.immersive() != filled {
            // The window is about to have another size: the page is laid out once, at that one.
            self.invalidate_own();
        } else if outcome.redraw {
            self.invalidate_own();
            // The card under a pointer that did not move, once the page is laid out again.
            if self.lay_out().is_some()
                && let Some(laid) = &self.laid
                && self.shell.settle(&mut self.app, &laid.drawn())
            {
                self.invalidate_own();
            }
        }
        self.app.beside_changed = beside;
        // What one window changes of the deck, the settings or anything else they share is seen in the other.
        if outcome.redraw || outcome.edited {
            self.invalidate_other();
        }
        // What moved is read as the page is painted: the page stands as it is laid out.
        self.redraw |= outcome.repaint;
        let of = (&self.shell, &self.app);
        self.redraw |= self
            .laid
            .as_ref()
            .is_some_and(|laid| laid.above.as_ref().is_some_and(|above| !above.is_as(of, &laid.placed)));
        self.edited(outcome);
        self.follow();
        self.shine();
        outcome
    }

    /// The light moved on a card's foil: the page as it is laid out is painted again.
    fn shine(&mut self) {
        self.redraw |= self.app.faces.lights().take_repaint();
    }

    /// Whether the light on the cards follows how the phone is held (`rememberDeviceTilt`): there is foil to light, the person
    /// left it on, and the page on show draws a card that shines.
    pub fn lit_by_tilt(&self) -> bool {
        self.foil_leans() || self.ground_leans()
    }

    /// Whether Material's ground parts by how a phone is held (`GroundTilt`): only while it may move.
    fn ground_leans(&self) -> bool {
        self.app.look().0 == Look::Material
            && self.app.builder.form.phone()
            && self.app.settings().material.react.part.on
            && self.ground_moves(self.now())
    }

    fn foil_leans(&self) -> bool {
        let state = &self.app.builder;
        let bare = matches!(self.shell.on(), PageId::Settings | PageId::World);
        self.companion.is_none()
            && state.form.touch()
            && state.prefs.foil_tilt
            && state.prefs.foil
            && (!bare || neue_pages::showcase::is_open(&self.app))
    }

    /// How the phone is tipped now, -1 to 1 each way, or none while its sensors are not listened to: the light on every card
    /// no finger is over.
    pub fn tipped(&mut self, tilt: Option<(f32, f32)>) {
        self.app.faces.lights().tip(tilt.filter(|_| self.foil_leans()));
        self.ground.tips(tilt.filter(|_| self.ground_leans()));
        self.shine();
    }

    /// What was asked while an input was answered that is the host's own to do; a picker and the camera are the window's
    /// ([`Host::take_window_asks`]). Then the settings that changed, owed to be kept.
    fn follow(&mut self) {
        let (own, windows): (Vec<_>, Vec<_>) = std::mem::take(&mut self.app.asked)
            .into_iter()
            .partition(|ask| matches!(ask, menus::Ask::Companion | menus::Ask::Rotate));
        self.app.asked = windows;
        for ask in own {
            if ask == menus::Ask::Companion {
                self.open_companion();
            } else {
                self.rotate();
                self.invalidate();
            }
        }
        self.leave_standing();
        let state = &self.app.builder;
        // One with changes when Auto save is turned on is owed a save, whatever is changed next (B358).
        let saved = neue_pages::library::being_saved(&self.app);
        if self.save_at.is_none()
            && state.prefs.auto_save
            && self.app.library.is_some()
            && owes_deck(&self.app)
            && !saved
        {
            self.save_at = Some(Instant::now() + AUTO_SAVE);
        }
        let classic = (state.format, state.prefs.search_effects);
        let changed = (self.app.take_unsaved(), std::mem::replace(&mut self.classic, classic) != classic);
        // What Prep and a web were typed waits with them, a moment from the last key.
        let typed = prep::typed(&mut self.app) | webs::typed(&mut self.app);
        if (changed != (false, false) || typed) && self.app.library.is_some() {
            self.keep_at = Some(Instant::now() + KEEP_SETTINGS);
            self.owed = (self.owed.0 | changed.0, self.owed.1 | changed.1);
        }
    }

    /// Where the window stands, kept with the settings: the next one opens there (`NeuePreferences.window`). Nothing drawn
    /// depends on it.
    pub fn stands(&mut self, bounds: WindowBounds) {
        if self.app.settings().window.as_ref() != Some(&bounds) {
            self.app.update_settings(|settings| settings.window = Some(bounds));
            self.follow();
        }
    }

    /// The window no longer fills the screen by the system's own doing: immersive mode is left with it.
    pub fn left_full_screen(&mut self) {
        if self.app.immersive() {
            self.shell.leave_immersive(&mut self.app);
            self.invalidate();
        }
    }

    /// What was asked for that only the window can answer: a file, the camera, a picture.
    pub fn take_window_asks(&mut self) -> Vec<menus::Ask> {
        std::mem::take(&mut self.app.asked)
    }

    /// Back, the system's or a key: the companion's while it is open, else the window's own chain. Whether there was
    /// anything to put away.
    pub fn back(&mut self) -> Option<&'static str> {
        if self.companion.is_some() {
            return self.companion_back();
        }
        let went = self.shell.back(&mut self.app);
        if went {
            self.follow();
            self.invalidate();
        }
        went.then_some("put away what was on top")
    }

    /// Whether Back has anything to put away.
    pub fn may_go_back(&self) -> bool {
        self.companion.is_some() || self.shell.may_go_back(&self.app)
    }

    /// The app is closing, or leaving the screen of a phone or tablet, which may end it there: what waits is written, the
    /// World's editor and desktop with it, a take under way is kept, and the deck is saved where Auto save owes it. One it does
    /// not, or that could not be saved, is copied beside the library.
    pub fn closing(&mut self) {
        self.keeps_first();
        let refused = self.last.refused();
        self.leaves_word_of(&refused);
        // Whoever goes on after all waits for the library as ever.
        if let Some(library) = &self.app.library {
            library.waits_as_ever();
        }
    }

    /// The app is closing: the deck and the settings are asked of the library's thread, and whether that takes longer than `at_most`,
    /// so that the person can be told ([`last::SLOW`]) before [`Host::keeps_first`] waits for it with the window standing still.
    pub fn keeps_slowly(&mut self, at_most: Duration) -> bool {
        self.asks_to_keep();
        let slow = self.app.library.as_ref().is_some_and(|library| !library.settled_within(at_most));
        if slow {
            neue_pages::library::hurries(&self.app, true);
            self.app.note(last::SLOW.to_string());
            self.invalidate();
        }
        slow
    }

    /// The deck, where Auto save owes it, and the settings asked of the library's thread, before whatever can wait there.
    fn asks_to_keep(&mut self) {
        self.follow();
        if let Some(library) = &self.app.library {
            library.waits_once();
        }
        if self.app.builder.prefs.auto_save {
            self.save_away();
        }
        if backups::settling(&self.app) {
            // Heard of first, they go over whatever was changed here, and written, since they were asked for.
            if self.app.library.as_ref().is_some_and(|library| library.settled_within(library.left())) {
                backups::follow(&mut self.app);
            }
        }
        if backups::settling(&self.app) {
            // Those of a restore are the ones to be there.
            self.app.take_unsaved();
            self.owed = (false, false);
            return;
        }
        self.keep_away();
    }

    /// The app is closing, and this comes before anything else there that may take its time or fail; and once more after it. The deck and
    /// the settings are asked of the library's thread, and what lies in files is kept while they wait there: another program can hold
    /// the library, and nothing of the person's work stands behind that. Then they are waited for.
    pub fn keeps_first(&mut self) {
        self.asks_to_keep();
        self.keeps_files();
        self.keeps_library();
    }

    /// The deck and the settings, by what the last line calls them, that are not in the library.
    fn owed_there(&self) -> [(&'static str, bool); 4] {
        let owes = owes_deck(&self.app);
        // One the person asked for is on its way, whatever Auto save says.
        let asked = self.app.builder.prefs.auto_save || neue_pages::library::being_saved(&self.app);
        let deck = owes && asked && self.app.library.is_some();
        let settings = self.owed != (false, false)
            || self.keeping.as_ref().is_some_and(|keeping| keeping.owed != (false, false))
            || webs::owed(&self.app)
            || prep::owed(&self.app);
        [
            (last::DECK, deck),
            (last::COPY, owes && !deck && self.app.folder.is_some()),
            (last::DUPLICATE, neue_pages::library::copies_wait(&self.app)),
            (last::SETTINGS, settings),
        ]
    }

    /// What waits to be written in files of its own as the app closes, and a copy of the deck where the library has not taken it yet.
    fn keeps_files(&mut self) {
        let last = self.last.clone();
        let duel = |app: &App| app.held::<Duels>().is_some_and(Duels::unsaved);
        let slides = |app: &App| app.held::<Presentations>().is_some_and(Presentations::unsaved);
        let files = [
            (last::DUEL, duel(&self.app)),
            (last::WORLD, world::owes(&self.app)),
            (last::SLIDES, slides(&self.app)),
            (last::UNSENT, neue_pages::ai::hands::owes_unsent(&self.app)),
        ];
        for (what, _) in self.owed_there().into_iter().chain(files).filter(|(_, owed)| *owed) {
            last.owes(what);
        }
        if self.app.library.as_ref().is_some_and(|library| !library.idle()) {
            last.at("the copy of a deck nobody saved");
            self.copy_early();
        }
        last.at("the duel");
        if self.app.held::<Duels>().is_some() {
            self.app.with(|duels: &mut Duels, app| duels.gives_back_all(app));
        }
        self.keep_duel();
        last.done(last::DUEL, duel(&self.app));
        last.at("the World");
        let kept = world::keep(&mut self.app);
        last.done(last::WORLD, !kept);
        last.at_for("a take or the slides", last::TAKES);
        present::holder::closing(&mut self.app);
        last.done(last::SLIDES, slides(&self.app));
        last.at("the words typed to Ai");
        let kept = neue_pages::ai::hands::keep_unsent(&mut self.app);
        last.done(last::UNSENT, !kept);
        // A dialog may ask the library whether its deck is still there, which is why it comes last of the files.
        last.at("what is half written in a dialog");
        let kept = self.app.keeps_drafts();
        if let Err(why) = &kept {
            (self.say)(&format!("what was being written was not kept: {why}"));
        }
        last.done(last::DRAFTS, kept.is_err());
    }

    /// What the library was asked for as the app closes, waited for: the deck, a copy of one that is not there, and the settings.
    fn keeps_library(&mut self) {
        let last = self.last.clone();
        let deck = self.owed_there()[0].1;
        last.at("the deck");
        if let Some(library) = &mut self.app.library {
            library.settle_first();
        }
        self.hears();
        // What came of them is known, whatever is still to be done there.
        for (what, _) in self.owed_there().into_iter().filter(|(what, owed)| !*owed && *what != last::COPY) {
            last.done(what, false);
        }
        last.at("the versions of the decks");
        if let Some(library) = &self.app.library {
            library.settle();
        }
        neue_pages::library::hurries(&self.app, false);
        last.at("the deck");
        // Once more what was refused, and what changed since.
        self.follow();
        if self.app.builder.prefs.auto_save && owes_deck(&self.app) {
            self.save_away();
            if let Some(library) = &self.app.library {
                library.settle();
            }
            self.hears();
        }
        last.done(last::DECK, deck && owes_deck(&self.app) && (self.app.builder.prefs.auto_save || self.told.0));
        last.at("the copy of a deck nobody saved");
        let kept = self.copy_unsaved();
        last.done(last::COPY, !kept);
        last.at("the settings");
        self.keep_settings();
        last.done(last::SETTINGS, self.owed_there()[3].1);
    }

    /// The app out of sight on a phone (`MainActivity.onStop`), which may end it there and not say so: what is owed is written,
    /// and a take being recorded is kept as it stands. A video being made goes on for as long as the phone lets it.
    pub fn out_of_sight(&mut self) {
        if self.app.builder.prefs.auto_save {
            self.save();
        }
        // Before anything that may take its time: the system gives a few seconds, and says nothing when they are over (B1815).
        if owes_deck(&self.app) && !neue_pages::library::is_kept(&self.app) {
            self.copy_early();
        }
        self.keep_duel();
        world::keep(&mut self.app);
        present::holder::out_of_sight(&mut self.app);
        neue_pages::ai::hands::keep_unsent(&mut self.app);
        self.app.out_of_sight();
        // What changed since the last input is owed with the rest.
        self.follow();
        self.keep_settings();
        self.outlives_being_put_down();
    }

    /// An update handed to Android's installer (`NeueUpdates.beforeInstaller`): its prompt only pauses the app, and ends it with no
    /// word once the person says yes, so everything is kept as it is on leaving, the deck whatever Auto save says.
    pub fn before_the_installer(&mut self) {
        self.save();
        self.out_of_sight();
    }

    /// The duel's last move in its file, waited for.
    fn keep_duel(&mut self) {
        if self.app.held::<Duels>().is_some() && !self.app.with(|duels: &mut Duels, _| duels.close()) {
            (self.say)("the duel in play was not kept as it stands");
        }
    }

    /// The system wants memory back, `some` of it or all there is: the pictures kept so that the next look is quicker, and what
    /// Skia keeps for the same. Nothing the person made is kept there.
    pub fn short_of_memory(&mut self, some: bool) {
        self.was = None;
        self.app.faces.let_go(some);
        skia_safe::graphics::purge_all_caches();
    }

    /// The settings that changed kept now, and what was typed on Prep: a moment after they changed, and as the window closes,
    /// as Kotlin's writes them. A settings document this build cannot read whole is not written over, and that is said.
    pub fn keep_settings(&mut self) {
        // One changed since the last input counts too.
        self.owed.0 |= self.app.take_unsaved();
        self.keep_owed(true);
    }

    /// The settings something just changed kept now, and not a moment from now: for whoever is about to say that they are.
    pub fn keep_changed(&mut self) {
        self.follow();
        if self.owed != (false, false) {
            self.keep_settings();
        }
    }

    /// The library opened anew where its drive went away and is back ([`neue_store::again`]). What is owed may be written to it
    /// only where it is as this window last saw it: a drive may have been at another computer meanwhile, whose work is the newer.
    fn library_again(&mut self) -> Back {
        let (Some(root), Some(library)) = (self.app.folder.clone(), &self.app.library) else { return Back::Away };
        if !neue_store::gone(library) || !neue_store::stands(&root) {
            return Back::Away;
        }
        // The folder is held by a file that went with the drive. One that another app holds by now is its own.
        self.hold = None;
        match root.hold(Duration::ZERO) {
            Ok(None) => return Back::Away,
            // A folder that cannot be held (some shares) is used without, as it is at a start.
            hold => self.hold = hold.ok().flatten(),
        }
        // One the Kotlin app left, that was away as this app started, is kept before it is written to, as at a first start.
        if root.taken() {
            let kept = match &self.hold {
                Some(_) => neue_store::start::came_back(&root, &self.app.version).map_err(|why| why.to_string()),
                None => Err("the folder could not be held for this app alone".to_string()),
            };
            if let Err(why) = kept {
                (self.say)(&format!("the library is back and was not opened: {why}"));
                return Back::Away;
            }
        }
        // A write that was cut off as the drive went is undone by the opening, so the file is looked at after it.
        let Some(now) = neue_store::again(&root) else { return Back::Away };
        let print = neue_store::print(&root);
        let same = print.is_some() && self.seen.as_ref().is_some_and(|seen| Some(seen.print) == print);
        if let Some(library) = &mut self.app.library {
            library.replace(now);
        }
        self.seen = None;
        self.sees();
        if same {
            (self.say)("the library was opened again: the file that was open had gone away");
            return Back::Same;
        }
        (self.say)("the library was opened again, changed by another app while it was away: it is read as it stands");
        self.stands_beside();
        Back::Other
    }

    /// The library is another's work by now: the deck on the builder, if it has changes, is made a deck of its own beside it, and
    /// everything else is read from where it is kept.
    fn stands_beside(&mut self) {
        let state = &mut self.app.builder;
        let own = state.unkept();
        let mut words =
            "The drive with your decks is back, and was changed somewhere else meanwhile. What is on it stands"
                .to_string();
        if own {
            if state.deck_id.take().is_some() {
                state.name = format!("{} (from this window)", state.name);
            }
            if state.prefs.auto_save && neue_pages::library::save_builder(&mut self.app).is_err() {
                self.save_at = Some(Instant::now() + TRY_AGAIN);
            }
            let kept = if self.app.builder.dirty { "is on the builder, not saved yet" } else { "is kept beside it" };
            words = format!("{words}, and your deck {kept} as \u{201c}{}\u{201d}", self.app.builder.name);
        }
        (self.owed, self.keep_at) = ((false, false), None);
        backups::another_library(&mut self.app);
        self.told = (false, false);
        self.sees();
        self.app.note(format!("{words}. Settings and events changed here since are not kept."));
        self.follow();
        self.invalidate();
    }

    /// The library's file as it stands remembered, where this window or another thread of the app wrote to it.
    fn sees(&mut self) {
        let (Some(root), Some(library)) = (&self.app.folder, &self.app.library) else { return };
        self.saw(neue_store::seen(root, library));
    }

    /// The same as it was `seen`. Of a file that cannot be read nothing new is known, and one put in its place is not it.
    fn saw(&mut self, seen: Option<Seen>) {
        let counts = |of: &Seen| (of.own, of.others);
        if let Some(seen) = seen.filter(|seen| self.seen.as_ref().map(counts) != Some(counts(seen))) {
            self.seen = Some(seen);
        }
        self.looked = Instant::now();
    }

    /// The library is written by a thread of its own, and what the window reads for a page by itself is asked there, so that no disk
    /// holds the window: every host's, a desk's, a phone's and a test's alike.
    fn waits_for_no_disk(&mut self) {
        let waker = self.app.waker.clone();
        if let Some(library) = &mut self.app.library {
            library.goes_away(move || waker.wake());
        }
    }

    /// The library's file looked at by the library's own thread, every so often.
    fn looks(&mut self) {
        self.looked = Instant::now();
        let (Some(root), Some(library)) = (self.app.folder.clone(), &mut self.app.library) else { return };
        self.looking = Some(library.ask("a look at the file", move |library| neue_store::seen(&root, library)));
    }

    /// What the library's own thread has done since: the deck saved, the settings kept, the file looked at.
    fn hears(&mut self) {
        if let Some(asked) = &self.looking {
            match asked.now() {
                Answer::Waits => {}
                Answer::Came(seen) => {
                    self.looking = None;
                    self.saw(seen);
                }
                Answer::Never => self.looking = None,
            }
        }
        if neue_pages::library::came(&mut self.app) {
            self.invalidate();
        }
        if let Some(kept) = neue_pages::library::copies_heard(&mut self.app) {
            self.last.done(last::DUPLICATE, !kept);
            self.follow();
            self.invalidate();
        }
        if let Some(heard) = neue_pages::library::heard(&mut self.app) {
            self.deck_saved(heard);
        }
        let was = webs::writes(&self.app) || prep::writes(&self.app);
        let under_way = webs::hear(&mut self.app) | prep::hear(&mut self.app);
        // One that failed is said on the window, which nothing else may draw again for an hour.
        if was && !under_way {
            self.invalidate();
        }
        // What the disk refused of them is still owed, and tried again as the settings are; at once where a drive is back.
        if !under_way && (prep::typed(&mut self.app) | webs::typed(&mut self.app)) {
            self.keep_at = Some(
                Instant::now() + if prep::owes(&self.app) || webs::owes(&self.app) { TRY_AGAIN } else { KEEP_SETTINGS },
            );
        }
        let Some(keeping) = &self.keeping else { return };
        let (owed, kept) = match keeping.asked.now() {
            Answer::Waits => return,
            Answer::Came(kept) => (keeping.owed, kept),
            Answer::Never => {
                let failed = keeping.owed.0.then(SaveError::broke_down);
                let other = keeping.owed.1.then(SaveError::broke_down);
                (keeping.owed, Kept { failed: (failed, other), seen: None, gone: false })
            }
        };
        self.keeping = None;
        self.kept(owed, kept, true);
    }

    /// What came of the save the library's own thread was asked for.
    fn deck_saved(&mut self, heard: Heard) {
        match heard.came {
            Ok(seen) => {
                self.told.0 = false;
                self.app.notes.mended(THE_DECK);
                self.saw(seen);
                // The library has it, so what was copied for want of that is of no deck any more.
                if !owes_deck(&self.app) {
                    self.uncopy();
                }
                if heard.by_hand {
                    let said = neue_pages::library::saved_words(&self.app);
                    self.app.builder.say(said);
                }
                self.invalidate();
            }
            // Its drive went away: it may be back, and the deck is written once more then.
            Err(Unsaved { gone: true, .. }) => {
                self.write_deck();
            }
            Err(Unsaved { why, .. }) => self.not_saved(&why),
        }
    }

    /// The settings that changed kept by the library's own thread, and what was typed on Prep and in a web with them.
    fn keep_away(&mut self) {
        self.owed.0 |= self.app.take_unsaved();
        self.keep_typed();
        let mut owed = std::mem::take(&mut self.owed);
        // One that waits still is not written: this one has all of it.
        if let Some(before) = self.keeping.take() {
            owed = (owed.0 | before.owed.0, owed.1 | before.owed.1);
        }
        self.keeping = self.keep(owed).map(|asked| Keeping { owed, asked });
    }

    /// The settings' documents that are `owed` written, after all that the library was asked before.
    fn keep(&mut self, owed: (bool, bool)) -> Option<Asked<Kept>> {
        let settings = owed.0.then(|| self.app.settings().clone());
        let (classic, root) = (owed.1.then_some(self.classic), self.app.folder.clone());
        let library = self.app.library.as_mut()?;
        Some(library.ask("the settings", move |library| {
            let classic = classic.and_then(|of| prefs::save_classic_choices(library, of.0, of.1).err());
            let settings = settings.and_then(|of| prefs::save_neue_ui(library, &of).err());
            let refused = [&settings, &classic].into_iter().any(|why| matches!(why, Some(SaveError::Sqlite(_))));
            Kept {
                failed: (settings, classic),
                seen: root.and_then(|root| neue_store::seen(&root, library)),
                gone: refused && neue_store::gone(library),
            }
        }))
    }

    /// What was typed on Prep and in a web written with the settings. What the disk refused of it is still owed, and tried again as
    /// they are.
    fn keep_typed(&mut self) {
        self.keep_at = None;
        webs::keep_typed(&mut self.app);
        if prep::keep(&mut self.app) {
            self.invalidate();
        }
        if prep::typed(&mut self.app) | webs::typed(&mut self.app) {
            self.keep_at = Some(Instant::now() + TRY_AGAIN);
        }
    }

    /// `again`: whether a library that went away may be looked for once more.
    fn keep_owed(&mut self, again: bool) {
        self.keep_typed();
        // What was asked for before is done first, and heard of; what came of it is owed again where it failed.
        if let Some(library) = &self.app.library {
            library.settle();
        }
        self.hears();
        let owed = std::mem::take(&mut self.owed);
        let Some(asked) = self.keep(owed) else { return };
        let Answer::Came(kept) = asked.within(Duration::MAX) else { return };
        self.kept(owed, kept, again);
    }

    /// What came of the settings' documents that were `owed`.
    fn kept(&mut self, (settings, classic): (bool, bool), kept: Kept, again: bool) {
        let Kept { failed: (own, other), seen, gone } = kept;
        // What the disk refused is still owed; a document this build cannot read whole is never written over, however often
        // it is tried.
        if let Some(why) = &other {
            (self.say)(&format!("the format and the search were not kept: {why:?}"));
            self.owed.1 |= matches!(why, SaveError::Sqlite(_));
        }
        if let Some(why) = &own {
            (self.say)(&format!("the settings were not kept: {why:?}"));
            self.owed.0 |= matches!(why, SaveError::Sqlite(_));
        }
        if self.owed != (false, false) {
            self.keep_at = Some(Instant::now() + TRY_AGAIN);
        }
        if again && (gone || prep::owes(&self.app) || webs::owes(&self.app)) {
            match self.library_again() {
                Back::Same => return self.keep_owed(false),
                Back::Other => return,
                Back::Away => {}
            }
        }
        let failed = own.or(other);
        self.owing.why = failed.as_ref().map(ToString::to_string);
        if failed.is_none() {
            self.saw(seen);
        }
        let told = self.told.1;
        if settings || classic {
            self.told.1 = failed.is_some();
        }
        if failed.is_none() && (settings || classic) {
            self.app.notes.mended(THE_SETTINGS);
        }
        if let Some(why) = failed.filter(|_| !told) {
            let words = match why {
                SaveError::Sqlite(_) => {
                    self.owing.at = self.owing.at.or(self.keep_at);
                    format!("The settings could not be kept: {why}. They will be tried again.")
                }
                _ => "The settings kept here are ones this version cannot read whole. They are left as they are, and \
                      changes last only while the app is open."
                    .to_string(),
            };
            self.app.notes.beside(Note::failed(words).of(THE_SETTINGS));
            self.invalidate();
        }
    }

    /// After an input the window ran itself on the builder's state: the save put off as an edit puts it off, and the
    /// deck saved at once when asked.
    pub fn edited(&mut self, outcome: Outcome) {
        if outcome.edited && self.app.library.is_some() && self.app.builder.prefs.auto_save {
            self.save_at = Some(Instant::now() + AUTO_SAVE);
        }
        if outcome.save {
            // One the person asked for is answered each time.
            self.told.0 = false;
            // One the person asked for is written whatever the deck holds, and says so; Auto save's says nothing, and is owed still
            // while a backup is put back.
            if !neue_pages::library::waits_for_a_backup(&mut self.app) {
                self.save_at = None;
                neue_pages::library::save_away(&mut self.app, true);
                self.hears();
            }
        }
    }

    /// Time passed, or a thread woke the window ([`neue_pages::shell::Waker`]): the page on show is given the tick it asked
    /// for, and a save that is owed is made. When the window should look again, the earliest of all of them; none while
    /// nothing moves and nothing is owed.
    pub fn tick(&mut self) -> Option<Instant> {
        // Out of sight a camera and a microphone are let go of whatever stands over the page.
        if takes::leaves_in(&self.app) == Some(0) && takes::follow(&mut self.app) {
            self.invalidate();
        }
        if self.app.introduce() {
            self.follow();
            self.invalidate();
        }
        // Under the companion nothing of the window's own is looked at.
        let open = self.companion.is_none();
        let now = self.now();
        // The wake is taken before what a thread sent is read, so what is sent meanwhile wakes the window again.
        let woken = open && self.app.waker.take();
        if open && self.app.turn_day() {
            self.invalidate();
        }
        if open && self.app.follow_rules() {
            self.invalidate();
        }
        if open && woken {
            // What the operator says of itself, and what the threads of the backups, the updates and the diagnostics file ended
            // with; each may ask the window for
            // something.
            let (backed_up, checked) = (backups::follow(&mut self.app), updates::follow(&mut self.app));
            // A guide went up, came down or did not.
            let sited = neue_pages::site::follow(&mut self.app);
            let at_desk = operator::follow(&mut self.app);
            if diagnostics::follow(&mut self.app) || backed_up || checked || sited || at_desk {
                self.follow();
                self.invalidate();
            }
        }
        if open && background::HERE.follow(&mut self.app) {
            self.invalidate();
        }
        if open && sync::follow(&mut self.app) {
            self.follow();
            self.invalidate();
        }
        let waits = self.pace.next(self.frame, Instant::now()).is_some();
        if open && (woken || !waits && self.shell.wakes(&self.app, now).is_some_and(|at| now >= at)) {
            self.pace.takes(self.frame, Instant::now());
            self.dispatch(Input::Tick);
        }
        let moves = self.ground_moves(self.now());
        self.redraw |= self.ground.tick(nanos(self.now()), moves);
        let beside = self.in_preview(|phone| phone.tick_beside(woken)).flatten();
        self.hears();
        if self.save_at.is_some_and(|at| Instant::now() >= at) {
            self.save_away();
        }
        if self.keep_at.is_some_and(|at| Instant::now() >= at) {
            self.keep_away();
            self.hears();
        }
        if self.looked.elapsed() >= LOOKS_AGAIN {
            self.looks();
            self.hears();
        }
        let companion = self.companion_tick();
        let round = self.round_tick();
        let again = self.asks_again();
        let owing = self.kept_after_all();
        // Last, since a note may have gone and a deck been saved by all this, and nothing may happen for an hour after.
        if open {
            self.say_what_was_left();
        }
        self.leave_standing();
        // After whatever the person asked of the library; its own thread wakes the window for the next.
        if open && self.drawn {
            neue_pages::library::sweep_versions(&mut self.app);
            if let Some(without) = neue_pages::library::without_versions(&mut self.app) {
                (self.say)(&format!("decks that do not read, and were kept no version of: {without}"));
            }
        }
        // Asleep until something happens, but for a tick the page or a note asked for, a save that is owed or the round clock.
        let now = self.now();
        let tick = self
            .shell
            .wakes(&self.app, now)
            .filter(|_| open)
            .map(|at| Instant::now() + Duration::from_millis(u64::try_from(at.saturating_sub(now)).unwrap_or(0)))
            .map(|at| self.pace.next(self.frame, Instant::now()).map_or(at, |next| at.max(next)));
        // Material's next step, or the moment nobody has been there for a minute.
        let moves = self.ground_moves(now);
        let step =
            self.ground.due(nanos(now), moves).map(|due| Instant::now() + Duration::from_nanos(due.unsigned_abs()));
        let due = sync::wait(&self.app).filter(|_| open).map(|wait| Instant::now() + wait);
        let meter = self.meter_tick();
        let heals = self.heals();
        let leaves = takes::leaves_in(&self.app)
            .map(|left| Instant::now() + Duration::from_millis(u64::try_from(left).unwrap_or(0)));
        tick.into_iter()
            .chain(leaves)
            .chain(step)
            .chain(due)
            .chain(self.save_at)
            .chain(self.keep_at)
            .chain(beside)
            .chain(companion)
            .chain(round)
            .chain(again)
            .chain(owing)
            .chain(meter)
            .chain(heals)
            .chain(self.settling)
            .min()
    }

    /// Time passed in the phone's preview, `woken` by a thread or not: its page's own tick, and when it wants the next. What the
    /// app does whichever window is looked at is the main one's ([`Host::tick`]).
    fn tick_beside(&mut self, woken: bool) -> Option<Instant> {
        if self.companion.is_some() {
            return self.companion_tick();
        }
        let now = self.now();
        if woken || self.shell.wakes(&self.app, now).is_some_and(|at| now >= at) {
            self.dispatch(Input::Tick);
        }
        let moves = self.ground_moves(self.now());
        self.redraw |= self.ground.tick(nanos(self.now()), moves);
        let now = self.now();
        let step = self.ground.due(nanos(now), moves).map(|due| Duration::from_nanos(due.unsigned_abs()));
        let next = self.shell.wakes(&self.app, now);
        let next = next.map(|at| Duration::from_millis(u64::try_from(at.saturating_sub(now)).unwrap_or(0)));
        let next = step.into_iter().chain(next).min().map(|wait| Instant::now() + wait);
        next.into_iter().chain(self.round_tick()).min()
    }

    /// The deck saved to the preview's own library, when it has changed: never a scene's, and never an empty deck that
    /// was never saved, or starting afresh would put an empty one in the library.
    pub fn save(&mut self) {
        self.save_at = None;
        if owes_deck(&self.app) {
            self.write_deck();
        }
    }

    /// The deck on the builder was not saved.
    fn not_saved(&mut self, why: &str) {
        (self.say)(&format!("the deck was not saved: {why}"));
        self.refused = Some(why.to_string());
        // Said on the window once, and tried again until it is written: the deck is only in memory until then. With Auto
        // save off nothing is written unasked: what stands on the builder by then may be more than the save asked for.
        let again = self.app.builder.prefs.auto_save;
        self.save_at = again.then(|| Instant::now() + TRY_AGAIN);
        self.owing.at = self.owing.at.or(self.save_at);
        if !std::mem::replace(&mut self.told.0, true) {
            self.app.notes.beside(
                Note::failed(match (Cause::of(why), again) {
                    (Some(Cause::Full), true) => {
                        "The disk is full, so the deck is not saved yet. Make some room, and Neue saves it by itself."
                            .into()
                    }
                    (Some(Cause::Full), false) => {
                        "The disk is full, so the deck is not saved. Make some room, then save it again.".into()
                    }
                    (_, true) => format!("The deck was not saved: {why}. It will be tried again."),
                    (_, false) => format!("The deck was not saved: {why}. Save it again in a moment."),
                })
                .of(THE_DECK),
            );
            self.invalidate();
        }
    }

    /// The deck saved by the library's own thread where Auto save owes it; [`Host::hears`] is told.
    fn save_away(&mut self) {
        // Not over a deck that is being put back from a backup.
        self.save_at = backups::restoring(&self.app).then(|| Instant::now() + AUTO_SAVE);
        if self.save_at.is_none() && owes_deck(&self.app) && !neue_pages::library::being_saved(&self.app) {
            neue_pages::library::save_away(&mut self.app, false);
            self.hears();
        }
    }

    /// The deck written to the library as it stands. Whether it was; a scene has no library.
    fn write_deck(&mut self) -> bool {
        self.save_at = None;
        if self.app.library.is_none() {
            return false;
        }
        let mut saved = neue_pages::library::save_builder(&mut self.app);
        if saved.is_err() {
            match self.library_again() {
                Back::Same => saved = neue_pages::library::save_builder(&mut self.app),
                Back::Other => return !self.app.builder.dirty,
                Back::Away => {}
            }
        }
        match saved {
            Ok(()) => {
                self.told.0 = false;
                self.app.notes.mended(THE_DECK);
                self.sees();
                // Saved, it is nothing for a crash to copy.
                self.leave_standing();
                self.invalidate();
            }
            Err(why) => {
                self.not_saved(&why);
                return false;
            }
        }
        true
    }
}
