//! A slide standing on a page: painted once into a picture of its own, at the size it stands at, and kept while nothing of it
//! changes. A list of slides then costs what its pictures do, and an edit paints only the slide it was made on.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::model::card::{Card, CardId};
use neue_core::present::play::present_show::CompiledShow;
use neue_core::present::present_model::Presentation;
use neue_core::present::themes;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Modifier, Node, Painter, Rect, measure};
use skia_safe::{Canvas, Image, Picture, PictureRecorder};

use super::holder::Presentations;
use super::paint::{self, Moment, Shows, View};
use crate::faces::{self, Shown, Slot};
use crate::shell::App;

/// How many pictures and compiled shows are kept, the latest asked for.
const KEPT: usize = 96;
const SHOWS: usize = 24;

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
}

impl<'a> Cards<'a> {
    /// For the slides of `p`, nothing asked for yet.
    pub fn new(kit: &'a Kit, app: &'a App, present: &'a Presentations, place: Place, p: &'a Presentation) -> Self {
        let arts = p.deck.as_ref().map_or(&[][..], |deck| &deck.arts.0);
        Cards { kit, app, present, place, arts, waiting: Cell::new(false) }
    }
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
        // A printing by its passcode; one of the person's own pictures is theirs to choose, and is worn as they have it now.
        let printed = self.arts.iter().find(|(of, choice)| *of == id && *choice > 0).map(|(_, choice)| *choice);
        let chosen = printed.map(|print| Card { id: CardId(print), ..card.clone() });
        let (card, id) = chosen.as_ref().map_or((card, id), |card| (card, card.id.0));
        let worn = self.app.faces.worn(id);
        if !self.app.faces.has(worn) && !self.app.faces.failed(worn) {
            self.waiting.set(true);
        }
        let slot = Slot::Slide(self.place as u8, id);
        let face = faces::face(self.kit, &self.app.faces, slot, card, width, height, Shown::default());
        measure(&face, Constraints::fixed(width, height)).paint(canvas);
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
    picture: Picture,
}

impl Kept {
    /// Whether it is still what slide `index` of `p` looks like.
    fn is(&self, p: &Arc<Presentation>, index: usize, size: (i32, i32), place: Place, look: &Look) -> bool {
        self.index == index
            && self.size == size
            && self.place == place
            && self.look == *look
            && (Arc::ptr_eq(&self.of, p) || alike(&self.of, p, index))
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

    /// The faces changed for every card: nothing painted is right any more.
    pub fn forget(&self) {
        self.kept.borrow_mut().clear();
    }
}

/// Slide `index` of `p` painted at `size`.
fn painted(cards: &Cards<'_>, p: &Arc<Presentation>, index: usize, size: (i32, i32), look: &Look) -> Option<Picture> {
    let stands = &cards.present.stands;
    let mut kept = stands.kept.borrow_mut();
    if let Some(at) = kept.iter().position(|one| one.is(p, index, size, cards.place, look)) {
        let one = kept.remove(at);
        let picture = one.picture.clone();
        kept.push(one);
        return Some(picture);
    }
    drop(kept);
    let slide = p.slides.get(index)?;
    let show = stands.show(p);
    let at = i32::try_from(index).ok()?;
    let theme = themes::of_presentation(p);
    let view = View {
        presentation: p,
        theme: &theme,
        faces: cards.present.faces(),
        raster: cards.kit.raster,
        shows: cards,
        editing: look.editing,
        finished: look.finished,
        camera: None,
    };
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
    let (w, h) = (size.0 as f32, size.1 as f32);
    let mut recorder = PictureRecorder::new();
    cards.waiting.set(false);
    paint::slide(recorder.begin_recording(skia_safe::Rect::from_wh(w, h), false), &view, &moment, (w, h));
    let picture = recorder.finish_recording_as_picture(None)?;
    if !cards.waiting.get() {
        let one =
            Kept { of: Arc::clone(p), index, size, place: cards.place, look: look.clone(), picture: picture.clone() };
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

/// Slide `index` of `p` as a node `size` pixels wide and high.
pub fn node(cards: &Cards<'_>, p: &Arc<Presentation>, index: usize, size: (i32, i32), look: &Look) -> Node {
    let picture = painted(cards, p, index, size, look);
    let draw = Painter(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        if let Some(picture) = &picture {
            canvas.save();
            canvas.translate((bounds.x as f32, bounds.y as f32));
            canvas.draw_picture(picture, None, None);
            canvas.restore();
        }
    }));
    Node::space().outside(vec![Modifier::Width(size.0), Modifier::Height(size.1), Modifier::Clip, Modifier::Draw(draw)])
}

/// How high a slide `width` pixels wide is.
pub fn high(width: i32) -> i32 {
    neue_kit::layout::kotlin_round(width as f32 * 9.0 / 16.0)
}
