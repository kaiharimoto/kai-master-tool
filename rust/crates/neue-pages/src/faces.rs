//! A card's face as `NeueCard` draws it (`table/.../cards/NeueCard.kt`): the faint ink behind it, its picture decoded as
//! Coil decodes the small render for the box and drawn `ContentScale.Fit` with Compose's default filter, the copy count
//! a paper block with an ink edge in the bottom corner, and the whole face at a third of its strength when every copy is
//! in the deck. A picture still arriving is the faint ink alone; one that failed is the card's name in a paper block
//! (`NeueCard.kt:358-367`). The face is content, not chrome: Neue UI's law names this file for the boxes it draws.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use neue_core::deck::card_marks::CornerMark;
use neue_core::layout::art_frame::ArtFrame;
use neue_core::model::card::Card;
use neue_core::model::deck::DeckSection;
use neue_core::model::unknown_card;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node, Painter, Rect, Same};
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::textlayout::TextAlign;
use skia_safe::{
    AlphaType, ColorType, CubicResampler, Data, FilterMode, Image, ImageInfo, MipmapMode, Paint, PaintStyle, Pixmap,
    RoundOut, SamplingOptions, images, surfaces,
};

use crate::art_library::Library;
use crate::decode;
use crate::foil::{self, Mask, Shine, Style};
use crate::light::{Foil, Key, Lies, Lights, Lit};
use crate::webp;

/// The width of the full-size original (`ORIGINAL_WIDTH`).
const ORIGINAL_WIDTH: i32 = 813;

/// How strong a face is drawn whose copies are all in the deck (`alpha(if (dimmed) 0.35f else 1f)`).
pub const DIMMED: f32 = 0.35;

/// `SELECT_RAISE`: how much larger a selected card stands than its neighbours.
pub const SELECT_RAISE: f32 = 0.05;

/// The selection's mark: a line of ink this wide (`2.dp`), its middle this far outside the card's edge (`4.dp` and half
/// the line).
const SELECTED_LINE: f32 = 2.0;
const SELECTED_OUT: f32 = 4.0;

/// The room round a corner mark and either side of its words (`padding(3.dp)`).
const MARK_INSET: f32 = 3.0;

/// A picture that failed: the name's block this far in from the card's edge (`padding(6.dp)`), the name this far in from
/// the block's across and down (`padding(horizontal = 4.dp, vertical = 2.dp)`), on at most this many lines.
const FAILED_INSET: f32 = 6.0;
const FAILED_ACROSS: f32 = 4.0;
const FAILED_DOWN: f32 = 2.0;
const FAILED_LINES: usize = 4;

/// The narrowest a card stands that carries its name, in dp: under it the name's block holds a few letters, or none.
const CARRIES_A_NAME: f32 = 80.0;

/// The most pictures kept decoded beside those drawn now; the ones drawn longest ago go first, and are read again from
/// the preview's own cache when they are drawn again. Coil's memory cache is a quarter of the JVM's heap
/// (`ImageLoading.kt:29-33`); YGOPRODeck's small render is 268 × 391, about 420 KB decoded, so this is about 170 MB,
/// a few pools' screens and a whole deck over.
pub const KEPT: usize = 400;

/// The most the decodes of the originals may hold together, in bytes, beside those drawn now: a window full of a deck and a
/// pool on a large screen, several times over.
const SHARP: usize = 160 * 1024 * 1024;

/// Where a face is drawn, as Compose keeps a box's state from one frame to the next: a pool cell by its card (the grid's
/// key), a deck cell by its section, its card and which copy of it it is (`key(id, copy)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    /// A pool cell, by passcode.
    Pool(i32),
    /// A deck cell: its section, its passcode and which copy, 0 for the first.
    Deck(DeckSection, i32, usize),
    /// The side column's card, whichever it reads.
    Inspector,
    /// A card a finger carries, drawn above it.
    Carried,
    /// A card of the companion's gallery, by passcode.
    Gallery(i32),
    /// The companion's one card, shown to the other player.
    Reader,
    /// The card shown full screen.
    Shown,
    /// A deck's cover in the library's list, by passcode.
    Cover(i32),
    /// A card of the cover picker, by passcode.
    Picker(i32),
    /// A card a deck of a web is known by, on its tile, by passcode.
    Tile(i32),
    /// The same in a row of a table or a list.
    Mark(i32),
    /// A card of an opponent being made, by passcode.
    Foe(i32),
    /// A card on the siding board: its section, its passcode and which copy.
    Board(DeckSection, i32, usize),
    /// A card a menu or a dialog of the siding editor shows.
    Side(i32),
    /// A card of a hand on Shootout: which hand, its place in it, and its passcode.
    Hand(usize, usize, i32),
    /// A card to compare, by passcode.
    Pick(i32),
    /// A card of an end board, or of a deck shown small, by passcode and how wide it is drawn, in dp.
    Zone(i32, i32),
    /// A card in a guide's picture: which picture, and which of its cards.
    Guide(u32, usize),
    /// A card on a slide of Present: where the slide stands, and its passcode.
    Slide(u8, i32),
    /// The card opened large.
    Viewer,
    /// A row of the search pop-out, by passcode, and the card read beside them.
    Found(i32),
    /// That card.
    Read,
    /// A card of an answer of Ai's, by passcode.
    Answered(i32),
    /// A card on a board of the World's: its place there, and its passcode.
    Pinned(usize, i32),
    /// A card of the duel's table, by the number it has there; below nought, a card read beside it.
    Table(i32),
    /// The same face down, or whose face is not to be seen.
    Back(i32),
    /// A card on a row of what a line typed at the table comes to.
    Said(i32),
}

/// The card pictures, by passcode, as Coil hands them to the boxes that draw them: each as its file decodes; Coil's
/// memory cache, which keeps the last decode made of each picture by its address alone (`MemoryCacheService.newCacheKey`
/// puts no size in a key without transformations) and hands it to a later request it is good enough for; and each box,
/// how wide it has been drawn (`reach`, which only rises: a box drawn smaller keeps its sharper decode) and the decode it
/// shows. Beside them, the cards whose picture failed, and the cards drawn since [`Faces::settle`] last asked, for a
/// window that fetches pictures to know which are on screen.
#[derive(Default)]
pub struct Faces {
    originals: HashMap<i32, Image>,
    /// Coil's memory cache: by passcode, the last decode, whether it was scaled down from its file, and the frame it was
    /// made in.
    decodes: RefCell<HashMap<i32, (Image, bool, u64)>>,
    /// Each box drawn: its reach, and the decode it shows.
    reach: RefCell<HashMap<Slot, (i32, Option<Shows>)>>,
    /// The cards on screen when this window was last drawn, and the other window's, while there is one.
    on: HashSet<i32>,
    beside: HashSet<i32>,
    /// Which frame is being drawn ([`Faces::frame`]): requests made in one frame all miss the cache together, as the
    /// requests a composition starts at once do.
    frame: Cell<u64>,
    failed: HashSet<i32>,
    /// Those of them that failed on the way, with no network to say, which may be had once it is back (B792); and those of these
    /// asked for once more, whose names stand until they are here.
    missed: HashSet<i32>,
    again: HashSet<i32>,
    /// The one card shown alone, its whole original by its passcode (`ArtLibrary`'s file), as its file decodes.
    whole: Option<(i32, Image)>,
    drawn: RefCell<(Vec<i32>, HashSet<i32>)>,
    /// Which change each picture came by, counted from 1: what keeps a picture of a face looks whether it is still that one
    /// ([`Faces::print`]).
    came: HashMap<i32, u64>,
    changes: u64,
    /// Every card's original on this device, where they are kept ([`crate::art_library`]).
    library: Option<Arc<Library>>,
    /// Their decodes, by passcode: how wide each was asked for, itself, and when it was last drawn.
    sharp: RefCell<HashMap<i32, Vec<Sharp>>>,
    /// Those asked for in the frame being drawn, and the passcodes whose original does not read.
    sharper: RefCell<Vec<(i32, i32)>>,
    blurred: HashSet<i32>,
    /// The card whose whole original is wanted though none is drawn alone: the one being given the person's own art.
    wanted: Option<i32>,
    /// It is shown alone, and waits as every other does ([`Faces::show_whole`]).
    waits: bool,
    /// The picture drawn larger than a small render has pixels for (`library?.want(card)`), whose whole original is wanted
    /// while the one above asks for none.
    large: Cell<Option<i32>>,
    /// The cards whose pictures something being made waits for though they are not drawn: kept while it does.
    needed: Vec<i32>,
    /// The same, of the picture being taken of the deck.
    posed: Vec<i32>,
    /// Whether anyone fetches what is not here.
    fetched: bool,
    /// The picture each card is drawn with where that is not its own, by the card's passcode (`LocalArts`).
    worn: HashMap<i32, i32>,
    /// Cards nothing in the window draws whose pictures are wanted all the same: a video's ([`Faces::also`]).
    also: Vec<i32>,
    /// The person's own pictures, each a file: its place here is its number ([`Faces::own`]).
    own: Vec<String>,
    /// When each picture kept was last drawn, by [`Faces::settle`]'s count.
    seen: HashMap<i32, u64>,
    settled: u64,
    /// How the cards that shine do (`LocalCardFoil`, `LocalNameStyle`), and the light on them.
    shine: Cell<Shine>,
    lights: Rc<Lights>,
}

/// The boxes one window draws its cards in, and the cards it has on screen.
#[derive(Default)]
pub(crate) struct Boxes {
    reach: RefCell<HashMap<Slot, (i32, Option<Shows>)>>,
    lights: Rc<Lights>,
}

/// A decode of a card's original: the width it was asked for, the picture, and the frame it was last drawn in.
type Sharp = (i32, Image, u64);

/// The decode a box shows: the passcode and the width it was asked for, and the bitmap.
type Shows = (i32, i32, Image);

/// The name a card's whole original is asked for, handed back and failed by, beside its small render's passcode: no passcode
/// is below nothing. The name of a name is the passcode again.
pub fn whole(passcode: i32) -> i32 {
    -passcode - 1
}

/// A picture's file decoded to pixels: on any thread, so a window decodes off its own.
pub fn decode(passcode: i32, encoded: &[u8]) -> Result<Image, String> {
    pixels(encoded).ok_or_else(|| format!("the picture of {passcode} does not decode"))
}

/// The most pixels a file of `bytes` may say it holds: as many as a talk's picture may, whatever the file's size, and of a
/// large file, more, for a camera's photograph is large on disk too.
fn most_pixels(bytes: usize) -> i64 {
    /// The most a picture in a talk may have.
    const ANY: i64 = 24_000_000;
    /// The most of any picture: twice a large camera's.
    const MOST: i64 = 200_000_000;
    /// What a pixel of a photograph or of a large screenshot takes at the least: a part of a byte.
    const A_BYTE: i64 = 64;
    i64::try_from(bytes).unwrap_or(MOST).saturating_mul(A_BYTE).clamp(ANY, MOST)
}

/// The most a WebP may have of them: its reader holds some ten bytes a point while it reads, where Skia holds four.
const MOST_WEBP: i64 = 80_000_000;

/// What makes a PNG or a JPEG of a picture that the app itself does not read.
type Reads = fn(&[u8]) -> Option<Vec<u8>>;

/// The system's own, where it has one.
static SYSTEM: OnceLock<Reads> = OnceLock::new();

/// From now on a HEIC or an AVIF is read by `system`, which makes a PNG or a JPEG of it: a phone's. A talk may hold one that today's app
/// kept as it was pasted (B1592). The first one told stays.
pub fn read_by_the_system(system: Reads) {
    let _ = SYSTEM.set(system);
}

/// Whether these are the first bytes of a HEIC or an AVIF: a box of this kind begins every one, and a video as well, which the system then
/// refuses.
fn boxed(encoded: &[u8]) -> bool {
    encoded.get(4..8) == Some(b"ftyp")
}

/// A picture's file as pixels, now and once, rather than at every draw of a lazy picture: the one door for a file of the person's, a
/// course's, a pack's or a site's. None for what is no picture, and for one that says it is far larger than its file could be: its size is
/// read off its first bytes, before any pixel. What Skia does not read may be a WebP, which today's app reads (B1588), or what the system
/// reads alone ([`read_by_the_system`]); a page of the Lounge's is sent none.
pub fn pixels(encoded: &[u8]) -> Option<Image> {
    let by_skia = |of: &[u8]| Image::from_encoded(Data::new_copy(of));
    if !crate::GUESTS_ALONE && boxed(encoded) {
        let made = SYSTEM.get()?(encoded)?;
        return drawn_now(&by_skia(&made)?, made.len());
    }
    match by_skia(encoded) {
        Some(image) => drawn_now(&image, encoded.len()),
        None if crate::GUESTS_ALONE => None,
        None => webp::image(&webp::points(encoded, most_pixels(encoded.len()).min(MOST_WEBP))?),
    }
}

/// The pixels of a picture Skia knows, of a file of `bytes`: none where it is too large or cut short.
fn drawn_now(image: &Image, bytes: usize) -> Option<Image> {
    let size = i64::from(image.width()) * i64::from(image.height());
    if size > most_pixels(bytes) { None } else { image.make_raster_image(None, None) }
}

/// How wide and high the picture in a file is, read off its first bytes: none of it is decoded, however large it says it is.
pub fn size(encoded: &[u8]) -> Option<(i32, i32)> {
    let image = Image::from_encoded(Data::new_copy(encoded)).map(|image| (image.width(), image.height()));
    if crate::GUESTS_ALONE { image } else { image.or_else(|| webp::size(encoded)) }
}

/// `picture` drawn whole in the middle of its box, as large as it fits (`ContentScale.Fit`).
pub(crate) fn whole_in(picture: &Image) -> Modifier {
    let picture = picture.clone();
    Modifier::Draw(Painter::still(Rc::new(move |canvas, at| {
        let (wide, tall) = (picture.width().max(1) as f32, picture.height().max(1) as f32);
        let times = (at.width as f32 / wide).min(at.height as f32 / tall);
        let (width, height) = (wide * times, tall * times);
        let left = at.x as f32 + (at.width as f32 - width) / 2.0;
        let top = at.y as f32 + (at.height as f32 - height) / 2.0;
        let dst = skia_safe::Rect::from_xywh(left, top, width, height);
        let linear = SamplingOptions::new(FilterMode::Linear, MipmapMode::None);
        canvas.draw_image_rect_with_sampling_options(&picture, None, dst, linear, &Paint::default());
    })))
}

impl Faces {
    /// No pictures.
    pub fn new() -> Self {
        Faces::default()
    }

    /// This window's boxes put away in `other`, and the other window's in their place.
    pub(crate) fn swap_boxes(&mut self, other: &mut Boxes) {
        self.reach.swap(&other.reach);
        std::mem::swap(&mut self.lights, &mut other.lights);
        std::mem::swap(&mut self.on, &mut self.beside);
    }

    /// The other window is gone, and with it what it had on screen.
    pub fn alone(&mut self) {
        self.beside = HashSet::new();
    }

    /// The picture for `passcode`, from its file's bytes (PNG or JPEG).
    pub fn add(&mut self, passcode: i32, encoded: &[u8]) -> Result<(), String> {
        let image = decode(passcode, encoded)?;
        self.put(passcode, image);
        Ok(())
    }

    /// The picture for `passcode`, decoded ([`decode`]).
    pub fn put(&mut self, passcode: i32, image: Image) {
        self.failed.remove(&passcode);
        self.missed.remove(&passcode);
        self.again.remove(&passcode);
        self.decodes.get_mut().remove(&passcode);
        self.lights.forget(passcode);
        Self::forget_shown(self.reach.get_mut(), |p| p == passcode);
        self.seen.insert(passcode, self.settled);
        self.originals.insert(passcode, image);
        self.comes(passcode);
    }

    /// Another picture of `passcode` is here than was.
    fn comes(&mut self, passcode: i32) {
        self.changes += 1;
        self.came.insert(passcode, self.changes);
    }

    /// What the card `passcode` is drawn with now: the picture it wears, and which change that came by.
    pub(crate) fn print(&self, passcode: i32) -> (i32, u64) {
        let worn = self.worn(passcode);
        (worn, self.came.get(&worn).copied().unwrap_or_default())
    }

    /// The picture `passcode` is on screen in something painted before, though no box draws it: it is fetched, sharpened and
    /// kept as any other that is.
    pub(crate) fn stands(&self, passcode: i32) {
        let mut asked = self.drawn.borrow_mut();
        if asked.1.insert(passcode) {
            asked.0.push(passcode);
        }
    }

    /// Whether `card`, `width` dp wide, would stand in `slot` as a paper square with no name that can be read: its picture could
    /// not be had for want of a network, and it is too small to carry its name. What asks shows the name in the card's place, and the picture is
    /// wanted as if it were drawn, so that it comes back with the network.
    pub fn nameless(&self, slot: Slot, card: &Card, width: f32) -> bool {
        let drawn = self.drawn_in(slot, card);
        self.stands(drawn);
        width < CARRIES_A_NAME && self.missed.contains(&drawn) && self.lacks(drawn)
    }

    /// Whether any picture wanted now could not be had for want of a network: without one no card is [`Faces::nameless`].
    pub fn misses(&self) -> bool {
        !self.missed.is_empty()
    }

    /// Whether the picture for `passcode` failed and no other of it is here.
    fn lacks(&self, passcode: i32) -> bool {
        !self.has(passcode) && self.failed(passcode) && !self.has_sharp(passcode)
    }

    /// The picture for `passcode` failed (`AsyncImagePainter.State.Error`): its face is its name, until it is drawn
    /// again after it was not.
    pub fn fail(&mut self, passcode: i32) {
        self.missed.remove(&passcode);
        self.again.remove(&passcode);
        if !self.originals.contains_key(&passcode) {
            self.failed.insert(passcode);
        }
    }

    /// The same, where nobody answered: another time it may be had.
    pub fn miss(&mut self, passcode: i32) {
        self.fail(passcode);
        if self.failed.contains(&passcode) {
            self.missed.insert(passcode);
        }
    }

    /// Whether a card on screen is its name for want of a network, and is not being asked for once more.
    pub fn missing(&self) -> bool {
        self.missed.iter().any(|p| self.to_ask_again(*p))
    }

    fn to_ask_again(&self, passcode: i32) -> bool {
        !self.again.contains(&passcode) && (self.on.contains(&passcode) || self.beside.contains(&passcode))
    }

    /// Those are to be asked for once more as the page is next laid out, their names standing meanwhile.
    pub fn ask_again(&mut self) {
        let again: Vec<i32> = self.missed.iter().copied().filter(|p| self.to_ask_again(*p)).collect();
        self.again.extend(again);
    }

    /// Whether the picture for `passcode` failed and is not to be asked for.
    pub fn given_up(&self, passcode: i32) -> bool {
        self.failed(passcode) && !self.again.contains(&passcode)
    }

    /// The whole original for the card shown alone: only the last one asked for is held, a picture of over a megabyte.
    pub fn put_whole(&mut self, passcode: i32, image: Image) {
        self.whole = Some((passcode, image));
    }

    /// Whether the whole original for `passcode` is here.
    pub fn has_whole(&self, passcode: i32) -> bool {
        self.whole.as_ref().is_some_and(|(p, _)| *p == passcode)
    }

    /// The whole original for `passcode` decoded for a face `drawn` pixels wide (`hdDecode`): its own size, or scaled down
    /// to the step the face has reached.
    pub(crate) fn decoded_whole(&self, passcode: i32, drawn: i32) -> Option<Image> {
        let (_, original) = self.whole.as_ref().filter(|(p, _)| *p == passcode)?;
        scaled_for(original, decode::width(drawn, 0, ORIGINAL_WIDTH))
    }

    /// The number the person's own picture `file` is held by, beside the passcodes: below every one of theirs, and never
    /// asked of anyone.
    pub fn own(&mut self, file: &str) -> i32 {
        let at = self.own.iter().position(|kept| kept == file).unwrap_or_else(|| {
            self.own.push(file.to_string());
            self.own.len() - 1
        });
        i32::MIN + at as i32
    }

    /// The pictures the cards are drawn with where they are not their own, by the cards' passcodes.
    pub(crate) fn wear(&mut self, worn: HashMap<i32, i32>) {
        self.worn = worn;
    }

    /// The picture the card `passcode` is drawn with.
    pub fn worn(&self, passcode: i32) -> i32 {
        self.worn.get(&passcode).copied().unwrap_or(passcode)
    }

    /// The picture `card` is drawn with in `slot`: the companion shows every card as printed.
    fn drawn_in(&self, slot: Slot, card: &Card) -> i32 {
        if matches!(slot, Slot::Gallery(_) | Slot::Reader) { card.id.0 } else { self.worn(card.id.0) }
    }

    /// `card` as it is drawn (`CustomArt.drawn`): the same card, by its picture's number.
    pub fn wearing(&self, card: &Card) -> Card {
        Card { id: neue_core::model::card::CardId(self.worn(card.id.0)), ..card.clone() }
    }

    /// Whether anyone fetches the pictures that are not here: said by the window that does.
    pub fn fetch(&mut self, fetched: bool) {
        self.fetched = fetched;
    }

    /// The pictures of `passcodes` wanted though they may not be drawn, until others are or none; one that failed is asked
    /// for again.
    pub fn need(&mut self, passcodes: Vec<i32>) {
        self.failed.retain(|p| !passcodes.contains(p));
        self.blurred.retain(|p| !passcodes.contains(p));
        self.needed = passcodes;
    }

    /// The same, for the picture being taken of the deck.
    pub fn pose(&mut self, passcodes: Vec<i32>) {
        self.failed.retain(|p| !passcodes.contains(p));
        self.blurred.retain(|p| !passcodes.contains(p));
        self.posed = passcodes;
    }

    /// Those of them still to come: neither here nor known to be nowhere. None where nobody fetches any.
    pub fn owed(&self) -> Vec<i32> {
        self.needed.iter().chain(&self.posed).filter(|p| self.small_to_come(**p)).copied().collect()
    }

    fn small_to_come(&self, passcode: i32) -> bool {
        self.fetched && !self.has(passcode) && !self.failed(passcode) && !self.has_sharp(passcode)
    }

    /// Whether the original of `passcode` is still to come, for something being made.
    fn whole_to_come(&self, passcode: i32) -> bool {
        let whole = |made: &Vec<Sharp>| made.iter().any(|(width, ..)| *width == ORIGINAL_WIDTH);
        self.library.is_some()
            && passcode > 0
            && !self.blurred.contains(&passcode)
            && !self.sharp.borrow().get(&passcode).is_some_and(whole)
    }

    /// Whether what [`Faces::need`] asked for is all here, small and whole, or known to be nowhere.
    pub fn all_here(&self) -> bool {
        !self.needed.iter().any(|p| self.small_to_come(*p) || self.whole_to_come(*p))
    }

    /// The same, of what [`Faces::pose`] did.
    pub fn all_posed(&self) -> bool {
        !self.posed.iter().any(|p| self.small_to_come(*p) || self.whole_to_come(*p))
    }

    /// The whole original of `passcode` asked for, as the one shown alone is, until another is or none.
    pub fn want_whole(&mut self, passcode: Option<i32>) {
        // One that failed before is asked for again.
        if let Some(passcode) = passcode {
            self.failed.remove(&whole(passcode));
        }
        (self.wanted, self.waits) = (passcode, false);
    }

    /// The same for a card shown alone: over a network that costs, it waits (`library?.want(card)`).
    pub fn show_whole(&mut self, passcode: Option<i32>) {
        self.want_whole(passcode);
        self.waits = passcode.is_some();
    }

    /// Whether the one wanted is fetched only over a network that costs nothing: any but the one the person is making a
    /// picture of (`library.ensure`).
    pub fn whole_waits(&self) -> bool {
        self.wanted.is_none() || self.waits
    }

    /// Whether the original of `passcode` is on this device already.
    pub fn whole_kept(&self, passcode: i32) -> bool {
        self.library.as_ref().is_some_and(|library| library.has(passcode))
    }

    /// The card whose whole original is wanted, while it is neither here nor known to be nowhere.
    pub fn wanted_whole(&self) -> Option<i32> {
        self.wanted.or(self.large.get()).filter(|passcode| !self.has_whole(*passcode) && !self.failed(whole(*passcode)))
    }

    /// The pictures of `passcodes` wanted from now on as if each were drawn in every frame; of none, no more.
    pub fn also(&mut self, passcodes: Vec<i32>) {
        self.also = passcodes;
    }

    /// The picture of `passcode` as its file decodes, when it is here.
    pub fn original(&self, passcode: i32) -> Option<Image> {
        self.originals.get(&passcode).cloned()
    }

    /// The whole original of `passcode`, when it is here.
    pub fn whole(&self, passcode: i32) -> Option<Image> {
        self.whole.as_ref().filter(|(p, _)| *p == passcode).map(|(_, image)| image.clone())
    }

    /// The best picture here for `passcode`: its whole original, else the widest decode of it, else its small render.
    pub fn best(&self, passcode: i32) -> Option<Image> {
        let widest = || {
            let sharp = self.sharp.borrow();
            sharp.get(&passcode)?.iter().max_by_key(|(width, ..)| *width).map(|(_, image, _)| image.clone())
        };
        self.whole(passcode).or_else(widest).or_else(|| self.originals.get(&passcode).cloned())
    }

    /// Cards are drawn from the originals `library` has from now on.
    pub(crate) fn drawn_from(&mut self, library: &Arc<Library>) {
        self.library = Some(Arc::clone(library));
    }

    /// The original of `passcode` for a face that has been `reach` pixels wide at the most: the decode for it, else the best
    /// there is while that is made; none until the first is.
    fn sharp(&self, passcode: i32, reach: i32) -> Option<Image> {
        let library = self.library.as_ref().filter(|_| passcode > 0 && reach > 0)?;
        let asked = decode::width(reach, 0, ORIGINAL_WIDTH);
        let mut all = self.sharp.borrow_mut();
        let made = all.entry(passcode).or_default();
        let enough = made.iter().enumerate().filter(|(_, one)| one.0 >= asked).min_by_key(|(_, one)| one.0);
        let best = enough.or_else(|| made.iter().enumerate().max_by_key(|(_, one)| one.0)).map(|(at, _)| at);
        if enough.is_none() && !self.blurred.contains(&passcode) && library.has(passcode) {
            let mut wanted = self.sharper.borrow_mut();
            if !wanted.contains(&(passcode, asked)) {
                wanted.push((passcode, asked));
            }
        }
        let one = &mut made[best?];
        one.2 = self.frame.get();
        Some(one.1.clone())
    }

    /// Whether a decode of its original is here.
    pub fn has_sharp(&self, passcode: i32) -> bool {
        self.sharp.borrow().get(&passcode).is_some_and(|made| !made.is_empty())
    }

    /// Whether a wider decode of its original than any here has been asked for since the last frame was settled: what was drawn
    /// of it is to be drawn again.
    pub(crate) fn sharpens(&self, passcode: i32) -> bool {
        self.sharper.borrow().iter().any(|(asked, _)| *asked == passcode)
    }

    /// An original decoded `width` pixels wide, or (`None`) one that does not read. Whether it changes what is drawn.
    pub(crate) fn put_sharp(&mut self, passcode: i32, width: i32, image: Option<Image>) -> bool {
        let Some(image) = image else {
            self.blurred.insert(passcode);
            return false;
        };
        self.lights.forget(passcode);
        let made = self.sharp.get_mut().entry(passcode).or_default();
        made.retain(|(had, ..)| *had != width);
        made.push((width, image, self.frame.get()));
        self.comes(passcode);
        self.on.contains(&passcode) || self.beside.contains(&passcode) || self.waited(passcode)
    }

    /// The originals of `came` are on the disk now: one that could not be had before is tried again. Whether any of them is a
    /// card on screen, or one that something being made waits for.
    pub(crate) fn arrived(&mut self, came: &[i32]) -> bool {
        let mut drawn = false;
        for id in came {
            self.blurred.remove(id);
            drawn |= self.on.contains(id) || self.beside.contains(id) || self.waited(*id);
        }
        drawn
    }

    /// Another original of `passcode` is on the disk than what was decoded of it, or none any more. Whether it is on screen.
    pub(crate) fn renewed(&mut self, passcode: i32) -> bool {
        self.sharp.get_mut().remove(&passcode);
        self.lights.forget(passcode);
        self.failed.remove(&whole(passcode));
        if self.has_whole(passcode) {
            self.whole = None;
        }
        self.comes(passcode);
        self.arrived(&[passcode])
    }

    /// The decodes the frames since this was last asked have wanted, and the whole of what something being made waits for.
    fn asks_sharp(&mut self) {
        let Some(library) = &self.library else { return };
        let mut wanted = std::mem::take(self.sharper.get_mut());
        for passcode in self.needed.iter().chain(&self.posed) {
            if self.whole_to_come(*passcode) && !wanted.contains(&(*passcode, ORIGINAL_WIDTH)) {
                wanted.push((*passcode, ORIGINAL_WIDTH));
            }
        }
        library.decodes(wanted);
        self.keep_sharp(SHARP);
    }

    /// The decodes that what was drawn since wanted, made here and now: for a picture that is drawn on a thread with time, as a video's
    /// are. Whether there were any, and what was drawn is to be drawn again.
    pub(crate) fn sharpened(&mut self) -> bool {
        let Some(library) = self.library.clone() else { return false };
        let wanted = std::mem::take(self.sharper.get_mut());
        for (passcode, width) in &wanted {
            self.put_sharp(*passcode, *width, library.decode(*passcode, *width));
        }
        self.keep_sharp(SHARP / 2);
        !wanted.is_empty()
    }

    /// No more than `most` bytes of the originals' decodes kept, beside those drawn now.
    fn keep_sharp(&mut self, most: usize) {
        // What was drawn longest ago goes first, and nothing drawn in this frame or the one before.
        let (sharp, now) = (self.sharp.get_mut(), self.frame.get());
        let size = |image: &Image| image.image_info().compute_min_byte_size();
        let mut held: usize = sharp.values().flatten().map(|(_, image, _)| size(image)).sum();
        if held <= most {
            return;
        }
        let mut old: Vec<(u64, i32, i32)> =
            sharp.iter().flat_map(|(p, made)| made.iter().map(|(width, _, at)| (*at, *p, *width))).collect();
        old.sort_unstable();
        for (at, passcode, width) in old {
            if held <= most || at + 1 >= now {
                break;
            }
            if self.needed.contains(&passcode) || self.posed.contains(&passcode) {
                continue;
            }
            if let Some(made) = sharp.get_mut(&passcode)
                && let Some(gone) = made.iter().position(|(had, ..)| *had == width)
            {
                held -= size(&made.remove(gone).1);
            }
        }
        sharp.retain(|_, made| !made.is_empty());
    }

    /// Whether something being made waits for `passcode`.
    fn waited(&self, passcode: i32) -> bool {
        self.needed.contains(&passcode) || self.posed.contains(&passcode)
    }

    /// Whether there is a picture for `passcode`.
    pub fn has(&self, passcode: i32) -> bool {
        self.originals.contains_key(&passcode)
    }

    /// How the cards that shine do from now on, as the settings say.
    pub fn shine(&self, shine: Shine) {
        self.shine.set(shine);
    }

    /// The light on the cards.
    pub fn lights(&self) -> &Lights {
        &self.lights
    }

    /// The same, for what is painted later.
    pub(crate) fn shared_lights(&self) -> Rc<Lights> {
        self.lights.clone()
    }

    /// A new frame drawn: what the frames before made is in Coil's memory cache now.
    pub fn frame(&self) {
        self.frame.set(self.frame.get() + 1);
        self.lights.laid_out();
    }

    /// The decodes the boxes show of the pictures `gone` names, let go.
    fn forget_shown(boxes: &mut HashMap<Slot, (i32, Option<Shows>)>, gone: impl Fn(i32) -> bool) {
        for (_, shown) in boxes.values_mut() {
            if shown.as_ref().is_some_and(|(p, ..)| gone(*p)) {
                *shown = None;
            }
        }
    }

    /// Whether the picture for `passcode` failed.
    pub fn failed(&self, passcode: i32) -> bool {
        self.failed.contains(&passcode)
    }

    /// The cards drawn since this was last asked, each once, in the order they were drawn: what is on screen. A failure
    /// of a card no longer drawn is forgotten, as Compose forgets a box's state with the box, so drawn again it is asked
    /// for again; and past [`KEPT`] pictures, the ones drawn longest ago are let go.
    pub fn settle(&mut self) -> Vec<i32> {
        let (mut order, mut now) = std::mem::take(self.drawn.get_mut());
        self.asks_sharp();
        // What something being made waits for is wanted as if it were drawn.
        order.extend(self.also.iter().filter(|passcode| now.insert(**passcode)));
        self.on = now;
        let on_screen: HashSet<i32> = self.on.union(&self.beside).copied().collect();
        self.settled += 1;
        for passcode in &order {
            if self.originals.contains_key(passcode) {
                self.seen.insert(*passcode, self.settled);
            }
        }
        let wanted = [self.wanted, self.large.take()].map(|wanted| wanted.map(whole));
        self.failed.retain(|p| {
            on_screen.contains(p)
                || self.needed.contains(p)
                || self.posed.contains(p)
                || (*p < 0 && on_screen.contains(&whole(*p)))
                || wanted.contains(&Some(*p))
        });
        self.missed.retain(|p| self.failed.contains(p));
        self.again.retain(|p| self.missed.contains(p));
        self.keep_small(KEPT);
        order
    }

    /// No more than `most` small renders kept, those drawn now and waited for among them however many they are.
    fn keep_small(&mut self, most: usize) {
        if self.originals.len() <= most {
            return;
        }
        let on_screen = |p: &i32| self.on.contains(p) || self.beside.contains(p);
        let mut old: Vec<(u64, i32)> = self
            .originals
            .keys()
            // One of the person's own is not asked for again, so it is kept.
            .filter(|p| **p >= 0 && !on_screen(p) && !self.waited(**p))
            .map(|p| (self.seen.get(p).copied().unwrap_or(0), *p))
            .collect();
        old.sort_unstable();
        let gone: HashSet<i32> = old.iter().take(self.originals.len() - most).map(|(_, p)| *p).collect();
        self.originals.retain(|p, _| !gone.contains(p));
        self.seen.retain(|p, _| !gone.contains(p));
        self.decodes.get_mut().retain(|p, _| !gone.contains(p));
        Self::forget_shown(self.reach.get_mut(), |p| gone.contains(&p));
    }

    /// The system wants memory back (Coil's `onTrimMemory`): `some` of it, and half of what is kept beside what is drawn is let go;
    /// else all of that. What is let go is read off the disk again when it is next drawn.
    pub fn let_go(&mut self, some: bool) {
        let sharp = self
            .sharp
            .get_mut()
            .values()
            .flatten()
            .map(|(_, image, _)| image.image_info().compute_min_byte_size())
            .sum::<usize>();
        let (small, sharp) = if some { (self.originals.len() / 2, sharp / 2) } else { (0, 0) };
        self.keep_small(small);
        self.keep_sharp(sharp);
        if !some && self.wanted.is_none() && self.whole.as_ref().is_some_and(|(p, _)| !self.on.contains(p)) {
            self.whole = None;
        }
    }

    /// The widest `slot` has been drawn, in `DecodeSize`'s steps.
    fn reached(&self, slot: Slot) -> i32 {
        self.reach.borrow().get(&slot).map_or(0, |(reach, _)| *reach)
    }

    /// The bitmap Coil hands a card drawn `drawn` pixels wide in `slot`: the box keeps the decode it shows while it asks
    /// for the same width (`DecodeSize`'s steps for the widest it has been drawn, held to the small render's width); a
    /// new width is a new request, which takes Coil's memory cache's decode of the picture when that is good enough
    /// (`isCacheValueValidForSize`, `Precision.INEXACT`), else decodes the file at that width and the card's height,
    /// scaled down by Skia's nearest pixel when it is larger, as `makeFromImage` does, and puts it in the cache.
    pub fn decoded(&self, slot: Slot, passcode: i32, drawn: i32) -> Option<Image> {
        self.stands(passcode);
        // The box's reach grows as it is drawn, picture or not, so a picture that arrives later is decoded for the
        // widest the box has been (`onSizeChanged`).
        let mut boxes = self.reach.borrow_mut();
        let (reached, shows) = boxes.entry(slot).or_default();
        let reach = decode::width(drawn, *reached, 0);
        *reached = reach;
        let original = self.originals.get(&passcode)?;
        let asked = decode::width(reach, 0, decode::SMALL_WIDTH);
        if let Some((p, w, image)) = shows
            && (*p, *w) == (passcode, asked)
        {
            return Some(image.clone());
        }
        let wanted = (asked, decode::height(asked));
        let cached = self.decodes.borrow().get(&passcode).cloned();
        let image = match cached {
            Some((image, sampled, made)) if made < self.frame.get() && good_enough(&image, sampled, wanted) => image,
            _ => {
                let source = (original.width(), original.height());
                let (width, height) = decode::bitmap(source, wanted);
                let image = if (width, height) == source { original.clone() } else { scaled(original, width, height)? };
                self.decodes
                    .borrow_mut()
                    .insert(passcode, (image.clone(), (width, height) != source, self.frame.get()));
                image
            }
        };
        *shows = Some((passcode, asked, image.clone()));
        Some(image)
    }
}

/// An original for a face asked for `asked` pixels wide (`hdDecode`): its own size, or scaled down.
pub(crate) fn scaled_for(original: &Image, asked: i32) -> Option<Image> {
    let source = (original.width(), original.height());
    let (width, height) = decode::bitmap(source, (asked, decode::height(asked)));
    if (width, height) == source { Some(original.clone()) } else { scaled(original, width, height) }
}

/// `original` scaled to `width` × `height` by the nearest pixel, as Coil's desktop decoder samples a picture down.
fn scaled(original: &Image, width: i32, height: i32) -> Option<Image> {
    sampled(original, width, height, SamplingOptions::new(FilterMode::Nearest, MipmapMode::None))
}

fn sampled(original: &Image, width: i32, height: i32, sampling: SamplingOptions) -> Option<Image> {
    let info = ImageInfo::new((width, height), ColorType::N32, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None)?;
    let dst = skia_safe::Rect::from_iwh(width, height);
    // No part of it is named: held strictly to one, Skia leaves a picture's smaller copies out.
    surface.canvas().draw_image_rect_with_sampling_options(original, None, dst, sampling, &Paint::default());
    Some(surface.image_snapshot())
}

/// A person's own picture as it is held: no wider than a card's whole original, which no face is drawn past. A phone's photo
/// is fifty megabytes decoded, and one is held for every card given one for as long as the app is open.
pub(crate) fn held(image: Image) -> Image {
    if image.width() <= ORIGINAL_WIDTH {
        return image;
    }
    let height = i64::from(image.height()) * i64::from(ORIGINAL_WIDTH) / i64::from(image.width());
    let height = i32::try_from(height).unwrap_or(i32::MAX).max(1);
    let smooth = SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear);
    sampled(&image, ORIGINAL_WIDTH, height, smooth).unwrap_or(image)
}

/// Whether Coil hands a request for `wanted` (`Scale.FIT`, `Precision.INEXACT`) the decode `image` it cached, `sampled`
/// when it was scaled down from its file (`MemoryCacheService.isCacheValueValidForSize`, Coil 3.5): a decode of the
/// whole file always; else one within a pixel of the size on the side that fits, or one no smaller than asked.
fn good_enough(image: &Image, sampled: bool, wanted: (i32, i32)) -> bool {
    if !sampled {
        return true;
    }
    let (width, height) = (image.width(), image.height());
    let across = f64::from(wanted.0) / f64::from(width);
    let down = f64::from(wanted.1) / f64::from(height);
    let off = if across < down { (wanted.0 - width).abs() } else { (wanted.1 - height).abs() };
    off <= 1 || across.min(down) <= 1.0
}

/// What stands in a card's top left corner ([`neue_core::deck::card_marks::CornerMark`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    /// It fails where it stands under the rules in force.
    Fails,
    /// Its Genesys points.
    Points(i32),
    /// The copies the list allows.
    Limit(usize),
}

impl Corner {
    /// The mark as it is drawn.
    pub fn of(mark: Option<CornerMark>) -> Option<Self> {
        mark.map(|mark| match mark {
            CornerMark::Fails(_) => Corner::Fails,
            CornerMark::Points(points) => Corner::Points(points),
            CornerMark::Limit(copies) => Corner::Limit(copies),
        })
    }
}

/// What a face shows besides its picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // What a face shows, each read alone.
pub struct Shown {
    /// What stands in its top left corner.
    pub corner: Option<Corner>,
    /// The colour of the group it is in, in its bottom left corner.
    pub marker: Option<skia_safe::Color>,
    /// Copies of it in the deck, said in the corner when there are any (the pool's cards).
    pub copies: usize,
    /// Whether every copy it may have is in the deck.
    pub dimmed: bool,
    /// Whether it is the card selected in the deck: raised over its neighbours and framed outside its edge.
    pub selected: bool,
    /// Whether the pointer is over it: ringed in ink inside its edge, unless it is selected.
    pub hovered: bool,
    /// Whether it wears the foil the settings chose; a small mark of a deck wears none.
    pub shines: bool,
}

/// A card's picture as a face draws it: the decode, and how it is scaled.
struct Print {
    picture: Image,
    sampling: SamplingOptions,
}

impl PartialEq for Print {
    fn eq(&self, other: &Self) -> bool {
        // A picture's number is no other's, and it is enlarged one way or the other.
        let Print { picture, sampling } = self;
        picture.unique_id() == other.picture.unique_id() && *sampling == other.sampling
    }
}

impl Print {
    /// `card`'s in `slot`, for a face `width` pixels wide; none while there is none.
    fn of(faces: &Faces, slot: Slot, card: &Card, width: i32) -> Option<Self> {
        let own = faces.drawn_in(slot, card);
        let small = faces.decoded(slot, own, width);
        // The card shown alone is drawn from its whole original once it is here, as smoothly as Compose draws it
        // (`FilterQuality.High`); every other from its small render, at Compose's default, `FilterQuality.Low`: bilinear,
        // no mipmaps.
        let whole = match slot {
            Slot::Reader | Slot::Shown => faces.decoded_whole(own, width),
            // Drawn wider than the small render: the original is asked for.
            Slot::Viewer | Slot::Read if width > decode::SMALL_WIDTH => {
                let here = faces.library.as_ref().is_some_and(|library| library.has(own));
                faces.large.set(Some(own).filter(|own| *own >= 0 && !here));
                faces.decoded_whole(own, width)
            }
            _ => None,
        };
        // Any card whose original is in the library is drawn from that, the small one only until it is decoded.
        let whole = whole.or_else(|| faces.sharp(own, faces.reached(slot)));
        let sampling = if whole.is_some() {
            SamplingOptions::from(CubicResampler::mitchell())
        } else {
            SamplingOptions::new(FilterMode::Linear, MipmapMode::None)
        };
        Some(Print { picture: whole.or(small)?, sampling })
    }

    /// Fitted over `bounds`.
    fn draw(&self, canvas: &skia_safe::Canvas, bounds: Rect) {
        let (width, height) = (self.picture.width(), self.picture.height());
        let (x, y, w, h) = decode::fitted((width, height), (bounds.width, bounds.height));
        let src = skia_safe::Rect::from_iwh(width, height);
        let dst = skia_safe::Rect::from_xywh((bounds.x + x) as f32, (bounds.y + y) as f32, w as f32, h as f32);
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        let from = Some((&src, SrcRectConstraint::Strict));
        canvas.draw_image_rect_with_sampling_options(&self.picture, from, dst, self.sampling, &paint);
    }
}

/// The faint ink behind a card's picture. Compose's paint is anti-aliased: the same pixels on the grid, and soft edges where
/// a raised card's layer scales them off it.
fn grounded(canvas: &skia_safe::Canvas, bounds: Rect, ground: skia_safe::Color) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(ground);
    canvas.draw_rect(skia_rect(bounds), &paint);
}

/// What `draw` draws inside the card's `clipToBounds()`, which Compose clips anti-aliased too: a raised card's edge is the
/// two coverages together.
fn within(canvas: &skia_safe::Canvas, bounds: Rect, draw: impl FnOnce()) {
    canvas.save();
    canvas.clip_rect(skia_rect(bounds), skia_safe::ClipOp::Intersect, true);
    draw();
    canvas.restore();
}

/// `card`'s picture in `slot`, for a face `width` pixels wide: the faint ink behind it and the picture fitted over it, or
/// the faint ink alone while there is none.
pub(crate) fn picture(kit: &Kit, faces: &Faces, slot: Slot, card: &Card, width: i32) -> Painter {
    let made = (kit.colors.ink06, Print::of(faces, slot, card, width));
    Painter::made(made, |canvas, bounds, (ground, print)| {
        grounded(canvas, bounds, *ground);
        if let Some(print) = print {
            within(canvas, bounds, || print.draw(canvas, bounds));
        }
    })
}

/// What is on `canvas` in a box `size` pixels from the corner `at`: out of the layer that is drawn in, which is a faded card's
/// own, since the page beneath does not have it yet.
fn read(canvas: &skia_safe::Canvas, at: (i32, i32), size: (i32, i32)) -> Option<Image> {
    let info = ImageInfo::new(size, ColorType::N32, AlphaType::Premul, None);
    let row = info.min_row_bytes();
    let mut pixels = vec![0; info.compute_byte_size(row)];
    let top = canvas.access_top_layer_pixels()?;
    let from = (at.0 - top.origin.x, at.1 - top.origin.y);
    let layer = Pixmap::new(&top.info, top.pixels, top.row_bytes)?;
    let there = layer.read_pixels(&info, &mut pixels, row, from);
    there.then(|| images::raster_from_data(&info, Data::new_copy(&pixels), row)).flatten()
}

/// What of a card `size` pixels standing at `at` on the screen an edge leaves, in its own pixels: left, top, right and bottom. A
/// duel's hands hang over the window's. None where nothing shows, and where the edge is not a straight one between two pixels.
fn left_of(canvas: &skia_safe::Canvas, at: (i32, i32), size: (i32, i32)) -> Option<[i32; 4]> {
    let clip = canvas.device_clip_bounds().filter(|_| canvas.is_clip_rect())?;
    let (across, down) = (|x: i32| (x - at.0).clamp(0, size.0), |y: i32| (y - at.1).clamp(0, size.1));
    let part = [across(clip.left), down(clip.top), across(clip.right), down(clip.bottom)];
    (part[0] < part[2] && part[1] < part[3]).then_some(part)
}

/// Whether what is drawn on `canvas` goes to a layer of its own first, as a faded card does.
fn in_a_layer(canvas: &skia_safe::Canvas) -> bool {
    let page = canvas.peek_pixels().map(|page| page.addr());
    canvas.access_top_layer_pixels().map(|top| top.pixels.as_ptr().cast()) != page
}

/// What is under a card's foil.
#[derive(PartialEq)]
enum Under {
    /// Its picture; none while there is none, and then nothing shines.
    Print(Option<Print>),
    /// A card's back.
    Back,
}

impl Under {
    /// The picture by its number.
    fn picture(&self) -> Option<u32> {
        match self {
            Under::Print(print) => print.as_ref().map(|print| print.picture.unique_id()),
            Under::Back => Some(0),
        }
    }

    fn draw(&self, canvas: &skia_safe::Canvas, bounds: Rect) {
        match self {
            Under::Print(print) => print.iter().for_each(|print| print.draw(canvas, bounds)),
            Under::Back => crate::card_back::back(1.0).draw(canvas, bounds),
        }
    }
}

/// A picture that wears foil, as it is painted: whose it is, how it shines, and the light on it.
#[derive(PartialEq)]
struct Foiled {
    lights: Same<Lights>,
    slot: Slot,
    shine: Shine,
    /// Whether the light on it glides (a face's holographic foil, `FollowLight`) or is where the pointer is.
    eased: bool,
    frame: Option<ArtFrame>,
    /// The letters of its name: read off a picture they are the same where they are the very same.
    name: Option<Same<Mask>>,
    /// The faint ink behind it; a card's back has none.
    ground: Option<skia_safe::Color>,
    under: Under,
}

impl Foiled {
    /// It painted: told where its card stands, for the pointer to find it, and saying how it would be lit now.
    fn painter(self) -> Painter {
        let (lights, slot) = (Rc::clone(&self.lights.0), self.slot);
        Painter::made_telling(
            self,
            |foil| foil.lights.lit(foil.slot, foil.eased),
            |canvas, bounds, foil, lit| foil.draw(canvas, bounds, lit),
        )
        .within()
        .stands(move |stands, seen| lights.stands(slot, stands, seen))
    }

    /// The card over `bounds`: what is under the foil and the foil on it, under the light on it now. The processor keeps one whose light stands
    /// still as it came out, and only puts it down again. One upright is drawn where it is and read back, since Skia
    /// rounds a scaled picture's pixels by where on the page it stands; one turned or scaled is drawn on a sheet of its own
    /// first. A graphics chip has nothing to save by either.
    fn draw(&self, canvas: &skia_safe::Canvas, bounds: Rect, lit: &Lit) {
        let place = skia_rect(bounds);
        let mut seen = canvas.local_clip_bounds().unwrap_or_default();
        if !seen.intersect(place) {
            seen = skia_safe::Rect::default();
        }
        let matrix = canvas.local_to_device_as_3x3();
        self.lights.painted(self.slot, place, seen, &matrix);
        let Some(picture) = self.under.picture() else {
            self.ground.into_iter().for_each(|ground| grounded(canvas, bounds, ground));
            return;
        };
        let raster = canvas.peek_pixels().is_some();
        // Out of sight, as most of a long list is: Skia would leave out every pixel of it, and only after all of its foil was made.
        if raster && seen.is_empty() {
            return;
        }
        let (light, still) = (lit.light, lit.still);
        let (lies, corner) = Lies::of(&matrix, (place.left, place.top));
        let key = Key {
            picture,
            ground: self.ground,
            size: (bounds.width, bounds.height),
            part: [0, 0, bounds.width, bounds.height],
            faded: false,
            light: light.map(|(x, y)| (x.to_bits(), y.to_bits())),
            shine: self.shine,
            lies,
        };
        if !raster || matrix.has_perspective() {
            self.stamped(canvas, bounds, (light, &key, raster));
            return;
        }
        if lies.upright() {
            let part = if seen == place { Some(key.part) } else { left_of(canvas, corner, key.size) };
            self.upright(canvas, bounds, (light, key, still.then_some(part).flatten()), corner);
            return;
        }
        let drawn = still.then(|| self.lights.kept(self.slot, &key)).flatten().or_else(|| {
            let mut on = matrix;
            on.post_translate((-corner.0 as f32, -corner.1 as f32));
            let within: skia_safe::IRect = on.map_rect(place).0.round_out();
            let mut surface = surfaces::raster_n32_premul(within.size())?;
            surface.canvas().translate((-within.left, -within.top)).concat(&on);
            self.stamped(surface.canvas(), bounds, (light, &key, raster));
            let drawn = (surface.image_snapshot(), (within.left, within.top));
            if still {
                self.lights.keep(self.slot, key, drawn.clone());
            }
            Some(drawn)
        });
        let Some((image, at)) = drawn else { return };
        canvas.save();
        canvas.reset_matrix();
        canvas.draw_image(&image, (corner.0 + at.0, corner.1 + at.1), None);
        canvas.restore();
    }

    /// The card on whole pixels, neither turned nor scaled, its corner at `corner` on the screen: `part` of it put down from what
    /// is kept, or drawn and then kept. None is of one that is not to be kept.
    fn upright(
        &self,
        canvas: &skia_safe::Canvas,
        bounds: Rect,
        (light, key, part): (Option<(f32, f32)>, Key, Option<[i32; 4]>),
        corner: (i32, i32),
    ) {
        let key = Key { part: part.unwrap_or_default(), faded: part.is_some() && in_a_layer(canvas), ..key };
        if part.is_some()
            && let Some((image, at)) = self.lights.kept(self.slot, &key)
        {
            canvas.draw_image(&image, (bounds.x + at.0, bounds.y + at.1), None);
            return;
        }
        self.stamped(canvas, bounds, (light, &key, true));
        if let Some([left, top, right, bottom]) = part
            && self.lights.is_whole((corner.0 + left, corner.1 + top, corner.0 + right, corner.1 + bottom))
            && let Some(image) = read(canvas, (corner.0 + left, corner.1 + top), (right - left, bottom - top))
        {
            self.lights.keep(self.slot, key, (image, (left, top)));
        }
    }

    /// The card drawn where the canvas is: the faint ink, what is under the foil and the foil over it.
    fn stamped(
        &self,
        canvas: &skia_safe::Canvas,
        bounds: Rect,
        (light, key, raster): (Option<(f32, f32)>, &Key, bool),
    ) {
        self.lights.shades();
        self.ground.into_iter().for_each(|ground| grounded(canvas, bounds, ground));
        within(canvas, bounds, || {
            self.under.draw(canvas, bounds);
            canvas.translate((bounds.x as f32, bounds.y as f32));
            let size = key.size;
            let named = (self.shine, self.name.as_deref());
            let stamp = |canvas: &skia_safe::Canvas| {
                foil::stamp(canvas, (size.0 as f32, size.1 as f32), light, self.frame.as_ref(), named);
            };
            // A graphics processor shades a deck of them in no time.
            let deck = matches!(self.slot, Slot::Deck(..));
            let turn = if deck && raster { self.lights.afloat(self.slot, key) } else { Foil::Here };
            let sheet = match turn {
                Foil::Here => None,
                Foil::Kept(sheet) => Some(sheet),
                Foil::Anew => surfaces::raster_n32_premul(size).map(|mut surface| {
                    stamp(surface.canvas());
                    let sheet = surface.image_snapshot();
                    self.lights.shaded(self.slot, sheet.clone());
                    sheet
                }),
            };
            match sheet {
                Some(sheet) => {
                    foil::put_down(canvas, &sheet, (size.0 as f32, size.1 as f32), self.frame.as_ref());
                }
                None => stamp(canvas),
            }
        });
    }
}

/// [`picture`] with the foil on it and its name stamped, under the light on it as it is painted.
fn foiled(kit: &Kit, faces: &Faces, slot: Slot, card: &Card, width: i32) -> Painter {
    let print = Print::of(faces, slot, card, width);
    let shine = faces.shine.get();
    let name = print.as_ref().filter(|_| shine.stamps()).and_then(|print| {
        let picture = &print.picture;
        let read = || Mask::read(picture, &card.frame_type);
        faces.lights.mask(faces.drawn_in(slot, card), picture.width(), read)
    });
    Foiled {
        lights: Same(faces.lights.clone()),
        slot,
        shine,
        eased: shine.style == Style::Holo,
        frame: ArtFrame::of(&card.frame_type),
        name: name.map(Same),
        ground: Some(kit.colors.ink06),
        under: Under::Print(print),
    }
    .painter()
}

/// The back of the card `uid` of a table (`ClassicCardBack`), its outer border in the faces' foil: a back has no art frame.
pub(crate) fn back(faces: &Faces, uid: i32) -> Painter {
    let shine = faces.shine.get();
    if shine.style == Style::Off {
        return crate::card_back::back(1.0);
    }
    Foiled {
        lights: Same(faces.lights.clone()),
        slot: Slot::Back(uid),
        shine,
        eased: false,
        frame: None,
        name: None,
        ground: None,
        under: Under::Back,
    }
    .painter()
}

/// `card`'s face in `slot` as a node `width` × `height` pixels, read as the card's name.
pub fn face(kit: &Kit, faces: &Faces, slot: Slot, card: &Card, width: i32, height: i32, shown: Shown) -> Node {
    if unknown_card::holds(card) {
        return number(kit, card, (width, height), shown);
    }
    let shines = shown.shines && faces.shine.get().style != Style::Off;
    let draw = if shines { foiled(kit, faces, slot, card, width) } else { picture(kit, faces, slot, card, width) };
    let drawn = faces.drawn_in(slot, card);
    let failed = faces.lacks(drawn);
    let mut marks = Vec::new();
    if failed {
        marks.push(unavailable(kit, &card.name));
    }
    if let Some(mark) = shown.corner {
        marks.push(on_face((Bias::START, Bias::START), corner(kit, mark)));
    }
    if shown.copies > 0 {
        marks.push(copies(kit, shown.copies));
    }
    if let Some(colour) = shown.marker {
        marks.push(on_face((Bias::START, Bias::END), chip(kit, colour)));
    }
    // Rings are drawn last and inside the card, so they never change its size: over everything on it.
    if shown.hovered && !shown.selected {
        marks.push(Node::space().with(Modifier::FillMaxSize).with(Modifier::Draw(ring(kit))));
    }
    let mut chain = vec![Modifier::Width(width), Modifier::Height(height), Modifier::Describes(card.name.clone())];
    if shown.selected {
        // The card's layer, raised about its middle: the picture is read where it is drawn, and the frame drawn with it.
        chain.push(Modifier::Scale(1.0 + SELECT_RAISE));
        chain.push(Modifier::Draw(frame(kit)));
        chain.push(Modifier::Describes(card.name.clone()));
    }
    if shown.dimmed {
        chain.push(Modifier::Alpha(DIMMED));
    }
    chain.extend([Modifier::Draw(draw), Modifier::Clip]);
    Node::stack((Bias::END, Bias::END), marks).outside(chain)
}

/// A number the card list does not know: itself, quiet, no grey box and no hatch, and the line round it while it is picked out.
fn number(kit: &Kit, card: &Card, (width, height): (i32, i32), shown: Shown) -> Node {
    let mut chain = vec![Modifier::Width(width), Modifier::Height(height)];
    chain.extend(shown.selected.then(|| Modifier::Draw(frame(kit))));
    chain.extend(shown.dimmed.then_some(Modifier::Alpha(DIMMED)));
    Node::stack((Bias::CENTER, Bias::CENTER), vec![kit.label(&card.name, true)]).outside(chain)
}

/// A face named as a pointer finds it: inside its layer, so a raised card is hit where it is drawn, as Compose tests a
/// pointer through a layer's scale; else the whole face.
pub fn targeted(mut face: Node, name: String) -> Node {
    let at = face.modifiers.iter().position(|m| matches!(m, Modifier::Scale(_))).map_or(0, |i| i + 1);
    face.modifiers.insert(at, Modifier::Named(name));
    face
}

/// What stands on a card whose picture failed: its name, in Text ink on at most four lines, in a paper block in the
/// middle of the card (`NeueCard.kt:362-367`).
fn unavailable(kit: &Kit, name: &str) -> Node {
    let paper = kit.colors.paper;
    let block = Painter::made(paper, |canvas, bounds, paper| {
        let mut paint = Paint::default();
        paint.set_color(*paper);
        canvas.draw_rect(skia_rect(bounds), &paint);
    });
    let (across, down, inset) = (kit.px(FAILED_ACROSS), kit.px(FAILED_DOWN), kit.px(FAILED_INSET));
    let words = kit
        .nu_text(name, Role::Text, kit.colors.ink, Some(FAILED_LINES), TextAlign::Left)
        .outside(vec![Modifier::Draw(block), Modifier::Padding(across, down, across, down)]);
    Node::stack((Bias::CENTER, Bias::CENTER), vec![words])
        .outside(vec![Modifier::FillMaxSize, Modifier::Padding(inset, inset, inset, inset)])
}

/// The hover's ring: one line of ink a dp wide just inside the card's edge.
fn ring(kit: &Kit) -> Painter {
    Painter::made((kit.colors.ink, kit.density), |canvas, bounds, &(ink, w)| {
        let mut paint = Paint::default();
        paint.set_color(ink);
        paint.set_anti_alias(true);
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(w);
        let r = skia_rect(bounds);
        canvas.draw_rect(
            skia_safe::Rect::new(r.left + w / 2.0, r.top + w / 2.0, r.right - w / 2.0, r.bottom - w / 2.0),
            &paint,
        );
    })
}

/// The selection's mark (`drawWithContent`, NEUE-UI §12): one line of ink outside the card's edge, all the way round.
fn frame(kit: &Kit) -> Painter {
    let (line, out) = (kit.density * SELECTED_LINE, kit.density * SELECTED_OUT + kit.density * SELECTED_LINE / 2.0);
    Painter::made((kit.colors.ink, line, out), |canvas, bounds, &(ink, line, out)| {
        let mut paint = Paint::default();
        paint.set_color(ink);
        paint.set_anti_alias(true);
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(line);
        let r = skia_rect(bounds);
        canvas.draw_rect(skia_safe::Rect::new(r.left - out, r.top - out, r.right + out, r.bottom + out), &paint);
    })
}

/// `CountMark`: a few letters on a card's face, in ink on paper with an ink edge, or `turned` over.
pub(crate) fn count_mark(kit: &Kit, words: &str, turned: bool) -> Node {
    block(kit, words, turned, MARK_LEAST)
}

/// Words on a block on a card's face (`CountMark`, the corner's marks): in ink on paper with an ink edge a pixel wide, or
/// turned over; at least `least` dp either way, 3 dp either side of its words.
fn block(kit: &Kit, words: &str, turned: bool, least: f32) -> Node {
    let (paper, ink) = (kit.colors.paper, kit.colors.ink);
    // A border is never thinner than it was asked for.
    let edge = kit.density.ceil();
    let made = (ink, paper, turned, edge);
    let ground = Painter::made(made, |canvas, bounds, &(ink, paper, turned, edge)| {
        let mut paint = Paint::default();
        paint.set_color(if turned { ink } else { paper });
        canvas.draw_rect(skia_rect(bounds), &paint);
        if turned {
            return;
        }
        // `border(1.dp, ink)`: a stroke its own width wide, inside the box's edge.
        let half = edge / 2.0;
        let mut line = Paint::default();
        line.set_color(ink);
        line.set_anti_alias(true);
        line.set_style(PaintStyle::Stroke);
        line.set_stroke_width(edge);
        let r = skia_rect(bounds);
        canvas.draw_rect(skia_safe::Rect::new(r.left + half, r.top + half, r.right - half, r.bottom - half), &line);
    });
    let (inset, least) = (kit.px(MARK_INSET), kit.px(least));
    let said = kit.nu_text(words, Role::Label, if turned { paper } else { ink }, Some(1), TextAlign::Left);
    Node::stack((Bias::CENTER, Bias::CENTER), vec![said]).outside(vec![
        Modifier::Draw(ground),
        Modifier::WidthIn(least, INFINITY),
        Modifier::HeightIn(least, INFINITY),
        Modifier::Padding(inset, 0, inset, 0),
    ])
}

/// The copy count, `×3`, 3 dp in from the corner.
fn copies(kit: &Kit, count: usize) -> Node {
    let inset = kit.px(MARK_INSET);
    let mark = block(kit, &format!("\u{d7}{count}"), false, 0.0);
    mark.outside(vec![Modifier::Padding(inset, inset, inset, inset)])
}

/// How wide and high a corner's mark is at least, in dp.
const MARK_LEAST: f32 = 16.0;

/// A cross on ink. The app's own type has no `\u{2715}`, which Kotlin's window takes from whatever font the system has, so it
/// is drawn: two strokes the weight of a Label's. Read as the sign it is.
fn crossed(kit: &Kit) -> Node {
    let (paper, ink) = (kit.colors.paper, kit.colors.ink);
    let (reach, weight) = (kit.density * 3.25, kit.density * 1.3);
    let cross = Painter::made((ink, paper, reach, weight), |canvas, bounds, &(ink, paper, reach, weight)| {
        let r = skia_rect(bounds);
        let mut paint = Paint::default();
        paint.set_color(ink);
        canvas.draw_rect(r, &paint);
        paint.set_color(paper);
        paint.set_anti_alias(true);
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(weight);
        let (x, y) = (r.center_x(), r.center_y());
        canvas.draw_line((x - reach, y - reach), (x + reach, y + reach), &paint);
        canvas.draw_line((x - reach, y + reach), (x + reach, y - reach), &paint);
    });
    let square = kit.px(MARK_LEAST);
    let read = Modifier::Describes("\u{2715}".to_string());
    Node::space().outside(vec![Modifier::Width(square), Modifier::Height(square), Modifier::Draw(cross), read])
}

/// What stands in a card's top left corner (`CardMarks`): its limit or a cross on ink, its Genesys points on paper.
fn corner(kit: &Kit, mark: Corner) -> Node {
    let inset = kit.px(MARK_INSET);
    let turned = |words: &str| {
        // A square whatever stands in it.
        let square = kit.px(MARK_LEAST);
        block(kit, words, true, 0.0).outside(vec![Modifier::Width(square), Modifier::Height(square)])
    };
    let mark = match mark {
        Corner::Limit(copies) => turned(&copies.to_string()),
        Corner::Fails => crossed(kit),
        Corner::Points(points) => {
            block(kit, &points.to_string(), false, 0.0).outside(vec![Modifier::HeightIn(kit.px(MARK_LEAST), INFINITY)])
        }
    };
    mark.outside(vec![Modifier::Padding(inset, inset, inset, inset)])
}

/// A card's group, its colour in the corner (`MarkerChip` with no letters).
fn chip(kit: &Kit, colour: skia_safe::Color) -> Node {
    let ground = Painter::made(colour, |canvas, bounds, colour| {
        let mut paint = Paint::default();
        paint.set_color(*colour);
        canvas.draw_rect(skia_rect(bounds), &paint);
    });
    let inset = kit.px(MARK_INSET);
    kit.label("", false).outside(vec![
        Modifier::Padding(inset, inset, inset, inset),
        Modifier::Draw(ground),
        Modifier::Padding(inset, 0, inset, 0),
    ])
}

/// `mark` over a whole face, standing `at` its place on it.
fn on_face(at: (Bias, Bias), mark: Node) -> Node {
    Node::stack(at, vec![mark]).with(Modifier::FillMaxSize)
}

/// A mark on the foot of a card on the siding board, `width` pixels wide (`CountMark`): `In`, or `Out`, as large as fits it.
pub(crate) fn footed(kit: &Kit, words: &str, turned: bool, width: i32) -> Node {
    let mark = block(&kit.fitted(&[words], width - kit.px(8.0), 0.5), words, turned, MARK_LEAST);
    on_face((Bias::CENTER, Bias::END), mark.outside(vec![Modifier::Padding(0, 0, 0, kit.px(3.0))]))
}

/// What is known of a card on the siding board, in its corner (`CountMark(note, outline = true)`).
pub(crate) fn noted(kit: &Kit, words: &str) -> Node {
    let inset = kit.px(2.0);
    let mark = block(kit, words, false, MARK_LEAST);
    on_face((Bias::START, Bias::START), mark.outside(vec![Modifier::Padding(inset, inset, inset, inset)]))
}

/// The selected card's line round what is not raised for it (`selectedLine`).
pub(crate) fn lined(kit: &Kit) -> Modifier {
    Modifier::Draw(frame(kit))
}

pub(crate) fn skia_rect(r: Rect) -> skia_safe::Rect {
    skia_safe::Rect::from_xywh(r.x as f32, r.y as f32, r.width as f32, r.height as f32)
}

#[cfg(test)]
mod tests {
    use super::{Arc, Faces, KEPT, Library, Slot, whole};
    use crate::art_library::{Manners, Ways};
    use crate::shell::Waker;
    use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

    fn picture() -> skia_safe::Image {
        let info = ImageInfo::new((2, 3), ColorType::N32, AlphaType::Premul, None);
        surfaces::raster(&info, None, None).expect("a surface").image_snapshot()
    }

    /// A HEIC, which neither Skia nor the WebP reader knows, is asked of the system by its first bytes and drawn as the system made it;
    /// one the system does not read either is no picture, and neither is what the system makes too large.
    #[test]
    fn what_only_the_system_reads_is_asked_of_it() {
        let heic = |rest: &[u8]| [b"\0\0\0\x1cftypheic".as_slice(), rest].concat();
        super::read_by_the_system(|bytes| {
            assert_eq!(bytes.get(4..8), Some(b"ftyp".as_slice()), "nothing else is asked of it");
            let size = match bytes.get(12..)? {
                b"turned" => (48, 64),
                b"large" => (6000, 6000),
                _ => return None,
            };
            let info = ImageInfo::new(size, ColorType::N32, AlphaType::Premul, None);
            let image = surfaces::raster(&info, None, None)?.image_snapshot();
            Some(image.encode(None, skia_safe::EncodedImageFormat::PNG, None)?.as_bytes().to_vec())
        });
        let size = |bytes: &[u8]| super::pixels(bytes).map(|image| (image.width(), image.height()));
        assert_eq!(size(&heic(b"turned")), Some((48, 64)));
        assert_eq!(size(&heic(b"none")), None);
        assert_eq!(size(&heic(b"large")), None);
        assert_eq!(size(b"no picture at all"), None);
    }

    /// Short of memory, half of what is kept goes and then all of it, the longest unseen first; what is drawn now stays, and so does
    /// the person's own, which nobody would fetch again.
    #[test]
    fn what_is_not_drawn_is_let_go_of_when_the_system_wants_memory() {
        let mut faces = Faces::new();
        faces.originals.insert(whole(9), picture());
        for card in 1..=20 {
            faces.put(card, picture());
            faces.decoded(Slot::Pool(card), card, 40);
            faces.settle();
        }
        // Drawn now.
        faces.frame();
        for card in [1, 2] {
            faces.decoded(Slot::Pool(card), card, 40);
        }
        faces.settle();
        let here = |faces: &Faces| (1..=20).filter(|card| faces.has(*card)).collect::<Vec<_>>();
        faces.let_go(true);
        let half = here(&faces);
        assert!(half.len() == 9 && half.starts_with(&[1, 2]) && half.ends_with(&[19, 20]), "{half:?}");
        faces.let_go(false);
        assert_eq!(here(&faces), [1, 2]);
        assert!(faces.has(whole(9)), "one that is not asked for again");
        let held =
            faces.decodes.borrow().len() + faces.reach.borrow().values().filter(|(_, shows)| shows.is_some()).count();
        assert_eq!(held, 4, "nor is one held by the box that drew it");
    }

    /// So do the originals' decodes, the most of what is held, and the one card shown alone once it is shown no more.
    #[test]
    fn the_originals_are_let_go_of_when_the_system_wants_memory() {
        let mut faces = Faces::new();
        for card in 1..=20 {
            faces.frame();
            faces.put_sharp(card, 200, Some(picture()));
        }
        faces.put_whole(3, picture());
        let here = |faces: &Faces| (1..=20).filter(|card| faces.has_sharp(*card)).collect::<Vec<_>>();
        faces.let_go(true);
        assert_eq!(here(&faces), (11..=20).collect::<Vec<_>>(), "half, the longest unseen first");
        assert!(faces.has_whole(3));
        // The card shown alone is drawn, and stays.
        faces.decoded(Slot::Shown, 3, 40);
        faces.settle();
        faces.let_go(false);
        assert_eq!(here(&faces), [19, 20], "this frame's and the one's before");
        assert!(faces.has_whole(3));
        faces.settle();
        faces.let_go(false);
        assert!(!faces.has_whole(3));
    }

    #[test]
    fn a_large_picture_of_the_persons_own_is_held_no_wider_than_an_original() {
        use super::{Image, ORIGINAL_WIDTH, held};
        let of = |size| surfaces::raster_n32_premul(size).expect("a surface").image_snapshot();
        let size = |image: Image| (image.width(), image.height());
        assert_eq!(size(held(of((3000, 4000)))), (ORIGINAL_WIDTH, 1084));
        assert_eq!(size(held(of((813, 1185)))), (813, 1185));
        assert_eq!(size(held(of((2000, 1)))), (ORIGINAL_WIDTH, 1));
    }

    /// Faces drawn from a library whose server never answers.
    fn from_a_library() -> (Faces, tempfile::TempDir) {
        struct Away;
        impl Ways for Away {
            fn may_ask(&self, _: &str) -> bool {
                true
            }
            fn picture(&self, _: &str) -> Result<Option<Vec<u8>>, String> {
                Err("away".into())
            }
        }
        let dir = tempfile::tempdir().expect("a folder");
        let root = neue_profile::DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut faces = Faces::new();
        faces.drawn_from(&Library::open(root, Arc::new(Away), Manners::default(), Waker::default()));
        (faces, dir)
    }

    fn blank(width: i32, height: i32) -> Option<skia_safe::Image> {
        surfaces::raster_n32_premul((width, height)).map(|mut surface| surface.image_snapshot())
    }

    #[test]
    fn a_persons_own_large_picture_is_made_smaller_from_all_of_it() {
        // Lines a pixel wide, every other one ink: from a few of its pixels alone they would be bars.
        let (wide, high) = (super::ORIGINAL_WIDTH * 5, 40);
        let mut surface = surfaces::raster_n32_premul((wide, high)).expect("a surface");
        surface.canvas().clear(skia_safe::Color::WHITE);
        for x in (0..wide).step_by(2) {
            surface
                .canvas()
                .draw_rect(skia_safe::Rect::from_xywh(x as f32, 0.0, 1.0, high as f32), &skia_safe::Paint::default());
        }
        let made = super::held(surface.image_snapshot());
        assert_eq!((made.width(), made.height()), (super::ORIGINAL_WIDTH, 8));
        let pixels = made.peek_pixels().expect("its pixels");
        for x in 1..super::ORIGINAL_WIDTH - 1 {
            let red = pixels.get_color((x, 4)).r();
            assert!((120..=136).contains(&red), "{red} at {x}");
        }
    }

    #[test]
    fn a_face_takes_the_least_decode_that_is_wide_enough_and_the_widest_until_there_is_one() {
        let (mut faces, _dir) = from_a_library();
        assert!(faces.sharp(7, 100).is_none() && faces.best(7).is_none());
        let wide = |faces: &Faces, reach| faces.sharp(7, reach).map(|image| image.width());
        for width in [192, 512] {
            assert!(!faces.put_sharp(7, width, blank(width, 10)), "nothing drawn changes");
        }
        assert_eq!((wide(&faces, 100), wide(&faces, 192), wide(&faces, 193)), (Some(192), Some(192), Some(512)));
        assert_eq!(wide(&faces, 700), Some(512), "the best there is");
        assert_eq!(faces.best(7).map(|image| image.width()), Some(512));
        // Of the same width, the newer.
        faces.put_sharp(7, 192, blank(190, 10));
        assert_eq!(wide(&faces, 100), Some(190));
        // The person's own pictures have none, and no face is no wide.
        assert!(faces.sharp(-7, 100).is_none() && faces.sharp(7, 0).is_none());
    }

    #[test]
    fn past_what_they_may_hold_the_decodes_drawn_longest_ago_go_and_never_one_that_is_waited_for() {
        let (mut faces, _dir) = from_a_library();
        // 16 MB each: ten are all they may hold.
        for id in 1..=12 {
            faces.frame();
            faces.put_sharp(id, 813, blank(2048, 2048));
        }
        faces.pose(vec![2]);
        faces.frame();
        assert!(faces.sharp(1, 100).is_some(), "drawn now");
        faces.settle();
        let here: Vec<i32> = (1..=12).filter(|id| faces.has_sharp(*id)).collect();
        assert_eq!(here, [1, 2, 5, 6, 7, 8, 9, 10, 11, 12]);
        faces.settle();
        assert_eq!((1..=12).filter(|id| faces.has_sharp(*id)).count(), 10);
    }

    #[test]
    fn something_being_made_waits_for_the_whole_original_or_for_it_to_be_nowhere() {
        let (mut faces, _dir) = from_a_library();
        faces.fetch(true);
        faces.need(vec![7, 8, -3]);
        faces.pose(vec![7]);
        assert_eq!(faces.owed(), [7, 8, -3, 7]);
        for id in [7, 8, -3] {
            faces.put(id, picture());
        }
        assert!(faces.owed().is_empty() && !faces.all_here() && !faces.all_posed());
        assert!(
            !faces.put_sharp(7, 192, blank(192, 10)) || !faces.all_posed(),
            "a small decode of it is not all of it"
        );
        assert!(faces.put_sharp(7, 813, blank(813, 1185)), "waited for");
        assert!(faces.all_posed() && !faces.all_here());
        faces.put_sharp(8, 813, None);
        assert!(faces.all_here(), "8 cannot be had, and the person's own has no other");
        // Asked for again, it is tried again.
        faces.need(vec![8]);
        assert!(!faces.all_here());
    }

    #[test]
    fn a_failure_lasts_while_its_card_is_drawn_and_a_picture_ends_it() {
        let mut faces = Faces::new();
        faces.fail(7);
        assert!(faces.decoded(Slot::Pool(7), 7, 100).is_none());
        assert_eq!(faces.settle(), [7]);
        assert!(faces.failed(7), "drawn this time, still failed");
        assert!(faces.settle().is_empty());
        assert!(!faces.failed(7), "not drawn, forgotten: drawn again, it is asked for again");
        faces.fail(7);
        faces.put(7, picture());
        assert!(!faces.failed(7) && faces.has(7));
        faces.fail(7);
        assert!(!faces.failed(7), "a card with a picture does not fail");
    }

    #[test]
    fn what_something_being_made_waits_for_is_owed_until_it_comes_or_fails_and_is_kept_meanwhile() {
        let mut faces = Faces::new();
        faces.need(vec![7, 8, 9]);
        assert!(faces.owed().is_empty(), "nobody fetches any");
        faces.fetch(true);
        faces.put(7, picture());
        assert_eq!(faces.owed(), [8, 9]);
        faces.fail(8);
        faces.settle();
        assert_eq!(faces.owed(), [9], "a failure lasts though the card is not drawn");
        for other in 100..100 + i32::try_from(KEPT).expect("a count") + 5 {
            faces.put(other, picture());
        }
        faces.settle();
        assert!(faces.has(7), "past the count, it is kept");
        faces.need(vec![8]);
        assert_eq!(faces.owed(), [8], "asked for again, one that failed is owed again");
    }

    #[test]
    fn a_whole_original_fails_and_is_forgotten_with_its_card() {
        let mut faces = Faces::new();
        assert_eq!(whole(whole(900_000_001)), 900_000_001);
        faces.fail(whole(7));
        faces.decoded(Slot::Reader, 7, 100);
        faces.settle();
        assert!(
            faces.failed(whole(7)) && !faces.failed(7),
            "its card is on screen: not asked for again at every frame"
        );
        faces.settle();
        assert!(!faces.failed(whole(7)));
        faces.put_whole(7, picture());
        assert!(faces.has_whole(7) && !faces.has(7));
        assert!(faces.decoded_whole(7, 400).is_some() && faces.decoded_whole(8, 400).is_none());
    }

    #[test]
    fn past_the_most_kept_the_pictures_drawn_longest_ago_are_let_go() {
        let mut faces = Faces::new();
        let most = i32::try_from(KEPT).expect("a count");
        for passcode in 0..most {
            faces.put(passcode, picture());
            faces.decoded(Slot::Pool(passcode), passcode, 10);
            faces.settle();
        }
        assert!((0..most).all(|p| faces.has(p)), "as many as are kept");
        // One more: the first is drawn again, so the second is the one drawn longest ago, and goes.
        faces.decoded(Slot::Pool(0), 0, 10);
        faces.put(most, picture());
        faces.settle();
        assert!(faces.has(0) && faces.has(most));
        assert!(!faces.has(1), "drawn longest ago");
        assert!(faces.has(2));
    }
}
