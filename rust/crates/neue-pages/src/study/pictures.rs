//! The pictures a study keeps and shows: a scene's thumbnail, a picture put in Ai's folder by what it is, and base64.

use neue_core::ai::chat::Image;
use neue_core::ai::memory::ai_memory;
use neue_profile::DataRoot;

/// A thumbnail's size, for telling scenes apart.
const THUMB: (i32, i32) = (32, 18);

/// `decodePicture(bytes)?.width`, height: 0 where it does not decode.
pub fn size(bytes: &[u8]) -> (i32, i32) {
    crate::faces::decode(0, bytes).map_or((0, 0), |image| (image.width(), image.height()))
}

/// `thumbnail(jpeg)`: a picture as 32 by 18 greys; nothing where it does not decode.
pub fn thumbnail(bytes: &[u8]) -> Vec<u8> {
    let Ok(image) = crate::faces::decode(0, bytes) else { return Vec::new() };
    let (width, height) = (image.width(), image.height());
    let (Ok(w), Ok(h)) = (usize::try_from(width), usize::try_from(height)) else { return Vec::new() };
    let kind = (skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Unpremul);
    let info = skia_safe::ImageInfo::new((width, height), kind.0, kind.1, None);
    let mut pixels = vec![0_u8; w * h * 4];
    if !image.read_pixels(&info, &mut pixels, w * 4, (0, 0), skia_safe::image::CachingHint::Disallow) {
        return Vec::new();
    }
    let grey = |x: i32, y: i32| {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else { return 0 };
        let at = (y * w + x) * 4;
        let of = |i: usize| pixels.get(at + i).copied().map_or(0, u32::from);
        u8::try_from((of(0) * 3 + of(1) * 6 + of(2)) / 10).unwrap_or(u8::MAX)
    };
    let all = (0..THUMB.1).flat_map(|y| (0..THUMB.0).map(move |x| (x, y)));
    all.map(|(x, y)| grey(x * width / THUMB.0, y * height / THUMB.1)).collect()
}

/// `AiFiles.putImage`: a picture kept among Ai's, once, named by what is in it; with its bytes, for the model that is shown it.
///
/// # Errors
///
/// Why it could not be written.
pub fn put(root: &DataRoot, conversation: &str, bytes: &[u8], mime: &str) -> Result<Image, String> {
    let kind = match mime {
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        _ => "jpg",
    };
    let name = hex(&sha1(bytes));
    let folder = format!("images/{}", ai_memory::safe_id(conversation));
    let file = format!("{folder}/{name}.{kind}");
    let at = format!("ai/{file}");
    if root.size(&at).is_err() {
        let kept = root.create_dir(&format!("ai/{folder}")).and_then(|()| root.write(&at, bytes));
        kept.map_err(|why| why.to_string())?;
    }
    let (width, height) = size(bytes);
    Ok(Image { file, mime: mime.to_string(), width, height, data: Some(base64(bytes)) })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().concat()
}

/// SHA-1 (RFC 3174), which a picture is named by, as Kotlin names it. It keeps nothing secret.
#[allow(clippy::many_single_char_names)] // The standard's own names.
fn sha1(bytes: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0];
    let mut data = bytes.to_vec();
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend((u64::try_from(bytes.len()).unwrap_or(0) * 8).to_be_bytes());
    for block in data.chunks_exact(64) {
        let mut w = [0_u32; 80];
        for (word, four) in w.iter_mut().zip(block.chunks_exact(4)) {
            *word = four.iter().fold(0, |n, b| n << 8 | u32::from(*b));
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, word) in w.iter().enumerate() {
            let (f, k) = match i {
                0..20 => (b & c | !b & d, 0x5a82_7999),
                20..40 => (b ^ c ^ d, 0x6ed9_eba1),
                40..60 => (b & c | b & d | c & d, 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6_u32),
            };
            let next = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*word);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, next);
        }
        for (sum, part) in h.iter_mut().zip([a, b, c, d, e]) {
            *sum = sum.wrapping_add(part);
        }
    }
    let mut out = [0; 20];
    for (four, word) in out.chunks_exact_mut(4).zip(h) {
        four.copy_from_slice(&word.to_be_bytes());
    }
    out
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `Base64.getEncoder()`.
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let n = three.iter().fold(0_usize, |n, b| n << 8 | usize::from(*b)) << (8 * (3 - three.len()));
        for i in 0..4 {
            let letter = char::from(LETTERS[n >> (18 - 6 * i) & 63]);
            out.push(if i <= three.len() { letter } else { '=' });
        }
    }
    out
}

/// `Base64.getDecoder()`; none where it is not base64.
pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=');
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 3);
    for four in text.as_bytes().chunks(4) {
        let mut n = 0_u32;
        for b in four {
            n = n << 6 | u32::try_from(LETTERS.iter().position(|l| l == b)?).ok()?;
        }
        if four.len() == 1 {
            return None;
        }
        n <<= 6 * (4 - four.len());
        out.extend(&n.to_be_bytes()[1..four.len()]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{base64, hex, sha1, thumbnail, unbase64};

    #[test]
    fn a_picture_is_named_and_written_as_the_standards_have_it() {
        assert_eq!(hex(&sha1(b"abc")), "a9993e364706816aba3e25717850c26c9cd0d89d");
        for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg==")] {
            assert_eq!(base64(plain.as_bytes()), coded);
            assert_eq!(unbase64(coded).as_deref(), Some(plain.as_bytes()));
        }
        assert_eq!((unbase64("a"), unbase64("a!==")), (None, None));
    }

    #[test]
    fn what_is_no_picture_has_no_thumbnail() {
        assert!(thumbnail(b"no picture").is_empty());
    }
}
