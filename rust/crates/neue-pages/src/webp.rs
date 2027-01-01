//! WebP, which the Skia built here does not read: `image-webp` does, in Rust alone. [`crate::faces::pixels`] is the one door to it for whatever
//! comes from outside, and [`crate::chessy`] reads her own pictures by it.

use std::io::Cursor;

use image_webp::WebPDecoder;
use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, images};

use crate::tools::held;

/// A picture's points, red, green, blue and how much there is of it, the first three already of that much.
pub(crate) type Points = (u32, u32, Vec<u8>);

/// How wide and how high.
type Size = (u32, u32);
/// A picture's colours, whether they are of the lossless kind, and how much there is of each point where that stands beside them.
type Colours<'a> = (bool, &'a [u8], Option<&'a [u8]>);

/// The first picture in a file, as the file says it is: nothing of it is made yet.
struct First<'a> {
    /// How large the whole is.
    canvas: Size,
    /// Where on it this lies, and how large it is: all of it, but in a file that moves.
    at: Size,
    size: Size,
    /// Its colours, and whether they are of the lossless kind, which has in itself how much there is of each point.
    lossless: bool,
    colours: &'a [u8],
    /// How much there is of each point, where that stands beside them.
    much: Option<&'a [u8]>,
}

/// The parts of a file, each by its four letters, until the first that is not whole.
struct Parts<'a>(&'a [u8]);

impl<'a> Iterator for Parts<'a> {
    type Item = (&'a [u8], &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        let (name, long) = (self.0.get(..4)?, self.0.get(4..8)?);
        let long = usize::try_from(u32::from_le_bytes(long.try_into().ok()?)).ok()?;
        let holds = self.0.get(8..)?.get(..long)?;
        // An odd one has a byte after it.
        self.0 = self.0.get(8 + long + long % 2..).unwrap_or_default();
        Some((name, holds))
    }
}

/// Three bytes as a number.
fn three(at: &[u8], from: usize) -> Option<u32> {
    let b = at.get(from..from + 3)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], 0]))
}

/// How large a picture's own first bytes say it is.
fn told(lossless: bool, colours: &[u8]) -> Option<Size> {
    if lossless {
        let head = (colours.first() == Some(&0x2f)).then(|| colours.get(1..5)).flatten()?;
        let bits = u32::from_le_bytes(head.try_into().ok()?);
        return Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1));
    }
    let head = (colours.get(3..6) == Some(&[0x9d, 0x01, 0x2a])).then(|| colours.get(6..10)).flatten()?;
    let of = |low: u8, high: u8| u32::from(u16::from_le_bytes([low, high]) & 0x3fff);
    let size = (of(head[0], head[1]), of(head[2], head[3]));
    (size.0 > 0 && size.1 > 0).then_some(size)
}

impl<'a> First<'a> {
    /// The colours among `parts`, and what stands beside them.
    fn colours(parts: Parts<'a>) -> Option<Colours<'a>> {
        let mut much = None;
        for (name, holds) in parts {
            match name {
                b"ALPH" => much = much.or(Some(holds)),
                b"VP8 " => return Some((false, holds, much)),
                b"VP8L" => return Some((true, holds, None)),
                _ => {}
            }
        }
        None
    }

    /// The first picture of a file whose first bytes are a WebP's, whatever it is called. One that says its size in two ways is refused.
    fn of(file: &'a [u8]) -> Option<Self> {
        if !file.starts_with(b"RIFF") || file.get(8..12) != Some(b"WEBP") {
            return None;
        }
        let mut parts = Parts(&file[12..]);
        let rest = parts.0;
        let (name, holds) = parts.next()?;
        if name != b"VP8X" {
            let (lossless, colours, _) = Self::colours(Parts(rest))?;
            let size = told(lossless, colours)?;
            return Some(First { canvas: size, at: (0, 0), size, lossless, colours, much: None });
        }
        let canvas = (three(holds, 4)? + 1, three(holds, 7)? + 1);
        let moves = holds.first()? & 2 != 0;
        let (at, size, inside) = if moves {
            let (_, frame) = parts.find(|(name, _)| *name == b"ANMF")?;
            let at = (three(frame, 0)? * 2, three(frame, 3)? * 2);
            (at, (three(frame, 6)? + 1, three(frame, 9)? + 1), Parts(frame.get(16..)?))
        } else {
            ((0, 0), canvas, parts)
        };
        let (lossless, colours, much) = Self::colours(inside)?;
        let fits = at.0 + size.0 <= canvas.0 && at.1 + size.1 <= canvas.1 && told(lossless, colours)? == size;
        fits.then_some(First { canvas, at, size, lossless, colours, much })
    }

    /// This picture as a file of its own, with nothing in it but what was looked at here.
    fn alone(&self) -> Option<Vec<u8>> {
        let mut out = b"RIFF\0\0\0\0WEBP".to_vec();
        let mut part = |name: &[u8], holds: &[u8]| {
            out.extend(name);
            out.extend(u32::try_from(holds.len()).ok()?.to_le_bytes());
            out.extend(holds);
            out.resize(out.len() + holds.len() % 2, 0);
            Some(())
        };
        if let Some(much) = self.much {
            let [w, h] = [self.size.0 - 1, self.size.1 - 1].map(u32::to_le_bytes);
            part(b"VP8X", &[0x10, 0, 0, 0, w[0], w[1], w[2], h[0], h[1], h[2]])?;
            part(b"ALPH", much)?;
        }
        part(if self.lossless { b"VP8L" } else { b"VP8 " }, self.colours)?;
        let long = u32::try_from(out.len() - 8).ok()?.to_le_bytes();
        out[4..8].copy_from_slice(&long);
        Some(out)
    }

    /// Its points as its file has them, four bytes each.
    fn read(&self) -> Option<Vec<u8>> {
        let file = self.alone()?;
        let mut read = WebPDecoder::new(Cursor::new(&file)).ok()?;
        if read.dimensions() != self.size || read.is_animated() {
            return None;
        }
        let mut raw = vec![0; read.output_buffer_size()?];
        read.read_image(&mut raw).ok()?;
        if read.has_alpha() {
            return Some(raw);
        }
        Some(raw.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect())
    }
}

/// How wide and high it says it is, read off its head: no point of it is made.
pub(crate) fn size(file: &[u8]) -> Option<(i32, i32)> {
    let (width, height) = First::of(file)?.canvas;
    Some((i32::try_from(width).ok()?, i32::try_from(height).ok()?))
}

/// Its points, the first picture's of one that moves; none where it does not read, or says that it has more than `most` of them.
pub(crate) fn points(file: &[u8], most: i64) -> Option<Points> {
    let first = First::of(file)?;
    let (width, height) = first.canvas;
    if i64::from(width) * i64::from(height) > most {
        return None;
    }
    // Whatever its reader meets in somebody else's file, it is no picture then, and nothing of the app's ends.
    let mut raw = held::held(|| first.read()).ok().flatten()?;
    for p in raw.chunks_exact_mut(4).filter(|p| p[3] != 255) {
        let much = u32::from(p[3]);
        p[..3].iter_mut().for_each(|c| *c = ((u32::from(*c) * much + 127) / 255) as u8);
    }
    if first.size == first.canvas {
        return Some((width, height, raw));
    }
    // It is a part of the whole, and round it there is nothing.
    let row = |points: u32| points as usize * 4;
    let mut whole = vec![0; row(width) * height as usize];
    for (y, from) in raw.chunks_exact(row(first.size.0)).enumerate() {
        let at = (first.at.1 as usize + y) * row(width) + row(first.at.0);
        whole.get_mut(at..at + from.len())?.copy_from_slice(from);
    }
    Some((width, height, whole))
}

/// Points as a picture.
pub(crate) fn image((width, height, points): &Points) -> Option<Image> {
    let (width, height) = (i32::try_from(*width).ok()?, i32::try_from(*height).ok()?);
    let info = ImageInfo::new((width, height), ColorType::RGBA8888, AlphaType::Premul, None);
    images::raster_from_data(&info, Data::new_copy(points), width as usize * 4)
}
