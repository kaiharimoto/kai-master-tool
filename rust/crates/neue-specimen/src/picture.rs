//! A picture as its pixels.

use std::io::Cursor;

use sha2::{Digest, Sha256};

/// Lowercase hex, as the fixtures write their hashes.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(DIGITS[usize::from(byte >> 4)] as char);
        text.push(DIGITS[usize::from(byte & 15)] as char);
    }
    text
}

/// The SHA-256 of `bytes`, in hex.
pub fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// A picture: RGBA, eight bits a channel, rows from the top, every pixel opaque.
///
/// Opaque on purpose. The specimen is a page, and a page has no holes; a renderer that hands back premultiplied or
/// half-clear pixels would otherwise be compared on numbers that mean something else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Picture {
    /// A picture from its pixels, refused when their count is not `width * height` or one of them is not opaque.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self, String> {
        let expected = (width as usize) * (height as usize) * 4;
        if rgba.len() != expected {
            return Err(format!("{} bytes of pixels for {width} x {height}, which needs {expected}", rgba.len()));
        }
        if let Some(at) = rgba.chunks_exact(4).position(|pixel| pixel[3] != 255) {
            let (x, y) = (at % width as usize, at / width as usize);
            return Err(format!("the pixel at {x},{y} is not opaque: a specimen is a whole page"));
        }
        Ok(Self { width, height, rgba })
    }

    /// Reads a PNG. Eight bits a channel, RGB or RGBA: what a renderer writes when it is asked for a screenshot.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().map_err(|e| format!("not a PNG: {e}"))?;
        let size = reader.output_buffer_size().ok_or("a PNG too large to read")?;
        let mut buffer = vec![0; size];
        let frame = reader.next_frame(&mut buffer).map_err(|e| format!("a PNG that does not decode: {e}"))?;
        buffer.truncate(frame.buffer_size());
        if frame.bit_depth != png::BitDepth::Eight {
            return Err(format!("{:?} bits a channel: write eight", frame.bit_depth));
        }
        let rgba = match frame.color_type {
            png::ColorType::Rgba => buffer,
            png::ColorType::Rgb => buffer.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
            other => return Err(format!("a {other:?} PNG: write RGB or RGBA")),
        };
        Self::new(frame.width, frame.height, rgba)
    }

    /// Writes the picture as a PNG.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| format!("the PNG's header: {e}"))?;
        writer.write_image_data(&self.rgba).map_err(|e| format!("the PNG's pixels: {e}"))?;
        writer.finish().map_err(|e| format!("the PNG's end: {e}"))?;
        Ok(bytes)
    }

    /// Its width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Its height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The colour at `x`, `y`.
    ///
    /// # Panics
    /// When the place is outside the picture.
    pub fn rgb(&self, x: u32, y: u32) -> [u8; 3] {
        assert!(x < self.width && y < self.height, "{x},{y} is outside a {} x {} picture", self.width, self.height);
        let at = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        [self.rgba[at], self.rgba[at + 1], self.rgba[at + 2]]
    }

    /// Sets the colour at `x`, `y`.
    ///
    /// # Panics
    /// When the place is outside the picture.
    pub fn set_rgb(&mut self, x: u32, y: u32, rgb: [u8; 3]) {
        assert!(x < self.width && y < self.height, "{x},{y} is outside a {} x {} picture", self.width, self.height);
        let at = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        self.rgba[at..at + 3].copy_from_slice(&rgb);
    }

    /// The SHA-256 of its pixels, which is the same whatever encoder wrote the file.
    pub fn sha256(&self) -> String {
        sha256(&self.rgba)
    }
}

/// The largest difference between two colours' channels: 0 for the same colour, 255 for black against white.
pub fn distance(a: [u8; 3], b: [u8; 3]) -> u8 {
    a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])).max(a[2].abs_diff(b[2]))
}

/// `#RRGGBB` as a colour.
pub fn parse_rgb(text: &str) -> Result<[u8; 3], String> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6).ok_or_else(|| format!("{text:?} is not #RRGGBB"))?;
    let value = u32::from_str_radix(digits, 16).map_err(|_| format!("{text:?} is not #RRGGBB"))?;
    Ok([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

/// `#AARRGGBB` as its alpha and its colour.
pub fn parse_argb(text: &str) -> Result<(u8, [u8; 3]), String> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 8).ok_or_else(|| format!("{text:?} is not #AARRGGBB"))?;
    let value = u32::from_str_radix(digits, 16).map_err(|_| format!("{text:?} is not #AARRGGBB"))?;
    Ok(((value >> 24) as u8, [(value >> 16) as u8, (value >> 8) as u8, value as u8]))
}

/// A colour as `#RRGGBB`.
pub fn show_rgb(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}
