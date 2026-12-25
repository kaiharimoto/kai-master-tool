//! Chessy's pictures (`ChessyAssets`): her pack and every layer, face and mouth part it names, read from the folder Kotlin
//! keeps them in and copied nowhere. They are decoded off the window's thread, since seventy-odd of them would hold the first
//! frame she shows.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Cursor;
use std::rc::Rc;

use neue_core::ai::chessy::chessy_pack::{ChessyPack, ChessyParts, Pic};
use skia_safe::{
    AlphaType, BlendMode, ColorType, Data, FilterMode, Image, ImageInfo, MipmapMode, Paint, Rect, SamplingOptions,
    TileMode, images, surfaces,
};

use super::copies::Copies;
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

/// How many steps a halving of her size has: a window drawn out asks for new copies this often, and no oftener.
pub(super) const STEPS: f32 = 8.0;

/// How much of a halving larger the copies are that a graphics card is asked for, so that what is drawn of them is sharper: Skia's
/// own (`fSharpenMipmappedTextures`).
const SHARPER: f32 = 0.5;

/// A picture as she is drawn with it, and smaller copies of it: she is drawn far smaller than her pictures, and plain linear
/// sampling would shimmer.
fn image((width, height, points): &Points) -> Option<Image> {
    let (width, height) = (*width as i32, *height as i32);
    let info = ImageInfo::new((width, height), ColorType::RGBA8888, AlphaType::Premul, None);
    let image: Image = images::raster_from_data(&info, Data::new_copy(points), width as usize * 4)?;
    Some(image.with_default_mipmaps().unwrap_or(image))
}

/// A file's picture, whole; none where it does not read.
fn whole(file: &[u8]) -> Option<Image> {
    image(&points(file)?)
}

/// A picture made ready for one size: its paint, and what a point of the picture is times to be one of the paint's.
#[derive(Clone)]
pub struct Sized {
    /// The picture, or its smaller copy.
    pub image: Image,
    /// The same as a paint.
    pub paint: Paint,
    /// Across and down.
    pub by: (f32, f32),
    /// Whether the clear parts of it may be left out: not where a graphics card is to choose among its mipmaps for Kotlin's sake.
    pub cut: bool,
}

/// `image` as it is sampled `halved` times over, a part of a time too, as the graphics card samples it for Kotlin's window: the two
/// of its smaller copies nearest that, one laid over the other by how near each is (`MipmapMode.LINEAR`).
///
/// The card sees at each pixel how far a bent picture is made smaller. Drawn without one, Skia never looks at the triangles and
/// took the picture whole: her lines broke up, and a thin one, her mouth, was lost.
fn smaller(image: &Image, halved: f32) -> Option<Image> {
    let part = halved.fract();
    let side = |long: i32, times: f32| ((long as f32 / times.floor().exp2()) as i32).max(1);
    let nearest = SamplingOptions::new(FilterMode::Linear, MipmapMode::Nearest);
    let copy = |times: f32| {
        let mut on = surfaces::raster_n32_premul((side(image.width(), times), side(image.height(), times)))?;
        let mut paint = Paint::default();
        paint.set_blend_mode(BlendMode::Src);
        let whole = Rect::from_iwh(on.width(), on.height());
        on.canvas().draw_image_rect_with_sampling_options(image, None, whole, nearest, &paint);
        Some(on.image_snapshot())
    };
    let (near, far) = (copy(halved)?, copy(halved + 1.0)?);
    let mut on = surfaces::raster_n32_premul(near.dimensions())?;
    let whole = Rect::from_iwh(on.width(), on.height());
    for (of, much, how) in [(&near, 1.0 - part, BlendMode::Src), (&far, part, BlendMode::Plus)] {
        let mut paint = Paint::default();
        paint.set_alpha_f(much).set_blend_mode(how);
        on.canvas().draw_image_rect_with_sampling_options(of, None, whole, FilterMode::Linear, &paint);
    }
    Some(on.image_snapshot())
}

fn sized(image: &Image, halved: f32) -> Option<(Sized, usize)> {
    let of = if halved > 0.0 { smaller(image, halved)? } else { image.clone() };
    let taken = if halved > 0.0 { of.width() as usize * of.height() as usize * 4 } else { 0 };
    let by = (of.width() as f32 / image.width() as f32, of.height() as f32 / image.height() as f32);
    let sampling =
        SamplingOptions::new(FilterMode::Linear, if halved > 0.0 { MipmapMode::None } else { MipmapMode::Linear });
    let shader = of.to_shader((TileMode::Clamp, TileMode::Clamp), sampling, None)?;
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_shader(shader);
    Some((Sized { image: of, paint, by, cut: true }, taken))
}

/// How long after a copy was last made from any her whole pictures are let go of, in milliseconds: all at once, for one tick.
const WHOLE_MS: i64 = 60_000;

/// `ChessyAssets`: her pack, her mood parts, her pictures, and the grids they are bent by.
pub struct Assets {
    /// Her sheet: the layers, back to front, and the parts of her face.
    pub pack: ChessyPack,
    /// Her moods' parts.
    pub parts: Option<ChessyParts>,
    /// Whole, as they are read: sixty megabytes of them. They are let go of a while after a copy was last made, and one is read
    /// again where another is wanted of it, which takes a few milliseconds.
    originals: RefCell<HashMap<&'static str, Image>>,
    /// When a copy was last made; none before the window has said what time it is.
    made: Cell<Option<i64>>,
    /// The clock the window's inputs are on, as she was last told it.
    now: Cell<i64>,
    /// Made once a size, so the same picture drawn every frame makes nothing new.
    sizes: RefCell<Copies>,
    meshes: RefCell<HashMap<(String, i32), Rc<Mesh>>>,
    /// How much smaller again she is put down than she is drawn.
    again: Cell<f32>,
    /// Whether her pictures are sampled as Kotlin asks, at any size.
    whole: Cell<bool>,
}

impl Assets {
    fn of(read: Vec<(&'static str, Image)>) -> Option<Self> {
        let pack = ChessyPack::read(PACK).ok()?;
        // Without her mood parts she still wears the Grin, the Fangs and the Tongue whole.
        let parts = ChessyParts::read(PARTS).ok();
        Some(Assets {
            pack,
            parts,
            originals: RefCell::new(read.into_iter().collect()),
            made: Cell::new(None),
            now: Cell::new(0),
            sizes: RefCell::default(),
            meshes: RefCell::default(),
            again: Cell::new(1.0),
            whole: Cell::new(false),
        })
    }

    /// All of it now, on this thread: for a picture of her, never for a window.
    pub fn read() -> Option<Self> {
        Assets::of(FILES.iter().filter_map(|(name, file)| Some((*name, whole(file)?))).collect())
    }

    /// The whole picture `file`, read again where it was let go of.
    fn original(&self, file: &str) -> Option<Image> {
        self.made.set(Some(self.now.get()));
        let mut kept = self.originals.borrow_mut();
        if let Some(original) = kept.get(file) {
            return Some(original.clone());
        }
        let (name, bytes) = FILES.iter().find(|(name, _)| *name == file)?;
        let image = whole(bytes)?;
        kept.insert(name, image.clone());
        Some(image)
    }

    /// What `draws` draws of her is kept to be put down `scale` times its size, and is drawn from pictures made for that.
    pub(super) fn put_down_at<T>(&self, scale: f32, draws: impl FnOnce() -> T) -> T {
        let before = self.again.replace(scale);
        let made = draws();
        self.again.set(before);
        made
    }

    /// Her pictures sampled as Kotlin asks for it, whole and by their mipmaps (`ChessyMesh.jvm.kt`): with a graphics card that is
    /// Kotlin's window, and without one it is Kotlin's studio, rough. To hold her to either, and for nothing a person sees.
    pub fn as_kotlin_asks(&self) {
        self.whole.set(true);
    }

    /// `p` as it is drawn at `scale` of the screen's pixels to one of the sheet's.
    pub(super) fn sized(&self, p: &Pic, scale: f32) -> Option<Sized> {
        let scale = scale * self.again.get();
        let step = if scale > 0.0 && !self.whole.get() {
            (((1.0 / scale).log2() - SHARPER) * STEPS).round().max(0.0) as i32
        } else {
            0
        };
        let cut = !self.whole.get();
        self.sizes.borrow_mut().of((p.file.clone(), step), || {
            let (made, taken) = sized(&self.original(&p.file)?, step as f32 / STEPS)?;
            Some((Sized { cut, ..made }, taken))
        })
    }

    /// The window was painted at `time`, on the clock its inputs are on: what no painting needs of her copies goes.
    pub(super) fn painted(&self, time: i64) {
        self.now.set(time);
        self.sizes.borrow_mut().painted(time);
    }

    /// How many copies of her pictures there are, and what they take in bytes.
    #[must_use]
    pub fn copies(&self) -> (usize, usize) {
        self.sizes.borrow().held()
    }

    /// How many of her whole pictures there are.
    #[must_use]
    pub fn originals(&self) -> usize {
        self.originals.borrow().len()
    }

    /// When something of her is to be let go of, unless it is asked for before ([`Assets::rest`]).
    pub(super) fn rests_at(&self) -> Option<i64> {
        let whole = self.made.get().unwrap_or_else(|| self.now.get()).saturating_add(WHOLE_MS);
        let whole = (self.originals() > 0).then_some(whole);
        whole.into_iter().chain(self.sizes.borrow().go_at()).min()
    }

    /// What nothing has asked for in a while at `time` let go of: her copies where she is not drawn, and her whole pictures where no
    /// more copies are made of them.
    pub(super) fn rest(&self, time: i64) {
        self.now.set(time);
        self.sizes.borrow_mut().rest(time);
        let made = self.made.get().unwrap_or(time);
        self.made.set(Some(made));
        if time >= made.saturating_add(WHOLE_MS) {
            *self.originals.borrow_mut() = HashMap::new();
        }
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
pub struct Reading(Work<Vec<(&'static str, Image)>>);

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
                all.extend(whole(file).map(|image| (*name, image)));
            }
            tell.say(all);
        });
        *self = reads.map_or(Pictures::Lost, |work| Pictures::Coming(Reading(work)));
    }

    /// Takes in what came. Whether she can be drawn now and could not before.
    pub fn follow(&mut self) -> bool {
        let Pictures::Coming(Reading(work)) = self else { return false };
        match work.next() {
            Some(Came::Found(read)) => {
                let made = Assets::of(read);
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
    fn a_small_copy_is_made_from_the_whole_picture() {
        // Lines a pixel wide, every other one ink.
        let line = |x: usize| if x.is_multiple_of(2) { [0, 0, 0, 255] } else { [255; 4] };
        let points = (0..256 * 64).flat_map(|at| line(at % 256)).collect();
        let lined = image(&(256, 64, points)).expect("a picture");
        for step in 8..40 {
            let (made, taken) = sized(&lined, step as f32 / STEPS).expect("a copy");
            let small = smaller(&lined, step as f32 / STEPS).expect("a copy");
            let (wide, high) = (small.width(), small.height());
            assert_eq!(made.by, (wide as f32 / 256.0, high as f32 / 64.0));
            assert_eq!(taken, (wide * high * 4) as usize);
            let pixels = small.peek_pixels().expect("its pixels");
            for x in 0..wide {
                let colour = pixels.get_color((x, high / 2));
                assert!((124..=131).contains(&colour.r()) && colour.a() >= 254, "{colour:?} at {x}, step {step}");
            }
        }
    }

    #[test]
    fn a_size_makes_its_copies_once_and_one_put_down_smaller_shares_them() {
        let all = Assets::read().expect("her pictures");
        let every = |scale: f32| {
            for (file, _) in FILES {
                let p = Pic { file: (*file).to_string(), x: 0, y: 0, w: 1, h: 1 };
                all.sized(&p, scale).expect("one of hers");
            }
            all.sizes.borrow().held()
        };
        let once = every(0.2);
        assert_eq!(once.0, FILES.len());
        assert_eq!((every(0.2), every(0.201)), (once, once));
        assert_eq!(all.put_down_at(0.5, || every(0.4)), once, "drawn at twice the size and put down at half");
    }

    #[test]
    fn a_whole_picture_goes_a_minute_after_its_last_copy_and_comes_again_the_same() {
        let all = Assets::read().expect("her pictures");
        let p = |file: &str| Pic { file: file.to_string(), x: 0, y: 0, w: 1, h: 1 };
        let bytes = |of: &Sized| of.image.peek_pixels().expect("pixels").bytes().expect("bytes").to_vec();
        all.painted(1_000);
        let first = bytes(&all.sized(&p("layer-face.webp"), 0.2).expect("a copy"));
        all.rest(WHOLE_MS);
        assert_eq!((all.originals(), all.rests_at()), (FILES.len(), Some(1_000 + WHOLE_MS)));
        all.rest(1_000 + WHOLE_MS);
        assert_eq!((all.originals(), all.rests_at()), (0, None), "and nothing more is asked for");
        // Her copies are small, and stay: she is drawn as she was, and no whole picture is wanted for it.
        let same = bytes(&all.sized(&p("layer-face.webp"), 0.2).expect("a copy")) == first;
        assert!(same, "as she was");
        assert_eq!(all.originals(), 0);
        // Another size has its picture read, and that one alone.
        let again = bytes(&all.sized(&p("layer-face.webp"), 0.4).expect("a copy"));
        assert_eq!((all.originals(), all.rests_at()), (1, Some(1_000 + 2 * WHOLE_MS)));
        let fresh = Assets::read().expect("her pictures");
        let same = again == bytes(&fresh.sized(&p("layer-face.webp"), 0.4).expect("a copy"));
        assert!(same, "as it is made from one never let go of");
    }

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
