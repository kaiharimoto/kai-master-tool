//! Chessy's pictures (`ChessyAssets`): her pack and every layer, face and mouth part it names, read from the folder Kotlin
//! keeps them in and copied nowhere. They are decoded off the window's thread, since seventy-odd of them would hold the first
//! frame she shows.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Cursor;
use std::rc::Rc;

use neue_core::ai::chessy::chessy_pack::{ChessyPack, ChessyParts, Pic};
use skia_safe::{
    AlphaType, ColorType, Data, FilterMode, Image, ImageInfo, MipmapMode, Paint, SamplingOptions, TileMode, images,
};

use super::mesh::Mesh;
use crate::shell::Waker;
use crate::work::{Came, Work};

macro_rules! kept {
    ($($name:literal,)+) => {
        &[$(($name, include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../app/neue/src/commonMain/composeResources/files/chessy/",
            $name
        )))),+]
    };
}

/// Every picture, by its file's name.
pub(super) const FILES: &[(&str, &[u8])] = kept![
    "brow-fangs-l.webp",
    "brow-fangs-r.webp",
    "brow-grin-l.webp",
    "brow-grin-r.webp",
    "brow-tongue-l.webp",
    "brow-tongue-r.webp",
    "brows-fangs.webp",
    "brows-grin.webp",
    "brows-tongue.webp",
    "eye-fangs-l.webp",
    "eye-fangs-r.webp",
    "eye-tongue-l.webp",
    "eye-tongue-r.webp",
    "features-fangs.webp",
    "features-grin.webp",
    "features-tongue.webp",
    "frown.webp",
    "halflid-sly-l-bed.webp",
    "halflid-sly-l-lash.webp",
    "halflid-sly-l-pupil.webp",
    "halflid-sly-l-skin.webp",
    "halflid-sly-r-bed.webp",
    "halflid-sly-r-lash.webp",
    "halflid-sly-r-pupil.webp",
    "halflid-sly-r-skin.webp",
    "halflid-wide-l-bed.webp",
    "halflid-wide-l-lash.webp",
    "halflid-wide-l-pupil.webp",
    "halflid-wide-l-skin.webp",
    "halflid-wide-r-bed.webp",
    "halflid-wide-r-lash.webp",
    "halflid-wide-r-pupil.webp",
    "halflid-wide-r-skin.webp",
    "layer-back.webp",
    "layer-bell.webp",
    "layer-bow-lo.webp",
    "layer-bow-up.webp",
    "layer-ear-l.webp",
    "layer-ear-r.webp",
    "layer-face.webp",
    "layer-front.webp",
    "layer-lock-l.webp",
    "layer-lock-r.webp",
    "layer-neck.webp",
    "layer-side-l.webp",
    "layer-side-r.webp",
    "lid-fangs-l.webp",
    "lid-fangs-r.webp",
    "lid-grin-l.webp",
    "lid-grin-r.webp",
    "mouth-fangs.webp",
    "mouth-tongue.webp",
    "part-blink.webp",
    "part-blinkBy-fangs.webp",
    "part-blinkBy-grin.webp",
    "part-cline.webp",
    "part-closed.webp",
    "part-closedBy-fangs.webp",
    "part-closedBy-grin.webp",
    "part-closedBy-tongue.webp",
    "part-openBy-fangs.webp",
    "part-openBy-grin.webp",
    "part-openBy-tongue.webp",
    "part-talk0.webp",
    "part-talk1.webp",
    "part-talk2.webp",
    "part-talk3.webp",
    "part-talk4.webp",
    "part-talk5.webp",
    "rim-back.webp",
    "rim-ear-l.webp",
    "rim-ear-r.webp",
    "rim-face.webp",
    "rim-front.webp",
    "rim-lock-l.webp",
    "rim-lock-r.webp",
    "rim-neck.webp",
    "tongue-tongue.webp",
];

const PACK: &str = include_str!("../../../../../app/neue/src/commonMain/composeResources/files/chessy/chessy.json");
const PARTS: &str = include_str!("../../../../../app/neue/src/commonMain/composeResources/files/chessy/moods.json");

/// A picture's points, red, green, blue and how much there is of it, the first three already of that much.
type Points = (u32, u32, Vec<u8>);

/// A WebP picture's points; none where it does not read.
fn points(file: &[u8]) -> Option<Points> {
    let mut read = image_webp::WebPDecoder::new(Cursor::new(file)).ok()?;
    let (width, height) = read.dimensions();
    let mut raw = vec![0; read.output_buffer_size()?];
    read.read_image(&mut raw).ok()?;
    let mut out = Vec::with_capacity(width as usize * height as usize * 4);
    if read.has_alpha() {
        for p in raw.chunks_exact(4) {
            let of = |c: u8| ((u32::from(c) * u32::from(p[3]) + 127) / 255) as u8;
            out.extend([of(p[0]), of(p[1]), of(p[2]), p[3]]);
        }
    } else {
        for p in raw.chunks_exact(3) {
            out.extend([p[0], p[1], p[2], 255]);
        }
    }
    Some((width, height, out))
}

/// A picture as she is drawn with it: its paint, made once, so the same picture drawn every frame makes nothing new.
fn paint((width, height, points): &Points) -> Option<Paint> {
    let (width, height) = (*width as i32, *height as i32);
    let info = ImageInfo::new((width, height), ColorType::RGBA8888, AlphaType::Premul, None);
    let image: Image = images::raster_from_data(&info, Data::new_copy(points), width as usize * 4)?;
    // Smaller copies of it: she is drawn far smaller than her pictures, and plain linear sampling would shimmer.
    let image = image.with_default_mipmaps().unwrap_or(image);
    let sampling = SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear);
    let shader = image.to_shader((TileMode::Clamp, TileMode::Clamp), sampling, None)?;
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_shader(shader);
    Some(paint)
}

/// `ChessyAssets`: her pack, her mood parts, her pictures, and the grids they are bent by.
pub struct Assets {
    /// Her sheet: the layers, back to front, and the parts of her face.
    pub pack: ChessyPack,
    /// Her moods' parts.
    pub parts: Option<ChessyParts>,
    paints: HashMap<String, Paint>,
    meshes: RefCell<HashMap<(String, i32), Rc<Mesh>>>,
}

impl Assets {
    fn of(points: &[(&'static str, Points)]) -> Option<Self> {
        let pack = ChessyPack::read(PACK).ok()?;
        // Without her mood parts she still wears the Grin, the Fangs and the Tongue whole.
        let parts = ChessyParts::read(PARTS).ok();
        let sheets = points.iter().filter_map(|(name, p)| Some(((*name).to_string(), paint(p)?))).collect();
        Some(Assets { pack, parts, paints: sheets, meshes: RefCell::default() })
    }

    /// All of it now, on this thread: for a picture of her, never for a window.
    pub fn read() -> Option<Self> {
        Assets::of(&FILES.iter().filter_map(|(name, file)| Some((*name, points(file)?))).collect::<Vec<_>>())
    }

    pub(super) fn paint(&self, p: &Pic) -> Option<&Paint> {
        self.paints.get(&p.file)
    }

    /// `p`'s grid with cells of `cell` sheet pixels, made once a size of cell.
    pub(super) fn mesh(&self, p: &Pic, cell: f32) -> Rc<Mesh> {
        let key = (p.file.clone(), cell as i32);
        self.meshes.borrow_mut().entry(key).or_insert_with(|| Rc::new(Mesh::new(p, cell))).clone()
    }
}

/// Her pictures on their way: asked for once, by whoever shows her first.
#[derive(Default)]
pub enum Pictures {
    /// Nobody has asked for them.
    #[default]
    Asleep,
    /// They are being decoded.
    Coming(Reading),
    /// They are here.
    Here(Rc<Assets>),
    /// They did not read, and she is not drawn.
    Lost,
}

/// The decoding under way.
pub struct Reading(Work<Vec<(&'static str, Points)>>);

impl Pictures {
    /// Asks for them, once.
    pub fn ask(&mut self, waker: &Waker) {
        if !matches!(self, Pictures::Asleep) {
            return;
        }
        let reads = Work::begin("Chessy's pictures", waker.clone(), |asked, tell| {
            let mut all = Vec::with_capacity(FILES.len());
            for (name, file) in FILES {
                if asked.stopped() {
                    return;
                }
                all.extend(points(file).map(|p| (*name, p)));
            }
            tell.say(all);
        });
        *self = reads.map_or(Pictures::Lost, |work| Pictures::Coming(Reading(work)));
    }

    /// Takes in what came. Whether she can be drawn now and could not before.
    pub fn follow(&mut self) -> bool {
        let Pictures::Coming(Reading(work)) = self else { return false };
        match work.next() {
            Some(Came::Found(points)) => {
                let made = Assets::of(&points);
                let here = made.is_some();
                *self = made.map_or(Pictures::Lost, |all| Pictures::Here(Rc::new(all)));
                here
            }
            Some(Came::Died(_) | Came::Over) => {
                *self = Pictures::Lost;
                false
            }
            None => false,
        }
    }

    /// Her pictures, once they are here.
    pub fn here(&self) -> Option<&Rc<Assets>> {
        if let Pictures::Here(all) = self { Some(all) } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_her_pack_names_is_here_and_no_other() {
        let pack = ChessyPack::read(PACK).expect("her pack");
        let parts = ChessyParts::read(PARTS).expect("her moods' parts");
        let mut named: Vec<&str> = pack.files().into_iter().chain(parts.files()).collect();
        named.sort_unstable();
        named.dedup();
        let kept: Vec<&str> = FILES.iter().map(|(name, _)| *name).collect();
        assert_eq!(kept, named);
        for (name, file) in FILES {
            let (w, h, all) = points(file).unwrap_or_else(|| panic!("{name} does not read"));
            assert_eq!(all.len(), w as usize * h as usize * 4, "{name}");
        }
    }

    #[test]
    fn they_come_from_another_thread_and_are_asked_for_once() {
        let mut pictures = Pictures::default();
        assert!(!pictures.follow() && pictures.here().is_none());
        pictures.ask(&Waker::default());
        let begun = std::time::Instant::now();
        while !pictures.follow() {
            assert!(begun.elapsed().as_secs() < 60, "they never came");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        pictures.ask(&Waker::default());
        assert!(pictures.here().is_some() && !pictures.follow());
    }
}
