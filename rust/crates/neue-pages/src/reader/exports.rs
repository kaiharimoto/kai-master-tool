//! What a guide is kept as (`AiDocs.kt`, `GuideHtmlDeck.kt`): its PDF, its slides, its page and the book itself, each made
//! by the core from the guide and the deck as they are now, with every card in the picture the person has of it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Deref;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::report::book::book_flow::Decks as Zones;
use neue_core::ai::report::book::book_html::{self, Page};
use neue_core::ai::report::book::book_marks::BookMarks;
use neue_core::ai::report::book::book_pdf::{self, Print};
use neue_core::ai::report::book::guide_book::{self, Block, GuideBook};
use neue_core::ai::report::book::guide_card_links::GuideCardLinks;
use neue_core::ai::report::book::guide_deck_fit::GuideDeckFit;
use neue_core::ai::report::book::guide_home::GuideHome;
use neue_core::ai::report::book::guide_reading_html::Reading;
use neue_core::ai::report::book::ink::Weight;
use neue_core::ai::report::book::pdf_ink::Pictures;
use neue_core::ai::report::book::{book_notes::BookNotes, book_slides};
use neue_core::ai::swarm::swarm_book;
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::pdf::pdf_document::PdfImage;
use neue_core::search::card_index::CardIndex;
use neue_core::ydk::deck_exports::base64;
use neue_core::ydk::deck_qr::Miniz;
use neue_kit::fonts::{FILES, FOR_BOOKS};
use neue_profile::DataRoot;
use neue_store::guide_art::{self, Files};
use skia_safe::{
    AlphaType, ColorType, CubicResampler, EncodedImageFormat, Image, ImageInfo, Paint, Rect, SamplingOptions, surfaces,
};

use super::contents::Decks;
use super::fitted::FittedDeck;
use super::home_page::{self, Home};
use super::list::{letter, stats};
use super::page::{Reader, covers};
use super::{books_type, shelf};
use crate::card_back;
use crate::library;
use crate::markers::{self, Palette};
use crate::menus::Ask;
use crate::shell::{App, Held};
use crate::work::{Came, Work};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// `AiDocs.date(at)`: the day in words, by the device's own clock.
pub(crate) fn date(app: &App, at: i64) -> String {
    let (year, month, day) = library::civil((at + (app.zone)(at)).div_euclid(86_400_000));
    let month = usize::try_from(month - 1).ok().and_then(|m| MONTHS.get(m)).copied().unwrap_or_default();
    format!("{day} {month} {year}")
}

/// `safe(name)`: a guide's title as a file's name.
pub(crate) fn safe(name: &str) -> String {
    let safe = name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "-");
    let safe = kotlin::trim(&safe);
    if safe.is_empty() { "Deck".into() } else { safe.into() }
}

/// `image` drawn `width` pixels wide, its own shape kept.
fn scaled(image: &Image, width: i32) -> Option<Image> {
    let height = ((width as f32 * image.height() as f32 / image.width().max(1) as f32) as i32).max(1);
    let info = ImageInfo::new((width, height), ColorType::N32, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None)?;
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    let to = Rect::from_wh(width as f32, height as f32);
    let sampling = SamplingOptions::from(CubicResampler::mitchell());
    surface.canvas().draw_image_rect_with_sampling_options(image, None, to, sampling, &paint);
    Some(surface.image_snapshot())
}

/// The same as a JPEG: small enough to send in a chat.
fn jpeg(image: &Image, width: i32, quality: u32) -> Option<(i32, i32, Vec<u8>)> {
    let small = scaled(image, width)?;
    let bytes = small.encode(None, EncodedImageFormat::JPEG, quality)?;
    Some((small.width(), small.height(), bytes.as_bytes().to_vec()))
}

/// The same by its colours, for a page printed plainly (`GuideExport.picture`).
pub(crate) fn print(image: &Image, width: i32) -> Option<Rc<PdfImage>> {
    let small = scaled(image, width)?;
    let (wide, tall) = (small.width(), small.height());
    let info = ImageInfo::new((wide, tall), ColorType::RGBA8888, AlphaType::Premul, None);
    let row = usize::try_from(wide).ok()? * 4;
    let mut pixels = vec![0; row * usize::try_from(tall).ok()?];
    if !small.read_pixels(&info, &mut pixels, row, (0, 0), skia_safe::image::CachingHint::Disallow) {
        return None;
    }
    let colours = pixels.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    PdfImage::rgb(wide, tall, colours).ok().map(Rc::new)
}

/// A card's picture as a print holds it, by the card and the width asked for.
type Prints = HashMap<(String, i32), Option<Rc<PdfImage>>>;

/// A guide, its deck and its cards' pictures as they are now, ready to be taken away from the window.
struct Goods {
    book: GuideBook,
    notes: BookNotes,
    /// Whether its deck is the one on the builder.
    live: bool,
    /// The day the guide was last changed.
    updated: String,
    decks: Decks,
    covers: HashMap<String, String>,
    cards: Arc<CardIndex>,
    /// The most copies of each card the rules in force allow.
    limits: HashMap<CardId, usize>,
    /// The picture each card is drawn with, by that picture's number, once all are here that come.
    faces: HashMap<i32, Image>,
    /// The number of the picture a card wears where that is not its own.
    worn: HashMap<CardId, i32>,
    fitted: Option<FittedDeck>,
    palette: &'static Palette,
    folder: Option<DataRoot>,
}

/// The same while they are written out, each picture made once.
struct Making {
    goods: Goods,
    pictures: RefCell<Prints>,
    addresses: RefCell<HashMap<(String, i32), Option<String>>>,
}

impl Deref for Making {
    type Target = Goods;

    fn deref(&self) -> &Goods {
        &self.goods
    }
}

/// The deck by name, its zones as a page or a print is told of them.
struct Lists {
    main: Option<Vec<String>>,
    extra: Option<Vec<String>>,
    side: Option<Vec<String>>,
}

impl Lists {
    fn zones(&self) -> Zones<'_> {
        Zones { main: self.main.as_deref(), extra: self.extra.as_deref(), side: self.side.as_deref() }
    }
}

impl Goods {
    /// The guide of `deck` with all it is made from, taken from the app: what is made of it asks the app nothing more.
    fn new(app: &App, deck: &str) -> Option<Self> {
        let reader = Reader::new(app, deck.to_string());
        let book = reader.book.as_deref().cloned()?;
        let covers = reader.source.as_ref().map(|source| source.covers.clone()).unwrap_or_default();
        Some(Goods {
            notes: shelf::marks(app, deck),
            live: reader.on_builder(app),
            decks: reader.decks(),
            fitted: reader.fitted.clone(),
            ..Self::bare(app, book, covers)
        })
    }

    /// `book` with no marks on it and no deck.
    fn bare(app: &App, book: GuideBook, covers: HashMap<String, String>) -> Self {
        let (state, rules) = (&app.builder, app.builder.rules());
        let all = || state.cards.cards().iter();
        let worn = |card: &Card| Some((card.id, app.faces.worn(card.id.0))).filter(|(id, worn)| id.0 != *worn);
        Goods {
            notes: BookNotes::default(),
            live: false,
            updated: date(app, if book.updated_at > 0 { book.updated_at } else { shelf::now() }),
            decks: Decks::default(),
            covers,
            cards: state.cards.clone(),
            limits: all().map(|card| (card.id, rules.copy_limit(card))).collect(),
            faces: HashMap::new(),
            worn: all().filter_map(worn).collect(),
            fitted: None,
            palette: markers::palette(&state.prefs.group_palette),
            folder: app.folder.clone(),
            book,
        }
    }

    /// The number of the picture `card` is drawn with.
    fn worn(&self, card: CardId) -> i32 {
        self.worn.get(&card).copied().unwrap_or(card.0)
    }

    /// How many of the cards it draws have no picture here.
    fn without(&self) -> usize {
        let mut lacking = self.drawn();
        lacking.retain(|id| !self.faces.contains_key(id));
        lacking.sort_unstable();
        lacking.dedup();
        lacking.len()
    }

    /// The pictures it draws, by their numbers: of every card and deck its words name, and of its deck.
    fn drawn(&self) -> Vec<i32> {
        // The design's code, how it is written and what is told of it name none (`mentionedPictures`).
        let plain = GuideBook {
            home: neue_core::kotlinx::constant("{}"),
            writing_style: String::new(),
            methodology: String::new(),
            ..self.book.clone()
        };
        let text = guide_book::write(&plain).unwrap_or_default();
        let blocks = self.book.chapters.iter().flat_map(|c| &c.sections).flat_map(|s| &s.blocks.0);
        let rivals = blocks.filter_map(|block| match block {
            Block::Ledger(ledger) => Some(ledger.side.matchup.clone()),
            _ => None,
        });
        let zones = [&self.decks.main, &self.decks.extra, &self.decks.side].into_iter().flatten().flatten().cloned();
        let names = self.book.cards().into_iter().chain(guide_book::named(&text)).chain(rivals).chain(zones);
        let mut out = Vec::new();
        for name in names {
            let cover = self.covers.get(&kotlin::lowercase(kotlin::trim(&name)));
            let cards = [Some(&name), cover].into_iter().flatten().filter_map(|name| self.cards.by_name(name));
            out.extend(cards.map(|card| self.worn(card.id)));
        }
        out
    }
}

impl Making {
    fn of(goods: Goods) -> Self {
        Making { goods, pictures: RefCell::default(), addresses: RefCell::default() }
    }

    fn card(&self, name: &str) -> Option<Card> {
        self.cards.by_name(name).cloned()
    }

    /// The deck's names; its Extra and Side Decks only where they are known, as Kotlin's print has them.
    fn lists(&self, all: bool) -> Lists {
        let (decks, known) = (&self.decks, all || self.live);
        let of = |names: &Option<Vec<String>>| names.clone().filter(|_| known);
        Lists { main: decks.main.clone(), extra: of(&decks.extra), side: of(&decks.side) }
    }

    fn face(&self, name: &str) -> Option<Image> {
        self.faces.get(&self.worn(self.cards.by_name(name)?.id)).cloned()
    }

    fn print(&self, name: &str, width: i32) -> Option<Rc<PdfImage>> {
        let of = (name.to_string(), width);
        if let Some(kept) = self.pictures.borrow().get(&of) {
            return kept.clone();
        }
        let made = self.face(name).and_then(|image| jpeg(&image, width, 82));
        let made = made.map(|(w, h, bytes)| Rc::new(PdfImage::jpeg(w, h, bytes)));
        self.pictures.borrow_mut().insert(of, made.clone());
        made
    }

    fn address(&self, name: &str, width: i32) -> Option<String> {
        let of = (name.to_string(), width);
        if let Some(kept) = self.addresses.borrow().get(&of) {
            return kept.clone();
        }
        let made = self.face(name).and_then(|image| jpeg(&image, width, 82)).map(|(.., bytes)| data(&bytes));
        self.addresses.borrow_mut().insert(of, made.clone());
        made
    }

    /// Who the names in the words are, handed to `with`.
    fn marked<R>(&self, with: impl FnOnce(BookMarks<'_>) -> R) -> R {
        let name = |n: &str| self.card(n).map(|c| c.name);
        let deck = |n: &str| self.covers.get(&kotlin::lowercase(kotlin::trim(n))).cloned();
        let frame = |n: &str| self.card(n).map(|c| c.frame_type);
        let stats = |n: &str| self.card(n).map(|c| stats(&c, self.limits.get(&c.id).copied().unwrap_or(3)));
        with(BookMarks {
            card: Some(&name),
            deck: Some(&deck),
            terms: true,
            frame: Some(&frame),
            stats: Some(&stats),
            refs: None,
        })
    }

    /// The guide on paper, or on slides, which are never written on.
    fn paper(&self, slides: bool) -> Option<Vec<u8>> {
        let back = card_back::picture().and_then(|image| jpeg(&image, image.width(), 85));
        let back = back.map(|(w, h, bytes)| Rc::new(PdfImage::jpeg(w, h, bytes)));
        let (lists, family) = (self.lists(false), books_type());
        let art = |name: &str| self.print(name, 240);
        let hero = |name: &str| self.print(name, 600).or_else(|| self.print(name, 240));
        let kind = |name: &str| self.card(name).as_ref().and_then(letter);
        self.marked(|marks| {
            let print = Print {
                pictures: Pictures { art: &art, hero: &hero, back },
                zlib: Some(Rc::new(Miniz)),
                updated: &self.updated,
                decks: lists.zones(),
                kind: Some(Rc::new(kind)),
                // The person's own marks, where they asked for them; never on the slides.
                notes: &self.notes,
                marks,
            };
            if slides {
                book_slides::render(&self.book, &family, &print, &guide_book::kept).ok()
            } else {
                book_pdf::render(&swarm_book::shared(&self.book), &family, &print, &guide_book::kept).ok()
            }
        })
    }

    /// The deck laid out in its groups for the page, where the guide shows it that way.
    fn fit(&self) -> Option<GuideDeckFit> {
        deck_fit(&self.book, &self.cards, self.fitted.as_ref()?, self.palette)
    }

    /// The guide as one page for a browser, everything it shows inside it.
    fn page(&self, book: &GuideBook, preview: bool) -> Result<String, String> {
        let failed = |_| "The guide could not be made".to_string();
        let lists = self.lists(true);
        let hero = book_pdf::hero(book);
        let art = |name: &str| self.address(name, 480);
        let large = |name: &str| self.address(name, 600).or_else(|| self.address(name, 480));
        let back = card_back::picture().and_then(|image| jpeg(&image, image.width(), 85)).map(|(.., b)| data(&b));
        let kind = |name: &str| self.card(name).as_ref().and_then(letter);
        let kind = Some(Rc::new(kind) as _);
        let shared = guide_book::for_export(book, guide_book::kept);
        let named: Vec<String> =
            [&lists.main, &lists.extra, &lists.side].into_iter().flatten().flatten().cloned().collect();
        self.marked(|marks| {
            if book.home.enabled && book.home.problem().is_none() {
                let shared = shared.with_ids();
                let links = GuideCardLinks::new(&shared, &named, &|name| self.card(name)).map_err(failed)?;
                let pack = self.pack(&book.home)?;
                let image = |name: &str| guide_art::illustration_in(&pack, name);
                let fit = self.fit();
                let reading = Reading {
                    decks: lists.zones(),
                    art: &art,
                    back: back.as_deref(),
                    marks,
                    kind,
                    links: Some(&links),
                    image: &image,
                    fit: fit.as_ref(),
                    ..Reading::plain(&self.notes)
                };
                let cover = hero.as_deref().filter(|_| book.home.artwork == "cover").and_then(large);
                return home_page::render(book, &Home { reading, pack: &pack, cover, preview });
            }
            let links = GuideCardLinks::new(&shared, &named, &|name| self.card(name)).map_err(failed)?;
            let faces = super::type_of_books();
            let fonts = [(Weight::Regular, FILES[0].1), (Weight::Medium, FILES[1].1)];
            let spare = [(Weight::Regular, FOR_BOOKS[0]), (Weight::Medium, FOR_BOOKS[1])];
            let page = Page {
                fonts: &fonts,
                fallback: &spare,
                art: &art,
                hero: &large,
                back: back.as_deref(),
                updated: &self.updated,
                decks: lists.zones(),
                kind,
                marks,
                links: Some(&links),
                card_css: home_page::CARD_CSS,
                card_js: home_page::CARD_JS,
                ..Page::plain(&faces, &self.notes)
            };
            book_html::render(book, &page, &guide_book::kept).map_err(failed)
        })
    }

    fn pack(&self, home: &GuideHome) -> Result<Files, String> {
        match &self.folder {
            Some(root) if home.artwork == "custom" => guide_art::files(root, &home.asset_id),
            _ => Ok(Files::new()),
        }
    }
}

/// `guideHtmlDeck`: a deck in its groups' colours for an overview of it in a guide's own home; none for a guide without either.
pub(crate) fn deck_fit(
    book: &GuideBook,
    cards: &CardIndex,
    fitted: &FittedDeck,
    palette: &Palette,
) -> Option<GuideDeckFit> {
    let overview = |b: &Block| matches!(b, Block::Cells(cells) if cells.overview);
    let blocks = book.chapters.iter().flat_map(|c| &c.sections).flat_map(|s| &s.blocks.0);
    if !book.home.enabled || !blocks.into_iter().any(overview) {
        return None;
    }
    let FittedDeck { deck, groups, shown, .. } = fitted;
    let Deck { main, extra, side } = deck;
    let mut ids: Vec<(String, i32)> = Vec::new();
    for id in main.iter().chain(extra).chain(side) {
        let Some(card) = cards.by_id(*id) else { continue };
        // Two printings share a name: the last is the one the name goes by.
        match ids.iter_mut().find(|(name, _)| *name == card.name) {
            Some((_, was)) => *was = id.0,
            None => ids.push((card.name.clone(), id.0)),
        }
    }
    let colour = |index: i32| {
        let at = usize::try_from(index.rem_euclid(palette.colors.len() as i32)).unwrap_or(0);
        palette.colors[at].cast_signed()
    };
    let named = main
        .iter()
        .all(|id| cards.by_id(*id).is_some_and(|c| ids.iter().any(|(name, of)| *name == c.name && *of == id.0)));
    let shown = shown.clone().filter(|_| named);
    let shown_ids = if shown.is_some() { main.iter().map(|id| id.0).collect() } else { Vec::new() };
    let palette = groups.groups.iter().map(|g| (g.color, colour(g.color))).collect();
    Some(GuideDeckFit { groups: groups.clone(), ids, palette, shown, shown_ids })
}

fn data(jpeg: &[u8]) -> String {
    format!("data:image/jpeg;base64,{}", base64(jpeg))
}

/// What a guide may be kept as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Pages to print or send.
    Pdf,
    /// Wide pages to present from.
    Slides,
    /// One page for a browser.
    Html,
    /// The book itself, for another copy of the app.
    Json,
}

impl Kind {
    /// Every one, with what it is called and what it is for.
    pub const ALL: [(Kind, &'static str, &'static str); 4] = [
        (Kind::Pdf, "PDF", "Printable guide"),
        (Kind::Slides, "Slide PDF", "Fixed pages. For an editable presentation, choose Make a deck profile."),
        (Kind::Html, "HTML", "Interactive guide for offline reading"),
        (Kind::Json, "JSON", "Guide data"),
    ];
}

/// What is being made of a guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// A file to keep.
    File(Kind),
    /// Its own page, asked for from the reader.
    Guide,
    /// The same asked for from the home's editor, or the artwork's tuner.
    Preview(bool),
    /// Two books of a trial, side by side.
    Pair,
    /// No guide of the reader's: a deck's siding guide.
    Siding,
}

/// What came of it.
enum Made {
    /// Its name, what it holds, and how many cards it draws that had no picture.
    File(String, Vec<u8>, usize),
    Page {
        html: String,
        finish: Option<String>,
        tuner: bool,
    },
    /// A page the system opens from the app's own folder.
    There(PathBuf),
    Failed(String),
}

/// What is written once the pictures are here, by their numbers, on a thread.
type Writes = Box<dyn FnOnce(HashMap<i32, Image>) -> Made + Send>;

/// How far something being made has come.
enum Stage {
    /// The pictures of the cards it draws are on their way (`library.ensure`).
    Fetching(Vec<i32>, Writes),
    /// It is being written.
    Writing(Work<Made>),
}

/// What is made of guides away from the window: one file at a time, and one page.
#[derive(Default)]
pub struct Exports {
    under_way: Vec<(Doing, Stage)>,
    /// Which two books are being made to stand side by side, or were last.
    pair: String,
    /// Why the last preview, or the last two books, could not be made, for whoever asked.
    pub refused: Option<String>,
}

impl Held for Exports {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

fn under_way(app: &App, is: impl Fn(&Doing) -> bool) -> Option<Doing> {
    app.held::<Exports>()?.under_way.iter().map(|(what, _)| *what).find(is)
}

/// The file being made now.
pub fn making(app: &App) -> Option<Kind> {
    under_way(app, |what| matches!(what, Doing::File(_))).and_then(|what| match what {
        Doing::File(kind) => Some(kind),
        _ => None,
    })
}

/// The page being made to be opened.
pub fn opening(app: &App) -> Option<Doing> {
    under_way(app, |what| !matches!(what, Doing::File(_) | Doing::Siding))
}

/// Whether a siding guide is being made.
pub fn siding(app: &App) -> bool {
    under_way(app, |what| *what == Doing::Siding).is_some()
}

/// A siding guide made of the pictures `wanted`, by their numbers, and offered to be kept by the name `writes` gives it.
pub(crate) fn siding_guide(
    app: &mut App,
    wanted: Vec<i32>,
    writes: impl FnOnce(&HashMap<i32, Image>) -> Option<(String, Vec<u8>)> + Send + 'static,
) {
    fetch(app, Doing::Siding, wanted, move |faces| {
        let made = writes(&faces).map(|(name, bytes)| Made::File(name, bytes, 0));
        made.unwrap_or_else(|| Made::Failed(unmade(Doing::Siding).into()))
    });
}

/// What is being made for the reader let go of, as it closes: a file half made is never offered.
pub fn forget(app: &mut App) {
    if app.held::<Exports>().is_some() {
        app.with(|exports: &mut Exports, _| exports.under_way.retain(|(what, _)| *what == Doing::Siding));
        need(app);
    }
}

fn begin(app: &mut App, what: Doing, mut goods: Goods, writes: impl FnOnce(Goods) -> Made + Send + 'static) {
    // The book itself draws none.
    let needed = if what == Doing::File(Kind::Json) { Vec::new() } else { goods.drawn() };
    app.with(|exports: &mut Exports, _| exports.refused = None);
    fetch(app, what, needed, move |faces| {
        goods.faces = faces;
        writes(goods)
    });
}

/// `what` begun with the pictures `needed`, each of them one of the person's own that is here, or one that may be asked for.
fn fetch(
    app: &mut App,
    what: Doing,
    mut needed: Vec<i32>,
    writes: impl FnOnce(HashMap<i32, Image>) -> Made + Send + 'static,
) {
    needed.retain(|id| *id >= 0 || app.faces.has(*id));
    needed.sort_unstable();
    needed.dedup();
    app.with(|exports: &mut Exports, _| {
        exports.under_way.push((what, Stage::Fetching(needed, Box::new(writes))));
    });
    need(app);
    fetched(app);
}

/// The pictures everything under way waits for asked of the window.
fn need(app: &mut App) {
    let all = |exports: &mut Exports, _: &mut App| {
        let of = |stage: &Stage| match stage {
            Stage::Fetching(needed, ..) => needed.clone(),
            Stage::Writing(_) => Vec::new(),
        };
        exports.under_way.iter().flat_map(|(_, stage)| of(stage)).collect()
    };
    let needed = app.with(all);
    app.faces.need(needed);
}

/// What waited for pictures begun, once each is here or known to be nowhere. Whether any was.
pub(crate) fn fetched(app: &mut App) -> bool {
    if under_way(app, |_| true).is_none() || !app.faces.all_here() {
        return false;
    }
    let ready = app.with(|exports: &mut Exports, _| {
        let at = exports.under_way.iter().position(|(_, stage)| matches!(stage, Stage::Fetching(..)));
        at.map(|at| exports.under_way.remove(at))
    });
    let Some((what, Stage::Fetching(needed, writes))) = ready else { return false };
    let picture = |id: &i32| Some((*id, app.faces.best(*id)?));
    let faces: HashMap<i32, Image> = needed.iter().filter_map(picture).collect();
    let begun = Work::begin("guide export", app.waker.clone(), move |_, tell| tell.say(writes(faces)));
    match begun {
        Ok(work) => app.with(|exports: &mut Exports, _| exports.under_way.push((what, Stage::Writing(work)))),
        Err(why) => failed(app, what, why),
    }
    if !fetched(app) {
        need(app);
    }
    true
}

/// What came of it, once it has. Whether anything is another thing to look at.
pub(crate) fn hear(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if under_way(app, |_| true).is_none() {
        return false;
    }
    let next = |exports: &mut Exports, _: &mut App| {
        let came = |(what, stage): &(Doing, Stage)| match stage {
            Stage::Writing(work) => Some((*what, work.next()?)),
            Stage::Fetching(..) => None,
        };
        exports.under_way.iter().find_map(came)
    };
    // What waits for pictures begins once they are here, whatever page is on show: a siding guide is asked for on another.
    let mut changed = fetched(app);
    while let Some((what, came)) = app.with(next) {
        changed = true;
        match came {
            Came::Found(Made::File(name, bytes, missing)) => {
                app.asked.push(Ask::KeepDocument { name, bytes, missing });
            }
            Came::Found(Made::Page { html, finish, tuner }) => app.asked.push(Ask::OpenGuide { html, finish, tuner }),
            Came::Found(Made::There(page)) => app.asked.push(Ask::Show(page)),
            Came::Found(Made::Failed(why)) => failed(app, what, why),
            Came::Died(_) => failed(app, what, unmade(what).to_string()),
            Came::Over => app.with(|exports: &mut Exports, _| exports.under_way.retain(|(of, _)| *of != what)),
        }
    }
    changed
}

fn failed(app: &mut App, what: Doing, why: String) {
    if matches!(what, Doing::Preview(_) | Doing::Pair) {
        app.with(|exports: &mut Exports, _| exports.refused = Some(why));
    } else {
        app.note(why);
    }
}

/// What is said where `what` could not be made.
fn unmade(what: Doing) -> &'static str {
    match what {
        Doing::File(Kind::Slides) => "The slides could not be made",
        Doing::File(_) | Doing::Siding => "The guide could not be made",
        Doing::Pair => "The two books could not be opened.",
        _ => "The guide could not be opened.",
    }
}

/// `hasMarks`: whether a file of the guide of `deck` has any of the person's highlights or notes to ask about.
pub fn has_marks(app: &App, deck: &str, book: &GuideBook) -> bool {
    shelf::marks(app, deck).on_export(&guide_book::for_export(book, guide_book::kept))
}

/// The guide of `deck` made into `kind` and offered to be kept (`deliverBook` and its like), unless something is being made.
/// The person's highlights and notes are on its print and its page where they asked for them (`marks`), and nowhere else.
pub fn deliver(app: &mut App, deck: &str, kind: Kind, marks: bool) {
    if making(app).is_some() {
        return;
    }
    let what = Doing::File(kind);
    let Some(mut goods) = Goods::new(app, deck) else {
        app.note(unmade(what));
        return;
    };
    goods.notes = goods.notes.for_export(marks);
    // What a campaign wrote for its owner alone stays home, and its cards are not missed.
    goods.book = swarm_book::shared(&goods.book);
    begin(app, what, goods, move |goods| {
        Making::of(goods).file(kind).unwrap_or_else(|| Made::Failed(unmade(what).into()))
    });
}

impl Making {
    fn file(&self, kind: Kind) -> Option<Made> {
        let title = safe(&self.book.title);
        let (name, bytes) = match kind {
            Kind::Pdf => (format!("{title} \u{b7} player's guide.pdf"), self.paper(false)),
            Kind::Slides => (format!("{title} \u{b7} slides.pdf"), self.paper(true)),
            Kind::Html => {
                let page = self.page(&swarm_book::shared(&self.book), false);
                (format!("{title} \u{b7} player's guide.html"), page.ok().map(String::into_bytes))
            }
            Kind::Json => {
                let book = guide_book::write(&swarm_book::shared(&self.book));
                (format!("{title} \u{b7} player's guide.json"), book.ok().map(String::into_bytes))
            }
        };
        // The book itself draws none.
        let missing = if kind == Kind::Json { 0 } else { self.without() };
        Some(Made::File(name, bytes?, missing))
    }

    /// The page of `book`, and its artwork's tuner beside it where its pack has one.
    fn opened(&self, book: &GuideBook, tuner: bool) -> Result<Made, String> {
        let html = self.page(book, true)?;
        let pack = self.pack(&book.home)?;
        let finish = pack.contains_key("tuner.html").then(|| home_page::tuner(&book.home, &pack)).transpose()?;
        Ok(Made::Page { html, finish, tuner })
    }
}

/// The two books being made let go of: whoever asked has gone on to another pair, and a page of these would be read as theirs.
pub(crate) fn drop_pair(app: &mut App) {
    if under_way(app, |what| *what == Doing::Pair).is_some() {
        app.with(|exports: &mut Exports, _| exports.under_way.retain(|(what, _)| *what != Doing::Pair));
        need(app);
    }
}

/// Two books, neither of them a deck's own, each made a page with the deck `decks` names, no marks and no groups; `keeps` puts
/// both away and says where the page is that shows them, which is then opened. `name` tells one pair from another: asked for
/// again while it is made, a pair is not heard, and another asked for takes its place, so that no page opens but the one asked
/// for last. Why they could not be is [`Exports::refused`].
///
/// # Errors
///
/// None is made while another page is.
pub(crate) fn beside(
    app: &mut App,
    (name, [left, right]): (&str, [GuideBook; 2]),
    decks: &Decks,
    keeps: impl FnOnce([String; 2]) -> Result<PathBuf, String> + Send + 'static,
) -> Result<(), String> {
    match opening(app) {
        Some(Doing::Pair) if app.held::<Exports>().is_some_and(|exports| exports.pair == name) => return Ok(()),
        Some(Doing::Pair) => drop_pair(app),
        Some(_) => return Err("Another page is being made: try again in a moment.".into()),
        None => {}
    }
    let covers = covers(app);
    let of = |book| Goods { decks: decks.clone(), ..Goods::bare(app, book, covers.clone()) };
    let (mut left, mut right) = (of(left), of(right));
    let mut needed = left.drawn();
    needed.extend(right.drawn());
    app.with(|exports: &mut Exports, _| (exports.refused, exports.pair) = (None, name.to_string()));
    fetch(app, Doing::Pair, needed, move |faces| {
        left.faces.clone_from(&faces);
        right.faces = faces;
        let page = |goods: Goods| {
            let making = Making::of(goods);
            making.page(&making.book, false)
        };
        let both = page(left).and_then(|left| Ok([left, page(right)?]));
        both.and_then(keeps).map_or_else(Made::Failed, Made::There)
    });
    Ok(())
}

/// `openGuideHome`: the guide's own page opened in the browser for the person's own eyes, their marks on it, with `home` in the
/// place of the one saved; or its artwork's tuner. Asked for again while something is made, it is not heard.
///
/// # Errors
///
/// It has no page of its own: in the words said to the person.
pub fn open(app: &mut App, deck: &str, home: Option<GuideHome>, tuner: bool) -> Result<(), String> {
    if opening(app).is_some() {
        return Ok(());
    }
    let what = if home.is_some() { Doing::Preview(tuner) } else { Doing::Guide };
    let goods = Goods::new(app, deck).ok_or("The guide could not be opened.")?;
    let mut book = goods.book.clone();
    book.home = home.unwrap_or(book.home);
    if !book.home.enabled {
        return Err("Enable Custom in Guide design first.".to_string());
    }
    if let Some(problem) = book.home.problem() {
        return Err(problem);
    }
    begin(app, what, goods, move |goods| Making::of(goods).opened(&book, tuner).unwrap_or_else(Made::Failed));
    Ok(())
}
