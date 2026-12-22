//! What the window stands on (`NeueApp.kt`'s `MaterialGround`): a flat look's paper, or Material's ground, whose picture is
//! `neue_core`'s tile and is drawn by the kit.
//!
//! The ground is still, as Kotlin's is with Settings' motion off or with a window at rest: its first step, and that moment
//! drawn again when a menu is held over it or a dialog recedes it. Its motion, fifteen steps a second on a thread or a
//! shader of its own, waits for the slice that owns the window's frames.

use neue_core::look::material::tile::{Hold, MaterialTile, Window};
use neue_core::stored::generated::MaterialSettings;
use neue_kit::grounds::{self, Tile};
use neue_kit::kit::Kit;
use neue_kit::layout::{Placed, Rect};
use skia_safe::{AlphaType, Canvas, ColorType, Data, ImageInfo, images};

/// The most rects the ground is held in: `MaterialGroundState` holds the first two placed.
const HELD: usize = 2;

/// The window's ground, kept from one frame to the next.
#[derive(Debug, Default)]
pub struct WindowGround(Option<Material>);

/// Material's ground for one window.
#[derive(Debug)]
struct Material {
    window: Window,
    settings: MaterialSettings,
    tile: MaterialTile,
    holds: Vec<Hold>,
    picture: Option<Tile>,
}

impl WindowGround {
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
        let window = Window::of(size.0, size.1, f64::from(kit.density));
        self.0 = settings.map(|settings| match self.0.take() {
            Some(made) if made.window == window && made.settings == *settings => made,
            _ => Material::new(window, settings.clone()),
        });
        let tile = self.0.as_mut().and_then(|made| made.still(placed.stands(), kit.density));
        grounds::page(canvas, kit.colors.paper, tile);
        placed.paint_on(canvas, tile);
    }
}

impl Material {
    fn new(window: Window, settings: MaterialSettings) -> Self {
        let tile = MaterialTile::new(window, settings.clone(), Vec::new(), false);
        Material { window, settings, tile, holds: Vec::new(), picture: None }
    }

    /// Its picture with `held` rects and a veil over it or none, drawn again only when either changed.
    fn still(&mut self, (held, veiled): (Vec<Rect>, bool), density: f32) -> Option<&Tile> {
        let dp = |pixels: i32| f64::from(pixels) / self.window.k;
        let holds: Vec<Hold> = held
            .into_iter()
            .take(HELD)
            .map(|r| Hold { x: dp(r.x), y: dp(r.y), w: dp(r.width), h: dp(r.height) })
            .collect();
        if self.picture.is_none() || holds != self.holds || veiled != self.tile.receded() {
            self.tile.set_holds(&holds);
            if veiled != self.tile.receded() {
                self.tile.set_recede(veiled);
            }
            self.holds = holds;
            // In Skia's own order, as Kotlin writes it: drawing it is then a copy, and a veil of it is blended as Kotlin's.
            let swapped = ColorType::N32 == ColorType::BGRA8888;
            let order = |[r, g, b, a]: [u8; 4]| if swapped { [b, g, r, a] } else { [r, g, b, a] };
            let pixels: Vec<u8> = self.tile.step(0.0, 0.0).iter().flat_map(|word| order(word.to_le_bytes())).collect();
            let size = (self.tile.cols as i32, self.tile.rows as i32);
            let info = ImageInfo::new(size, ColorType::N32, AlphaType::Opaque, None);
            let image = images::raster_from_data(&info, Data::new_copy(&pixels), info.min_row_bytes());
            self.picture = image.map(|image| Tile { image, pixel: self.tile.pp, density });
        }
        self.picture.as_ref()
    }
}
