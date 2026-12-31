//! A slide standing on a page: painted once into a picture of its own, at the size it stands at, and kept while nothing of it
//! changes. A list of slides then costs what its pictures do, and an edit paints only the slide it was made on.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::model::card::{Card, CardId};
use neue_core::present::play::present_show::{CompiledShow, Cursor};
use neue_core::present::present_model::{Presentation, Slide};
use neue_core::present::stage::webcam_layout;
use neue_core::present::themes;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Modifier, Node, Painter, Rect, measure};
use skia_safe::{Canvas, Image, Picture, PictureRecorder};

use super::holder::Presentations;
use super::paint::{self, Moment, Shows, View};
use super::show::Playing;
use crate::faces::{self, Corner, Shown, Slot};
use crate::rules::ListWorn;
use crate::shell::App;

/// How many pictures and compiled shows are kept, the latest asked for.
const KEPT: usize = 96;
const SHOWS: usize = 24;
const STILLS: usize = 6;

/// What every slide drawn is called, wherever it stands.
pub const DRAWN: &str = "present:drawn";

/// Where a slide stands, which tells its cards' boxes from another's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// On the canvas, being made.
    Canvas = 1,
    /// In the list of slides.
    Sorter = 2,
    /// On a presentation's tile in the library.
    Tile = 3,
    /// Shown to an audience.
    Stage = 4,
    /// On the presenter's own screen.
    Console = 5,
    /// In a dialog.
    Dialog = 6,
    /// In a file, at its full size.
    Out = 7,
}

/// The app's cards and the presentation's pictures, as a slide asks for them.
pub struct Cards<'a> {
    /// What the faces are drawn with.
    pub kit: &'a Kit,
    /// The app.
    pub app: &'a App,
    /// The pictures.
    pub present: &'a Presentations,
    /// Where the slide stands.
    pub place: Place,
    /// The artwork the presentation has for its cards, over the one each is worn with elsewhere (`DeckSnapshot.arts`).
    pub arts: &'a [(i32, i32)],
    /// Whether anything it asked for is still on its way.
    pub waiting: Cell<bool>,
    /// Whether a card was drawn from less than it will be: a wider decode of its original is on its way.
    pub sharpens: Cell<bool>,
    /// The cards drawn since a picture was begun, each with what it was drawn with.
    drew: RefCell<Vec<Drew>>,
    /// The camera's newest picture, and whether it is mirrored, where it stands live in its zone.
    pub live: Option<(Image, bool)>,
}

/// A card's print, and what [`faces::Faces::print`] said of it.
type Drew = (i32, (i32, u64));

/// What the faces in something painted were drawn by: while it is so, they would be drawn alike.
struct Worn {
    drew: Vec<Drew>,
    /// What is in their corners, and the pool their words are read from.
    list: ListWorn,
    pool: (usize, usize),
}

impl Worn {
    /// Of the picture just painted.
    fn of(cards: &Cards<'_>) -> Self {
        let mut drew = cards.drew.take();
        drew.sort_unstable();
        drew.dedup();
        Worn { drew, list: cards.app.builder.list_worn(), pool: pool(cards) }
    }

    /// Whether every face in it is still what it was, and so on screen again. One whose picture had failed is, for as long
    /// as the failure is known; forgotten, as it is once the card is off the screen, its picture is asked for again.
    fn still(&self, cards: &Cards<'_>) -> bool {
        let faces = &cards.app.faces;
        let alike = |(print, was): &Drew| faces.print(*print) == *was && (was.1 != 0 || faces.failed(was.0));
        let same = self.drew.iter().all(alike)
            && (self.drew.is_empty() || (self.list, self.pool) == (cards.app.builder.list_worn(), pool(cards)));
        if same {
            self.drew.iter().for_each(|(_, (worn, _))| faces.stands(*worn));
        }
        same
    }
}

/// Which pool the cards are of.
fn pool(cards: &Cards<'_>) -> (usize, usize) {
    let all = cards.app.builder.cards.cards();
    (all.as_ptr().addr(), all.len())
}

impl<'a> Cards<'a> {
    /// For the slides of `p`, nothing asked for yet.
    pub fn new(kit: &'a Kit, app: &'a App, present: &'a Presentations, place: Place, p: &'a Presentation) -> Self {
        let arts = p.deck.as_ref().map_or(&[][..], |deck| &deck.arts.0);
        let (waiting, sharpens) = (Cell::new(false), Cell::new(false));
        Cards { kit, app, present, place, arts, waiting, sharpens, drew: RefCell::default(), live: None }
    }
}

/// Which printing the card `id` is shown as: by its passcode where the presentation chose one. One of the person's own pictures is
/// theirs to choose, and is worn as they have it now.
pub(super) fn printed(arts: &[(i32, i32)], id: i32) -> i32 {
    arts.iter().find(|(of, choice)| *of == id && *choice > 0).map_or(id, |(_, choice)| *choice)
}

/// `card`'s face from the canvas's corner, as a slide shows it.
pub(super) fn face(
    canvas: &Canvas,
    (kit, faces): (&Kit, &faces::Faces),
    (card, corner): (&Card, Option<Corner>),
    (arts, place): (&[(i32, i32)], Place),
    (width, height): (i32, i32),
) {
    let print = printed(arts, card.id.0);
    let chosen = (print != card.id.0).then(|| Card { id: CardId(print), ..card.clone() });
    let slot = Slot::Slide(place as u8, print);
    let shown = Shown { corner, ..Shown::default() };
    let face = faces::face(kit, faces, slot, chosen.as_ref().unwrap_or(card), width, height, shown);
    measure(&face, Constraints::fixed(width, height)).paint(canvas);
}

impl Shows for Cards<'_> {
    fn picture(&self, name: &str) -> Option<Image> {
        let picture = self.present.picture(name);
        if picture.is_none() && !self.present.settled([name]) {
            self.waiting.set(true);
        }
        picture
    }

    fn name(&self, id: i32) -> Option<String> {
        self.app.builder.cards.by_id(CardId(id)).map(|card| card.name.clone())
    }

    fn card(&self, canvas: &Canvas, id: i32, (width, height): (i32, i32)) {
        let Some(card) = self.app.builder.cards.by_id(CardId(id)) else { return };
        let print = printed(self.arts, id);
        let worn = self.app.faces.worn(print);
        self.drew.borrow_mut().push((print, self.app.faces.print(print)));
        let faces = &self.app.faces;
        // Its original, or its small picture: with the one here nobody asks for the other (`ArtWaits.kt`).
        if !faces.has(worn) && !faces.has_sharp(worn) && !faces.failed(worn) {
            self.waiting.set(true);
        }
        let corner = self.app.builder.listed(card);
        face(canvas, (self.kit, faces), (card, corner), (self.arts, self.place), (width, height));
        if faces.sharpens(worn) {
            self.sharpens.set(true);
        }
    }
}

/// How a slide is drawn beside what is on it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Look {
    /// For whoever makes it.
    pub editing: bool,
    /// As a finished picture.
    pub finished: bool,
    /// A slide of the deck without the deck's cards.
    pub bare: bool,
    /// The element left out, its words being written in place.
    pub hidden: Option<String>,
}

/// A slide painted.
struct Kept {
    of: Arc<Presentation>,
    index: usize,
    size: (i32, i32),
    place: Place,
    look: Look,
    worn: Worn,
    picture: Picture,
}

impl Kept {
    /// Whether it is still what slide `index` of `p` looks like.
    fn is(&self, cards: &Cards<'_>, p: &Arc<Presentation>, index: usize, size: (i32, i32), look: &Look) -> bool {
        self.index == index
            && self.size == size
            && self.place == cards.place
            && self.look == *look
            && (Arc::ptr_eq(&self.of, p) || alike(&self.of, p, index))
            && self.worn.still(cards)
    }
}

/// Whether slide `index` of two is drawn alike: itself, and what of the presentation it is drawn by. A slide of the deck is told
/// by the ones before it too.
fn alike(a: &Presentation, b: &Presentation, index: usize) -> bool {
    let same = |i: usize| a.slides.get(i) == b.slides.get(i);
    let told = a.slides.get(index).is_some_and(|slide| slide.deck.is_some());
    a.theme == b.theme
        && a.theme_override == b.theme_override
        && a.webcam == b.webcam
        && a.card_media == b.card_media
        && a.style == b.style
        && a.deck == b.deck
        && if told { a.slides.len() == b.slides.len() && (0..a.slides.len()).all(same) } else { same(index) }
}

/// What is kept of slides painted, and of shows compiled.
#[derive(Default)]
pub struct Stands {
    kept: RefCell<Vec<Rc<Kept>>>,
    shows: RefCell<Vec<(Arc<Presentation>, Rc<CompiledShow>)>>,
    /// The presenter's own pictures, each by what it is of.
    held: RefCell<Vec<(Still, Worn, Picture)>>,
    /// How many pictures were painted, all told.
    paints: Cell<u64>,
}

/// A moment of a show with every build done, by what tells it from another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Still {
    /// The slide and the step, or the whole deck round them.
    pub at: (i32, i32),
    /// The whole deck.
    pub overview: bool,
    /// How large it is drawn.
    pub size: (i32, i32),
}

impl Stands {
    /// `CompiledShow(p)`, made once for each presentation as it stands.
    pub fn show(&self, p: &Arc<Presentation>) -> Rc<CompiledShow> {
        let mut shows = self.shows.borrow_mut();
        let found = shows.iter().position(|(of, _)| Arc::ptr_eq(of, p));
        let one = match found {
            Some(at) => shows.remove(at),
            None => (Arc::clone(p), Rc::new(CompiledShow::new((**p).clone()))),
        };
        let show = Rc::clone(&one.1);
        shows.push(one);
        let over = shows.len().saturating_sub(SHOWS);
        shows.drain(..over);
        show
    }

    /// How many pictures were painted so far: a page at rest paints none, however often it is laid out.
    pub fn paints(&self) -> u64 {
        self.paints.get()
    }

    /// A show begins: the presenter's pictures are of another.
    pub fn begin(&self) {
        self.held.borrow_mut().clear();
    }
}

/// Slide `index` of `p` painted at `size`.
fn painted(cards: &Cards<'_>, p: &Arc<Presentation>, index: usize, size: (i32, i32), look: &Look) -> Option<Picture> {
    let stands = &cards.present.stands;
    let mut kept = stands.kept.borrow_mut();
    if let Some(at) = kept.iter().position(|one| one.is(cards, p, index, size, look)) {
        let one = kept.remove(at);
        let picture = one.picture.clone();
        kept.push(one);
        return Some(picture);
    }
    drop(kept);
    let slide = p.slides.get(index)?;
    let show = stands.show(p);
    let at = i32::try_from(index).ok()?;
    let (zone, stage) = (show.zone(at), show.stage(at));
    let deck = if look.bare { None } else { show.deck_frame(at, false) };
    let hidden: Vec<String> = look.hidden.iter().cloned().collect();
    let moment = Moment {
        slide,
        zone: zone.as_ref(),
        stage: &stage,
        deck: deck.as_deref().filter(|_| slide.deck.is_some()),
        state: &|e| paint::at_rest(slide, e),
        hidden: &hidden,
        ground: 1.0,
        elements: 1.0,
    };
    let picture = recorded(cards, p, size, |canvas, view| {
        let view = View { editing: look.editing, finished: look.finished, ..*view };
        paint::slide(canvas, &view, &moment, (size.0 as f32, size.1 as f32));
    })?;
    if !cards.waiting.get() {
        let one = Kept {
            of: Arc::clone(p),
            index,
            size,
            place: cards.place,
            look: look.clone(),
            worn: Worn::of(cards),
            picture: picture.clone(),
        };
        let mut kept = stands.kept.borrow_mut();
        // The one it takes the place of is not asked for again.
        kept.retain(|other| {
            !(other.index == index && other.place == cards.place && other.of.id == p.id && other.size == size)
        });
        kept.push(Rc::new(one));
        let over = kept.len().saturating_sub(KEPT);
        kept.drain(..over);
    }
    Some(picture)
}

/// What `paint` paints of `p` in `size` pixels, and in `cards` whether it waits for a picture.
fn recorded(
    cards: &Cards<'_>,
    p: &Presentation,
    size: (i32, i32),
    paint: impl FnOnce(&Canvas, &View<'_>),
) -> Option<Picture> {
    let theme = themes::of_presentation(p);
    let film = |canvas: &Canvas, size: (f32, f32)| {
        if let Some((picture, mirror)) = &cards.live {
            paint::camera::film(canvas, picture, size, *mirror);
        }
    };
    let view = View {
        presentation: p,
        theme: &theme,
        faces: cards.present.faces(),
        raster: cards.kit.raster,
        shows: cards,
        editing: false,
        finished: false,
        camera: cards.live.as_ref().map(|_| &film as paint::Live<'_>),
    };
    let mut recorder = PictureRecorder::new();
    cards.waiting.set(false);
    cards.sharpens.set(false);
    cards.drew.borrow_mut().clear();
    cards.present.stands.paints.set(cards.present.stands.paints.get() + 1);
    paint(recorder.begin_recording(skia_safe::Rect::from_wh(size.0 as f32, size.1 as f32), false), &view);
    recorder.finish_recording_as_picture(None)
}

/// `picture` as a node `size` pixels wide and high; an empty one without it.
fn framed(picture: Option<Picture>, size: (i32, i32)) -> Node {
    let draw = Painter::still(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        if let Some(picture) = &picture {
            canvas.save();
            canvas.translate((bounds.x as f32, bounds.y as f32));
            canvas.draw_picture(picture, None, None);
            canvas.restore();
        }
    }));
    Node::space()
        .outside(vec![Modifier::Width(size.0), Modifier::Height(size.1), Modifier::Clip, Modifier::Draw(draw)])
        .named(DRAWN)
}

/// What an audience sees of `playing` at `time`, `size` pixels wide and high.
pub fn stage(cards: &Cards<'_>, playing: &Playing, time: i64, size: (i32, i32)) -> Node {
    let paint = |canvas: &Canvas, view: &View<'_>| {
        paint::show::stage(canvas, view, playing, time, (size.0 as f32, size.1 as f32));
    };
    framed(recorded(cards, &playing.of, size, paint), size)
}

/// A moment of `show`, `p` compiled, with its builds done, as a finished picture `size` pixels large: no empty camera panel and
/// no guides.
pub fn finished(
    cards: &Cards<'_>,
    p: &Presentation,
    show: &CompiledShow,
    at: Cursor,
    size: (i32, i32),
) -> Option<Picture> {
    let slide = p.slides.get(usize::try_from(at.slide).ok()?)?;
    let (zone, stage) = (show.zone(at.slide), show.stage(at.slide));
    let frame = show.deck_frame(at.slide, false).filter(|_| slide.deck.is_some());
    let moment = Moment {
        slide,
        zone: zone.as_ref(),
        stage: &stage,
        deck: frame.as_deref(),
        state: &|e| show.state(at, e, i64::MAX / 4),
        hidden: &[],
        ground: 1.0,
        elements: 1.0,
    };
    recorded(cards, p, size, |canvas, view| {
        let view = View { finished: true, ..*view };
        paint::slide(canvas, &view, &moment, (size.0 as f32, size.1 as f32));
    })
}

/// `picture`, `whole` pixels large, as a node `size` pixels large.
pub fn shrunk(picture: &Picture, whole: (i32, i32), size: (i32, i32)) -> Node {
    let picture = picture.clone();
    let draw = Painter::still(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        canvas.save();
        canvas.translate((bounds.x as f32, bounds.y as f32));
        canvas.scale((size.0 as f32 / whole.0 as f32, size.1 as f32 / whole.1 as f32));
        canvas.draw_picture(&picture, None, None);
        canvas.restore();
    }));
    Node::space().outside(vec![Modifier::Width(size.0), Modifier::Height(size.1), Modifier::Clip, Modifier::Draw(draw)])
}

/// The pen's strokes on a slide `size` pixels large.
pub fn strokes(playing: &Playing, size: (i32, i32)) -> Node {
    let (theme, ink) = (themes::of_presentation(&playing.of), playing.ink.clone());
    let draw = Painter::still(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        canvas.save();
        canvas.translate((bounds.x as f32, bounds.y as f32));
        paint::camera::pen(canvas, &theme, &ink, bounds.width as f32 / Presentation::WIDTH);
        canvas.restore();
    }));
    Node::space().outside(vec![Modifier::Width(size.0), Modifier::Height(size.1), Modifier::Clip, Modifier::Draw(draw)])
}

/// A moment of `playing` with its builds done, for the presenter: a slide at a step, or the whole deck.
pub fn still(cards: &Cards<'_>, playing: &Playing, still: Still) -> Node {
    let held = &cards.present.stands.held;
    if let Some((.., picture)) = held.borrow().iter().find(|(of, worn, _)| *of == still && worn.still(cards)) {
        return framed(Some(picture.clone()), still.size);
    }
    let (at, show) = (Cursor::new(still.at.0, still.at.1), &playing.show);
    let whole = Slide::new("overview");
    let slide = if still.overview { Some(&whole) } else { playing.slide_at(at.slide) };
    let picture = slide.and_then(|slide| {
        let (zone, frame) = (show.zone(at.slide), show.deck_frame(at.slide, still.overview));
        let stage = if still.overview { webcam_layout::safe() } else { show.stage(at.slide) };
        let moment = Moment {
            slide,
            zone: zone.as_ref(),
            stage: &stage,
            deck: frame.as_deref(),
            state: &|e| show.state(at, e, i64::MAX / 4),
            hidden: &[],
            ground: 1.0,
            elements: 1.0,
        };
        let (w, h) = still.size;
        recorded(cards, &playing.of, still.size, |canvas, view| {
            paint::slide(canvas, view, &moment, (w as f32, h as f32));
        })
    });
    if let Some(picture) = picture.as_ref().filter(|_| !cards.waiting.get()) {
        let mut held = held.borrow_mut();
        held.retain(|(of, ..)| *of != still);
        if held.len() >= STILLS {
            held.remove(0);
        }
        held.push((still, Worn::of(cards), picture.clone()));
    }
    framed(picture, still.size)
}

/// Slide `index` of `p` as a node `size` pixels wide and high.
pub fn node(cards: &Cards<'_>, p: &Arc<Presentation>, index: usize, size: (i32, i32), look: &Look) -> Node {
    framed(painted(cards, p, index, size, look), size)
}

/// How high a slide `width` pixels wide is.
pub fn high(width: i32) -> i32 {
    neue_kit::layout::kotlin_round(width as f32 * 9.0 / 16.0)
}

#[cfg(test)]
mod tests {
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::duel::effects::fx_ref;
    use neue_core::model::deck::Deck;
    use neue_core::present::present_model::Element;
    use neue_kit::fonts::Fonts;
    use neue_kit::tokens::{Look as Colours, tokens};

    use super::*;
    use crate::builder::BuilderState;
    use crate::faces::Faces;

    /// Without a small picture its original stands on a slide as well: the slide is kept once one is here, and painted again
    /// as a wider one comes.
    #[test]
    fn a_slide_sharpens_as_a_cards_original_is_decoded_wider() {
        let pool = fx_ref::cards();
        let id = pool[0].id.0;
        let builder = BuilderState::new(pool, Deck::default(), "", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        let present = <Presentations as crate::shell::Held>::make(&app);
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Colours::Light, false), 1.0);
        let card = Element { cards: vec![id], w: 300.0, h: 438.0, ..Element::new("e", Element::CARD) };
        let slide = Slide { elements: vec![card], ..Slide::new("s") };
        let p = Arc::new(Presentation { slides: vec![slide], ..Presentation::new("p", "") });
        let sees = |app: &App| {
            let cards = Cards::new(&kit, app, &present, Place::Canvas, &p);
            painted(&cards, &p, 0, (640, 360), &Look::default()).expect("a picture");
            (present.stands.paints(), cards.waiting.get())
        };
        assert_eq!((sees(&app), sees(&app)), ((1, true), (2, true)), "nothing of it is here");
        let decode = |width: i32| {
            skia_safe::surfaces::raster_n32_premul((width, width * 3 / 2)).map(|mut made| made.image_snapshot())
        };
        app.faces.put_sharp(id, 100, decode(100));
        assert_eq!((sees(&app), sees(&app).0), ((3, false), 3), "kept, though its small picture is not here");
        app.faces.put_sharp(id, 300, decode(300));
        assert_eq!((sees(&app).0, sees(&app).0), (4, 4));
    }
}
