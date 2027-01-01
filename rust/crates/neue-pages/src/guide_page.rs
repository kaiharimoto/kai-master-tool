//! A deck's guide as one page that opens in any browser (`AiDocs.bookHtml`, `guideHtmlDeck`): its words set in the app's own
//! type, every card it names drawn in the artwork the person chose, all of it inside the file.
//!
//! It is made off the window's thread, from what the window knew as it began ([`Known`]).
//!
//! A guide whose person gave it a home page of its own (`GuideHome.enabled`) is made with it (`reader/home_page.rs`), as the
//! reader previews and exports it: its artwork's own files inside the page, and nothing that only this device has a use for.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::ai::report::book::book_flow::Decks;
use neue_core::ai::report::book::book_html::{self, Page};
use neue_core::ai::report::book::book_marks::{BookMark, BookMarks};
use neue_core::ai::report::book::book_notes::BookNotes;
use neue_core::ai::report::book::book_pdf;
use neue_core::ai::report::book::guide_book::{self, Block, GuideBook};
use neue_core::ai::report::book::guide_card_links::GuideCardLinks;
use neue_core::ai::report::book::guide_home::GuideHome;
use neue_core::ai::report::book::guide_reading_html::Reading;
use neue_core::ai::report::book::ink::Weight;
use neue_core::ai::report::book::lookups::CardStats;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::model::card::{Card, CardCategory, CardId};
use neue_core::model::card_art;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::ydk::deck_exports::base64;
use neue_kit::fonts::{FILES, FOR_BOOKS};
use neue_profile::DataRoot;
use neue_store::guide_art::{self, Files};
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{
    AlphaType, ColorType, CubicResampler, EncodedImageFormat, Image, ImageInfo, Paint, Rect, SamplingOptions, encode,
    surfaces,
};

use crate::markers::{self, Palette};
use crate::reader::exports::deck_fit;
use crate::reader::fitted::FittedDeck;
use crate::reader::home_page::{self, CARD_CSS, CARD_JS, Home};
use crate::reader::page::saved_fitted;
use crate::shell::App;
use crate::{card_back, faces, own_art, parts, reader};

/// How wide a card's picture is, and the cover's.
const CARD: i32 = 480;
const HERO: i32 = 600;
/// How well a picture is kept, and the card back.
const QUALITY: u32 = 82;
const BACK: u32 = 85;

/// A picture's bytes by its address, kept or fetched; none where it is not to be had.
pub type Pictures<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// What a page is made from that only the window knows, taken as the making began.
pub struct Known {
    cards: Vec<Card>,
    /// How many copies the list in force allows, where that is not three.
    limits: HashMap<i32, i32>,
    /// Each saved deck's name to the card whose art stands for it (`deckCovers`).
    covers: HashMap<String, String>,
    /// The artworks chosen, and the person's own pictures.
    arts: Vec<(i32, i32)>,
    own: HashMap<i32, Vec<String>>,
    root: Option<DataRoot>,
    zone: fn(i64) -> i64,
    /// The colours its groups are drawn in.
    palette: &'static Palette,
}

impl Known {
    /// What the window knows now.
    pub fn of(app: &App) -> Self {
        let cards = app.builder.cards.cards().to_vec();
        let rules = app.builder.rules();
        let limit = |card: &Card| (card.id.0, i32::try_from(rules.status_of(card).max_copies()).unwrap_or(3));
        let decks = app.library.as_deref().and_then(|library| neue_store::decks::all(library).ok()).unwrap_or_default();
        let cover = |stored: &neue_store::decks::StoredDeck| {
            let name = kotlin::trim(&stored.entry.name).to_lowercase();
            let first = parts::known_by(app, stored).first().map(|card| card.name.clone())?;
            (!name.is_empty()).then_some((name, first))
        };
        Known {
            limits: cards.iter().map(limit).filter(|(_, most)| *most != 3).collect(),
            covers: decks.iter().filter_map(cover).collect(),
            cards,
            arts: app.settings().arts.0.clone(),
            own: own_art::files(app),
            root: app.folder.clone(),
            zone: app.zone,
            palette: markers::palette(&app.builder.prefs.group_palette),
        }
    }
}

/// The cards a page's deck list shows, by their names, a section at a time.
#[derive(Clone, Default)]
pub struct Lists {
    /// The Main Deck.
    pub main: Vec<String>,
    /// The Extra Deck.
    pub extra: Vec<String>,
    /// The Side Deck.
    pub side: Vec<String>,
    /// The deck itself with its groups, for an overview of it in its groups.
    fitted: Option<FittedDeck>,
}

impl Lists {
    /// Those of the deck `id` as it was saved, of the cards `app` knows.
    pub fn of(app: &App, id: &str, deck: &Deck, extended: Option<&Object>) -> Self {
        let names = |ids: &[CardId]| {
            ids.iter().filter_map(|id| app.builder.cards.by_id(*id)).map(|card| card.name.clone()).collect()
        };
        Lists {
            main: names(&deck.main),
            extra: names(&deck.extra),
            side: names(&deck.side),
            fitted: Some(saved_fitted(app, id, deck, extended)),
        }
    }
}

/// `date(at)`: `23 December 2026`, by the device's own day.
fn date(at: i64, zone: fn(i64) -> i64) -> String {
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
    let (year, month, day) = crate::library::civil((at + zone(at)).div_euclid(86_400_000));
    let month = usize::try_from(month - 1).ok().and_then(|at| MONTHS.get(at)).copied().unwrap_or_default();
    format!("{day} {month} {year}")
}

/// `GuideExport.scaled`: smoothed as Compose's `FilterQuality.High` smooths.
fn scaled(image: &Image, wide: i32, tall: i32) -> Option<Image> {
    let info = ImageInfo::new((wide, tall), ColorType::N32, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None)?;
    let (from, to) = (Rect::from_iwh(image.width(), image.height()), Rect::from_iwh(wide, tall));
    let smooth = SamplingOptions::from(CubicResampler::mitchell());
    let whole = Some((&from, SrcRectConstraint::Fast));
    surface.canvas().draw_image_rect_with_sampling_options(image, whole, to, smooth, &Paint::default());
    Some(surface.image_snapshot())
}

/// `image` as a JPEG `wide` pixels wide at its own shape, as an address that holds it.
fn address(image: &Image, wide: i32, quality: u32) -> Option<String> {
    // `(w * image.height.toFloat() / image.width).toInt().coerceAtLeast(1)`.
    let tall = ((wide as f32 * image.height() as f32 / image.width() as f32) as i32).max(1);
    let sized =
        if (wide, tall) == (image.width(), image.height()) { image.clone() } else { scaled(image, wide, tall)? };
    let jpeg = encode::image(None, &sized, EncodedImageFormat::JPEG, quality)?;
    Some(format!("data:image/jpeg;base64,{}", base64(&jpeg)))
}

/// The cards of a page being made, and their pictures as they are asked for.
struct Shelf<'a> {
    known: &'a Known,
    index: CardIndex,
    pictures: Pictures<'a>,
}

impl Shelf<'_> {
    fn named(&self, name: &str) -> Option<&Card> {
        self.index.by_name(name)
    }

    /// `GuideExport.picture`: the artwork chosen for the card called `name`, else its own.
    fn picture(&self, name: &str, wide: i32) -> Option<String> {
        let card = self.named(name)?;
        let choice = self.known.arts.iter().find(|(of, _)| *of == card.id.0).map(|(_, choice)| *choice);
        let own = choice.filter(|choice| *choice < 0).and_then(|choice| {
            self.known.own.get(&card.id.0)?.get(usize::try_from(choice.unsigned_abs()).ok()?.checked_sub(1)?)
        });
        let kept = own.and_then(|file| self.known.root.as_ref()?.read(file).ok());
        let bytes = kept.or_else(|| {
            let drawn = card_art::show(card, choice.map(CardId));
            (self.pictures)(drawn.image_url.as_deref()?)
        })?;
        address(&faces::pixels(&bytes)?, wide, QUALITY)
    }

    /// `AiDocs.stats(card, limits)`.
    fn stats(&self, name: &str) -> Option<CardStats> {
        self.named(name).map(|card| CardStats {
            frame: card.frame_type.clone(),
            level: card.level,
            race: card.race.clone(),
            attribute: Some(card.attribute.name().to_string()),
            atk: card.atk,
            def: card.def,
            limit: self.known.limits.get(&card.id.0).copied().unwrap_or(3),
        })
    }
}

/// `mentionedPictures`: the deck covers and the cards only the words name, such as in a table's cell.
fn mentioned(book: &GuideBook, marks: BookMarks) -> Result<Vec<String>, String> {
    let plain = GuideBook {
        home: GuideHome::default(),
        writing_style: String::new(),
        methodology: String::new(),
        ..book.clone()
    };
    let mut named = guide_book::named(&guide_book::write(&plain).map_err(|why| why.to_string())?);
    named.extend(book.blocks().filter_map(|block| match block {
        Block::Ledger(ledger) => Some(ledger.side.matchup.clone()),
        _ => None,
    }));
    let mut out: Vec<String> = Vec::new();
    for name in named {
        let card = match marks.resolve(&name) {
            Some(BookMark::Deck { cover, .. }) => cover,
            Some(BookMark::Card { card, .. }) => card,
            _ => continue,
        };
        if !out.contains(&card) {
            out.push(card);
        }
    }
    Ok(out)
}

/// `AiDocs.bookHtml(h, book, …)`: `book` with the deck list `lists` and `notes`, as it is at `now`.
///
/// # Errors
///
/// Its own home page cannot be made here (its artwork is not on this device), or it holds a part that cannot be written: in words.
pub fn html<'a>(
    known: &Known,
    book: &GuideBook,
    lists: &'a Lists,
    notes: &BookNotes,
    now: i64,
    pictures: Pictures,
) -> Result<String, String> {
    // Kotlin makes the page as it did before where the home cannot be used.
    let own = book.home.enabled && book.home.problem().is_none();
    let pack = match &known.root {
        // Asked first: without its artwork nothing is fetched.
        Some(root) if own && book.home.artwork == "custom" => guide_art::files(root, &book.home.asset_id)?,
        _ => Files::new(),
    };
    let shelf = Shelf { known, index: CardIndex::build(known.cards.clone()), pictures };
    let hero = book_pdf::hero(book);
    let made: RefCell<HashMap<String, String>> = RefCell::default();
    let draw = |name: &str| {
        if !made.borrow().contains_key(name)
            && let Some(picture) = shelf.picture(name, CARD)
        {
            made.borrow_mut().insert(name.to_string(), picture);
        }
    };
    for name in book.cards().iter().chain(&lists.extra).chain(&lists.side).chain(&lists.main) {
        draw(name);
    }
    let large = hero.as_deref().filter(|_| !book.home.enabled || book.home.artwork == "cover");
    let large = large.and_then(|name| shelf.picture(name, HERO).map(|picture| (name.to_string(), picture)));

    let updated = date(if book.updated_at > 0 { book.updated_at } else { now }, known.zone);
    let printed = |name: &str| shelf.named(name).map(|card| card.name.clone());
    let cover = |name: &str| known.covers.get(&kotlin::trim(name).to_lowercase()).cloned();
    let frame = |name: &str| shelf.named(name).map(|card| card.frame_type.clone());
    let stats = |name: &str| shelf.stats(name);
    let marks = BookMarks {
        card: Some(&printed),
        deck: Some(&cover),
        terms: true,
        frame: Some(&frame),
        stats: Some(&stats),
        refs: None,
    };
    for name in mentioned(book, marks)? {
        draw(&name);
    }

    let made = made.into_inner();
    let art = |name: &str| made.get(name).cloned();
    let cover_art = |name: &str| {
        large.as_ref().filter(|(of, _)| of == name).map(|(_, picture)| picture.clone()).or_else(|| art(name))
    };
    let kind = |name: &str| {
        shelf.named(name).and_then(|card| match card.category() {
            CardCategory::Monster => Some('M'),
            CardCategory::Spell => Some('S'),
            CardCategory::Trap => Some('T'),
            CardCategory::Other => None,
        })
    };
    let shared = guide_book::for_export(book, guide_book::kept);
    let shared = if own { shared.with_ids() } else { shared };
    let others: Vec<String> = lists.main.iter().chain(&lists.extra).chain(&lists.side).cloned().collect();
    let links = GuideCardLinks::new(&shared, &others, &|name| shelf.named(name).cloned()).map_err(|e| e.to_string())?;
    let back = card_back::picture().and_then(|image| address(&image, image.width(), BACK));
    let some = |list: &'a Vec<String>| (!list.is_empty()).then_some(list.as_slice());
    let decks = Decks { main: some(&lists.main), extra: some(&lists.extra), side: some(&lists.side) };
    if own {
        let fit = lists.fitted.as_ref();
        let fit = fit.and_then(|fitted| deck_fit(book, &shelf.index, fitted, known.palette));
        let image = |name: &str| guide_art::illustration_in(&pack, name);
        let reading = Reading {
            decks,
            notes,
            art: &art,
            back: back.as_deref(),
            marks,
            kind: Some(Rc::new(kind)),
            links: Some(&links),
            image: &image,
            fit: fit.as_ref(),
            updated: &updated,
        };
        let cover = hero.as_deref().filter(|_| book.home.artwork == "cover").and_then(cover_art);
        return home_page::render(book, &Home { reading, pack: &pack, cover, preview: false });
    }
    let faces = reader::type_of_books();
    let [regular, medium] = FILES.map(|(_, bytes)| bytes);
    let [spare, spare_medium] = FOR_BOOKS;
    let page = Page {
        fonts: &[(Weight::Regular, regular), (Weight::Medium, medium)],
        fallback: &[(Weight::Regular, spare), (Weight::Medium, spare_medium)],
        faces: &faces,
        art: &art,
        hero: &cover_art,
        back: back.as_deref(),
        updated: &updated,
        decks,
        kind: Some(Rc::new(kind)),
        notes,
        marks,
        links: Some(&links),
        card_css: CARD_CSS,
        card_js: CARD_JS,
    };
    book_html::render(book, &page, &guide_book::kept).map_err(|why| why.to_string())
}
