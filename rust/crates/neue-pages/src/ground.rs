//! What the window stands on (`NeueApp.kt`'s `MaterialGround`): a flat look's paper, or Material's ground, whose picture is
//! `neue_core`'s tile and is drawn by the kit.
//!
//! The ground moves fifteen steps a second while somebody is there and nothing of theirs moves over it (`Ambient`,
//! `GroundRest`), answers the pointer or a phone's tilt, and on a machine that is slow at it takes fewer steps and then larger
//! pixels (`MATERIAL.md` §4.4, §5, §6). At rest it holds the last of them, and asks for nothing. With *Motion* off it is its
//! first step alone, drawn again when a menu is held over it or a dialog recedes it.
//!
//! A step is every pixel of the window made anew, twenty milliseconds of a large one, so where a window has given it a thread
//! ([`WindowGround::on_a_thread`]) the tile goes there and comes back with its picture; meanwhile the last one stands.

use std::sync::mpsc::{Sender, channel};
use std::time::Instant;

use neue_core::look::material::cadence::{MaterialCadence, MaterialLadder, PERIOD, awake_dt, ground_dt};
use neue_core::look::material::tile::{Hold, MaterialTile, Window};
use neue_core::stored::generated::MaterialSettings;
use neue_kit::grounds::{self, Tile};
use neue_kit::kit::Kit;
use neue_kit::layout::{Placed, Rect};
use neue_kit::part::Stands;
use skia_safe::{AlphaType, Bitmap, Canvas, ColorType, IRect, ImageInfo};

use crate::shell::Waker;
use crate::work::{Came, Work};

/// The most rects the ground is held in: `MaterialGroundState` holds the first two placed.
const HELD: usize = 2;

/// The pointer's places kept between two steps (`RING`).
const KEPT: usize = 64;

/// The window's ground, kept from one frame to the next.
#[derive(Default)]
pub struct WindowGround {
    material: Option<Material>,
    /// What wakes the window, where the steps are taken on a thread of their own; and that thread, once it was begun.
    waker: Option<Waker>,
    thread: Option<Thread>,
    /// The page as it was last painted; none while that is not known.
    painted: Option<Painted>,
}

/// A page as it was painted: where all of it stood, and on which picture of Material's.
struct Painted {
    stands: Stands,
    tile: Option<u32>,
    size: (i32, i32),
}

/// The thread the steps are taken on: what it is sent, and what comes back.
struct Thread {
    orders: Sender<(Tiles, Order)>,
    done: Work<Tiles>,
}

/// One place of the pointer in the window, in dp, or none for having left it; where that is across it, and when.
#[derive(Debug, Clone, Copy)]
struct Sample {
    at: Option<(f64, f64)>,
    across: (f64, f64),
    /// In milliseconds of the ground's own time.
    now: f64,
}

/// What stands on the ground: the rects menus are held in, and whether a dialog recedes it.
#[derive(Debug, Clone, Default, PartialEq)]
struct Standing {
    holds: Vec<Hold>,
    veiled: bool,
}

/// One step to be taken: how many of the cadence's it spans, when, and what came since the last.
struct Order {
    span: f64,
    now: f64,
    wall: i64,
    samples: Vec<Sample>,
    tilt: Option<(f64, f64)>,
    standing: Standing,
}

/// The tile at its own pixel, and at twice that once the ladder came to its last rung.
struct Tiles {
    fine: MaterialTile,
    coarse: Option<MaterialTile>,
    /// Whether the coarse one is what moves.
    on_coarse: bool,
    settings: MaterialSettings,
    ladder: MaterialLadder,
    /// How many times what a step costs here it is taken to cost: 1, but where a test wants a slow machine.
    cost: i64,
}

/// Material's ground for one window.
struct Material {
    window: Window,
    settings: MaterialSettings,
    /// None while a step is being taken on the thread.
    tiles: Option<Tiles>,
    standing: Standing,
    /// What stood on the picture as it was made.
    drawn: Standing,
    density: f32,
    picture: Option<Tile>,
    cadence: MaterialCadence,
    /// Whether it has moved yet.
    begun: bool,
    /// The steps not taken yet, on a rung that takes fewer.
    owed: f64,
    /// Every how many-th step is taken, and the rung that says so.
    every: i32,
    rung: i32,
    samples: Vec<Sample>,
    tilt: Option<(f64, f64)>,
    /// The moment it last stepped at, in milliseconds of its own time.
    now: f64,
}

impl WindowGround {
    /// The steps taken on a thread from here on, which wakes the window with `waker` when one is done.
    pub fn on_a_thread(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// The window drawn: its ground, Material's by its `settings` where that is the look and `kit`'s paper where there are
    /// none, and `placed` over it; `size` device pixels in all.
    pub fn paint(
        &mut self,
        canvas: &Canvas,
        kit: &Kit,
        settings: Option<&MaterialSettings>,
        size: (i32, i32),
        placed: &mut Placed,
    ) {
        self.painted = None;
        self.stands(kit, settings, size, placed);
        let tile = self.material.as_ref().and_then(|made| made.picture.as_ref());
        grounds::page(canvas, kit.colors.paper, tile);
        placed.paint_on(canvas, tile);
    }

    /// Where the window, drawn as [`Self::paint`] would draw it now, is another than it was last painted, and what it is now kept for
    /// the next time that is asked; none where all of it may be. `was` is the page that was painted then, `placed` itself where it is
    /// that; none where it is not known.
    pub fn changed(
        &mut self,
        kit: &Kit,
        settings: Option<&MaterialSettings>,
        size: (i32, i32),
        (placed, was): (&Placed, Option<&Placed>),
    ) -> Option<Vec<IRect>> {
        self.stands(kit, settings, size, placed);
        let tile = self.material.as_ref().and_then(|made| made.picture.as_ref());
        let before = self.painted.take();
        let stands = placed.stands_drawn(size, tile)?;
        let now = Painted { stands, tile: tile.map(|tile| tile.image.unique_id()), size };
        let boxes = before.filter(|before| before.tile == now.tile && before.size == now.size).zip(was).and_then(
            |(before, was)| {
                if std::ptr::eq(was, placed) {
                    now.stands.changed(&before.stands)
                } else {
                    Some(now.stands.changed_from(placed, (was, &before.stands)))
                }
            },
        );
        self.painted = Some(now);
        boxes
    }

    /// Whether the page that was last asked how it stands could say.
    pub fn is_told(&self) -> bool {
        self.painted.is_some()
    }

    /// `boxes` of the window drawn, and whatever else that takes outside them, as [`Self::changed`] just found it to stand. Whether it
    /// did: nothing is drawn where that is not known.
    pub fn paint_in(&mut self, canvas: &Canvas, kit: &Kit, placed: &mut Placed, boxes: &[IRect]) -> bool {
        let Some(painted) = &self.painted else { return false };
        let tile = self.material.as_ref().and_then(|made| made.picture.as_ref());
        for one in boxes {
            let saved = canvas.save();
            canvas.clip_rect(skia_safe::Rect::from(*one), None, false);
            grounds::page(canvas, kit.colors.paper, tile);
            canvas.restore_to_count(saved);
        }
        placed.paint_in(canvas, tile, (&painted.stands, boxes));
        true
    }

    /// All of the window drawn, as [`Self::changed`] just found it to stand.
    pub fn paint_again(&mut self, canvas: &Canvas, kit: &Kit, placed: &mut Placed) {
        let tile = self.material.as_ref().and_then(|made| made.picture.as_ref());
        grounds::page(canvas, kit.colors.paper, tile);
        match &self.painted {
            Some(painted) => placed.paint_as(canvas, tile, &painted.stands),
            None => placed.paint_on(canvas, tile),
        }
    }

    /// What the window is drawn on made ready: Material's by its `settings`, or none.
    fn stands(&mut self, kit: &Kit, settings: Option<&MaterialSettings>, size: (i32, i32), placed: &Placed) {
        let window = Window::of(size.0, size.1, f64::from(kit.density));
        let was = self.material.take();
        self.material = settings.map(|settings| match was {
            Some(made) if made.window == window && made.settings == *settings => made,
            _ => {
                // What the thread was at is another window's: its end is not waited for.
                self.thread = None;
                Material::new(window, settings.clone())
            }
        });
        if let Some(made) = &mut self.material {
            made.held(placed.stands(), kit.density);
        }
    }

    /// The pointer is at `at` in the window, in pixels, or has left it, at `wall` nanoseconds: the ground parts for it, its wake
    /// follows it and its light is on it, from the next step.
    pub fn points(&mut self, at: Option<(f32, f32)>, wall: i64) {
        let Some(made) = &mut self.material else { return };
        let window = made.window;
        let dp = |pixels: f32| f64::from(pixels) / window.k;
        let across = |at: f64, of: f64| if of > 0.0 { at / of * 2.0 - 1.0 } else { 0.0 };
        let at = at.map(|(x, y)| (dp(x), dp(y)));
        let (x, y) = at.unwrap_or_default();
        if made.samples.len() == KEPT {
            made.samples.remove(0);
        }
        // One that came while it rests is the first moment after.
        let now = made.cadence.now_ms_at(wall);
        made.samples.push(Sample { at, across: (across(x, window.w), across(y, window.h)), now });
    }

    /// How a phone is tipped, -1 to 1 each way, which its ground parts for in the pointer's place; or none where nothing says.
    pub fn tips(&mut self, tilt: Option<(f32, f32)>) {
        if let Some(made) = &mut self.material {
            made.tilt = tilt.map(|(x, y)| (f64::from(x), f64::from(y)));
        }
    }

    /// When the next step is due at `wall` nanoseconds, in as many more; none while the ground does not `move`, or is paper.
    pub fn due(&self, wall: i64, moves: bool) -> Option<i64> {
        let made = self.material.as_ref().filter(|made| made.picture.is_some())?;
        if made.tiles.is_none() {
            // The thread wakes the window; a window that cannot be woken looks for itself. A tile that died with it is still.
            return self.thread.as_ref().map(|_| PERIOD);
        }
        // What begins to move, or comes to rest, is told so at once.
        if made.cadence.resting() == moves { Some(0) } else { made.cadence.due_in(wall) }
    }

    /// A tick at `wall`: what the thread made shown, and the step that is due begun, while it `moves`. Whether the window is to
    /// be painted again.
    pub fn tick(&mut self, wall: i64, moves: bool) -> bool {
        let Some(made) = self.material.as_mut().filter(|made| made.picture.is_some()) else { return false };
        let mut shown = false;
        while let Some(thread) = &self.thread {
            match thread.done.next() {
                Some(Came::Found(stepped)) => {
                    made.shows(stepped);
                    shown = true;
                }
                // The tile went with the thread: the ground holds its last frame, and is made anew with the next window.
                Some(Came::Died(_) | Came::Over) => self.thread = None,
                None => break,
            }
        }
        let Some((tiles, order)) = made.tick(wall, moves, &mut shown) else { return shown };
        if self.thread.is_none()
            && let Some(waker) = &self.waker
        {
            let (orders, asked) = channel::<(Tiles, Order)>();
            let steps = Work::begin("ground", waker.clone(), move |_, tell| {
                while let Ok((mut tiles, order)) = asked.recv() {
                    tiles.step(order);
                    tell.say(tiles);
                }
            });
            self.thread = steps.ok().map(|done| Thread { orders, done });
        }
        let kept = match &self.thread {
            Some(thread) => thread.orders.send((tiles, order)).err().map(|back| back.0),
            None => Some((tiles, order)),
        };
        if let Some((mut tiles, order)) = kept {
            tiles.step(order);
            made.shows(tiles);
            shown = true;
        }
        shown
    }

    /// The same ground on a machine `times` as slow at a step.
    #[doc(hidden)]
    pub fn slower(&mut self, times: i64) {
        if let Some(tiles) = self.material.as_mut().and_then(|made| made.tiles.as_mut()) {
            tiles.cost = times;
        }
    }

    /// Which rung of the ladder it is on, 1 to 4; none where it is paper.
    pub fn rung(&self) -> Option<i32> {
        self.material.as_ref().map(|made| made.rung)
    }
}

impl Tiles {
    /// The tile that is drawn now.
    fn tile(&mut self) -> &mut MaterialTile {
        if self.on_coarse { self.coarse.as_mut().unwrap_or(&mut self.fine) } else { &mut self.fine }
    }

    fn stands(&mut self, standing: &Standing) {
        let tile = self.tile();
        tile.set_holds(&standing.holds);
        if standing.veiled != tile.receded() {
            tile.set_recede(standing.veiled);
        }
    }

    /// The tile where it is, no time passing, with what is held on it and the veil as they are now.
    fn stand(&mut self, standing: &Standing, now: f64) {
        self.stands(standing);
        self.tile().step(0.0, now);
    }

    /// Which of the two pixels moves from here on, the ground passed to it whole.
    fn at_pixel(&mut self, coarse: bool) {
        if self.on_coarse == coarse {
            return;
        }
        if coarse {
            let window = self.fine.window();
            let twice = MaterialSettings { pixel: self.settings.pixel * 2.0, ..self.settings.clone() };
            let made = self.coarse.get_or_insert_with(|| MaterialTile::new(window, twice, Vec::new(), false));
            made.take_after(&self.fine);
        } else if let Some(made) = &self.coarse {
            self.fine.take_after(made);
        }
        self.on_coarse = coarse;
    }

    /// The step `order` says: the pointer's places since the last, the ease and the ground's time.
    fn step(&mut self, order: Order) {
        let began = Instant::now();
        self.at_pixel(self.ladder.coarse());
        self.stands(&order.standing);
        let settings = self.settings.clone();
        let tile = self.tile();
        for s in order.samples {
            match s.at {
                Some(at) => tile.pointer(at, true, order.tilt.unwrap_or(s.across), s.now),
                None => tile.leave(),
            }
        }
        if let Some(tilt) = order.tilt {
            tile.tilt(tilt);
        }
        tile.ease(awake_dt(order.span), order.now);
        tile.step(ground_dt(&settings, tile.rate(), order.span), order.now);
        let drawn = tile.tile.len();
        // As it would have cost at its own pixel, so the last rung's cheaper steps never lift the ground off it.
        let cost = i64::try_from(began.elapsed().as_nanos()).unwrap_or(i64::MAX);
        let whole = i64::try_from(self.fine.tile.len() / drawn.max(1)).unwrap_or(1).max(1);
        self.ladder.record(cost.saturating_mul(whole).saturating_mul(self.cost), order.wall);
    }
}

impl Material {
    fn new(window: Window, settings: MaterialSettings) -> Self {
        let mut cadence = MaterialCadence::default();
        cadence.start(0);
        cadence.rest(0);
        let tiles = Tiles {
            fine: MaterialTile::new(window, settings.clone(), Vec::new(), false),
            coarse: None,
            on_coarse: false,
            settings: settings.clone(),
            ladder: MaterialLadder::begun(0),
            cost: 1,
        };
        Material {
            window,
            settings,
            tiles: Some(tiles),
            standing: Standing::default(),
            drawn: Standing::default(),
            density: 1.0,
            picture: None,
            cadence,
            begun: false,
            owed: 0.0,
            every: 1,
            rung: 1,
            samples: Vec::new(),
            tilt: None,
            now: 0.0,
        }
    }

    /// Its picture with `held` rects and a veil over it or none, drawn again at the same moment only when either changed; one
    /// that is being stepped has them in its next.
    fn held(&mut self, (held, veiled): (Vec<Rect>, bool), density: f32) {
        let dp = |pixels: i32| f64::from(pixels) / self.window.k;
        let holds = held.into_iter().take(HELD);
        let holds = holds.map(|r| Hold { x: dp(r.x), y: dp(r.y), w: dp(r.width), h: dp(r.height) });
        self.standing = Standing { holds: holds.collect(), veiled };
        self.density = density;
        if self.picture.is_none() || self.standing != self.drawn {
            self.stand();
        }
    }

    /// Its picture made again where it stands. Whether it could be.
    fn stand(&mut self) -> bool {
        let Some(tiles) = &mut self.tiles else { return false };
        tiles.stand(&self.standing, self.now);
        self.drawn = self.standing.clone();
        self.pictures();
        true
    }

    /// Its picture as the tile now is, in Skia's own order, as Kotlin writes it: drawing it is then a copy, and a veil of it is
    /// blended as Kotlin's. Written once and where Skia reads it: it is eight megabytes at 1920 by 1080, and a page of memory
    /// touched for the first time costs more than what is written in it.
    fn pictures(&mut self) {
        let Some(tiles) = &mut self.tiles else { return };
        let tile = tiles.tile();
        let size = (tile.cols as i32, tile.rows as i32);
        let mut bitmap = Bitmap::new();
        self.picture = None;
        if !bitmap.try_alloc_pixels_info(&ImageInfo::new(size, ColorType::N32, AlphaType::Opaque, None), None) {
            return;
        }
        let Some(out) = bitmap.peek_pixels().and_then(|mut pixels| pixels.bytes_mut()) else { return };
        let swapped = ColorType::N32 == ColorType::BGRA8888;
        // A word at a time, its red and blue changed places in it: a byte at a time was a fifth of what a frame cost.
        for (to, word) in out.chunks_exact_mut(4).zip(&tile.tile) {
            let word = if swapped { word & 0xFF00_FF00 | word >> 16 & 0xFF | (word & 0xFF) << 16 } else { *word };
            to.copy_from_slice(&word.to_le_bytes());
        }
        // Shared by its picture and not copied, once nothing can write to it.
        bitmap.set_immutable();
        self.picture = Some(Tile { image: bitmap.as_image(), pixel: tile.pp, density: self.density });
    }

    /// A step that was taken, shown.
    fn shows(&mut self, tiles: Tiles) {
        (self.every, self.rung) = (tiles.ladder.every(), tiles.ladder.rung);
        self.tiles = Some(tiles);
        self.pictures();
    }

    /// Whether the ground is to rest, or a step of it is due: that step, and the tiles to take it with. What is drawn again where
    /// it stands is `shown`.
    fn tick(&mut self, wall: i64, moves: bool, shown: &mut bool) -> Option<(Tiles, Order)> {
        if !moves {
            self.cadence.rest(wall);
            // What is held still is always the ground at its own pixel, and with what stands on it now.
            if let Some(tiles) = self.tiles.as_mut().filter(|tiles| tiles.on_coarse) {
                tiles.at_pixel(false);
                *shown |= self.stand();
            } else if self.standing != self.drawn {
                *shown |= self.stand();
            }
            return None;
        }
        if self.cadence.resting() {
            self.cadence.wake(wall);
            if !std::mem::replace(&mut self.begun, true)
                && let Some(tiles) = &mut self.tiles
            {
                tiles.ladder = MaterialLadder::begun(wall);
            }
        }
        // A step under way: the next is taken once it is back.
        self.tiles.as_ref()?;
        self.owed += self.cadence.take(wall)?;
        if self.owed < f64::from(self.every) {
            return None;
        }
        let span = std::mem::take(&mut self.owed).min(4.0);
        self.now = self.cadence.now_ms(wall);
        self.drawn = self.standing.clone();
        let samples = std::mem::take(&mut self.samples);
        let (now, tilt, standing) = (self.now, self.tilt, self.standing.clone());
        self.tiles.take().map(|tiles| (tiles, Order { span, now, wall, samples, tilt, standing }))
    }
}
