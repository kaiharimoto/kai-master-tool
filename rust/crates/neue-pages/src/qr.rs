//! A QR code's modules, as `ZXing` 3.5.4 makes them (`qr/Qr.kt`'s `QrMatrix`), and its picture (`qr/QrCode.kt`'s
//! `QrPicture`), named content: black modules on white with the quiet zone round them in every look, since a scanner reads
//! black on white. Every word round a code is its dialog's.
//!
//! A deck's code (`DeckQr`) keeps to the alphanumeric mode; a slide's is any words, an address most often, written in digits
//! or in bytes where it must be. At the two levels Kotlin asks for, M and L. The tests hold the modules to `ZXing`'s own, at
//! every version.

use skia_safe::{Canvas, Color, Paint, Rect};

/// The light border a scanner needs, in modules: the standard's four.
pub const QUIET: usize = 4;

/// The widest code level M is kept for, in modules: version 25.
const WIDEST_M: usize = 117;

/// The alphanumeric mode's characters, in the order of their values.
const ALPHABET: &[u8; 45] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

/// How much of a code may be lost and it still read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    L,
    M,
}

impl Level {
    /// Its two bits in the format's word.
    fn bits(self) -> u32 {
        match self {
            Level::L => 1,
            Level::M => 0,
        }
    }
}

/// A level's blocks at one version: the correcting words of each, then how many blocks of how many data words.
type Blocks = (usize, &'static [(usize, usize)]);

/// The forty versions: every word a code holds, its blocks at L and at M, and the centres of its alignment patterns.
const VERSIONS: [(usize, Blocks, Blocks, &[usize]); 40] = [
    (26, (7, &[(1, 19)]), (10, &[(1, 16)]), &[]),
    (44, (10, &[(1, 34)]), (16, &[(1, 28)]), &[6, 18]),
    (70, (15, &[(1, 55)]), (26, &[(1, 44)]), &[6, 22]),
    (100, (20, &[(1, 80)]), (18, &[(2, 32)]), &[6, 26]),
    (134, (26, &[(1, 108)]), (24, &[(2, 43)]), &[6, 30]),
    (172, (18, &[(2, 68)]), (16, &[(4, 27)]), &[6, 34]),
    (196, (20, &[(2, 78)]), (18, &[(4, 31)]), &[6, 22, 38]),
    (242, (24, &[(2, 97)]), (22, &[(2, 38), (2, 39)]), &[6, 24, 42]),
    (292, (30, &[(2, 116)]), (22, &[(3, 36), (2, 37)]), &[6, 26, 46]),
    (346, (18, &[(2, 68), (2, 69)]), (26, &[(4, 43), (1, 44)]), &[6, 28, 50]),
    (404, (20, &[(4, 81)]), (30, &[(1, 50), (4, 51)]), &[6, 30, 54]),
    (466, (24, &[(2, 92), (2, 93)]), (22, &[(6, 36), (2, 37)]), &[6, 32, 58]),
    (532, (26, &[(4, 107)]), (22, &[(8, 37), (1, 38)]), &[6, 34, 62]),
    (581, (30, &[(3, 115), (1, 116)]), (24, &[(4, 40), (5, 41)]), &[6, 26, 46, 66]),
    (655, (22, &[(5, 87), (1, 88)]), (24, &[(5, 41), (5, 42)]), &[6, 26, 48, 70]),
    (733, (24, &[(5, 98), (1, 99)]), (28, &[(7, 45), (3, 46)]), &[6, 26, 50, 74]),
    (815, (28, &[(1, 107), (5, 108)]), (28, &[(10, 46), (1, 47)]), &[6, 30, 54, 78]),
    (901, (30, &[(5, 120), (1, 121)]), (26, &[(9, 43), (4, 44)]), &[6, 30, 56, 82]),
    (991, (28, &[(3, 113), (4, 114)]), (26, &[(3, 44), (11, 45)]), &[6, 30, 58, 86]),
    (1085, (28, &[(3, 107), (5, 108)]), (26, &[(3, 41), (13, 42)]), &[6, 34, 62, 90]),
    (1156, (28, &[(4, 116), (4, 117)]), (26, &[(17, 42)]), &[6, 28, 50, 72, 94]),
    (1258, (28, &[(2, 111), (7, 112)]), (28, &[(17, 46)]), &[6, 26, 50, 74, 98]),
    (1364, (30, &[(4, 121), (5, 122)]), (28, &[(4, 47), (14, 48)]), &[6, 30, 54, 78, 102]),
    (1474, (30, &[(6, 117), (4, 118)]), (28, &[(6, 45), (14, 46)]), &[6, 28, 54, 80, 106]),
    (1588, (26, &[(8, 106), (4, 107)]), (28, &[(8, 47), (13, 48)]), &[6, 32, 58, 84, 110]),
    (1706, (28, &[(10, 114), (2, 115)]), (28, &[(19, 46), (4, 47)]), &[6, 30, 58, 86, 114]),
    (1828, (30, &[(8, 122), (4, 123)]), (28, &[(22, 45), (3, 46)]), &[6, 34, 62, 90, 118]),
    (1921, (30, &[(3, 117), (10, 118)]), (28, &[(3, 45), (23, 46)]), &[6, 26, 50, 74, 98, 122]),
    (2051, (30, &[(7, 116), (7, 117)]), (28, &[(21, 45), (7, 46)]), &[6, 30, 54, 78, 102, 126]),
    (2185, (30, &[(5, 115), (10, 116)]), (28, &[(19, 47), (10, 48)]), &[6, 26, 52, 78, 104, 130]),
    (2323, (30, &[(13, 115), (3, 116)]), (28, &[(2, 46), (29, 47)]), &[6, 30, 56, 82, 108, 134]),
    (2465, (30, &[(17, 115)]), (28, &[(10, 46), (23, 47)]), &[6, 34, 60, 86, 112, 138]),
    (2611, (30, &[(17, 115), (1, 116)]), (28, &[(14, 46), (21, 47)]), &[6, 30, 58, 86, 114, 142]),
    (2761, (30, &[(13, 115), (6, 116)]), (28, &[(14, 46), (23, 47)]), &[6, 34, 62, 90, 118, 146]),
    (2876, (30, &[(12, 121), (7, 122)]), (28, &[(12, 47), (26, 48)]), &[6, 30, 54, 78, 102, 126, 150]),
    (3034, (30, &[(6, 121), (14, 122)]), (28, &[(6, 47), (34, 48)]), &[6, 24, 50, 76, 102, 128, 154]),
    (3196, (30, &[(17, 122), (4, 123)]), (28, &[(29, 46), (14, 47)]), &[6, 28, 54, 80, 106, 132, 158]),
    (3362, (30, &[(4, 122), (18, 123)]), (28, &[(13, 46), (32, 47)]), &[6, 32, 58, 84, 110, 136, 162]),
    (3532, (30, &[(20, 117), (4, 118)]), (28, &[(40, 47), (7, 48)]), &[6, 26, 54, 82, 110, 138, 166]),
    (3706, (30, &[(19, 118), (6, 119)]), (28, &[(18, 47), (31, 48)]), &[6, 30, 58, 86, 114, 142, 170]),
];

/// A QR code's modules, [`QrMatrix::size`] a side, dark or light.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    /// How many modules a side.
    pub size: usize,
    dark: Vec<bool>,
}

impl QrMatrix {
    /// `text` as a QR code, or none when it is too long for one: level M while that keeps the code at version 25 or under,
    /// past that level L, whose smaller code a camera reads more easily off a screen.
    pub fn of(text: &str) -> Option<QrMatrix> {
        let m = encode(text, Level::M);
        match m {
            Some(m) if m.size <= WIDEST_M => Some(m),
            m => encode(text, Level::L).or(m),
        }
    }

    /// Whether the module at `x`, `y` is dark.
    pub fn dark(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.size + x]
    }

    /// The code in `r` of `canvas`: each module a whole number of pixels, so no edge is blurred, in the middle of it with
    /// the quiet zone round them.
    pub fn draw(&self, canvas: &Canvas, r: Rect) {
        let mut paint = Paint::default();
        paint.set_anti_alias(true).set_color(Color::WHITE);
        canvas.draw_rect(r, &paint);
        paint.set_color(Color::BLACK);
        let span = (self.size + QUIET * 2) as f32;
        let module = (r.width().min(r.height()) / span).floor().max(1.0);
        let start = |room: f32| ((room - module * span) / 2.0).floor() + module * QUIET as f32;
        let (left, top) = (r.left + start(r.width()), r.top + start(r.height()));
        for y in 0..self.size {
            let mut x = 0;
            while x < self.size {
                let run = (x..self.size).take_while(|at| self.dark(*at, y)).count();
                if run > 0 {
                    let (across, down) = (left + x as f32 * module, top + y as f32 * module);
                    canvas.draw_rect(Rect::from_xywh(across, down, run as f32 * module, module), &paint);
                }
                x += run.max(1);
            }
        }
    }
}

/// Bits, the first of them the highest.
#[derive(Default)]
struct Bits(Vec<bool>);

impl Bits {
    fn put(&mut self, value: usize, count: usize) {
        self.0.extend((0..count).rev().map(|i| value >> i & 1 == 1));
    }

    fn words(&self) -> Vec<u8> {
        self.0.chunks(8).map(|word| word.iter().fold(0, |all, bit| all << 1 | u8::from(*bit))).collect()
    }
}

/// What a text is written in: the first of these that holds all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Digits,
    Alphanumeric,
    Bytes,
}

impl Mode {
    /// `Encoder.chooseMode`.
    fn of(text: &str) -> Self {
        if text.is_empty() || !text.bytes().all(|b| ALPHABET.contains(&b)) {
            Mode::Bytes
        } else if text.bytes().all(|b| b.is_ascii_digit()) {
            Mode::Digits
        } else {
            Mode::Alphanumeric
        }
    }

    /// Its four bits.
    fn bits(self) -> usize {
        match self {
            Mode::Digits => 0b0001,
            Mode::Alphanumeric => 0b0010,
            Mode::Bytes => 0b0100,
        }
    }

    /// How many bits say how many characters there are, at the version `at` from the first.
    fn count_bits(self, at: usize) -> usize {
        let step = match at + 1 {
            ..=9 => 0,
            10..=26 => 1,
            _ => 2,
        };
        match self {
            Mode::Digits => 10 + step * 2,
            Mode::Alphanumeric => 9 + step * 2,
            Mode::Bytes => 8 + step.min(1) * 8,
        }
    }

    /// `text` in it, and how many characters that is.
    fn write(self, text: &str) -> (usize, Bits) {
        let mut bits = Bits::default();
        if self == Mode::Bytes {
            // Latin-1, a character it has not a question mark, as Kotlin's bytes are.
            let units: Vec<u8> = text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect();
            for unit in &units {
                bits.put(usize::from(*unit), 8);
            }
            return (units.len(), bits);
        }
        let values: Vec<usize> = text.bytes().filter_map(|b| ALPHABET.iter().position(|a| *a == b)).collect();
        // Two characters in eleven bits and one in six; three digits in ten, two in seven and one in four.
        let (base, widths): (usize, &[usize]) = if self == Mode::Digits { (10, &[4, 7, 10]) } else { (45, &[6, 11]) };
        for some in values.chunks(widths.len()) {
            bits.put(some.iter().fold(0, |all, value| all * base + value), widths[some.len() - 1]);
        }
        (values.len(), bits)
    }
}

fn blocks(at: usize, level: Level) -> Blocks {
    match level {
        Level::L => VERSIONS[at].1,
        Level::M => VERSIONS[at].2,
    }
}

/// The data words a version holds at `level`.
fn room(at: usize, level: Level) -> usize {
    blocks(at, level).1.iter().map(|(count, data)| count * data).sum()
}

fn encode(text: &str, level: Level) -> Option<QrMatrix> {
    let mode = Mode::of(text);
    let (length, written) = mode.write(text);
    let at =
        (0..VERSIONS.len()).find(|at| (4 + mode.count_bits(*at) + written.0.len()).div_ceil(8) <= room(*at, level))?;
    let mut bits = Bits::default();
    bits.put(mode.bits(), 4);
    bits.put(length, mode.count_bits(at));
    bits.0.extend(written.0);
    let words = interleaved(&padded(bits, room(at, level)), blocks(at, level));
    let masks = (0..8).map(|mask| filled(at, level, mask, &words));
    // The first of the least penalty.
    masks.min_by_key(penalty)
}

/// The bits ended, filled to a whole word and padded to `room` words.
fn padded(mut bits: Bits, room: usize) -> Vec<u8> {
    let end = (room * 8 - bits.0.len()).min(4);
    bits.put(0, end);
    bits.put(0, bits.0.len().next_multiple_of(8) - bits.0.len());
    let mut words = bits.words();
    words.extend([0xEC, 0x11].into_iter().cycle().take(room - words.len()));
    words
}

/// The data words and their correcting ones, a word of every block at a time.
fn interleaved(words: &[u8], (correcting, blocks): Blocks) -> Vec<u8> {
    let by = generator(correcting);
    let mut rest = words;
    let mut data = Vec::new();
    for size in blocks.iter().flat_map(|(count, size)| std::iter::repeat_n(*size, *count)) {
        let (block, after) = rest.split_at(size);
        data.push(block);
        rest = after;
    }
    let checks: Vec<Vec<u8>> = data.iter().map(|block| remainder(block, &by)).collect();
    let longest = data.iter().map(|block| block.len()).max().unwrap_or(0);
    let mut out: Vec<u8> =
        (0..longest).flat_map(|i| data.iter().filter_map(move |block| block.get(i).copied())).collect();
    out.extend((0..correcting).flat_map(|i| checks.iter().map(move |check| check[i])));
    out
}

/// `a` times `b` in the field of 256 the code corrects in, whose polynomial is `0x11D`.
fn times(a: u8, b: u8) -> u8 {
    (0..8).rev().fold(0, |all, i| {
        let doubled = all << 1 ^ if all & 0x80 == 0 { 0 } else { 0x1D };
        doubled ^ if b >> i & 1 == 1 { a } else { 0 }
    })
}

/// The generator of `degree` correcting words, its leading one left out.
fn generator(degree: usize) -> Vec<u8> {
    let mut by = vec![0; degree];
    by[degree - 1] = 1;
    let mut root = 1;
    for _ in 0..degree {
        for i in 0..degree {
            by[i] = times(by[i], root) ^ by.get(i + 1).copied().unwrap_or(0);
        }
        root = times(root, 2);
    }
    by
}

/// A block's correcting words.
fn remainder(block: &[u8], by: &[u8]) -> Vec<u8> {
    let mut left = vec![0; by.len()];
    for word in block {
        let first = word ^ left.remove(0);
        left.push(0);
        for (l, b) in left.iter_mut().zip(by) {
            *l ^= times(*b, first);
        }
    }
    left
}

/// Modules as they are laid: none where nothing stands yet.
struct Laid {
    size: usize,
    at: Vec<Option<bool>>,
}

impl Laid {
    fn put(&mut self, x: usize, y: usize, dark: bool) {
        self.at[y * self.size + x] = Some(dark);
    }

    /// A finder with its middle at `x`, `y`, and the light line round it as far as the code goes.
    fn finder(&mut self, x: usize, y: usize) {
        for (dy, dx) in (0..9).flat_map(|dy| (0..9).map(move |dx| (dy, dx))) {
            let (Some(across), Some(down)) = ((x + dx).checked_sub(4), (y + dy).checked_sub(4)) else { continue };
            if across < self.size && down < self.size {
                let ring = dx.abs_diff(4).max(dy.abs_diff(4));
                self.put(across, down, ring != 2 && ring != 4);
            }
        }
    }

    /// An alignment pattern with its middle at `x`, `y`.
    fn alignment(&mut self, x: usize, y: usize) {
        for (dy, dx) in (0..5).flat_map(|dy| (0..5).map(move |dx| (dy, dx))) {
            self.put(x + dx - 2, y + dy - 2, dx.abs_diff(2).max(dy.abs_diff(2)) != 1);
        }
    }
}

/// `value` with its remainder by `by` after it, as the format's and the version's words are kept.
fn checked(value: u32, by: u32) -> u32 {
    let degree = by.ilog2();
    let mut left = value << degree;
    while left != 0 && left.ilog2() >= degree {
        left ^= by << (left.ilog2() - degree);
    }
    value << degree | left
}

/// Whether `mask` turns the module at `x`, `y`.
fn turns(mask: u32, x: usize, y: usize) -> bool {
    0 == match mask {
        0 => (y + x) % 2,
        1 => y % 2,
        2 => x % 3,
        3 => (y + x) % 3,
        4 => (y / 2 + x / 3) % 2,
        5 => y * x % 2 + y * x % 3,
        6 => (y * x % 2 + y * x % 3) % 2,
        _ => (y * x % 3 + (y + x) % 2) % 2,
    }
}

/// The whole code under `mask`.
fn filled(at: usize, level: Level, mask: u32, words: &[u8]) -> QrMatrix {
    let size = 21 + at * 4;
    let mut laid = Laid { size, at: vec![None; size * size] };
    for (x, y) in [(3, 3), (size - 4, 3), (3, size - 4)] {
        laid.finder(x, y);
    }
    let centres = VERSIONS[at].3;
    for (x, y) in centres.iter().flat_map(|y| centres.iter().map(move |x| (*x, *y))) {
        if laid.at[y * size + x].is_none() {
            laid.alignment(x, y);
        }
    }
    for i in 8..size - 8 {
        laid.put(i, 6, i % 2 == 0);
        laid.put(6, i, i % 2 == 0);
    }
    laid.put(8, size - 8, true);
    let format = checked(level.bits() << 3 | mask, 0x537) ^ 0x5412;
    for i in 0..15 {
        let dark = format >> i & 1 == 1;
        let (x, y) = match i {
            0..=5 => (8, i),
            6 | 7 => (8, i + 1),
            8 => (7, 8),
            _ => (14 - i, 8),
        };
        laid.put(x, y, dark);
        if i < 8 { laid.put(size - 1 - i, 8, dark) } else { laid.put(8, size + i - 15, dark) }
    }
    if at >= 6 {
        let version = checked(at as u32 + 1, 0x1F25);
        for i in 0..18 {
            let dark = version >> i & 1 == 1;
            laid.put(i / 3, size - 11 + i % 3, dark);
            laid.put(size - 11 + i % 3, i / 3, dark);
        }
    }
    // The words from the foot of the right side, up and down two columns at a time, past the upright timing.
    let mut bits = words.iter().flat_map(|word| (0..8).rev().map(move |i| word >> i & 1 == 1));
    let mut right = size - 1;
    let mut up = true;
    loop {
        for i in 0..size {
            let y = if up { size - 1 - i } else { i };
            for x in [right, right - 1] {
                if laid.at[y * size + x].is_none() {
                    let dark = bits.next().unwrap_or(false);
                    laid.put(x, y, dark ^ turns(mask, x, y));
                }
            }
        }
        up = !up;
        right = match right {
            1 => break,
            8 => 5,
            right => right - 2,
        };
    }
    QrMatrix { size, dark: laid.at.into_iter().map(|dark| dark.unwrap_or(false)).collect() }
}

/// How hard a code is to read, as the standard's four rules count it and `ZXing` reads them: the pattern that looks like a
/// finder counts only where the four light modules by it are inside the code.
fn penalty(code: &QrMatrix) -> usize {
    let size = code.size;
    let mut all = 0;
    for turned in [false, true] {
        let dark = |line: usize, i: usize| if turned { code.dark(line, i) } else { code.dark(i, line) };
        for line in 0..size {
            let mut run = 0;
            for i in 0..size {
                run = if i > 0 && dark(line, i) == dark(line, i - 1) { run + 1 } else { 1 };
                all += match run {
                    5 => 3,
                    6.. => 1,
                    _ => 0,
                };
            }
            let light = |from: usize, to: usize| to <= size && (from..to).all(|i| !dark(line, i));
            for i in 0..size.saturating_sub(6) {
                let like = (0..7).all(|at| dark(line, i + at) != matches!(at, 1 | 5));
                if like && (i >= 4 && light(i - 4, i) || light(i + 7, i + 11)) {
                    all += 40;
                }
            }
        }
    }
    for (x, y) in (0..size - 1).flat_map(|y| (0..size - 1).map(move |x| (x, y))) {
        let one = code.dark(x, y);
        if [(x + 1, y), (x, y + 1), (x + 1, y + 1)].into_iter().all(|(x, y)| code.dark(x, y) == one) {
            all += 3;
        }
    }
    let (dark, total) = (code.dark.iter().filter(|dark| **dark).count(), size * size);
    all + (dark * 2).abs_diff(total) * 10 / total * 10
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `length` of the mode's characters, one after another by a rule the pins' writer shares.
    fn text(length: usize) -> String {
        let mut r = length as u64;
        let mut next = || {
            r = (r * 1_103_515_245 + 12_345) & 0x7fff_ffff;
            char::from(ALPHABET[(r >> 8) as usize % 45])
        };
        (0..length).map(|_| next()).collect()
    }

    /// FNV-1a over the modules, row by row.
    fn hash(code: &QrMatrix) -> u64 {
        code.dark.iter().fold(0xcbf2_9ce4_8422_2325, |h, dark| (h ^ u64::from(*dark)).wrapping_mul(0x0100_0000_01b3))
    }

    /// `fixtures/ui/qr/modules.txt`: the shortest and the longest text of every version at both levels, each with its
    /// code's width and the hash of its modules, written by `ZXing` 3.5.4's own `Encoder`.
    #[test]
    fn every_version_at_both_levels_is_the_code_zxing_makes() {
        let pins = include_str!("../../../../fixtures/ui/qr/modules.txt");
        let mut held = 0;
        for line in pins.lines() {
            let said: Vec<&str> = line.split(' ').collect();
            let length = said[0].parse().expect("a length");
            let level = if said[1] == "L" { Level::L } else { Level::M };
            let code = encode(&text(length), level).unwrap_or_else(|| panic!("no code: {line}"));
            assert_eq!(format!("{} {:x}", code.size, hash(&code)), said[2..].join(" "), "{line}");
            held += 1;
        }
        assert_eq!(held, 160, "forty versions, their first and last lengths, at two levels");
        assert_eq!(encode(&text(4297), Level::L), None, "a character past the last version");
        assert_eq!(encode(&text(3392), Level::M), None);
    }

    #[test]
    fn level_m_is_kept_to_version_25_and_l_is_past_it() {
        let size = |length| QrMatrix::of(&text(length)).map(|code| code.size);
        let m = |length| encode(&text(length), Level::M).map(|code| code.size);
        assert_eq!((size(1451), m(1451)), (Some(117), Some(117)), "the longest M at version 25");
        assert_eq!((size(1452), m(1452)), (Some(105), Some(121)), "and one past it at L");
        assert_eq!(QrMatrix::of(&text(4297)), None);
    }

    /// `fixtures/ui/qr/words.txt`: a slide's own words, by `ZXing` through `QrMatrix.of` (`SlideKindsPicturesTest`), each the
    /// code's width, the hash of its modules and the words.
    #[test]
    fn any_words_are_the_code_zxing_makes() {
        let pins = include_str!("../../../../fixtures/ui/qr/words.txt");
        let wrong: Vec<&str> = pins
            .lines()
            .filter(|line| {
                let mut said = line.splitn(3, ' ');
                let theirs = (said.next(), said.next());
                let words = said.next().unwrap_or_default();
                let ours = QrMatrix::of(words).map(|code| (code.size.to_string(), format!("{:x}", hash(&code))));
                theirs != ours.as_ref().map_or((None, None), |(size, hash)| (Some(size.as_str()), Some(hash.as_str())))
            })
            .collect();
        assert!(wrong.is_empty() && pins.lines().count() > 30, "{wrong:?}");
    }
}
