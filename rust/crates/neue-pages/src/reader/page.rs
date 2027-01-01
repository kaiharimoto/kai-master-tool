//! The player's guide over the whole window (`BookReader.kt`, `ReaderPage`): what is open of it, what is pressed on it, and
//! where in it the person is. How it is drawn is [`super::chrome`] and [`super::item`].

use std::any::Any;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use neue_core::ai::evidence::ledger;
use neue_core::ai::memory::ai_memory;
use neue_core::ai::report::book::book_flow::Refs;
use neue_core::ai::report::book::book_freshness::{self, Status};
use neue_core::ai::report::book::book_notes::BookNotes;
use neue_core::ai::report::book::guide_book::{self, Block, GuideBook};
use neue_core::ai::report::book::guide_card_index::{self, GuideCardMention, GuideNames};
use neue_core::ai::report::book::guide_facts;
use neue_core::ai::report::book::ink::Op;
use neue_core::ai::report::book::own_words::{OwnWords, Spot};
use neue_core::ai::report::book::pen::Faces;
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::deck::deck_groups_codec;
use neue_core::input::key_chord::KeyChord;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::layout::group_bands::BandLayout;
use neue_core::library::deck_library::deck_covers;
use neue_core::model::card::{Card, CardId};
use neue_core::model::card_identity;
use neue_core::model::deck::{Deck, DeckSection};
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, INFINITY, Node, measure};
use neue_kit::tokens::{Look as Theme, tokens};
use neue_store::decks::{self, StoredDeck};
use neue_store::guide_art;
use skia_safe::Image;

use super::adding::{Adding, Share, Where};
use super::contents::{Decks, Search, Title, rail_opacity};
use super::drawing::{Called, Look, Pictures, TAG, card_places};
use super::earlier::{self, Earlier};
use super::editors::{HomeEditor, TaglineEditor, TextEditor};
use super::fitted::{FittedDeck, Grid};
use super::item::{self, Page, board_drawing};
use super::layout::{GuideBar, ReaderLayout, Told, cover_grid, guide_bar};
use super::list::{Flows, List, Shape, Source, beside, first_at, flowing};
use super::pass::ChapterPass;
use super::passages::{self, Topic};
use super::recovered::Recovered;
use super::reviews::{Reviews, Update};
use super::rows::{self, IN_GLOSSARY, IN_SOURCES, Laid, ORPHANS, Row, SOURCES};
use super::shelf::{self, Begun, Books, Left};
use super::suggesting::Marks;
use super::suggestions::{self, Suggestions};
use super::trail::{Place, Trail, Visit};
use super::{card, chrome, cut, editing, exports, tools, type_of_books};
use crate::builder::Arrangement;
use crate::desk::Input;
use crate::drafts;
use crate::faces;
use crate::groups;
use crate::library;
use crate::menus::Ask;
use crate::motion::ease;
use crate::parts::{Writing, Wrote};
use crate::shell::{After, App, Dialog, Drawn, Field, Grip, Stands};
use crate::sync;
use crate::work::Work;

/// The reader's list, which the window scrolls.
pub const LIST: &str = "scroll:dialog:reader";
/// The same while a dialog or a sheet is over it, which the window lets be.
pub const STILL: &str = "still:reader";
/// The contents' list, and a sheet's.
pub const CONTENTS: &str = "scroll:dialog:reader-contents";
/// The sheet's list.
pub const SHEET: &str = "scroll:dialog:reader-sheet";

/// What is pressed on the window round the guide.
/// One of the bar's and the sheet's own controls.
pub const CLOSE: &str = "reader:close";
/// One of the bar's and the sheet's own controls.
pub const INDEX: &str = "reader:contents";
/// One of the bar's and the sheet's own controls.
pub const RETURN: &str = "reader:back";
pub(super) const EDIT: &str = "reader:edit";
pub(super) const SUGGEST: &str = "reader:suggest";
pub(super) const PUBLISH: &str = "reader:publish";
/// The ways to give the guide to somebody.
pub(super) const SHARE: &str = "reader:share";
/// The guide begun by hand.
pub(super) const BEGIN: &str = "reader:begin";
/// Another chapter written by hand, and another paragraph of the chapter named after it.
pub(super) const CHAPTER: &str = "reader:add-chapter";
pub(super) const PARAGRAPH: &str = "reader:add-paragraph:";
/// One of the bar's and the sheet's own controls.
pub const UPDATE: &str = "reader:update";
/// One of the bar's and the sheet's own controls.
pub const TOOLS: &str = "reader:tools";
pub(super) const GO: &str = "reader:go:";
pub(super) const FIND: &str = "reader:find";
pub(super) const CLEAR: &str = "reader:clear";
pub(super) const COVER: &str = "reader:cover";
/// The least room a list has, in dp, with a running head over it.
pub(super) const HEAD_ROOM: f32 = 240.0;
pub(super) const DRAWER: &str = "reader:drawer";
pub(super) const SHEET_CLOSE: &str = "reader:sheet-close";
pub(super) const SHEET_BACK: &str = "reader:sheet-back";
/// One of the bar's and the sheet's own controls.
pub const SHEET_GO: &str = "reader:sheet-go";
pub(super) const STYLE: &str = "reader:style";
pub(super) const HEADING: &str = "reader:title";
pub(super) const DESIGN: &str = "reader:design";
pub(super) const TAGLINE: &str = "reader:tagline";
pub(super) const REVIEWS: &str = "reader:reviews";
pub(super) const PASS: &str = "reader:pass";
/// The mark that the guide is older than its deck put away on this device, or shown again.
pub(super) const REMINDER: &str = "reader:reminder";
/// The home's design was saved: the cover is gone to, unless the guide is being marked up.
pub(super) const DESIGNED: &str = "reader:designed";
/// Older chapters' numbers said to be older, or not.
pub(super) const NUMBERS: &str = "reader:numbers";
/// Which words are the person's own, shown or not; and shown, whatever they were.
pub const OWN: &str = "reader:own";
pub(super) const OWN_SHOWN: &str = "reader:own-shown";
pub(super) const TEACHING: &str = "reader:teaching";
/// A passage's own words opened to be written in: the row, then which of its passages.
pub(super) const WORDS: &str = "reader:words:";
pub(super) const OTHER: &str = "reader:other:";

/// How long the pointer rests on a name before what it is comes out, in milliseconds.
const REST_MS: i64 = 300;
/// How long a line's cards take from one board to the next: `NuMotion.SLOW + NuMotion.BASE`.
fn glide_ms() -> i32 {
    let motion = tokens().motion;
    motion.slow + motion.base
}

/// The most a note may say, in UTF-16's units (`BookNotes.NOTE_MAX`).
const NOTE_MAX: usize = 2_000;

/// A note being written on a block.
#[derive(Debug, Clone, PartialEq)]
pub struct Noting {
    /// The block.
    pub block: String,
    /// Its words.
    pub(super) writing: Writing,
    /// What the note said when this was begun, or when the person last chose between it and the draft.
    pub base: String,
    /// Whether it is written on the sheet.
    pub sheet: bool,
}

/// A line's cards on their way from the board before.
#[derive(Debug, Clone)]
pub struct Glide {
    /// The line.
    pub block: String,
    /// Where each card was.
    pub from: HashMap<String, (f32, f32)>,
    began: Option<i64>,
    now: i64,
}

impl Glide {
    /// How far they have come, from 0 to 1.
    pub fn done(&self) -> f32 {
        let gone = self.began.map_or(0, |began| self.now - began);
        ease((gone as f32 / glide_ms() as f32).clamp(0.0, 1.0))
    }

    fn over(&self) -> bool {
        self.began.is_some_and(|began| self.now - began >= i64::from(glide_ms()))
    }
}

/// What the pointer rests on, and since when.
#[derive(Debug, Clone, PartialEq)]
struct Resting {
    tag: String,
    since: i64,
    /// Whether it is on the window's right half, so what it is stands on the left.
    right: bool,
}

/// What a name rested on is, beside the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    /// What it is.
    pub topic: Topic,
    /// Whether it stands on the left.
    pub on_left: bool,
}

/// The sheet's own list, and the visit it is of.
struct Sheet {
    visit: String,
    key: Key,
    list: Rc<List>,
}

/// The deck's grids as they were laid out, and for what.
type Gridded = ((u32, bool), Rc<Vec<Grid>>);

/// What the list was laid out for: again when any of it changes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Key {
    width: i32,
    density: u32,
    text: u32,
    suggesting: bool,
    touch: bool,
}

/// The guide of one deck, open.
#[allow(clippy::struct_excessive_bools)] // Kotlin's own, each said apart.
pub struct Reader {
    /// The deck whose guide it is.
    pub deck: String,
    faces: Faces,
    /// Its pictures, taken apart.
    pub pictures: Pictures,
    /// The guide; none where there is none, or it cannot be read.
    pub book: Option<Rc<GuideBook>>,
    /// The person's marks on it.
    pub notes: BookNotes,
    /// What it is laid out from.
    pub(super) source: Option<Source>,
    /// The deck as it is now.
    pub current: Option<Deck>,
    /// The deck's print, for whether the guide is of it as it is.
    pub print: Option<String>,
    /// The hash of what Ai keeps on the deck.
    pub notes_hash: Option<String>,
    /// How the guide stands to the deck.
    pub fresh: Option<Status>,
    /// The pictures of its pack, by their names, the cover's empty.
    art: RefCell<HashMap<String, Option<Image>>>,
    /// The deck as the builder lays it out.
    pub fitted: Option<FittedDeck>,
    /// Its grids, by their width and whether they are an overview.
    grids: RefCell<Vec<Gridded>>,
    /// Its names.
    pub names: Option<GuideNames>,
    mentions: Vec<GuideCardMention>,
    search: Option<Search>,
    version: u64,
    pool: usize,

    list: RefCell<Option<(Key, Rc<List>)>>,
    sheet: RefCell<Option<Sheet>>,
    /// How far down the list is to stand, where laying it out moved it: written down once the window is laid out.
    owed: Cell<Option<i32>>,
    /// The row at the top and how far it has gone under: what is kept when the layout changes.
    place: RefCell<(String, i32)>,
    /// Which row of the list that was. A book from elsewhere may give two blocks one id, and the first of them is not where the reader is.
    placed_at: Cell<usize>,
    /// How far down the list was scrolled when [`Self::place`] was noted.
    noted: Cell<Option<u32>>,
    /// Where it was asked to open, until it is first laid out; one it does not have leaves the place kept.
    landing: RefCell<Option<String>>,
    size: Cell<(i32, i32)>,
    /// The kit it was last drawn with.
    kit: RefCell<Option<Kit>>,

    /// Whether the contents are out, and what they were last opened or closed for.
    pub contents: bool,
    contents_for: Option<(bool, bool, bool)>,
    /// The contents' search, while it has the keys or says something.
    pub(super) query: Writing,
    /// Whether it has the keys.
    pub finding: bool,
    /// The words being written that were last brought clear of the keyboard, their passage, and the room there was.
    followed_words: Option<(String, String, (i32, i32))>,
    /// Whether their field is still to be looked for, once its row is made.
    words_owed: bool,
    /// The row of the contents last brought into sight.
    followed: Option<String>,
    /// What `dismissed` was last read for.
    judged: Option<String>,
    /// Whether the person said not to be told that the guide is older than its deck.
    pub dismissed: bool,
    /// Where following references went.
    pub trail: Trail,
    /// Hands whose answer the person asked for, or put away.
    pub answered: HashMap<String, bool>,
    /// The hand each odds block is worked out for.
    pub odds: HashMap<String, i32>,
    /// The note that has the keys.
    pub noting: Option<Noting>,
    /// The others begun, neither kept nor cancelled.
    pub(super) begun: Vec<Begun>,
    /// The block whose marks the pointer is over.
    pub passed: Option<String>,
    /// A line's cards on their way.
    pub glide: Option<Glide>,
    resting: Option<Resting>,
    /// What the name the pointer rests on is.
    pub preview: Option<Preview>,
    /// Whether the guide is being written in by hand.
    pub editing: bool,
    /// Whether it is being marked up as its editor.
    pub suggesting: bool,
    /// Who writes the guides: Ai's own name.
    pub writer: String,
    /// What the person has suggested of it.
    pub suggestions: Suggestions,
    /// Whether the chapters written on an older deck say so of their numbers.
    pub flag_numbers: bool,
    /// The places whose words are the person's own, as the file of them names them, and the chapters and sections that are theirs whole, each with
    /// [`item::ALL`] before it; none where it does not read.
    pub own: Option<HashSet<String>>,
    /// Whether they are shown as theirs.
    pub show_own: bool,
    /// What stands by name while its pictures are not to be had, by its row, and the blocks where that is another than it was measured with.
    pub(super) by_name: RefCell<HashMap<String, Vec<String>>>,
    pub(super) renamed: RefCell<Vec<String>>,
    /// Whether there is a file this version cannot read.
    pub unreadable: bool,
    /// Other decks' guides, said where this one has none.
    pub others: Vec<(String, String)>,
    /// Which decks have one, being looked for.
    counting: Option<Work<()>>,
}

/// The groups `deck` was saved with, of the cards still in it.
fn saved_groups(app: &App, deck: &Deck, extended: Option<&Object>) -> DeckGroups {
    let all: Vec<CardId> = deck.main.iter().chain(&deck.extra).chain(&deck.side).copied().collect();
    let canonical = |id| card_identity::canonical(id, |id| app.builder.cards.by_id(id));
    deck_groups_codec::read(extended).groups.projected_onto(&all, canonical)
}

/// `bandCache.fittedFor`: the bands the builder shows its Main Deck in, where they are `deck`'s with these `groups`.
fn shown_bands(app: &App, deck: &Deck, groups: &DeckGroups) -> Option<BandLayout> {
    let fitted = app.builder.prefs.arrangement == Arrangement::Fitted;
    let pieces = &app.builder.frame().filter(|_| fitted)?.pieces;
    let main = pieces.sections.iter().find(|s| s.section == DeckSection::Main)?;
    let keying = groups::roles(&deck.main, groups);
    pieces.bands.clone().filter(|b| b.row.len() == deck.main.len() && main.keying == keying)
}

/// `guideHtmlDeck`'s for a deck as it was saved: laid as the builder shows it only where the builder shows this very one.
pub(crate) fn saved_fitted(app: &App, id: &str, deck: &Deck, extended: Option<&Object>) -> FittedDeck {
    let groups = saved_groups(app, deck, extended);
    let on_builder = app.builder.deck_id.as_deref() == Some(id) && app.builder.deck.main == deck.main;
    let shown = if on_builder { shown_bands(app, deck, &groups) } else { None };
    FittedDeck { deck: deck.clone(), groups, shown, solved: RefCell::default() }
}

/// `openBook(deckId)`: the guide of `deck` over the window, or of the deck on the builder.
pub fn open(app: &mut App, deck: Option<&str>) {
    let Some(id) = deck.map(str::to_string).or_else(|| app.builder.deck_id.clone()) else {
        app.note("Save the deck first to open its guide");
        return;
    };
    app.scrolls.remove(LIST);
    sync::open_guide(app, &id);
    shelf::take_up(app, &id);
    let reader = Reader::new(app, id);
    app.open_dialog(reader);
}

/// `GUIDE_EDITOR`: the mode that suggests, on or off, where a guide is open and nothing over it.
pub fn turn_suggesting(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    app.with_top(|reader: &mut Reader, _| reader.turn_suggesting());
}

/// The reader closed where it is open on `deck`, its place in the guide kept.
pub(crate) fn leave(app: &mut App, deck: &str) {
    let on = |dialog: &dyn Dialog| (dialog as &dyn Any).downcast_ref::<Reader>().is_some_and(|r| r.deck == deck);
    let place = app.dialogs().filter(|dialog| on(*dialog)).last().and_then(|dialog| {
        let reader = (dialog as &dyn Any).downcast_ref::<Reader>()?;
        Some((reader.place.borrow().clone(), reader.left()))
    });
    let Some((place, left)) = place else { return };
    forget(app, deck, place, left);
    app.shut::<Reader>();
}

/// What the reader held while it was open let go of, and its place in the guide of `deck` and what is half written there kept.
fn forget(app: &mut App, deck: &str, place: (String, i32), left: Left) {
    app.with(|books: &mut Books, _| {
        books.places.insert(deck.to_string(), place);
        books.left.insert(deck.to_string(), left);
    });
    sync::close_guide(app);
    exports::forget(app);
    app.scrolls.remove(LIST);
    app.scrolls.remove(SHEET);
    app.scrolls.remove(CONTENTS);
}

/// `reminderPath(deckId)`.
pub fn reminder_path(deck: &str) -> String {
    format!("reader-notices/{}.txt", ai_memory::safe_id(deck))
}

impl Reader {
    /// The guide of `deck`, read.
    pub fn new(app: &App, deck: String) -> Self {
        let books = app.held::<Books>();
        let place = books.and_then(|b| b.places.get(&deck)).cloned().unwrap_or_default();
        let begun = books.and_then(|b| b.left.get(&deck)).map(|left| left.notes.clone()).unwrap_or_default();
        let mut reader = Reader {
            writer: app.assistant().to_string(),
            suggestions: Suggestions::new(app, &deck),
            deck,
            faces: type_of_books(),
            pictures: Pictures::default(),
            book: None,
            notes: BookNotes::default(),
            source: None,
            current: None,
            print: None,
            notes_hash: None,
            fresh: None,
            art: RefCell::default(),
            fitted: None,
            grids: RefCell::default(),
            names: None,
            mentions: Vec::new(),
            search: None,
            version: books.map_or(0, |b| b.version),
            pool: 0,
            list: RefCell::new(None),
            sheet: RefCell::new(None),
            owed: Cell::new(None),
            place: RefCell::new(place),
            placed_at: Cell::new(0),
            noted: Cell::new(None),
            landing: RefCell::new(None),
            size: Cell::new((0, 0)),
            kit: RefCell::new(None),
            contents: false,
            contents_for: None,
            query: Writing::new(FIND, "", false),
            finding: false,
            followed_words: None,
            words_owed: false,
            followed: None,
            judged: None,
            dismissed: false,
            trail: Trail::default(),
            answered: HashMap::new(),
            odds: HashMap::new(),
            noting: None,
            begun,
            passed: None,
            glide: None,
            resting: None,
            preview: None,
            editing: false,
            suggesting: false,
            flag_numbers: false,
            own: None,
            show_own: false,
            by_name: RefCell::default(),
            renamed: RefCell::default(),
            unreadable: false,
            others: Vec::new(),
            counting: None,
        };
        reader.read(app);
        *reader.landing.borrow_mut() = books.and_then(|b| b.landing.get(&reader.deck)).cloned();
        reader
    }

    /// Whether the guide's deck is the one on the builder.
    pub fn on_builder(&self, app: &App) -> bool {
        app.builder.deck_id.as_deref() == Some(&*self.deck)
    }

    /// The deck as it is kept, when it is not on the builder.
    fn stored(&self, app: &App) -> Option<StoredDeck> {
        app.library.as_deref().and_then(|library| decks::by_id(library, &self.deck).ok().flatten())
    }

    /// Everything read again: the guide, the marks on it, and the deck it is of.
    fn read(&mut self, app: &App) {
        let book = guide_book::read(shelf::read(app, &guide_book::path(&self.deck)).as_deref());
        *self.art.borrow_mut() = HashMap::new();
        self.book = book.map(|book| Rc::new(book.with_ids()));
        self.unreadable = self.book.is_none() && shelf::there(app, &guide_book::path(&self.deck));
        self.notes = shelf::marks(app, &self.deck);
        self.read_own(app);
        self.notes_hash = shelf::notes_hash(app, &self.deck);
        self.read_deck(app);
    }

    /// Whose the words are, read again.
    fn read_own(&mut self, app: &App) {
        self.show_own = shelf::shows_own(app);
        let standing = |own: OwnWords| {
            let book = self.book.as_deref()?;
            let mut keys: HashSet<String> = own.standing(book).iter().map(|here| here.spot.key()).collect();
            let sections = book.chapters.iter().flat_map(|c| &c.sections).map(|s| Spot::Section(s.id.clone()));
            let heads = book.chapters.iter().map(|c| Spot::Chapter(c.id.clone())).chain(sections);
            let whole = heads.filter(|head| own.has_all(book, &head.and_within(book)));
            keys.extend(whole.map(|head| format!("{}{}", item::ALL, head.key())));
            Some(keys)
        };
        self.own = shelf::own_words(app, &self.deck).and_then(standing);
    }

    /// The person's word on whose the words at a place are.
    fn own_at(&mut self, app: &mut App, name: &str, mine: bool) {
        let (whole, key) = name.strip_prefix(item::ALL).map_or((false, name), |key| (true, key));
        let (Some(spot), Some(book)) = (Spot::of(key), self.book.clone()) else { return };
        let at = shelf::now();
        let spots = if whole { spot.and_within(&book) } else { vec![spot] };
        let one = |own: OwnWords, spot: &Spot| if mine { own.claimed(&book, spot, at) } else { own.freed(spot, at) };
        let change = |own: OwnWords| spots.iter().fold(own, one);
        match shelf::change_own(app, &self.deck, change) {
            Ok(()) => shelf::changed(app),
            Err(why) => app.note(why),
        }
        self.read_own(app);
        self.forget_layout();
    }

    /// Whose the words are shown, or shown no more.
    fn turn_own(&mut self, app: &mut App, on: bool) {
        if let Err(why) = shelf::show_own(app, on) {
            app.note(why);
        }
        self.show_own = on;
        self.forget_layout();
    }

    /// How the guide stands to its deck and to what is taught of it. What was put away, and the numbers said to be older,
    /// last until either changes.
    fn judge(&mut self, app: &App) {
        let also: Vec<String> = self.current.iter().map(ledger::fingerprint_v1).collect();
        let of =
            |book: &Rc<GuideBook>| book_freshness::of(book, self.print.as_deref(), self.notes_hash.as_deref(), &also);
        self.fresh = self.book.as_ref().map(of);
        let key = self.reminder();
        if self.judged.as_ref() != Some(&key) {
            self.dismissed = shelf::read(app, &reminder_path(&self.deck)).as_deref() == Some(&*key);
            self.flag_numbers = false;
            self.judged = Some(key);
        }
    }

    /// `reminderKey(print, notesHash)`: what the guide was last seen to be older than.
    pub fn reminder(&self) -> String {
        let said = |v: &Option<String>| v.clone().unwrap_or_default();
        format!("deck={}\nnotes={}", said(&self.print), said(&self.notes_hash))
    }

    /// The deck read again, and what the guide's pictures are worked out from.
    fn read_deck(&mut self, app: &App) {
        let cards = &app.builder.cards;
        self.pool = cards.size();
        self.current = if self.on_builder(app) {
            Some(app.builder.deck.clone())
        } else {
            self.stored(app).map(|stored| stored.entry.deck)
        };
        let find = |id: CardId| cards.by_id(id);
        self.print = self.current.as_ref().map(|deck| ledger::fingerprint(deck, Some(&find)));
        self.judge(app);
        // An empty Main Deck is still a deck; only a missing one falls back to the guide's own roles.
        let names = |ids: &[CardId]| ids.iter().filter_map(|id| cards.by_id(*id)).map(|c| c.name.clone()).collect();
        let some = |ids: &[CardId]| Some(names(ids)).filter(|n: &Vec<String>| !n.is_empty());
        let decks = self.current.as_ref().map_or_else(Decks::default, |deck| Decks {
            main: Some(names(&deck.main)),
            extra: some(&deck.extra),
            side: some(&deck.side),
        });
        self.others =
            if self.book.as_ref().is_none_or(|b| b.chapters.is_empty()) { self.other_guides(app) } else { Vec::new() };
        let Some(book) = self.book.clone() else {
            (self.source, self.names, self.search) = (None, None, None);
            self.mentions = Vec::new();
            self.forget_layout();
            return;
        };
        let zones = guide_card_index::Zones {
            main: decks.main.as_deref(),
            extra: decks.extra.as_deref(),
            side: decks.side.as_deref(),
        };
        let index = guide_card_index::build_shown(&book, zones, &|name| cards.by_name(name).map(|c| c.id.0));
        let (names, mentions) = index.map_or((None, Vec::new()), |index| {
            let mentions = index.mentions().unwrap_or_default();
            (Some(index.into_names()), mentions)
        });
        (self.names, self.mentions) = (names, mentions);
        self.read_fitted(app);
        self.search = Some(Search::new(Rc::clone(&book), decks.clone()));
        self.source = Some(Source { book, decks, covers: covers(app), facts: OnceCell::new(), refs: Refs::default() });
        self.forget_layout();
    }

    fn forget_layout(&self) {
        *self.list.borrow_mut() = None;
        *self.sheet.borrow_mut() = None;
    }

    /// `OtherDeckGuides`: the other decks with a guide, one of this name first. Titles are no identities.
    fn other_guides(&mut self, app: &App) -> Vec<(String, String)> {
        let all = app.library.as_deref().and_then(|library| decks::all(library).ok()).unwrap_or_default();
        let names: Vec<(String, String)> = all.into_iter().map(|d| (d.entry.id, d.entry.name)).collect();
        let own = names.iter().find(|(id, _)| *id == self.deck).map(|(_, name)| kotlin::trim(name).to_string());
        let ids = names.iter().map(|(id, _)| id.as_str()).filter(|id| *id != self.deck);
        let (with, counting) = shelf::chapters_so_far(app, ids);
        self.counting = counting;
        let mut out: Vec<(String, String)> = names.into_iter().filter(|(id, _)| with.contains_key(id)).collect();
        let same = |name: &str| own.as_ref().is_some_and(|own| kotlin::equals_ignore_case(kotlin::trim(name), own));
        out.sort_by_key(|(_, name)| !same(name));
        out
    }

    /// `FittedGuideDeck`: the deck and its groups as the builder has them, for a guide that shows its list that way.
    fn read_fitted(&mut self, app: &App) {
        *self.grids.borrow_mut() = Vec::new();
        self.fitted = None;
        let wants = self.book.iter().flat_map(|b| &b.chapters).flat_map(|c| &c.sections).flat_map(|s| &s.blocks.0);
        let mut wants = wants.filter(|b| rows::uses_builder_grid(Some(b), true, 0));
        let Some(deck) = self.current.clone().filter(|deck| deck.total_cards() > 0 && wants.next().is_some()) else {
            return;
        };
        let on_builder = self.on_builder(app);
        let groups = if on_builder {
            app.builder.groups.groups.clone()
        } else {
            saved_groups(app, &deck, self.stored(app).and_then(|stored| stored.extended).as_ref())
        };
        let shown = if on_builder { shown_bands(app, &deck, &groups) } else { None };
        self.fitted = Some(FittedDeck { deck, groups, shown, solved: RefCell::default() });
    }

    /// The deck's grids `width` dp wide, laid out once.
    pub fn grids(&self, app: &App, width: f32, overview: bool) -> Option<Rc<Vec<Grid>>> {
        let fitted = self.fitted.as_ref()?;
        let of = (width.to_bits(), overview);
        if let Some((_, grids)) = self.grids.borrow().iter().find(|(was, _)| *was == of) {
            return Some(Rc::clone(grids));
        }
        let name = |id: CardId| app.builder.cards.by_id(id).map(|c| c.name.clone());
        let grids = Rc::new(fitted.grids(width, overview, &name));
        self.grids.borrow_mut().push((of, Rc::clone(&grids)));
        Some(grids)
    }

    /// Whether the deck has groups with a card in it; none for a guide that shows no list the builder's way.
    fn has_groups(&self) -> Option<bool> {
        self.fitted.as_ref().map(FittedDeck::has_groups)
    }

    /// Who a name in the guide is: by the guide's own names first.
    pub fn card(&self, app: &App, name: &str) -> Option<Card> {
        let cards = &app.builder.cards;
        match self.names.as_ref().and_then(|names| names.id(name)) {
            None => cards.by_name(name).cloned(),
            Some(id) if id > 0 => cards.by_id(CardId(id)).cloned(),
            Some(_) => None,
        }
    }

    /// What the place to touch `tag` opens.
    pub fn topic(&self, app: &App, tag: &str) -> Option<Topic> {
        let cards = &app.builder.cards;
        let (book, names) = (self.book.as_ref()?, self.names.as_ref()?);
        passages::topic(book, names, tag, &|n| cards.by_name(n).cloned(), &|id| cards.by_id(CardId(id)).cloned())
    }

    /// What Ai is called.
    pub fn assistant(&self, app: &App) -> String {
        app.assistant().to_string()
    }

    /// Whether a chapter was written on an older deck and its numbers are to say so.
    pub fn on_older_deck(&self, chapter: i32) -> bool {
        let Some((book, fresh)) = self.book.as_ref().zip(self.fresh.as_ref()).filter(|_| self.flag_numbers) else {
            return false;
        };
        let chapter = usize::try_from(chapter).ok().and_then(|i| book.chapters.get(i));
        chapter.is_some_and(|c| fresh.older_deck.contains(&c.id))
    }

    /// The frame a stepper shows.
    pub fn frame_shown(&self, app: &App, stepper: &str) -> usize {
        app.held::<Books>().and_then(|b| b.frames.get(stepper)).copied().unwrap_or(0)
    }

    /// The step a line's board shows, once one was chosen.
    pub fn step_shown(&self, app: &App, line: &str) -> Option<usize> {
        app.held::<Books>().and_then(|b| b.steps.get(line)).copied()
    }

    /// How many frames a stepper has.
    pub fn frames_of(&self, list: &List, stepper: &str) -> usize {
        let Some(book) = &self.book else { return 0 };
        list.rows.iter().filter(|r| rows::frame_of(book, r.item.as_ref()).is_some_and(|(b, _)| b.id == stepper)).count()
    }

    /// How wide the cover's grid is, in points.
    pub fn cover_wide(&self, list: &List) -> f32 {
        list.shape.cover.span(list.shape.cover.columns)
    }

    /// How much of the window the cover has, in dp: all of it but the contents' while suggesting.
    fn cover_room(&self, lay: &ReaderLayout) -> f32 {
        lay.viewport - if self.suggesting { lay.rail + lay.gutter } else { 0.0 }
    }

    /// How many dp a point of the cover is.
    pub fn cover_scale(&self, list: &List) -> f32 {
        let grid = list.shape.cover;
        ((self.cover_room(&list.shape.lay) - 2.0 * grid.margin) / self.cover_wide(list)).clamp(0.5, 1.0)
    }

    /// How far right of the middle the column stands, in dp.
    pub fn shift(&self, lay: &ReaderLayout) -> f32 {
        if self.previewing() && lay.desktop {
            lay.preview_shift
        } else if self.contents_for.is_some_and(|(_, _, auto)| auto) && !self.contents {
            0.0
        } else {
            lay.shift
        }
    }

    /// A picture of the guide's own pack: its cover, or the one called `name`; read once, and again after a save where it
    /// was not here.
    pub fn art(&self, app: &App, name: Option<&str>) -> Option<Image> {
        let of = name.unwrap_or_default().to_string();
        if let Some(kept) = self.art.borrow().get(&of) {
            return kept.clone();
        }
        let id = &self.book.as_ref()?.home.asset_id;
        let root = app.folder.as_ref()?;
        let bytes = match name {
            None => guide_art::poster(root, id).ok(),
            Some(name) => guide_art::illustration(root, id, name),
        };
        let image = bytes.and_then(|bytes| faces::decode(0, &bytes).ok());
        self.art.borrow_mut().insert(of, image.clone());
        image
    }

    /// Whether a reference is followed on a sheet.
    pub fn previewing(&self) -> bool {
        self.trail.current().is_some()
    }

    /// Whether the guide is written in now.
    pub fn authoring(&self) -> bool {
        self.editing && !self.suggesting && self.has_pages()
    }

    /// Whether there is anything to read.
    pub fn has_pages(&self) -> bool {
        self.book.as_ref().is_some_and(|book| !book.chapters.is_empty())
    }

    /// What its bar has room for, `width` pixels wide.
    pub(super) fn bar(&self, kit: &Kit, width: i32) -> GuideBar {
        let told = Told { stale: self.stale(), followed: self.trail.previous().is_some(), authoring: self.authoring() };
        guide_bar(width as f32 / kit.density, kit.letters(14.0) / 14.0, told)
    }

    /// The guide marked up as its editor does, or read again.
    fn turn_suggesting(&mut self) {
        self.editing = false;
        self.suggesting = !self.suggesting && self.has_pages();
        self.put_down_note();
        self.finding = false;
    }

    /// Whether the guide is older than its deck, and the person has not said to be left alone about it.
    pub fn stale(&self) -> bool {
        self.fresh.as_ref().is_some_and(Status::stale) && !self.dismissed
    }

    /// The deck as it is now, by name.
    pub fn decks(&self) -> Decks {
        self.source.as_ref().map(|source| source.decks.clone()).unwrap_or_default()
    }

    /// The card whose art stands for the kept deck called `name`.
    pub fn cover_of(&self, name: &str) -> Option<String> {
        self.source.as_ref()?.covers.get(&kotlin::lowercase(name)).cloned()
    }

    /// The kit in the guide's own look, which may be another than the app's.
    pub fn dressed(&self, kit: &Kit, app: &App) -> Kit {
        let theme = match self.book.as_ref().map(|book| book.reader_theme.as_str()) {
            Some("light") => Theme::Light,
            Some("dark") => Theme::Dark,
            _ => return kit.clone(),
        };
        let mut kit = kit.clone();
        kit.colors = *tokens().colors(theme, app.look().1);
        kit
    }

    fn shape(&self, width: f32) -> Shape {
        let lay = ReaderLayout::new(width);
        let home = self.book.as_ref().is_some_and(|book| book.home.enabled);
        let (cover, scroll) = cover_grid(self.cover_room(&lay), home);
        Shape { lay, cover, scroll }
    }

    /// `with` handed what `list` is drawn by.
    pub fn drawing<R>(
        &self,
        kit: &Kit,
        app: &App,
        list: &List,
        (bare, sheet): (bool, bool),
        with: impl FnOnce(&Page<'_, '_>) -> R,
    ) -> Option<R> {
        self.flowing(app, &list.shape, |flows| {
            let cards = |name: &str| self.card(app, name);
            let opens = |tag: &str| self.topic(app, tag).map(|topic| topic.name);
            let (names, corner) = (self.names.as_ref(), |card: &Card| app.builder.plainly(card));
            let called = |row: &str, tag: &str| self.called(app, list, row, tag);
            let heard = app.listened.then_some(&called as &Called<'_>);
            let look = Look { kit, faces: &app.faces, cards: &cards, corner: &corner, names, opens: &opens, heard };
            with(&Page { kit, app, reader: self, list, flows, look, bare, sheet })
        })
    }

    fn flowing<R>(&self, app: &App, shape: &Shape, with: impl FnOnce(&Flows<'_>) -> R) -> Option<R> {
        let rules = app.builder.rules();
        let card = |name: &str| self.card(app, name);
        Some(flowing(self.source.as_ref()?, &self.faces, &self.notes, shape, &card, &|c| rules.copy_limit(c), with))
    }

    /// The list for a window `width` pixels wide, laid out when it is not yet, the place in it kept.
    pub fn list(&self, kit: &Kit, app: &App, width: i32) -> Option<Rc<List>> {
        let key = self.key(kit, width);
        if let Some((of, list)) = self.list.borrow().as_ref()
            && *of == key
        {
            return Some(Rc::clone(list));
        }
        // The grids of the width it had are of no more use.
        self.grids.borrow_mut().clear();
        let shape = self.shape(width as f32 / kit.density);
        let fitted = self.has_groups();
        let knows = |name: &str| self.card(app, name).is_some();
        let mut list = self.flowing(app, &shape, |flows| List::new(flows, fitted, &knows, None))??;
        let gone = self.book.as_ref().is_some_and(|book| !self.notes.orphans(book).is_empty());
        if gone {
            let mut rows = std::mem::take(&mut list.rows);
            rows.push(Row { id: ORPHANS.into(), chapter: IN_SOURCES, before: 3, ..Row::default() });
            list.keep_only(rows);
        }
        let list = Rc::new(list);
        *self.list.borrow_mut() = Some((key, Rc::clone(&list)));
        let found = |row: &str| self.book.as_ref().and_then(|book| rows::row_of(&list.rows, book, row, None));
        if let Some(landing) = self.landing.take().filter(|id| found(id).is_some()) {
            *self.place.borrow_mut() = (landing, i32::MIN);
        }
        let (row, into) = self.place.borrow().clone();
        if !row.is_empty() {
            let at = found(&row).unwrap_or(0);
            let tops = self.tops(kit, app, &list, width);
            // One asked for stands under the running head; one kept, where it stood.
            let down = if into == i32::MIN { self.under(kit, &list, at) } else { into };
            self.owed.set(Some((tops[at] + down).max(0)));
        }
        Some(list)
    }

    fn key(&self, kit: &Kit, width: i32) -> Key {
        Key {
            width,
            density: kit.density.to_bits(),
            text: kit.text_scale.to_bits(),
            suggesting: self.suggesting,
            touch: kit.touch,
        }
    }

    /// How tall the list was last drawn.
    fn tall(&self) -> i32 {
        self.kit.borrow().as_ref().map_or(0, |kit| chrome::list_tall(self, kit, self.size.get()))
    }

    /// Each row's top as the list was last drawn, those not known measured again.
    fn tops_now(&self, app: &App, list: &List) -> Option<Rc<Vec<i32>>> {
        let kit = self.kit.borrow().clone()?;
        Some(self.tops(&kit, app, list, self.size.get().0))
    }

    /// Each row's top.
    pub fn tops(&self, kit: &Kit, app: &App, list: &List, room: i32) -> Rc<Vec<i32>> {
        self.measured(kit, app, list, room, false)
    }

    fn measured(&self, kit: &Kit, app: &App, list: &List, room: i32, sheet: bool) -> Rc<Vec<i32>> {
        let tops = self.drawing(kit, app, list, (true, sheet), |page| {
            list.tops(|i| {
                let (_, node) = page.row(i, room);
                measure(&node, Constraints::up_to(room, INFINITY)).bounds.height
            })
        });
        tops.unwrap_or_default()
    }

    /// How tall the running head stands over the list, in pixels: nothing where a soft keyboard leaves the list too little
    /// for both (`HEAD_ROOM`).
    pub fn head(&self, kit: &Kit, list: &List) -> i32 {
        // Before it is first laid out its room is not known, and is taken for the window's.
        if self.size.get().1 > 0 && self.tall() < kit.px(HEAD_ROOM) {
            return 0;
        }
        let lay = &list.shape.lay;
        kit.px((lay.grid.head_line + 2.0 * lay.grid.line()) * lay.scale)
    }

    /// How far short of its top a row gone to stands, so it is under the running head and never beneath it.
    fn under(&self, kit: &Kit, list: &List, at: usize) -> i32 {
        let chapters = self.book.as_ref().map_or(0, |book| book.chapters.len());
        let row = list.rows.get(at);
        let in_one = row.is_some_and(|r| usize::try_from(r.chapter).is_ok_and(|c| c < chapters) && !r.opener);
        if in_one { -self.head(kit, list) } else { 0 }
    }

    /// How far down the row at the top puts the list now, unless it was scrolled since that was noted: the list keeps its
    /// first row where it is while those over it grow, as a `LazyColumn` does.
    fn kept(&self, app: &App, tops: &[i32]) -> Option<i32> {
        self.noted.get().filter(|noted| *noted == scrolled_bits(app))?;
        let place = self.place.borrow();
        let list = self.laid()?;
        let named = list.rows.iter().enumerate().filter(|(_, row)| row.id == place.0).map(|(at, _)| at);
        let at = named.min_by_key(|at| at.abs_diff(self.placed_at.get()))?;
        Some(tops.get(at)? + place.1)
    }

    /// How far down the list stands, held to its ends.
    pub fn down(&self, app: &App, tops: &[i32], tall: i32) -> i32 {
        let by = self.owed.get().or_else(|| self.kept(app, tops)).unwrap_or_else(|| app.scrolled(LIST));
        let last = tops.last().copied().unwrap_or(0);
        // The room under it is measured only where the last row is in sight: this is asked some ten times a frame.
        if by + tall <= last {
            return by.max(0);
        }
        by.min(last + self.end_room() - tall).max(0)
    }

    /// The room under the last row.
    pub fn end_room(&self) -> i32 {
        let orphans = self.kit.borrow().as_ref().zip(self.laid()).and_then(|(kit, list)| {
            let node = self.marking(kit)?.orphans()?;
            let wide = kit.px(list.shape.lay.column * list.shape.lay.scale);
            Some(measure(&node, Constraints::up_to(wide, INFINITY)).bounds.height)
        });
        orphans.unwrap_or(0) + (80.0 * self.density()).round() as i32
    }

    /// The suggestions as they are drawn, while the guide is being marked up.
    pub fn marking<'a>(&'a self, kit: &'a Kit) -> Option<Marks<'a>> {
        let book = self.book.as_deref().filter(|_| self.suggesting)?;
        Some(Marks { own: &self.suggestions, book, kit })
    }

    /// The rows measured again whose suggestions changed, or the words written on them.
    fn touch_suggested(&self, before: Vec<String>) {
        let mut all = self.suggestions.blocks();
        all.extend(before);
        all.sort_unstable();
        all.dedup();
        for block in all {
            self.touch_block(&block);
        }
    }

    fn density(&self) -> f32 {
        self.list.borrow().as_ref().map_or(1.0, |(key, _)| f32::from_bits(key.density))
    }

    /// The list as it is, once it is laid out.
    pub fn laid(&self) -> Option<Rc<List>> {
        self.list.borrow().as_ref().map(|(_, list)| Rc::clone(list))
    }

    /// The chapter and the section at the top of `tall` pixels (`place`): the last row that has come under the running
    /// head, or at the list's end the last in sight.
    pub fn here(
        &self,
        list: &List,
        tops: &[i32],
        (by, tall, head): (i32, i32, i32),
    ) -> (Option<usize>, Option<String>) {
        let under = tops.last().copied().unwrap_or(0);
        let ended = by > 0 && by + tall >= under && by + tall >= under + self.end_room();
        let shown = |i: usize| tops[i + 1] > tops[i] && tops[i] < by + tall && tops[i + 1] > by;
        let first = first_at(tops, by);
        let at = (first..list.rows.len())
            .take_while(|i| tops[*i] < by + tall)
            .filter(|i| shown(*i) && (ended || tops[*i] - by <= head))
            .last()
            .unwrap_or(first);
        let row = list.rows.get(at);
        let chapter = row.filter(|r| r.chapter < IN_GLOSSARY).and_then(|r| usize::try_from(r.chapter).ok());
        (chapter, row.and_then(|r| r.section.clone()))
    }

    /// `guideRailTop`: where the first chapter's top is, `by` pixels down a list `tall` in sight.
    pub fn rail_top(&self, list: &List, tops: &[i32], by: i32, tall: i32) -> i32 {
        let Some(first) = list.first_chapter.filter(|_| by > 0) else { return tall };
        if first_at(tops, by) >= first { 0 } else { (tops[first] - by).min(tall) }
    }

    /// The sheet's own list, `width` pixels wide: what the followed reference goes to, and what follows it in its section.
    pub fn sheet(&self, kit: &Kit, app: &App, width: i32) -> Option<Rc<List>> {
        let (visit, key) = (self.trail.current()?, self.key(kit, width));
        if let Some(sheet) = self.sheet.borrow().as_ref()
            && sheet.visit == visit.id
            && sheet.key == key
        {
            return Some(Rc::clone(&sheet.list));
        }
        let (book, main) = (self.book.as_ref()?, self.laid()?);
        let target = main.rows.get(rows::row_of(&main.rows, book, &visit.id, None)?)?;
        let lay = ReaderLayout::new(width as f32 / kit.density);
        let shape = Shape { lay, cover: lay.grid, scroll: lay.scroll };
        let fitted = self.has_groups();
        let knows = |name: &str| self.card(app, name).is_some();
        let mut list = self.flowing(app, &shape, |flows| List::new(flows, fitted, &knows, Some(target.chapter)))??;
        let mut own = std::mem::take(&mut list.rows);
        let from = rows::row_of(&own, book, &visit.id, None).unwrap_or(0);
        own.drain(..from);
        match &target.section {
            _ if target.chapter == IN_GLOSSARY => own.truncate(1),
            Some(section) => {
                let until = own.iter().position(|r| r.section.as_ref() != Some(section));
                own.truncate(until.unwrap_or(own.len()));
            }
            None => {}
        }
        list.keep_only(own);
        let list = Rc::new(list);
        *self.sheet.borrow_mut() = Some(Sheet { visit: visit.id.clone(), key, list: Rc::clone(&list) });
        Some(list)
    }

    /// The tops of the sheet's rows.
    pub fn sheet_tops(&self, kit: &Kit, app: &App, list: &List, room: i32) -> Rc<Vec<i32>> {
        self.measured(kit, app, list, room, true)
    }

    /// How wide a sheet is, in pixels.
    pub fn sheet_wide(&self, kit: &Kit) -> i32 {
        self.laid().map_or(0, |list| kit.px(list.shape.lay.preview_width))
    }

    /// What a sheet is called.
    pub fn sheet_title(&self) -> String {
        let of = || {
            let (visit, main, book) = (self.trail.current()?, self.laid()?, self.book.as_ref()?);
            let row = main.rows.get(rows::row_of(&main.rows, book, &visit.id, None)?)?;
            let chapter = usize::try_from(row.chapter).ok().and_then(|i| book.chapters.get(i));
            Some(
                chapter
                    .map_or_else(|| if row.id == SOURCES { "Sources" } else { "Glossary" }.into(), |c| c.title.clone()),
            )
        };
        of().unwrap_or_default()
    }

    /// The contents, or what the search in them finds; `chapter` is the one open.
    pub fn titles(&self, chapter: Option<usize>) -> Vec<Title> {
        let glossary = self.laid().is_some_and(|list| list.glossary);
        self.search.as_ref().map(|s| s.titles(glossary, chapter, self.query.field.text())).unwrap_or_default()
    }

    /// The passages that name `id`.
    pub fn passages(&self, id: i32) -> Vec<passages::Passage> {
        self.book.as_ref().map(|book| passages::passages(book, &self.mentions, id)).unwrap_or_default()
    }

    // ---- what is done with it

    /// The place at the top of the window, as it stands.
    fn note_place(&self, app: &App, tall: i32) {
        let Some(list) = self.laid() else { return };
        let Some(tops) = self.tops_now(app, &list) else { return };
        let by = self.down(app, &tops, tall);
        let at = first_at(&tops, by);
        if let Some(row) = list.rows.get(at) {
            *self.place.borrow_mut() = (row.id.clone(), by - tops[at]);
            self.placed_at.set(at);
            self.noted.set(Some(scrolled_bits(app)));
        }
    }

    /// The list moved so the row at `at` stands at its top, under the running head.
    fn move_to(&mut self, app: &mut App, kit: &Kit, at: usize) {
        let Some(list) = self.laid() else { return };
        let tops = self.tops(kit, app, &list, self.size.get().0);
        self.scroll_to(app, tops[at] + self.under(kit, &list, at));
        if self.drawer() {
            self.contents = false;
        }
    }

    fn scroll_to(&self, app: &mut App, by: i32) {
        self.owed.set(None);
        app.scrolls.insert(LIST.to_string(), by.max(0) as f32);
    }

    /// The passage whose note or suggestion a finger is writing brought clear of the soft keyboard, its words' own foot with it:
    /// as the field takes the keys, the keyboard comes or the phone is turned, and never after, so the page may be read away
    /// from it. The rows out of sight are not made, so nothing else could find it.
    fn follow_words(
        &mut self,
        app: &mut App,
        kit: &Kit,
        list: &List,
        (tops, tall): (&[i32], i32),
        drawn: Option<&Drawn<'_>>,
    ) {
        let noted = self.noting.as_ref().filter(|n| !n.sheet).map(|n| (n.writing.name.clone(), n.block.clone()));
        let written = noted.or_else(|| self.suggestions.written_on().filter(|_| self.suggesting));
        let now = written.filter(|_| app.builder.form.touch()).map(|(name, block)| (name, block, self.size.get()));
        if now == self.followed_words {
            let Some(drawn) = drawn else { return };
            // Its row is made now, so the field itself is known: the whole of it, below the head.
            let owed = now.filter(|_| std::mem::take(&mut self.words_owed));
            if let Some(field) = owed.and_then(|(name, ..)| drawn.placed.whole(&name)) {
                let foot = self.size.get().1;
                let top = foot - tall + self.head(kit, list);
                let (above, under) = (field[1] as i32 - top, field[3].ceil() as i32 - foot);
                let by = self.down(app, tops, tall);
                if under > 0 || above < 0 {
                    self.scroll_to(app, by + if above < 0 { above } else { under.min(above) });
                }
            }
            return;
        }
        self.words_owed = now.is_some();
        self.followed_words.clone_from(&now);
        let Some(book) = self.book.as_ref() else { return };
        let Some(row) = now.and_then(|(_, block, ..)| rows::row_of(&list.rows, book, &block, None)) else { return };
        let Some(foot) = tops.get(row + 1).copied() else { return };
        let by = self.down(app, tops, tall);
        if foot > by + tall || foot <= by {
            self.scroll_to(app, foot - tall);
        }
    }

    /// The row that shows `id`.
    fn row_of(&self, id: &str) -> Option<usize> {
        rows::row_of(&self.laid()?.rows, self.book.as_ref()?, id, None)
    }

    /// Whether the contents stand over the page rather than beside it.
    pub fn drawer(&self) -> bool {
        self.contents && !self.contents_for.is_some_and(|(_, _, auto)| auto)
    }

    /// Goes to what is called `id`, from the contents or a dialog.
    pub fn jump(&mut self, app: &mut App, kit: &Kit, id: &str) {
        if let Some(at) = self.row_of(id) {
            self.move_to(app, kit, at);
        }
    }

    /// Goes to the row at `at`, where it was kept to come back to.
    fn follow(&mut self, app: &mut App, kit: &Kit, at: usize) {
        self.note_place(app, self.tall());
        let (row, offset) = self.place.borrow().clone();
        let chapter = self.laid().and_then(|list| {
            let tops = self.tops_now(app, &list)?;
            let by = self.down(app, &tops, self.tall());
            self.here(&list, &tops, (by, self.tall(), self.head(kit, &list))).0
        });
        let title = chapter.and_then(|i| self.book.as_ref()?.chapters.get(i)).map(|c| c.title.clone());
        self.trail.follow(Place { row, offset, title: title.unwrap_or_else(|| "previous page".into()) });
        app.scrolls.remove(SHEET);
        self.sheet_gone();
        self.move_to(app, kit, at);
    }

    /// Back to where a reference was followed from. Whether there was anywhere.
    fn return_to_place(&mut self, app: &mut App) -> bool {
        let Some(place) = self.trail.take_previous() else { return false };
        let tops = self.laid().and_then(|list| self.tops_now(app, &list));
        if let Some((at, tops)) = self.row_of(&place.row).zip(tops) {
            self.scroll_to(app, tops[at] + place.offset);
        }
        true
    }

    /// A reference opened on a sheet, the page kept under it.
    fn open_sheet(&mut self, app: &mut App, id: &str) {
        if self.row_of(id).is_some() {
            self.keep_sheet(app);
            self.trail.open(id);
            let down = self.trail.current().map_or(0, |v| v.down);
            app.scrolls.insert(SHEET.to_string(), down as f32);
        }
    }

    /// Where the sheet stands kept with its visit.
    fn keep_sheet(&mut self, app: &App) {
        let down = app.scrolled(SHEET);
        if let Some(visit) = self.trail.current_mut() {
            visit.down = down;
        }
    }

    /// The sheet before this one, or none left.
    fn sheet_back(&mut self, app: &mut App) -> bool {
        if !self.trail.back() {
            return false;
        }
        match self.trail.current().map(|v: &Visit| v.down) {
            Some(down) => app.scrolls.insert(SHEET.to_string(), down as f32),
            None => app.scrolls.remove(SHEET),
        };
        self.sheet_gone();
        true
    }

    /// A note written on the sheet that has closed is gone on with on the page.
    fn sheet_gone(&mut self) {
        if !self.previewing() && self.noting.as_ref().is_some_and(|n| n.sheet) {
            self.put_down_note();
        }
    }

    /// Marks changed by `change`, saved, and the guide told.
    fn keep(&mut self, app: &mut App, change: impl FnOnce(&BookNotes, i64) -> BookNotes) -> bool {
        let next = change(&self.notes, shelf::now());
        let saved = shelf::save_marks(app, &self.deck, &self.notes, &next);
        let done = saved.is_ok();
        if let Err(why) = saved {
            app.note(why);
        }
        shelf::changed(app);
        done
    }

    /// The marks read again, and only the rows they stand by measured again.
    fn read_marks(&mut self, app: &App) {
        let was = std::mem::replace(&mut self.notes, shelf::marks(app, &self.deck));
        let (Some(book), Some(list)) = (&self.book, self.laid()) else { return };
        if was.orphans(book).is_empty() != self.notes.orphans(book).is_empty() {
            *self.list.borrow_mut() = None;
            return;
        }
        let of = |notes: &BookNotes| -> Vec<String> { notes.marks.iter().map(|m| m.mark.block.clone()).collect() };
        let blocks: std::collections::HashSet<String> = of(&was).into_iter().chain(of(&self.notes)).collect();
        for block in blocks.iter().filter(|b| was.of(b) != self.notes.of(b)) {
            self.touch(&list, Some(block));
        }
        if was.orphans(book) != self.notes.orphans(book) {
            self.touch(&list, None);
        }
    }

    fn touch(&self, list: &List, block: Option<&str>) {
        let Some(book) = &self.book else { return };
        list.touch(book, block);
        if let Some(sheet) = self.sheet.borrow().as_ref() {
            sheet.list.touch(book, block);
        }
    }

    fn touch_block(&self, block: &str) {
        if let Some(list) = self.laid() {
            self.touch(&list, Some(block));
        }
    }

    /// The step a line's board shows, chosen; its cards set on their way from where they are.
    fn choose_step(&mut self, app: &mut App, line: &str, step: usize) {
        let from = self.laid().and_then(|list| {
            let (at, block) = self.find_line(&list, line)?;
            let last = block.line.steps.len().checked_sub(1)?;
            let was = self.step_shown(app, line).unwrap_or(last).min(last);
            let before = self.flowing(app, &list.shape, |flows| board_drawing(&list, flows, at, block, was))??;
            (was != step.min(last)).then(|| card_places(&before))
        });
        app.with(|books: &mut Books, _| books.steps.insert(line.to_string(), step));
        self.glide = from.map(|from| Glide { block: line.to_string(), from, began: None, now: 0 });
        self.touch_block(line);
    }

    fn find_line<'b>(
        &'b self,
        list: &List,
        line: &str,
    ) -> Option<(rows::At, &'b neue_core::ai::report::book::guide_book::LineBlock)> {
        let book = self.book.as_ref()?;
        list.rows.iter().filter_map(|r| r.item.as_ref()?.block).find_map(|at| match at.of(book) {
            Some(Block::Line(b)) if b.id == line => Some((at, b)),
            _ => None,
        })
    }

    /// A card, or an archetype the guide tells of, opened large with the passages that name it.
    fn open_topic(&mut self, app: &mut App, topic: Topic) {
        self.preview = None;
        self.resting = None;
        let passages = self.passages(topic.id);
        app.open_dialog(card::Opened::new(topic, passages));
    }

    /// A place in a picture pressed: `tag` in the row called `row`.
    fn pressed_tag(&mut self, app: &mut App, kit: &Kit, row: &str, tag: &str) {
        if let Some(topic) = self.topic(app, tag) {
            self.open_topic(app, topic);
            return;
        }
        let Some((kind, what)) = tag.split_once(':') else { return };
        match kind {
            "chapter" => self.jump(app, kit, what),
            // A home's cover goes there; the words of a chapter show it on a sheet.
            "link" if row == "cover" => self.jump(app, kit, what),
            "link" => self.open_sheet(app, what),
            "check" | "step" => {
                let Ok(i) = what.parse::<i32>() else { return };
                let block = self.block_of(row);
                let Some(block) = block else { return };
                if kind == "step" {
                    self.choose_step(app, &block, usize::try_from(i).unwrap_or(0));
                } else {
                    let ticked = self.notes.of(&block).is_some_and(|m| m.ticks.contains(&i));
                    self.keep(app, |notes, at| notes.tick(&block, i, !ticked, at));
                }
            }
            _ => {}
        }
    }

    /// The id of the block the row called `row` draws.
    fn block_of(&self, row: &str) -> Option<String> {
        let sheet = self.sheet.borrow().as_ref().map(|s| Rc::clone(&s.list));
        let found = |list: &List| list.item(row).and_then(|(laid, _)| laid.block);
        let at = self.laid().as_deref().and_then(found).or_else(|| sheet.as_deref().and_then(found))?;
        at.of(self.book.as_ref()?).map(Block::id)
    }

    /// One of the controls under a block. Whether it was one.
    fn pressed_control(&mut self, app: &mut App, name: &str) -> bool {
        let numbered = |rest: &str| {
            let (n, block) = rest.split_once('/')?;
            Some((n.parse::<usize>().ok()?, block.to_string()))
        };
        if let Some(key) = name.strip_prefix(item::MINE) {
            self.own_at(app, key, true);
        } else if let Some(key) = name.strip_prefix(item::FREE) {
            self.own_at(app, key, false);
        } else if let Some(rest) = name.strip_prefix(item::HIGHLIGHT) {
            let (way, block) = rest.split_once('/').unwrap_or(("on", rest));
            self.keep(app, |notes, at| notes.highlight(block, way == "on", at));
        } else if let Some(block) = name.strip_prefix(item::NOTE) {
            let note = self.notes.of(block).map(|m| m.note.clone()).unwrap_or_default();
            self.write_note(Begun { block: block.to_string(), text: note.clone(), base: note });
        } else if let Some((step, line)) = name.strip_prefix(item::STEP).and_then(numbered) {
            self.choose_step(app, &line, step);
        } else if let Some((frame, stepper)) = name.strip_prefix(item::FRAME).and_then(numbered) {
            app.with(|books: &mut Books, _| books.frames.insert(stepper.clone(), frame));
            self.touch_block(&stepper);
        } else if let Some(block) = name.strip_prefix(item::FIVE) {
            self.odds.insert(block.to_string(), 5);
            self.touch_block(block);
        } else if let Some(block) = name.strip_prefix(item::SIX) {
            self.odds.insert(block.to_string(), 6);
            self.touch_block(block);
        } else if let Some(hand) = name.strip_prefix(item::ANSWER) {
            self.answered.insert(hand.to_string(), true);
            self.touch_hand(hand);
        } else if let Some((i, block)) = name.strip_prefix(item::HAD).and_then(numbered) {
            self.keep(app, |notes, at| notes.grade(&block, i as i32, Some(true), at));
        } else if let Some((i, block)) = name.strip_prefix(item::MISSED).and_then(numbered) {
            self.keep(app, |notes, at| notes.grade(&block, i as i32, Some(false), at));
        } else if let Some(hand) = name.strip_prefix(item::AGAIN) {
            self.answered.insert(hand.to_string(), false);
            if let Some((i, block)) = numbered(hand) {
                self.keep(app, |notes, at| notes.grade(&block, i as i32, None, at));
            }
            self.touch_hand(hand);
        } else if let Some(block) = name.strip_prefix(item::FORGET) {
            self.keep(app, |notes, _| notes.remove(block));
        } else if let Some((i, block)) = name.strip_prefix(item::BROWSE).and_then(numbered) {
            let link = self.book.as_ref().and_then(|book| {
                let mut blocks = book.chapters.iter().flat_map(|c| &c.sections).flat_map(|s| &s.blocks.0);
                blocks.find_map(|b| match b {
                    Block::Text(b) if b.id == block => b.links.get(i).filter(|l| l.safe()).map(|l| l.url.clone()),
                    _ => None,
                })
            });
            app.asked.extend(link.map(Ask::Browse));
        } else {
            return false;
        }
        true
    }

    fn touch_hand(&self, hand: &str) {
        if let Some((_, block)) = hand.split_once('/') {
            self.touch_block(block);
        }
    }

    /// The keys put in the note `begun`.
    fn write_note(&mut self, begun: Begun) {
        self.put_down_note();
        self.finding = false;
        let writing = Writing::new(&format!("{}{}", item::NOTE_FIELD, begun.block), &begun.text, false);
        self.touch_block(&begun.block);
        self.noting = Some(Noting { block: begun.block, writing, base: begun.base, sheet: self.previewing() });
    }

    /// The keys put back in the note begun on `block`, if they are elsewhere.
    fn take_up_note(&mut self, block: &str) {
        if let Some(at) = self.begun.iter().position(|b| b.block == block) {
            let begun = self.begun.remove(at);
            self.write_note(begun);
        }
    }

    /// The keys taken from the note being written: what is written of it stands under its block, to be gone on with.
    fn put_down_note(&mut self) {
        self.begun = self.notes_begun();
        self.leave_note();
    }

    /// What is half written, of the notes and of the suggestions.
    fn left(&self) -> Left {
        Left { notes: self.notes_begun(), asking: self.suggestions.left() }
    }

    /// Every note begun and neither kept nor cancelled, the one with the keys last.
    fn notes_begun(&self) -> Vec<Begun> {
        let noting = self.noting.as_ref().map(|n| Begun {
            block: n.block.clone(),
            text: n.writing.field.text().to_string(),
            base: n.base.clone(),
        });
        self.begun.iter().cloned().chain(noting.filter(|n| n.text != n.base)).collect()
    }

    /// The note being written let go of.
    fn leave_note(&mut self) {
        if let Some(noting) = self.noting.take() {
            self.touch_block(&noting.block);
        }
    }

    /// One of the note's own words.
    fn pressed_note(&mut self, app: &mut App, name: &str) {
        let Some(noting) = &mut self.noting else { return };
        let block = noting.block.clone();
        let saved = self.notes.of(&block).map(|m| m.note.clone()).unwrap_or_default();
        match name {
            item::NOTE_KEEP | item::NOTE_REMOVE => {
                let said =
                    if name == item::NOTE_KEEP { noting.writing.field.text().to_string() } else { String::new() };
                if self.keep(app, |notes, at| notes.note(&block, &said, at)) {
                    self.leave_note();
                }
            }
            item::NOTE_SAVED => {
                let called = noting.writing.name.clone();
                (noting.writing, noting.base) = (Writing::new(&called, &saved, false), saved);
                self.touch_block(&block);
            }
            item::NOTE_DRAFT => {
                noting.base = saved;
                self.touch_block(&block);
            }
            _ => self.leave_note(),
        }
    }

    fn close(&mut self, app: &mut App) -> After {
        self.put_away(app);
        After::Closes
    }

    /// An input for the field that has the keys: a note's, or the contents' search.
    fn takes(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        if let Some(noting) = &mut self.noting {
            let wrote = noting.writing.takes(input);
            let kept = cut(noting.writing.field.text(), NOTE_MAX);
            noting.writing.kept(kept);
            return wrote != Wrote::Nothing;
        }
        if let Some(book) = self.book.clone().filter(|_| self.suggesting && self.suggestions.writing.is_some()) {
            let before = self.suggestions.blocks();
            let took = self.suggestions.takes(app, &book, input);
            self.touch_suggested(before);
            return took;
        }
        if !self.finding {
            return false;
        }
        match self.query.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Done => {
                let found = self.titles(None).into_iter().find(|t| t.matched);
                if let Some(title) = found.filter(|_| !kotlin::is_blank(self.query.field.text())) {
                    app.with(|books: &mut Books, _| books.jump = Some(title.id));
                    self.clear_search();
                    self.finding = false;
                }
            }
            Wrote::Changed => {
                app.scrolls.remove(CONTENTS);
            }
            Wrote::Moved => {}
        }
        true
    }

    fn clear_search(&mut self) {
        self.query = Writing::new(FIND, "", false);
    }

    /// The tag under a press name, with the row it is in.
    fn tag(name: &str) -> Option<(&str, &str)> {
        name.strip_prefix(TAG)?.split_once('|')
    }
}

/// `deckCovers`: each kept deck's first cover card, by its name in lower case.
pub(super) fn covers(app: &App) -> HashMap<String, String> {
    let all = app.library.as_deref().and_then(|library| decks::all(library).ok()).unwrap_or_default();
    let cards = &app.builder.cards;
    let of = |stored: StoredDeck| {
        let name = kotlin::lowercase(kotlin::trim(&stored.entry.name));
        let chosen = library::covers(app, &stored.entry.id);
        let shown = deck_covers::shown(chosen, &stored.entry.deck);
        let card = shown.into_iter().find_map(|id| cards.by_id(id))?;
        (!name.is_empty()).then(|| (name, card.name.clone()))
    };
    all.into_iter().filter_map(of).collect()
}

/// How far down the list is scrolled, to the bit: whether it was since.
fn scrolled_bits(app: &App) -> u32 {
    app.scrolls.get(LIST).map_or(0, |by| by.to_bits())
}

impl Dialog for Reader {
    fn title(&self, _: &App) -> String {
        "Player's guide".into()
    }

    fn stands(&self) -> Stands {
        Stands::Whole
    }

    fn whole(&self, kit: &Kit, app: &App, window: (i32, i32)) -> Node {
        let kit = self.dressed(kit, app);
        *self.kit.borrow_mut() = Some(kit.clone());
        self.size.set((window.0, self.size.get().1));
        chrome::window(self, &kit, app, window)
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        let Some(kit) = self.kit.borrow().clone() else { return After::Stays };
        if let Some((row, tag)) = Self::tag(name) {
            self.pressed_tag(app, &kit, row, tag);
            return After::Stays;
        }
        if let Some(id) = name.strip_prefix(GO) {
            self.clear_search();
            self.finding = false;
            self.jump(app, &kit, id);
            return After::Stays;
        }
        if let Some(deck) = name.strip_prefix(OTHER) {
            // The reader alone turns to it: the deck on the builder may not be saved.
            self.put_away(app);
            sync::open_guide(app, deck);
            shelf::take_up(app, deck);
            *self = Reader::new(app, deck.to_string());
            app.scrolls.remove(LIST);
            return After::Stays;
        }
        if let Some(block) = name.strip_prefix(item::NOTE_FIELD) {
            self.take_up_note(block);
            return After::Stays;
        }
        if let Some((block, word)) = name.strip_prefix(item::NOTE_OF).and_then(|rest| rest.split_once('|')) {
            self.take_up_note(block);
            self.pressed_note(app, word);
            return After::Stays;
        }
        if [item::NOTE_KEEP, item::NOTE_REMOVE, item::NOTE_CANCEL, item::NOTE_SAVED, item::NOTE_DRAFT].contains(&name) {
            self.pressed_note(app, name);
            return After::Stays;
        }
        if name == suggestions::CLOSE {
            self.suggesting = false;
            return After::Stays;
        }
        if name.starts_with(suggestions::NAMED) {
            if let Some(book) = self.book.clone() {
                let before = self.suggestions.blocks();
                self.suggestions.chose(app, &book, name);
                self.touch_suggested(before);
            }
            return After::Stays;
        }
        if self.pressed_control(app, name) {
            return After::Stays;
        }
        match name {
            CLOSE => return self.close(app),
            INDEX => self.contents = !self.contents,
            DRAWER => self.contents = false,
            RETURN => {
                self.return_to_place(app);
            }
            SHEET_CLOSE => {
                self.trail.close();
                self.sheet_gone();
            }
            SHEET_BACK => {
                self.sheet_back(app);
            }
            SHEET_GO => self.go_on(app, &kit),
            FIND => {
                self.put_down_note();
                self.finding = true;
            }
            CLEAR => {
                self.clear_search();
                app.scrolls.remove(CONTENTS);
            }
            COVER => {
                self.finding = false;
                self.jump(app, &kit, "cover/head");
                if self.row_of("cover/head").is_none() {
                    self.scroll_to(app, 0);
                }
            }
            TOOLS => app.open_dialog(tools::Tools::new(app, self, &kit, drawn)),
            name => self.asked(app, name),
        }
        After::Stays
    }

    fn put_away(&mut self, app: &mut App) {
        let place = self.place.borrow().clone();
        forget(app, &self.deck, place, self.left());
    }

    fn out_of_sight(&mut self, app: &mut App) {
        drafts::put(app, &shelf::left_key(&self.deck), self.left().draft(&self.deck));
    }

    fn back(&mut self, app: &mut App) -> bool {
        if self.finding && !self.query.field.text().is_empty() {
            self.clear_search();
            return true;
        }
        if self.drawer() {
            self.contents = false;
            return true;
        }
        if self.sheet_back(app) {
            return true;
        }
        if self.suggesting {
            self.suggesting = false;
            return true;
        }
        !self.authoring() && self.return_to_place(app)
    }

    fn chorded(&mut self, app: &mut App, chord: &KeyChord<'_>) -> bool {
        let Some(book) = self.book.clone().filter(|_| self.suggesting && !chord.ctrl && !self.finding) else {
            return false;
        };
        self.suggestions.chorded(app, &book, chord.key, chord.alt)
    }

    fn saves(&mut self, app: &mut App) -> Option<After> {
        self.suggesting.then(|| {
            self.suggestions.save_now(app);
            After::Stays
        })
    }

    fn gripped(&mut self, app: &mut App, name: &str, grip: Grip, density: f32) -> bool {
        let Some(book) = self.book.clone().filter(|_| self.suggesting) else { return false };
        let (Grip::Down(_, at) | Grip::Moved(_, at)) = grip else {
            self.suggestions.dragged(app, &book, (name, None), density);
            return matches!(grip, Grip::Up(_));
        };
        if name.starts_with(suggestions::MOVES) {
            self.suggestions.dragged(app, &book, (name, Some(at.1)), density);
        } else {
            self.suggestions.swept(name, at, matches!(grip, Grip::Down(..)));
        }
        true
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        let suggested = self.suggestions.writing.as_mut().filter(|_| self.suggesting);
        let query = self.finding.then_some(&mut self.query);
        let noted = self.noting.as_mut().map(|n| &mut n.writing);
        let Some(writing) = noted.or(suggested).or(query) else { return false };
        change(&mut writing.field);
        true
    }

    fn field(&self) -> Option<&str> {
        let suggested = self.suggestions.writing.as_ref().filter(|_| self.suggesting);
        match self.noting.as_ref().map(|n| &n.writing).or(suggested) {
            Some(writing) => Some(writing.field.text()),
            None => self.finding.then(|| self.query.field.text()),
        }
    }

    fn pointed(&mut self, app: &mut App, drawn: &Drawn<'_>, at: Option<(f32, f32)>, time: i64) -> bool {
        let at = at.filter(|_| !app.builder.form.touch());
        let over = |r: &[f32; 4], (x, y): (f32, f32)| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
        // Only a sheet's own are passed over while one is open, and none under the contents.
        let sheet = drawn.placed.targets(SHEET).into_iter().next().map(|(_, r)| r);
        let on = |at: (f32, f32)| {
            let marks = drawn.placed.targets(item::MARKS);
            let mine = |r: &[f32; 4]| !self.previewing() || sheet.is_some_and(|s| over(&s, at) && r[0] >= s[0]);
            let found = marks.into_iter().rev().find(|(_, r)| over(r, at) && mine(r));
            found.map(|(name, _)| name[item::MARKS.len()..].to_string())
        };
        let own = |name: &str| name.is_empty() || name.starts_with(item::HERE);
        let clear =
            at.filter(|at| !self.drawer() && drawn.placed.pressed(at.0, at.1).is_none_or(|(p, _)| own(&p.name)));
        let passed = clear.and_then(on);
        let mut changed = std::mem::replace(&mut self.passed, passed.clone()) != passed;
        if self.suggesting {
            let all = drawn.placed.targets(suggestions::OVER).into_iter();
            let hot = |at: (f32, f32)| {
                let over =
                    all.filter(|(_, r)| over(r, at)).map(|(name, _)| name[suggestions::OVER.len()..].to_string());
                over.collect::<Vec<_>>()
            };
            let hot = at.filter(|_| !self.previewing()).map(hot).unwrap_or_default();
            changed |= std::mem::replace(&mut self.suggestions.hot, hot.clone()) != hot;
        }
        let name = at.and_then(|at| drawn.placed.pressed(at.0, at.1));
        let resting = name.and_then(|(press, r)| {
            let tag = Self::tag(&press.name)?.1;
            self.topic(app, tag)?;
            let right = f32::midpoint(r[0], r[2]) > drawn.size.0 as f32 / 2.0;
            Some((press.name.clone(), right))
        });
        match (resting, &self.resting) {
            (Some((tag, _)), Some(was)) if was.tag == tag => {}
            (Some((tag, right)), _) => {
                self.resting = Some(Resting { tag, since: time, right });
                changed |= self.preview.take().is_some();
            }
            (None, _) => {
                self.resting = None;
                changed |= self.preview.take().is_some();
            }
        }
        changed
    }

    fn prepare(&mut self, app: &mut App, size: (i32, i32)) {
        let size = self.room(app, size);
        self.size.set(size);
        self.takes_over(app, size, None);
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let size = self.room(app, drawn.size);
        let mut changed = self.size.replace(size) != size;
        for block in std::mem::take(&mut *self.renamed.borrow_mut()) {
            self.touch_block(&block);
            changed = true;
        }
        self.takes_over(app, size, Some(drawn)) | changed
    }

    fn wakes(&self) -> Option<i64> {
        let glide = self.glide.as_ref().map(|g| g.began.map_or(i64::MIN, |_| g.now + 16));
        let rest = self.resting.as_ref().filter(|_| self.preview.is_none()).map(|r| r.since + REST_MS);
        glide.into_iter().chain(rest).min()
    }

    fn tick(&mut self, app: &mut App, time: i64) -> bool {
        let mut changed = shelf::counted_all(&mut self.counting);
        if changed {
            self.others = self.other_guides(app);
        }
        if let Some(glide) = &mut self.glide {
            glide.began.get_or_insert(time);
            glide.now = time;
            changed = true;
            if glide.over() {
                self.glide = None;
            }
        }
        if let Some(resting) = self.resting.as_ref().filter(|r| self.preview.is_none() && time >= r.since + REST_MS) {
            let topic = Self::tag(&resting.tag).and_then(|(_, tag)| self.topic(app, tag));
            self.preview = topic.map(|topic| Preview { topic, on_left: resting.right });
            changed = true;
        }
        changed
    }
}

impl Reader {
    /// What the soft keyboard leaves of a window of `size`, which is what the reader is laid out in.
    fn room(&self, app: &App, (width, height): (i32, i32)) -> (i32, i32) {
        let over = self.kit.borrow().as_ref().map_or(0, |kit| crate::shell::over(kit, app, height));
        (width, height - over)
    }

    /// What the reader takes over from what the app holds since: a guide written again, a deck changed, somewhere to go; and once
    /// it is `drawn`, what asks where things stand. Whether anything drawn changed.
    fn takes_over(&mut self, app: &mut App, size: (i32, i32), drawn: Option<&Drawn<'_>>) -> bool {
        let mut changed = false;
        let Some(kit) = self.kit.borrow().clone() else { return false };
        let version = app.held::<Books>().map_or(0, |b| b.version);
        if version != self.version {
            self.version = version;
            let before = self.suggestions.blocks();
            self.suggestions.refresh(app);
            self.touch_suggested(before);
            let path = guide_book::path(&self.deck);
            let book = guide_book::read(shelf::read(app, &path).as_deref()).map(|book| book.with_ids());
            if book.as_ref() == self.book.as_deref() {
                self.read_marks(app);
                let hash = shelf::notes_hash(app, &self.deck);
                if hash != self.notes_hash {
                    self.notes_hash = hash;
                    self.judge(app);
                    self.forget_layout();
                }
            } else {
                self.read(app);
            }
            changed = true;
        }
        let caret = |name: &str, at: (f32, f32)| {
            let placed = drawn?.placed;
            let corner = placed.press_at(name)?;
            placed.caret_at(name, corner[0] + at.0, corner[1] + at.1)
        };
        if let Some(book) = self.book.clone().filter(|_| drawn.is_some() && self.suggesting)
            && self.suggestions.choose(&book, caret)
        {
            self.touch_suggested(Vec::new());
            changed = true;
        }
        changed |= exports::fetched(app);
        let deck = if self.on_builder(app) { Some(&app.builder.deck) } else { self.current.as_ref() };
        if deck != self.current.as_ref() || app.builder.cards.size() != self.pool {
            self.read_deck(app);
            changed = true;
        }
        let (landing, passage) = app.with(|books: &mut Books, _| {
            books.landing.remove(&self.deck);
            (books.jump.take(), books.passage.take())
        });
        if let Some(asked) = app.with(|books: &mut Books, _| books.asked.take()) {
            self.asked(app, &asked);
            changed = true;
        }
        let Some(list) = self.list(&kit, app, size.0) else { return changed };
        let stood = app.scrolls.get(LIST).copied();
        if let Some(id) = landing {
            self.jump(app, &kit, &id);
            changed = true;
        }
        if let Some((destination, group, card)) = passage {
            self.go_to_passage(app, &kit, &destination, &group, card);
            changed = true;
        }
        if let Some(owed) = self.owed.take() {
            app.scrolls.insert(LIST.to_string(), owed as f32);
            self.noted.set(None);
        }
        let tall = chrome::list_tall(self, &kit, size);
        let tops = self.tops(&kit, app, &list, size.0);
        if let Some(kept) = self.kept(app, &tops).filter(|kept| *kept != app.scrolled(LIST)) {
            app.scrolls.insert(LIST.to_string(), kept as f32);
            self.noted.set(Some(scrolled_bits(app)));
        }
        self.follow_words(app, &kit, &list, (&tops, tall), drawn);
        let by = self.down(app, &tops, tall);
        let reading = rail_opacity(self.rail_top(&list, &tops, by, tall), tall) > 0.0;
        let wide = list.shape.lay.desktop;
        let auto = wide && (self.suggesting || reading);
        let now = (wide, self.suggesting, auto);
        if self.contents_for != Some(now) {
            self.contents_for = Some(now);
            self.contents = self.suggesting || auto;
            changed = true;
        }
        if self.trail.current().is_some_and(|v| self.row_of(&v.id).is_none()) {
            // Written over since: never a sheet with nothing on it.
            self.trail.close();
            self.sheet_gone();
            changed = true;
        }
        self.note_place(app, tall);
        changed |= app.scrolls.get(LIST).copied() != stood;
        if let Some(drawn) = drawn {
            changed |= self.follow_contents(app, drawn, &list, (&tops, by, tall));
        }
        changed
    }

    /// One of the things done with a guide rather than in it, asked of the bar or of its tools.
    fn asked(&mut self, app: &mut App, name: &str) {
        match name {
            item::OPEN => {
                if let Err(why) = tools::open_guide(app, &self.deck) {
                    app.note(why);
                }
            }
            EDIT => {
                self.editing = !self.authoring();
                self.put_down_note();
                if self.drawer() {
                    self.contents = false;
                }
                if let Some(list) = self.laid() {
                    self.touch(&list, None);
                }
            }
            SUGGEST => self.turn_suggesting(),
            STYLE => {
                let named = if self.on_builder(app) { Some(app.builder.name.clone()) } else { None };
                let named = named.or_else(|| self.stored(app).map(|d| d.entry.name)).unwrap_or_default();
                let title = if kotlin::is_blank(&named) { "Player's guide".to_string() } else { named };
                let place = editing::Place { style: true, ..editing::Place::default() };
                let begun = GuideBook { title: title.clone(), ..neue_core::kotlinx::constant(r#"{"title":""}"#) };
                let begins = self.book.is_none().then_some(title);
                if let Some(mut edit) = editing::edit_at(self.book.as_deref().unwrap_or(&begun), &place) {
                    edit.begins = begins;
                    app.open_dialog(TextEditor::new(app, &self.deck, edit));
                }
            }
            HEADING => {
                let edit = self.book.as_ref().and_then(|book| editing::edit_at(book, &editing::Place::default()));
                if let Some(edit) = edit {
                    app.open_dialog(TextEditor::new(app, &self.deck, edit));
                }
            }
            DESIGN => {
                if let Some(book) = &self.book {
                    app.open_dialog(HomeEditor::new(&self.deck, book.home.clone()));
                }
            }
            TAGLINE => {
                if let Some(book) = &self.book {
                    let main = self.decks().main;
                    let facts = guide_facts::of(&book.roles, main.as_deref(), &[], guide_facts::SEED);
                    app.open_dialog(TaglineEditor::new(&self.deck, book.key_tagline.clone(), facts));
                }
            }
            REVIEWS if self.book.is_some() => {
                let center = Reviews::new(self, app);
                app.open_dialog(center);
            }
            UPDATE => {
                if let Some(update) = Update::new(self, app, self.chapter_in_sight(app)) {
                    app.open_dialog(update);
                }
            }
            REMINDER => {
                self.judged = None;
                let flagged = self.flag_numbers;
                self.judge(app);
                self.flag_numbers = flagged;
            }
            DESIGNED if !self.suggesting => {
                self.contents = false;
                // No place is kept: the save has the page laid out again, which would go back to it.
                *self.place.borrow_mut() = (String::new(), 0);
                self.scroll_to(app, 0);
            }
            OWN => self.turn_own(app, !self.show_own),
            OWN_SHOWN => self.turn_own(app, true),
            NUMBERS => {
                self.flag_numbers = !self.flag_numbers;
                self.forget_layout();
            }
            item::WRITE => {
                self.put_away(app);
                app.shut::<Reader>();
                crate::ai::hands::write_guide(app);
            }
            PASS => {
                let chapter = self.id_in_sight(app);
                app.open_dialog(ChapterPass::new(app, &self.deck, chapter));
            }
            TEACHING => crate::ai::hands::open_notes(app, Some(&self.deck)),
            PUBLISH => crate::site::ask(app, &self.deck),
            SHARE => app.open_dialog(Share { deck: self.deck.clone() }),
            BEGIN | CHAPTER => self.adds(app, name),
            name if name.starts_with(PARAGRAPH) => self.adds(app, name),
            tools::SYNC_NOW => sync::sync_now(app),
            earlier::OPEN => app.open_dialog(Earlier::new(app, &self.deck, self.id_in_sight(app))),
            tools::COPIES => app.open_dialog(Recovered::new(&self.deck)),
            _ => {
                let Some((row, at)) = name.strip_prefix(WORDS).and_then(|rest| rest.rsplit_once('/')) else { return };
                let edits = self.passages_of(row);
                if let Some(edit) = at.parse::<usize>().ok().and_then(|at| edits.into_iter().nth(at)) {
                    app.open_dialog(TextEditor::new(app, &self.deck, edit));
                }
            }
        }
    }

    /// The id of the chapter at the top of the page; none on the cover.
    fn id_in_sight(&self, app: &App) -> Option<String> {
        Some(self.book.as_ref()?.chapters.get(self.chapter_in_sight(app)?)?.id.clone())
    }

    /// Something to be written by hand: the guide begun, another chapter, another paragraph.
    fn adds(&self, app: &mut App, name: &str) {
        match name {
            BEGIN => {
                let named = if self.on_builder(app) { Some(app.builder.name.clone()) } else { None };
                let named = named.or_else(|| self.stored(app).map(|d| d.entry.name)).unwrap_or_default();
                app.open_dialog(Adding::new(&self.deck, Where::Chapter(named), true));
            }
            CHAPTER => app.open_dialog(Adding::new(&self.deck, Where::Chapter(String::new()), false)),
            _ => {
                let chapter = name.strip_prefix(PARAGRAPH).unwrap_or_default().to_string();
                app.open_dialog(Adding::new(&self.deck, Where::Paragraph(chapter), false));
            }
        }
    }

    /// The chapter at the top of the page; none on the cover.
    fn chapter_in_sight(&self, app: &App) -> Option<usize> {
        let (kit, list) = (self.kit.borrow().clone()?, self.laid()?);
        let (tops, tall) = (self.tops(&kit, app, &list, self.size.get().0), self.tall());
        let by = self.down(app, &tops, tall);
        self.here(&list, &tops, (by, tall, self.head(&kit, &list))).0
    }

    /// `editChoices`: the passages the row called `row` draws that somebody wrote: its own words, and the section's title
    /// where that stands in it.
    pub fn passages_of(&self, row: &str) -> Vec<editing::Edit> {
        fn of<'r>(rows: &'r [Row], id: &str) -> Option<(&'r Row, Option<&'r Laid>)> {
            rows.iter().find_map(|row| {
                if row.id == id && row.passages.is_empty() {
                    return Some((row, row.item.as_ref()));
                }
                let side = row.item.as_ref().and_then(|item| item.side.as_deref());
                let side = side.filter(|side| beside(&row.id, side) == id);
                side.map(|side| (row, Some(side))).or_else(|| of(&row.passages, id))
            })
        }
        let (Some(book), Some(list)) = (&self.book, self.laid()) else { return Vec::new() };
        let Some((row, item)) = of(&list.rows, row) else { return Vec::new() };
        // What stands in the margin is its own passage alone.
        let aside = item.zip(row.item.as_ref()).is_some_and(|(a, b)| a.id != b.id);
        let chapter = usize::try_from(row.chapter).ok().and_then(|i| book.chapters.get(i));
        let Some(chapter) = chapter.filter(|c| !guide_book::is_view(c)) else { return Vec::new() };
        let place = editing::Place { chapter: chapter.id.clone(), ..editing::Place::default() };
        let mut places = Vec::new();
        if row.id == chapter.id && !aside {
            places.push(place.clone());
        }
        let drawn = item.and_then(|item| item.block);
        let index = usize::try_from(row.chapter).unwrap_or(usize::MAX);
        for (si, section) in chapter.sections.iter().enumerate() {
            let at = editing::Place { section: section.id.clone(), ..place.clone() };
            if !aside && (section.id == row.id || row.aliases.contains(&section.id)) {
                places.push(at.clone());
            }
            for (bi, block) in section.blocks.0.iter().enumerate() {
                let here = editing::Place { block: block.id(), ..at.clone() };
                if !aside && matches!(block, Block::Note(_)) && row.aliases.contains(&here.block) {
                    places.push(here.clone());
                }
                if drawn != Some(rows::At { chapter: index, section: si, block: bi }) {
                    continue;
                }
                if let Block::CardNotes(_) = block {
                    let drawn = item.iter().flat_map(|item| &item.pieces).flat_map(|d| d.flat());
                    let cards = drawn.filter_map(|op| match op {
                        Op::Artwork { name, .. } => Some(name.clone()),
                        _ => None,
                    });
                    places.extend(cards.map(|card| editing::Place { card, ..here.clone() }));
                } else if aside || row.part == 0 {
                    places.push(here);
                }
            }
        }
        places.iter().filter_map(|place| editing::edit_at(book, place)).collect()
    }

    /// The contents kept with the reading: the row of the section at the top brought into their list, once each.
    fn follow_contents(&mut self, app: &mut App, drawn: &Drawn<'_>, list: &List, at: (&[i32], i32, i32)) -> bool {
        let (tops, by, tall) = at;
        if !self.contents || !self.query.field.text().is_empty() {
            return false;
        }
        let Some(kit) = self.kit.borrow().clone() else { return false };
        let (chapter, section) = self.here(list, tops, (by, tall, self.head(&kit, list)));
        let chapter = chapter.and_then(|i| self.book.as_ref()?.chapters.get(i)).map(|c| c.id.clone());
        let here = section.or(chapter);
        if here == self.followed {
            return false;
        }
        self.followed = here;
        let row = self.followed.as_ref().and_then(|id| drawn.placed.whole(&format!("{GO}{id}")));
        let room = drawn.placed.targets(CONTENTS).into_iter().next().map(|(_, r)| r);
        let (Some(row), Some(room)) = (row, room) else { return false };
        let past = if row[3] > room[3] { row[3] - room[3] } else { (row[1] - room[1]).min(0.0) };
        if past == 0.0 {
            return false;
        }
        let now = (app.scrolled(CONTENTS) as f32 + past).max(0.0);
        app.scrolls.insert(CONTENTS.to_string(), now);
        true
    }

    /// `Continue here`: the page itself goes to what the sheet has come to.
    fn go_on(&mut self, app: &mut App, kit: &Kit) {
        let Some(visit) = self.trail.current().map(|v| v.id.clone()) else { return };
        let row = self.sheet.borrow().as_ref().and_then(|sheet| {
            let tops = self.sheet_tops(kit, app, &sheet.list, self.sheet_wide(kit));
            sheet.list.rows.get(first_at(&tops, app.scrolled(SHEET))).map(|r| r.id.clone())
        });
        let at = row.and_then(|id| self.row_of(&id)).or_else(|| self.row_of(&visit));
        if let Some(at) = at {
            self.follow(app, kit, at);
        }
    }

    /// `currentJump`: a passage gone to from a card's own page, at the row of its block that names the card.
    pub fn go_to_passage(&mut self, app: &mut App, kit: &Kit, destination: &str, group: &str, card: i32) {
        let (Some(list), Some(book), Some(names)) = (self.laid(), self.book.clone(), self.names.as_ref()) else {
            return;
        };
        let drawings = |row: &Row| {
            let pieces = row.item.as_ref().map_or(&row.pieces, |item| &item.pieces);
            pieces.iter().any(|d| passages::mentions(d, names, card))
        };
        let at = rows::row_of(&list.rows, &book, destination, Some(&drawings))
            .or_else(|| rows::row_of(&list.rows, &book, group, None));
        let Some(at) = at else { return };
        if let Some((stepper, frame)) = rows::frame_of(&book, list.rows[at].item.as_ref()) {
            let id = stepper.id.clone();
            app.with(|books: &mut Books, _| books.frames.insert(id.clone(), frame));
            self.touch_block(&id);
        }
        if self.previewing() { self.follow(app, kit, at) } else { self.move_to(app, kit, at) }
    }
}
