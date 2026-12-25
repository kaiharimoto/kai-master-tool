//! `core/ydk/DeckFile.kt`: a deck file as another program or a person's disk has it, before [`super::ydk_codec`] reads its
//! lines: which words its bytes are, and whether there is a deck in it at all.

use super::ydk_codec::YdkParseResult;

/// `LOOKED_AT`: how much of a file is looked at for the zeros of UTF-16.
const LOOKED_AT: usize = 1024;

/// `text`: the words in `bytes`. UTF-8, as every deck editor writes; or UTF-16, which Windows' Notepad calls "Unicode" (B873):
/// by the mark it begins with, or, where that is missing, by the zero that is one half of every digit's two bytes. What is
/// not a letter in either is U+FFFD, and its line is skipped as any odd line is.
#[must_use]
pub fn text(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => match zeros(bytes) {
            Some(1) => utf16(bytes, u16::from_le_bytes),
            Some(_) => utf16(bytes, u16::from_be_bytes),
            None => String::from_utf8_lossy(bytes).into_owned(),
        },
    }
}

/// `refusal`: why the file called `name` takes nobody's place on the builder, or none where it holds a deck (B870). A file that
/// carries a payload is a deck's however few cards it has.
#[must_use]
pub fn refusal(name: &str, read: &YdkParseResult) -> Option<String> {
    if read.document.deck.total_cards() > 0 || read.document.is_ydkx() {
        return None;
    }
    let why = match read.warnings.len() {
        0 => "holds no cards".to_string(),
        1 => "holds no cards: its one line could not be read".to_string(),
        n => format!("holds no cards: {n} lines in it could not be read"),
    };
    Some(format!("\u{201c}{name}\u{201d} {why}. Your deck is as it was."))
}

/// `zeros`: which byte of each two is the high one, where at least half of them are zero there and fewer are in the other.
fn zeros(bytes: &[u8]) -> Option<usize> {
    let looked = &bytes[..bytes.len().min(LOOKED_AT)];
    let count = |at: usize| looked.chunks_exact(2).filter(|two| two[at] == 0).count();
    let (first, second, pairs) = (count(0), count(1), looked.len() / 2);
    if second > first && second * 2 >= pairs {
        Some(1)
    } else if first > second && first * 2 >= pairs {
        Some(0)
    } else {
        None
    }
}

/// `utf16`: half of a pair alone is U+FFFD, and a last odd byte nothing.
fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = bytes.chunks_exact(2).map(|two| unit([two[0], two[1]]));
    char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
}
