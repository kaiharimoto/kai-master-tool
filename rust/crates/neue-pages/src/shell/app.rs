//! What outlives a page (`NeueHolders` and `NeueState`): the settings, the library, the builder's deck and hands, the cards'
//! pictures, what stands over the page, and what one page keeps for another to read.

use std::any::{Any, TypeId};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use neue_core::ai::held::Standing;
use neue_core::ai::helping::Models;
use neue_core::data::pool_sync::PoolProgress;
use neue_core::duel::matches::series::night_rest::Load;
use neue_core::edition;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::desk_words;
use neue_core::model::unknown_card;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::documents;
use neue_core::stored::generated::{NeuePreferences, NeueTheme};
use neue_core::ydk::deck_file;
use neue_kit::tokens::Look;
use neue_profile::DataRoot;
use neue_store::shelf::Shelf;

use crate::brought::Waits;
use crate::library::{Every, Saving};

use super::aloud::Aloud;
use super::ambient::Ambient;
use super::choosing;
use super::dialog::{self, After, Dialog, Stands};
use super::menu::{self, Menu};
use super::meter::FrameMeter;
use super::notes::{Note, Notes};
use super::page::{Drawn, PageId};
use super::palette::Palette;
use super::waker::Waker;
use crate::art_crop::ArtCrop;
use crate::builder::{BuilderState, Preferences};
use crate::desk::{Desk, Holding};
use crate::edits::Hand;
use crate::faces::Faces;
use crate::foil::Shine;
use crate::lists::{self, Lists};
use crate::menus::Ask;
use crate::phone_preview::Viewport;
use crate::reader::shelf;
use crate::zen::Zen;
use crate::{cuts, drafts, effects, field, imports, offline, own_art, present, remote, rules, shootout, shot};

/// Something pages share that the window knows nothing of (`NeueHolders`' `by lazy`): the webs, an event, a duel. It is made
/// the first time a page asks for it, and lives as long as the app.
pub trait Held: Any {
    /// Made, from the app as it stands.
    fn make(app: &App) -> Self
    where
        Self: Sized;
}

/// What reads the other programs' work; none where it could not be read just now.
pub type Loads = Arc<dyn Fn() -> Option<Load> + Send + Sync>;

/// What takes a file by its name and what it holds, and whether it did.
type Takes = fn(&mut App, &str, &[u8]) -> bool;

/// Something the app is fetching, as the bar and the index say it (`Offline.readout`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Work {
    /// What it is.
    pub label: String,
    /// How far it has got.
    pub figure: String,
    /// The same in a sentence, for the pointer.
    pub detail: String,
}

impl Work {
    /// The card pool brought up to date, `step` how far it is (`Offline.readout`, whose other half is the art library's).
    pub fn pool(step: &PoolProgress) -> Self {
        Work {
            label: "Card pool".into(),
            figure: format!("{}%", (step.fraction() * 100.0) as i32),
            detail: format!("Updating the card pool: {}", step.words()),
        }
    }
}

/// What a window with no way to a model says. Each hands its own over as it opens its data folder (`neue_runs::talk::answers`), so
/// this is said only where that could not be used.
pub(crate) const UNREACHED: &str = "Ai cannot work in this window: the app's data folder could not be used as it opened. Close the \
                                    app and open it again.";

/// The words for something of the Kotlin app's that is not here yet.
pub(crate) fn not_here(what: &str) -> String {
    edition::THIS.says(&format!("{what} is not in this version yet."), "The app you have now has it.")
}

/// The same of a key, which is kept in that folder.
pub(crate) const UNKEPT: &str = "Nothing was saved: the app's data folder could not be used as it opened. Close the app and open it \
                                 again.";

/// A press from its going down to its coming up, on the clock the inputs are on.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tapped {
    /// When it went down.
    pub down: i64,
    /// When it came up.
    pub up: i64,
    /// Where it went down, in pixels.
    pub at: (f32, f32),
}

/// The app as every page sees it. Drawing reads it; a page's hands change it.
#[allow(clippy::struct_excessive_bools)] // What the window can do and is doing, each read alone.
pub struct App {
    /// The deck being built and the card pool.
    pub builder: BuilderState,
    /// The pointer, what it is doing to a card, and the card opened large.
    pub desk: Desk,
    /// The cards' pictures.
    pub faces: Faces,
    /// The preview's own library, its settings and its other documents; none for a scene, which is never written.
    pub library: Option<Shelf>,
    /// The builder's deck on its way to the library ([`crate::library::save_away`]).
    pub saving: Option<Saving>,
    /// The saved decks as they were last read, for the pages that show them ([`crate::library::every`]).
    pub(crate) every: Every,
    /// Whoever can reach a model for a page; none where the data folder could not be used as the window opened, and for a scene.
    pub models: Option<Arc<dyn Models>>,
    /// The preview's own folder, for what a page keeps in files; none for a scene.
    pub folder: Option<DataRoot>,
    /// Ai's files whose last read failed, though they are there (`AiFiles.unread`): what is made of nothing is not written over
    /// one.
    pub(crate) unread: RefCell<BTreeSet<String>>,
    /// What is half written in a dialog while the app is not there.
    pub(crate) drafts: RefCell<crate::drafts::Waiting>,
    /// Whether a file is held over the window, to be dropped on it.
    pub dropping: bool,
    /// The modifiers held now.
    pub holding: Holding,
    /// Whether the system has a share sheet (`Platform.canShare`).
    pub shares: bool,
    /// Whether this is the Lounge's page in a friend's browser ([`crate::lounge::guest`]): one page, its bar its own, and no
    /// keys but the duel's.
    pub guest: bool,
    /// Whether this is an Android device, whose decks are scanned and whose files are the system's.
    pub android: bool,
    /// Whether a phone or a tablet has a keyboard on it now (`NeueState.hardwareKeyboard`): the window says so.
    pub keyboard: bool,
    /// What this device is called, for its backups (`Platform.deviceName`).
    pub device: String,
    /// The Duel Companion's round clock, as the host last read it ([`crate::companion::RoundLeft`]).
    pub round: Option<crate::companion::RoundLeft>,
    /// A round was logged on Prep: the match in the Duel Companion was of it, and the host puts that away.
    pub round_logged: bool,
    /// How far this device's clock is ahead of UTC at a moment, both in milliseconds.
    pub zone: fn(i64) -> i64,
    /// Whether what the device is on the network by costs nothing (`Platform.onUnmeteredNetwork`); always, on a desk.
    pub unmetered: fn() -> bool,
    /// What it last said, and when ([`App::on_free_network`]).
    pub(super) network: Cell<Option<(i64, bool)>>,
    /// Whether Ai's panel had the page's whole room when the window was last laid out, as a small tablet gives it.
    pub(super) all_ai: Cell<bool>,
    /// How many times their size the device itself sets words (Android's font size); 1 on a desk.
    pub font_scale: f32,
    /// The app's version, as the index says it.
    pub version: String,
    /// Whether the card pool is being brought up to date.
    pub syncing: bool,
    /// What is known of the card pool, and the way to ask after it.
    pub pool: offline::Pool,
    /// What is being fetched, when the bar should say so.
    pub work: Option<Work>,
    /// A newer version that is ready.
    pub update: Option<String>,
    /// The menu open, over everything but the notes.
    pub menu: Option<Menu>,
    /// The command palette, while it is open.
    pub palette: Option<Palette>,
    /// The passing notes.
    pub notes: Notes,
    /// How many pixels of the page's foot the soft keyboard stands over: 0 while it is away, and at a desk.
    pub ime: i32,
    /// Where each scrolling box called `scroll:…` is scrolled to, in pixels.
    pub scrolls: HashMap<String, f32>,
    /// What only the window can answer, for it to take.
    pub asked: Vec<Ask>,
    /// The last press that chose something: when it went down and came up, and where.
    pub tapped: Tapped,
    /// Whether what moves by itself may move now.
    pub ambient: Ambient,
    /// Whether a screen reader listens to the window.
    pub listened: bool,
    /// What it is told of that the keys are not on.
    pub aloud: Aloud,
    /// What the pointer is told in Chessy's room. The page under it goes on having words of its own ready, and never says them there.
    pub(crate) hers: Option<crate::cursor::Caption>,
    /// Whether what is done now is done by a key, and not by a hand, a thread or Ai.
    pub by_key: bool,
    /// The control a page puts the keys on once it is laid out, by its name, and whether it is a field.
    pub keys_on: Option<(String, bool)>,
    /// Zen's clock and its hands.
    pub zen: Zen,
    /// The phone's preview, while it is open (`NeueState.preview`).
    pub preview: Option<Viewport>,
    previewing: bool,
    /// Whether what is done now is done by Claude at the desk, for the person (`OperatorActing`): a move of the duel's says so.
    pub at_desk: bool,
    /// The person asked for the app to end and start again.
    pub start_again: bool,
    /// The person lets the app close though their deck could be kept nowhere (B1747).
    pub closes_anyway: bool,
    /// The frame meter, while it is shown.
    pub meter: Option<FrameMeter>,
    /// The memory of the app and of the computer in words, where a window reads it.
    pub memory: Option<Arc<dyn Fn() -> String + Send + Sync>>,
    /// What the other programs take of the computer now, where a window can read it: what plays by night asks it, and none plays
    /// where nothing answers.
    pub load: Option<Loads>,
    /// What a thread wakes the window with: cloned into it, and called when it has something for its page.
    pub waker: Waker,
    /// Held while a guide book is read, changed and written (`BookLocks`): an agent's write taken back on another thread and a
    /// save of the person's never write over each other.
    pub books: BookLock,
    /// What takes a file for the page on show, before the builder does: set as the page is turned to, and cleared as it is
    /// turned from.
    pub(crate) taking: Option<Takes>,
    /// Who waits for a file or a picture asked of the system.
    pub(crate) waits: Waits,
    /// How many dialogs were opened.
    opened: u64,
    /// The time of the input being answered, on the clock [`Page::input`](super::Page::input) is given.
    pub time: i64,
    /// How many screens this computer has, as the window last counted them.
    pub screens: usize,
    /// The window beside this one is to be drawn again, and this one need not be.
    pub beside_changed: bool,
    /// The dialogs, the newest last.
    pub(super) dialogs: Vec<Box<dyn Dialog>>,
    /// What kind of dialog was last closed by what it was asked.
    shut: Option<TypeId>,
    /// The settings, as they are kept.
    settings: NeuePreferences,
    /// Ai's as they stand, for what works beside the window.
    pub ai_now: Standing,
    /// What the faces were last given their artworks from ([`crate::own_art`]).
    pub(crate) worn: own_art::Worn,
    /// Whether they changed since they were last kept.
    unsaved: bool,
    /// The dialog being told something is done with ([`App::finish_dialog`]).
    finished: bool,
    /// What pages share, by its type.
    held: HashMap<TypeId, Box<dyn Any>>,
    /// What of it is being changed now, off its shelf.
    out: HashSet<TypeId>,
    /// The page asked for, and what it is asked to open.
    going: Option<(PageId, Option<String>)>,
    /// The desk's actions asked for from a menu, a dialog or the palette, in order.
    doing: Vec<DeskAction>,
    /// What a field's own menu asks of it: the letter that does it with Ctrl.
    pub(super) editing: Option<&'static str>,
    /// The page on show, as the window last turned to it.
    pub(super) on: PageId,
}

/// What of the app is one window's own: the hands, and everything open over its page.
#[derive(Default)]
pub(crate) struct Own {
    pub previewing: bool,
    desk: Desk,
    dropping: bool,
    holding: Holding,
    menu: Option<Menu>,
    palette: Option<Palette>,
    notes: Notes,
    scrolls: HashMap<String, f32>,
    dialogs: Vec<Box<dyn Dialog>>,
    going: Option<(PageId, Option<String>)>,
    doing: Vec<DeskAction>,
    /// Zen's clock and hands, on the layer the window's own deck floats in.
    pub zen: Zen,
}

/// One writer of guide books at a time, on any thread (`BookLocks`).
#[derive(Debug, Clone, Default)]
pub struct BookLock(Arc<Mutex<()>>);

impl BookLock {
    /// `step`, while nobody else writes one.
    pub fn with<R>(&self, step: impl FnOnce() -> R) -> R {
        let _held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        step()
    }
}

impl App {
    /// What is this window's own put away in `other`, and the other window's in its place.
    pub(crate) fn swap_own(&mut self, other: &mut Own) {
        use std::mem::swap;
        swap(&mut self.previewing, &mut other.previewing);
        swap(&mut self.desk, &mut other.desk);
        swap(&mut self.dropping, &mut other.dropping);
        swap(&mut self.holding, &mut other.holding);
        swap(&mut self.menu, &mut other.menu);
        swap(&mut self.palette, &mut other.palette);
        swap(&mut self.notes, &mut other.notes);
        swap(&mut self.scrolls, &mut other.scrolls);
        swap(&mut self.dialogs, &mut other.dialogs);
        swap(&mut self.going, &mut other.going);
        swap(&mut self.doing, &mut other.doing);
        swap(&mut self.zen, &mut other.zen);
    }

    /// Whether this window is the phone's preview, which has none of its own (`isPhonePreview`).
    pub fn previewing(&self) -> bool {
        self.previewing
    }

    /// Everything open over the page put away, as closing it by hand does.
    pub fn put_all_away(&mut self) {
        while self.dismiss_top() {}
    }

    /// The app opened on a builder and its cards' pictures, its settings Kotlin's own but for what the builder says.
    pub fn new(builder: BuilderState, faces: Faces) -> Self {
        let mut settings = documents::default_preferences();
        let mut builder = builder;
        builder.prefs.write(&mut settings);
        builder.lists = Lists::of(&settings);
        App {
            listened: false,
            hers: None,
            by_key: false,
            keys_on: None,
            aloud: Aloud::default(),
            zen: Zen::on(builder.zen.clone()),
            builder,
            desk: Desk::new(),
            faces,
            library: None,
            saving: None,
            every: Every::default(),
            models: None,
            folder: None,
            drafts: RefCell::default(),
            unread: RefCell::default(),
            books: BookLock::default(),
            shares: false,
            dropping: false,
            holding: Holding::default(),
            guest: false,
            android: false,
            keyboard: false,
            device: "This computer".into(),
            round: None,
            round_logged: false,
            zone: |_| 0,
            unmetered: || true,
            network: Cell::new(None),
            all_ai: Cell::new(false),
            font_scale: 1.0,
            version: String::new(),
            syncing: false,
            pool: offline::Pool::default(),
            work: None,
            update: None,
            menu: None,
            palette: None,
            notes: Notes::default(),
            ime: 0,
            scrolls: HashMap::new(),
            asked: Vec::new(),
            tapped: Tapped::default(),
            ambient: Ambient::default(),
            preview: None,
            previewing: false,
            at_desk: false,
            start_again: false,
            closes_anyway: false,
            meter: None,
            memory: None,
            load: None,
            waker: Waker::default(),
            taking: None,
            waits: Waits::default(),
            opened: 0,
            time: 0,
            screens: 1,
            beside_changed: false,
            dialogs: Vec::new(),
            shut: None,
            ai_now: Standing::default(),
            settings,
            worn: own_art::Worn::default(),
            unsaved: false,
            finished: false,
            held: HashMap::new(),
            out: HashSet::new(),
            going: None,
            doing: Vec::new(),
            editing: None,
            on: PageId::Builder,
        }
    }

    /// The same app with the settings its library keeps, which the builder follows from now on.
    #[must_use]
    pub fn with_settings(mut self, settings: NeuePreferences) -> Self {
        self.settings = settings;
        self.ai_now.told(&self.settings.ai);
        self.builder.prefs = Preferences::of(&self.settings, self.builder.prefs.search_effects);
        self.builder.lists = Lists::of(&self.settings);
        self
    }

    /// The settings (`NeueState.prefs`).
    pub fn settings(&self) -> &NeuePreferences {
        &self.settings
    }

    /// The settings changed, made sound as Kotlin makes them, and kept a moment later (`NeueState.update`).
    pub fn update_settings(&mut self, change: impl FnOnce(&mut NeuePreferences)) {
        let mut next = self.settings.clone();
        change(&mut next);
        self.adopt_settings(next);
        self.unsaved = true;
    }

    /// The settings replaced by those that were kept, which need not be kept again.
    pub(crate) fn adopt_settings(&mut self, settings: NeuePreferences) {
        self.settings = settings.sanitised();
        self.ai_now.told(&self.settings.ai);
        self.builder.prefs = Preferences::of(&self.settings, self.builder.prefs.search_effects);
        self.builder.lists = Lists::of(&self.settings);
        own_art::dress(self);
        rules::follow(self);
        remote::follow(self);
    }

    /// What the builder's own hands changed of its settings (the wheel's size, a pane hidden) put with the rest. Whether it
    /// changed any.
    pub(crate) fn follow_builder(&mut self) -> bool {
        if self.builder.prefs == Preferences::of(&self.settings, self.builder.prefs.search_effects) {
            return false;
        }
        let mine = self.builder.prefs.clone();
        self.update_settings(|settings| mine.write(settings));
        true
    }

    /// Whether the settings changed since this was last asked: whoever asks keeps them.
    pub fn take_unsaved(&mut self) -> bool {
        std::mem::take(&mut self.unsaved)
    }

    /// Whether the settings changed since they were last kept.
    pub fn unsaved(&self) -> bool {
        self.unsaved
    }

    /// The look in force, by its stored word (`lookInForce`).
    pub fn look_word(&self) -> &str {
        self.settings.look_in_force(|look| look == "material")
    }

    /// The look in force, and whether it is drawn at High contrast (`NuLook.of`).
    pub fn look(&self) -> (Look, bool) {
        let look = match self.look_word() {
            "dark" => Look::Dark,
            "material" => Look::Material,
            _ => Look::Light,
        };
        (look, self.settings.contrast == "high")
    }

    /// How many times their size words are set (`textScaleOn`), on top of what the device sets them at itself.
    pub fn text_scale(&self) -> f32 {
        let form = self.builder.form;
        self.font_scale * self.settings.text_scale_on(form.touch(), form.phone())
    }

    /// How the cards that shine do: the foil and the names the settings chose, none while the builder's Foil is off.
    pub fn shine(&self) -> Shine {
        // On again from off is Holo (`toggleFoil`), whatever the settings still say.
        let foil = match (self.builder.prefs.foil, self.settings.foil.as_str()) {
            (false, _) => "off",
            (true, "off") => "holo",
            (true, foil) => foil,
        };
        Shine::of(foil, &self.settings.foil_names)
    }

    /// Whether the index stands beside the page: pinned, or for a finger, which cannot reach an edge for it
    /// (`NeueState.railPinned`). A phone has tabs in its place, and in immersive mode it comes out over the page.
    pub fn index_stands(&self) -> bool {
        !self.builder.form.phone() && !self.immersive() && self.index_pinned()
    }

    /// Whether the index is kept out (`NeueState.railPinned`), also while it is folded for immersive mode.
    pub fn index_pinned(&self) -> bool {
        self.settings.rail_pinned || self.builder.form.touch()
    }

    /// Whether the window is the page and nothing else (`NeueState.immersive`): its bars come out over it, and the window
    /// has the whole screen, which is for whoever holds it to see to.
    pub fn immersive(&self) -> bool {
        self.builder.immersive
    }

    /// A moment as this device's clock reads it: `12:04`.
    pub fn clock(&self, at: i64) -> String {
        let minutes = (at + (self.zone)(at)).rem_euclid(86_400_000) / 60_000;
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    }

    /// Paper to ink and back; from another look, to paper (`NeueState.toggleTheme`).
    pub fn toggle_theme(&mut self) {
        self.update_settings(|s| {
            s.theme =
                if s.look.take().is_some() || s.theme == NeueTheme::Ink { NeueTheme::Paper } else { NeueTheme::Ink };
        });
    }

    /// What pages share of type `T`, with the app beside it, made now if no page asked for it before.
    ///
    /// # Panics
    ///
    /// Asked for `T` again from inside `change`: there is one of it, and the second would be lost without a word.
    pub fn with<T: Held, R>(&mut self, change: impl FnOnce(&mut T, &mut App) -> R) -> R {
        let of = TypeId::of::<T>();
        assert!(self.out.insert(of), "{} is asked for inside itself", std::any::type_name::<T>());
        // Out of the shelf while it is changed, so the app beside it is whole.
        let kept = self.held.remove(&of).and_then(|kept| kept.downcast::<T>().ok());
        let mut kept = kept.unwrap_or_else(|| Box::new(T::make(self)));
        let done = change(&mut kept, self);
        self.held.insert(of, kept);
        self.out.remove(&of);
        done
    }

    /// What pages share of type `T`, to be read; none until a page has asked for it with [`App::with`], and none from inside
    /// that.
    pub fn held<T: Held>(&self) -> Option<&T> {
        self.held.get(&TypeId::of::<T>())?.downcast_ref()
    }

    /// Turn to `page` once what is being done is done, `about` what it should open (`neue.go`).
    pub fn go(&mut self, page: PageId, about: Option<String>) {
        self.going = Some((page, about));
    }

    /// Turn to Settings at `topic`: whoever is sent there is sent to the place itself (B1722).
    pub fn go_to_settings(&mut self, topic: SettingsTopic) {
        self.go(PageId::Settings, Some(topic.name().into()));
    }

    /// The same, and `row` of it brought into view.
    pub fn go_to_setting(&mut self, topic: SettingsTopic, row: &str) {
        self.go(PageId::Settings, Some(format!("{}\n{row}", topic.name())));
    }

    /// The page it is about to turn to.
    pub fn going(&self) -> Option<PageId> {
        self.going.as_ref().map(|(page, _)| *page)
    }

    /// The page on show, or the one asked for that the window is about to turn to (`neue.page`).
    pub fn page(&self) -> PageId {
        self.going.as_ref().map_or(self.on, |(page, _)| *page)
    }

    /// Whether something was asked for that the window has not done yet: a page to turn to, or one of the desk's actions.
    pub(crate) fn owes(&self) -> bool {
        self.going.is_some() || !self.doing.is_empty()
    }

    /// What was being changed when it broke down is let go of, and made again from what is kept when it is next asked for.
    pub(crate) fn mend(&mut self) {
        self.out = HashSet::new();
        // What broke down may have been a call of Ai's: the next edit is the person's own.
        self.builder.hand = Hand::Person;
    }

    /// Do one of the desk's actions once what is being done is done, as its key would (`NeueHolders.run`).
    pub fn run(&mut self, action: DeskAction) {
        self.doing.push(action);
    }

    /// Whether something waits to be done once what is being done is done: an action, or a page to turn to.
    pub(crate) fn has_to_do(&self) -> bool {
        !self.doing.is_empty() || self.going.is_some()
    }

    /// What the deck is checked against made what the settings, the pool and the banlists say now: the window asks after an
    /// input, and when a thread wakes it. Whether anything drawn changed.
    pub fn follow_rules(&mut self) -> bool {
        if crate::GUESTS_ALONE {
            return false;
        }
        self.builder.still = self.look().0 == Look::Material && !self.settings.material_motion;
        let cut = cuts::follow(self);
        let ruled = rules::follow(self);
        let read = field::follow(self);
        let judged = shootout::follow(self);
        let written = effects::follow(self);
        let presented = present::holder::follow(self)
            | present::takes::follow(self)
            | crate::pages::present::show_takes(self)
            | crate::pages::present::with_ai::watch(self);
        let taken = shot::follow(self);
        let paired = remote::follow(self);
        let listed = lists::follow(self);
        let found = self.builder.seek() || listed || crate::offline::follow(self);
        field::beside(self) || cut || ruled || read || judged || written || presented || taken || paired || found
    }

    /// The day the deck is checked for made the day it is where the person is, which an app left open goes past (`today`, B142):
    /// whether it is another.
    pub fn turn_day(&mut self) -> bool {
        let day = crate::library::day_of(crate::library::now(), self.zone);
        let turned = self.builder.today != day;
        if turned {
            self.builder.today = day;
        }
        turned
    }

    /// Says `words` in a passing note (`neue.note`).
    pub fn note(&mut self, words: impl Into<String>) {
        self.notes.beside(Note::new(words));
    }

    /// Says in `words` what went wrong, in a note that stands until it is put away.
    pub fn failed(&mut self, words: impl Into<String>) {
        self.notes.beside(Note::failed(words));
    }

    /// Says what was done, or what went wrong.
    pub fn note_ended(&mut self, done: Result<String, String>) {
        self.notes.beside(done.map_or_else(Note::failed, Note::new));
    }

    /// Says `words` in a note that stands for `milliseconds`: one with something to read, or said only once (`lastsMs`).
    pub fn note_lasting(&mut self, words: impl Into<String>, milliseconds: i64) {
        self.notes.beside(Note::new(words).lasting(milliseconds));
    }

    /// A finger's screen the first time it opens the app: the three things a finger does to a card, once, with the way to
    /// the rest (`touchIntroSeen`). Said over the Builder's cards and never over what stands before them: over the setup it hid the choice it lay on.
    /// Whether it was said now.
    pub fn introduce(&mut self) -> bool {
        let first =
            self.library.is_some() && !self.previewing && self.builder.form.touch() && !self.settings.touch_intro_seen;
        let first = first && self.on == PageId::Builder && !self.covered();
        if first {
            let note = Note::new(desk_words::TOUCH_INTRO).with("All gestures", |app| app.run(DeskAction::Help));
            self.notes.say(note.lasting(12_000));
            self.update_settings(|settings| settings.touch_intro_seen = true);
        }
        first
    }

    /// Why nothing here can reach a model, said before anything a person could mend: the window was given no way to one, since
    /// it has no folder. None in a window that opened as it should.
    pub(crate) fn unreached(&self) -> Option<String> {
        (self.folder.is_none() && self.models.is_none()).then(|| UNREACHED.to_string())
    }

    /// Says that `what` is one of the Kotlin app's that has not been brought over yet.
    pub fn missing(&mut self, what: &str) {
        // A friend in a browser has no other app to go to.
        self.note(if self.guest { format!("{what} is not on the Lounge's page.") } else { not_here(what) });
    }

    /// A file dropped on the window, called `name`: a picture is the newest dialog's to take, else the card's that is read; a
    /// deck's file is the builder's next deck. One that was asked for goes to whoever asked ([`crate::brought`]).
    pub fn given(&mut self, name: &str, bytes: &[u8]) {
        if crate::GUESTS_ALONE {
            return;
        }
        self.dropping = false;
        if own_art::is_picture(bytes) {
            // Ai's panel takes it where it stands open: its head says so while one is carried over the window.
            if crate::ai::pictures::takes(self) {
                crate::ai::pictures::attach(self, name, bytes);
                return;
            }
            let took = self.dialog_open().then(|| self.dialog_given(bytes));
            if took != Some(true) && self.takes(name, bytes) {
                return;
            }
            match (took, self.builder.inspected().filter(|card| !unknown_card::holds(card)).map(Cow::into_owned)) {
                (Some(_), _) => {}
                (None, Some(card)) => ArtCrop::open(self, &card, Some(bytes.to_vec())),
                (None, None) => self.note("Point at a card, then drop the picture to make it its art"),
            }
            return;
        }
        if self.takes(name, bytes) {
            return;
        }
        if imports::is_deck(name) {
            // What is no letter, in a comment of an old program's file, is passed over, as Import passes over it.
            imports::document(self, name, &deck_file::text(bytes));
        } else {
            self.note("That is not a deck file or a picture Neue can read.");
        }
    }

    /// Whether the page on show took a file for itself.
    fn takes(&mut self, name: &str, bytes: &[u8]) -> bool {
        self.taking.is_some_and(|taking| taking(self, name, bytes))
    }

    /// Whether the network costs nothing, asked of the system at most each half minute: a frame may ask.
    pub fn on_free_network(&self) -> bool {
        const KEPT: i64 = 30_000;
        match self.network.get() {
            Some((at, free)) if (0..KEPT).contains(&(self.time - at)) => free,
            _ => {
                let free = (self.unmetered)();
                self.network.set(Some((self.time, free)));
                free
            }
        }
    }

    /// Opens a dialog over what is open.
    pub fn open_dialog(&mut self, dialog: impl Dialog + 'static) {
        self.opened += 1;
        self.dialogs.push(Box::new(dialog));
    }

    /// How many dialogs are open, and how many were opened: the same twice where the newest is the same one.
    pub(crate) fn stood(&self) -> (usize, u64) {
        (self.dialogs.len(), self.opened)
    }

    /// A picture handed to the newest dialog. Whether it took it.
    pub(crate) fn dialog_given(&mut self, picture: &[u8]) -> bool {
        self.with_dialog(|dialog, app| (After::Stays, dialog.given(app, picture))) == Some(true)
    }

    /// Every dialog open told that the app is out of sight; what could not be kept of them is said.
    pub fn out_of_sight(&mut self) {
        if let Err(why) = self.keeps_drafts() {
            self.note(format!("What you were writing could not be kept: {why}"));
        }
    }

    /// What is half written in every dialog open, and in the guides that were left, kept to stand there when they are opened again: the app
    /// may end now. They stay open.
    ///
    /// # Errors
    ///
    /// The disk refused it, or what is there does not read, and why.
    pub fn keeps_drafts(&mut self) -> Result<(), String> {
        drafts::begin(self);
        shelf::out_of_sight(self);
        let mut open = std::mem::take(&mut self.dialogs);
        for dialog in &mut open {
            dialog.out_of_sight(self);
        }
        // One that had another opened has it over itself.
        open.append(&mut self.dialogs);
        self.dialogs = open;
        drafts::keep(self)
    }

    /// The dialogs open, the first opened first.
    pub(crate) fn dialogs(&self) -> impl Iterator<Item = &dyn Dialog> {
        self.dialogs.iter().map(AsRef::as_ref)
    }

    /// Closes the newest dialog, which hears of it. Whether there was one.
    pub fn close_dialog(&mut self) -> bool {
        let closed = self.dialogs.pop();
        self.scrolls.remove(&dialog::scroll(self.dialogs.len()));
        choosing::shut(self, self.dialogs.len());
        closed.map(|mut dialog| dialog.put_away(self)).is_some()
    }

    /// The dialog that hears a press now scrolled to its end, or to its top. It is off the list while it hears one, so its place is after the others'.
    pub(crate) fn scroll_dialog(&mut self, end: bool) {
        // Drawn at the end it has, wherever that is, and held to it as it is drawn.
        const PAST_ANY: f32 = 1e8;
        let name = dialog::scroll(self.dialogs.len());
        if end {
            self.scrolls.insert(name, PAST_ANY);
        } else {
            self.scrolls.remove(&name);
        }
    }

    /// Whether a dialog has the whole window, so that nothing of the page under it is seen.
    pub(crate) fn wholly_covered(&self) -> bool {
        self.dialogs.iter().any(|dialog| dialog.stands() == Stands::Whole)
    }

    /// Whether a dialog of type `T` is open.
    pub fn dialog_is<T: Dialog>(&self) -> bool {
        self.dialogs.iter().any(|dialog| (dialog.as_ref() as &dyn Any).is::<T>())
    }

    /// The newest dialog of type `T`, while one is open.
    pub(crate) fn dialog_of<T: Dialog>(&mut self) -> Option<&mut T> {
        self.dialogs.iter_mut().rev().find_map(|dialog| (dialog.as_mut() as &mut dyn Any).downcast_mut())
    }

    /// The dialog on top, where it is a `D`, with the app beside it.
    pub(crate) fn with_top<D: Dialog>(&mut self, does: impl FnOnce(&mut D, &mut App)) {
        let Some(mut top) = self.dialogs.pop_if(|top| (&**top as &dyn Any).is::<D>()) else { return };
        if let Some(own) = (&mut *top as &mut dyn Any).downcast_mut() {
            does(own, self);
        }
        self.dialogs.push(top);
    }

    /// Closes the dialog of type `T`, wherever among them it stands: what it was open for is over.
    pub(crate) fn shut<T: Dialog>(&mut self) {
        if let Some(at) = self.dialogs.iter().position(|dialog| (dialog.as_ref() as &dyn Any).is::<T>()) {
            choosing::shut(self, at);
        }
        self.dialogs.retain(|dialog| !(dialog.as_ref() as &dyn Any).is::<T>());
        // One that closes itself is off the list while it is asked.
        self.shut = Some(TypeId::of::<T>());
        self.scrolls.remove(&dialog::scroll(self.dialogs.len()));
    }

    /// Where a menu was scrolled to, forgotten once it is not the one open: the next opens at its top.
    pub(super) fn forget_menus(&mut self) {
        let open = self.menu.as_ref().map(Menu::scroll);
        self.scrolls.retain(|name, _| !name.starts_with(menu::SCROLL) || open.as_ref() == Some(name));
    }

    /// The newest dialog, changed with the app beside it; it closes when `change` says so. None when no dialog is open.
    pub(crate) fn with_dialog<R>(&mut self, change: impl FnOnce(&mut dyn Dialog, &mut App) -> (After, R)) -> Option<R> {
        let mut dialog = self.dialogs.pop()?;
        let at = self.dialogs.len();
        (self.shut, self.finished) = (None, false);
        let (after, said) = change(dialog.as_mut(), self);
        let shut = self.shut.take() == Some((dialog.as_ref() as &dyn Any).type_id());
        if after == After::Stays && !std::mem::take(&mut self.finished) && !shut {
            // Under any it opened itself.
            self.dialogs.insert(at.min(self.dialogs.len()), dialog);
        } else {
            self.scrolls.remove(&dialog::scroll(at));
            choosing::shut(self, at);
        }
        Some(said)
    }

    /// Every dialog told the window was laid out again, the first opened first. Whether that changes what is drawn.
    pub(super) fn settle_dialogs(&mut self, drawn: &Drawn<'_>) -> bool {
        self.each_dialog(|dialog, app| dialog.settle(app, drawn))
    }

    /// Before the window is laid out at `size`: what each dialog takes over from the app ([`Dialog::prepare`]).
    pub(super) fn prepare_dialogs(&mut self, size: (i32, i32)) {
        self.each_dialog(|dialog, app| {
            dialog.prepare(app, size);
            false
        });
    }

    /// `change` made to every dialog, out of the app's hands meanwhile; one that shuts itself is gone. Whether any changed.
    fn each_dialog(&mut self, change: impl Fn(&mut dyn Dialog, &mut App) -> bool) -> bool {
        let mut open = Vec::new();
        let mut changed = false;
        for mut dialog in std::mem::take(&mut self.dialogs) {
            self.shut = None;
            changed |= change(dialog.as_mut(), self);
            if self.shut.take() == Some((dialog.as_ref() as &dyn Any).type_id()) {
                self.scrolls.remove(&dialog::scroll(open.len()));
                choosing::shut(self, open.len());
                changed = true;
            } else {
                open.push(dialog);
            }
        }
        open.append(&mut self.dialogs);
        self.dialogs = open;
        changed
    }

    /// The dialog being told something closes once it has heard it, as one closes by the action pressed on it: Enter in its
    /// one field.
    pub fn finish_dialog(&mut self) {
        self.finished = true;
    }

    /// The newest dialog, while one is open.
    pub fn top_dialog(&self) -> Option<&dyn Dialog> {
        self.dialogs.last().map(AsRef::as_ref)
    }

    /// Whether a dialog is open.
    pub fn dialog_open(&self) -> bool {
        !self.dialogs.is_empty()
    }

    /// How far down the box called `name` is scrolled, in whole pixels.
    pub fn scrolled(&self, name: &str) -> i32 {
        self.scrolls.get(name).map_or(0, |by| by.round() as i32)
    }

    /// Whether the window has something of its own over the page: a menu, the palette or a dialog.
    pub(crate) fn overlaid(&self) -> bool {
        self.menu.is_some() || self.palette.is_some() || self.dialog_open()
    }

    /// Whether anything stands over the page that takes the keys from it (`NeueState.overlayOpen`).
    pub fn covered(&self) -> bool {
        self.overlaid() || self.desk.viewing.is_some() || self.under_ai()
    }

    /// Closes what is on top (`NeueState.dismissTop`): a menu, the card opened large, the palette, then the newest dialog.
    /// Whether there was anything.
    pub(super) fn dismiss_top(&mut self) -> bool {
        self.menu.take().is_some()
            || self.desk.viewing.take().is_some()
            || self.palette.take().is_some()
            || self.back_or_close()
            || crate::ai::hands::back(self)
    }

    /// What has the whole window put away, for a deck another app opened with this one: it came in unseen under a guide, the search
    /// studio, a card opened large and a phone's Ai (B1318). What was written in them is kept as when they are closed; a dialog
    /// over a guide stays, with the guide, since what is written in it would be lost. A show ends as the builder is turned to
    /// (`takeOpenedDeck`).
    pub fn uncover(&mut self) {
        (self.menu, self.desk.viewing, self.palette) = (None, None, None);
        while self.dialogs.last().is_some_and(|top| top.stands() == Stands::Whole && !top.sets_up()) {
            self.close_dialog();
        }
        if self.under_ai() && !crate::ai::hands::setting_up(self) {
            crate::ai::hands::set_open(self, false);
        }
    }

    /// What is inside the newest dialog put away, else the dialog. Whether there was one.
    pub(super) fn back_or_close(&mut self) -> bool {
        self.with_dialog(|dialog, app| (After::Stays, dialog.back(app))) == Some(true) || self.close_dialog()
    }

    /// Whether the page is under Ai, which has the whole screen of a phone (`aiSheet`) and the whole page of a small tablet.
    pub(crate) fn under_ai(&self) -> bool {
        let whole = self.builder.form.phone() || self.all_ai.get();
        whole && crate::ai::hands::open(self) || crate::ai::hands::setting_up(self)
    }

    /// The page asked for since this was last asked.
    pub(super) fn take_going(&mut self) -> Option<(PageId, Option<String>)> {
        self.going.take()
    }

    /// The actions asked for since this was last asked.
    pub(super) fn take_doing(&mut self) -> Vec<DeskAction> {
        std::mem::take(&mut self.doing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;

    struct Tally(usize);

    impl Held for Tally {
        fn make(app: &App) -> Self {
            Tally(app.builder.name.len())
        }
    }

    fn app() -> App {
        let builder = BuilderState::new(Vec::new(), Deck::default(), "abc", StoredGroups::default(), "2026-12-15");
        App::new(builder, Faces::new())
    }

    #[test]
    fn what_pages_share_is_made_once_and_kept() {
        let mut app = app();
        assert!(app.held::<Tally>().is_none(), "nothing asked for it yet");
        app.with(|tally: &mut Tally, app| {
            tally.0 += 1;
            app.builder.name.push('d');
        });
        assert_eq!(app.held::<Tally>().map(|t| t.0), Some(4));
        assert_eq!(app.with(|tally: &mut Tally, _| tally.0), 4, "made once");
    }

    #[test]
    #[should_panic(expected = "Tally is asked for inside itself")]
    fn what_pages_share_is_never_asked_for_inside_itself() {
        app().with(|_: &mut Tally, app| app.with(|tally: &mut Tally, _| tally.0 += 1));
    }

    #[test]
    fn the_builder_and_the_settings_keep_in_step_both_ways() {
        let mut app = app();
        assert!(!app.follow_builder() && !app.unsaved(), "as they open they agree");
        app.builder.prefs.deck_zoom = 0.8;
        app.builder.prefs.pool_visible = false;
        assert!(app.follow_builder());
        assert!(app.take_unsaved() && !app.take_unsaved());
        assert_eq!((app.settings().deck_zoom, app.settings().pool_visible), (0.8, false));
        app.update_settings(|s| {
            s.pool_visible = true;
            s.deck_zoom = 0.1;
        });
        assert_eq!(
            (app.builder.prefs.pool_visible, app.builder.prefs.deck_zoom),
            (true, 0.4),
            "made sound, and followed"
        );
    }

    #[test]
    fn the_look_goes_from_paper_to_ink_and_back_and_from_material_to_paper() {
        let mut app = app();
        assert_eq!(app.look(), (Look::Light, false));
        app.toggle_theme();
        assert_eq!(app.look(), (Look::Dark, false));
        app.update_settings(|s| {
            s.look = Some("material".into());
            s.contrast = "high".into();
        });
        assert_eq!(app.look(), (Look::Material, true));
        // A look this build has not got reads as the theme.
        app.update_settings(|s| s.look = Some("chalk".into()));
        assert_eq!(app.look(), (Look::Dark, true));
        app.toggle_theme();
        assert_eq!((app.look(), app.settings().look.clone()), ((Look::Light, true), None));
    }
}
