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
//! - [`crash`]: the crash journal written, through the preview's own folder.
//! - [`kept`]: where a card's picture is kept in the preview's own folder.
//! - [`seed`]: the made-up studio scene put into the preview's own store, for a window with no network.

pub mod builder;
pub mod crash;
pub mod kept;
pub mod seed;

use std::time::{Duration, Instant};

use neue_core::model::card::CardId;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Placed, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::{BuilderState, Frame, page};
use neue_pages::cursor;
use neue_pages::desk::{Desk, Input, Outcome, View};
use neue_pages::faces::Faces;
use skia_safe::{Canvas, Image};

use crate::builder::{Loaded, Store};

/// Auto save (kai, 1.0.18): a changed deck is saved this long after the last change.
pub const AUTO_SAVE: Duration = Duration::from_millis(1_500);

/// How often a held press is looked at, for a hold.
pub const HOLD_TICK: Duration = Duration::from_millis(50);

/// Where a window asks for the pictures of the cards it draws.
pub trait Pictures {
    /// Whether the picture at `url` may be asked for at all. A card whose address may not be asked for has failed at
    /// once, and its face shows its name.
    fn may_ask(&self, url: &str) -> bool;

    /// The cards on screen without a picture, by passcode and address, in the order they are drawn: what waits to be
    /// fetched from now on, in place of what waited before. What arrives is handed back with [`Host::picture`].
    fn want(&mut self, cards: Vec<(i32, String)>);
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

/// The page as last laid out, for drawing and for finding what the pointer is over.
pub struct Laid {
    /// The page, placed.
    pub placed: Placed,
    /// Where its panes and the deck's cards stand.
    pub frame: Frame,
    /// The kit it was laid out with.
    pub kit: Kit,
    /// The size it was laid out at, in pixels.
    pub size: (u32, u32),
}

/// The builder hosted: its state, its pictures and its hands, the page as last laid out, and when the deck is next
/// saved.
pub struct Host {
    fonts: Fonts,
    /// The builder's state.
    pub state: BuilderState,
    /// Its cards' pictures.
    pub faces: Faces,
    /// Where the deck is saved: the preview's own library; none for a scene.
    pub store: Option<Store>,
    /// The builder's hands.
    pub desk: Desk,
    /// Where the cards' pictures are asked for; none for a scene, whose pictures are its own.
    pictures: Option<Box<dyn Pictures>>,
    /// The window, once it has a size.
    window: Option<Window>,
    /// The page as last laid out; none once something changed.
    laid: Option<Laid>,
    /// When a changed deck is next saved.
    save_at: Option<Instant>,
    /// When the host started: the hands' clock.
    started: Instant,
    /// Whether something drawn changed since the window last asked.
    redraw: bool,
    /// What the host says when something goes wrong that the window should tell.
    say: Box<dyn Fn(&str)>,
}

impl Host {
    /// The builder as `loaded` opened it, asking `pictures` for its cards' pictures, and saying what goes wrong
    /// through `say`.
    pub fn new(fonts: Fonts, loaded: Loaded, pictures: Option<Box<dyn Pictures>>, say: Box<dyn Fn(&str)>) -> Self {
        Host {
            fonts,
            state: loaded.state,
            faces: loaded.faces,
            store: loaded.store,
            desk: Desk::new(),
            pictures,
            window: None,
            laid: None,
            save_at: None,
            started: Instant::now(),
            redraw: true,
            say,
        }
    }

    /// The window is now `width` × `height` pixels at `density`: the page is laid out again when either changed.
    pub fn set_window(&mut self, width: u32, height: u32, density: f32) {
        let window = Window { width, height, density };
        if self.window != Some(window) {
            self.window = Some(window);
            self.invalidate();
        }
    }

    /// The window, once it has a size.
    pub fn window(&self) -> Option<Window> {
        self.window
    }

    /// Something drawn changed: the page is laid out again before it is next drawn or hit.
    pub fn invalidate(&mut self) {
        self.laid = None;
        self.redraw = true;
    }

    /// Whether something drawn changed since this was last asked: the window draws a frame when it did.
    pub fn take_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraw)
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
            let kit = Kit::new(self.fonts.clone(), *tokens().colors(Look::Light, false), window.density);
            let (width, height) = (window.width as i32, window.height as i32);
            let mut placed =
                measure(&page(&kit, &self.state, &self.faces, width, height), Constraints::fixed(width, height));
            // A card with no address to ask is a failed picture at once; drawn again, it shows its name.
            if self.ask_pictures() {
                placed =
                    measure(&page(&kit, &self.state, &self.faces, width, height), Constraints::fixed(width, height));
                self.faces.settle();
            }
            let frame = Frame::of(&self.state, width, height, window.density);
            self.laid = Some(Laid { placed, frame, kit, size: (window.width, window.height) });
        }
        self.laid.as_ref()
    }

    /// The page as last laid out, if it is.
    pub fn laid(&self) -> Option<&Laid> {
        self.laid.as_ref()
    }

    /// The pictures of the cards just drawn that are not here, asked for in the order they were drawn, in place of
    /// what was asked before; whether a card drawn has no address to ask, and so failed now.
    fn ask_pictures(&mut self) -> bool {
        let drawn = self.faces.settle();
        let Some(pictures) = &mut self.pictures else { return false };
        let mut wanted = Vec::new();
        let mut failed = false;
        for passcode in drawn {
            if self.faces.has(passcode) || self.faces.failed(passcode) {
                continue;
            }
            // `card.imageUrlSmall ?: card.imageUrl` (`NeueCard.kt:399`); none, or one the preview may not ask, fails.
            let card = self.state.cards.by_id(CardId(passcode));
            match card.and_then(|c| c.image_url_small.as_ref().or(c.image_url.as_ref())) {
                Some(url) if pictures.may_ask(url) => wanted.push((passcode, url.clone())),
                _ => {
                    self.faces.fail(passcode);
                    failed = true;
                }
            }
        }
        pictures.want(wanted);
        failed
    }

    /// A card's picture arrived, or (`None`) could not be had: the page is laid out again with it.
    pub fn picture(&mut self, passcode: i32, image: Option<Image>) {
        match image {
            Some(image) => self.faces.put(passcode, image),
            None => self.faces.fail(passcode),
        }
        self.invalidate();
    }

    /// The page painted on `canvas`, as last laid out: its paper, the page, and the cursor's caption over everything.
    /// Nothing while it is not laid out.
    pub fn paint(&mut self, canvas: &Canvas) {
        let Some(laid) = &mut self.laid else { return };
        neue_kit::grounds::page(canvas, laid.kit.colors.paper);
        laid.placed.paint(canvas);
        // The cursor's caption over everything; the triangle is the system's own pointer.
        if let Some(caption) = &self.desk.caption {
            cursor::draw_caption(canvas, &laid.kit, caption, (laid.size.0 as i32, laid.size.1 as i32));
        }
    }

    /// One input to the builder's hands, against the page as it is drawn; then the page laid out again if it changed,
    /// and the deck's save put off until the edits stop.
    pub fn dispatch(&mut self, input: Input<'_>) -> Outcome {
        let time = self.now();
        if self.lay_out().is_none() {
            return Outcome::default();
        }
        let Some(laid) = &self.laid else { return Outcome::default() };
        let outcome =
            self.desk.dispatch(&mut self.state, &View { page: &laid.placed, frame: &laid.frame }, input, time);
        if outcome.redraw {
            self.invalidate();
            // The card under a pointer that did not move, once the page is laid out again.
            if self.lay_out().is_some()
                && let Some(laid) = &self.laid
                && self.desk.settle(&mut self.state, &View { page: &laid.placed, frame: &laid.frame })
            {
                self.invalidate();
            }
        }
        self.edited(outcome);
        outcome
    }

    /// After an input the window ran itself on the builder's state: the save put off as an edit puts it off, and the
    /// deck saved at once when asked.
    pub fn edited(&mut self, outcome: Outcome) {
        if outcome.edited && self.store.is_some() && self.state.prefs.auto_save {
            self.save_at = Some(Instant::now() + AUTO_SAVE);
        }
        if outcome.save {
            self.save();
        }
    }

    /// Time passed: a press held still is looked at for a hold, and a save that is owed is made. When the window should
    /// look again, if it should.
    pub fn tick(&mut self) -> Option<Instant> {
        if self.desk.pressing() {
            self.dispatch(Input::Tick);
        }
        if self.save_at.is_some_and(|at| Instant::now() >= at) {
            self.save();
        }
        // Asleep until something happens, but for a press held for a hold or a save that is owed.
        let tick = self.desk.pressing().then(|| Instant::now() + HOLD_TICK);
        tick.into_iter().chain(self.save_at).min()
    }

    /// The deck saved to the preview's own library, when it has changed: never a scene's, and never an empty deck that
    /// was never saved, or starting afresh would put an empty one in the library.
    pub fn save(&mut self) {
        self.save_at = None;
        let Some(store) = &self.store else { return };
        if !self.state.dirty || (self.state.deck_id.is_none() && self.state.deck.total_cards() == 0) {
            return;
        }
        match store.save(&mut self.state) {
            Ok(()) => self.invalidate(),
            Err(why) => (self.say)(&format!("the deck was not saved: {why}")),
        }
    }
}
