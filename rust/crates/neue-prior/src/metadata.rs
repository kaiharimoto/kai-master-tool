//! What an ONNX file says of itself (`metadata_props`, field 14 of `ModelProto`): pairs of words, which the engine reads past.
//! The file is Protocol Buffers: each field is its number and its kind in a varint, then its value.

/// `ModelProto.metadata_props`.
const PROPS: u64 = 14;
/// `StringStringEntryProto`'s two.
const KEY: u64 = 1;
const VALUE: u64 = 2;

/// A whole number from the front of `at`, seven bits a byte, the least first.
fn varint(at: &mut &[u8]) -> Option<u64> {
    let mut whole = 0_u64;
    for shift in (0..64).step_by(7) {
        let (byte, rest) = at.split_first()?;
        *at = rest;
        whole |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(whole);
        }
    }
    None
}

/// The first `n` bytes of `at`.
fn taken<'a>(at: &mut &'a [u8], n: u64) -> Option<&'a [u8]> {
    let (front, rest) = at.split_at_checked(usize::try_from(n).ok()?)?;
    *at = rest;
    Some(front)
}

/// The next field: its number, and its bytes where it is a string or a message of its own.
fn field<'a>(at: &mut &'a [u8]) -> Option<(u64, Option<&'a [u8]>)> {
    let key = varint(at)?;
    let held = match key & 7 {
        0 => varint(at).map(|_| None),
        1 => taken(at, 8).map(|_| None),
        2 => {
            let long = varint(at)?;
            taken(at, long).map(Some)
        }
        5 => taken(at, 4).map(|_| None),
        _ => None,
    };
    Some((key >> 3, held?))
}

/// Every pair in the order it is written; none when the file is not one, or ends before it is whole.
pub(super) fn read(mut file: &[u8]) -> Option<Vec<(String, String)>> {
    let mut out = Vec::new();
    while !file.is_empty() {
        let (PROPS, Some(mut entry)) = field(&mut file)? else { continue };
        let (mut key, mut value) = (String::new(), String::new());
        while !entry.is_empty() {
            let (number, words) = field(&mut entry)?;
            let words = || words.map(|w| String::from_utf8_lossy(w).into_owned()).unwrap_or_default();
            match number {
                KEY => key = words(),
                VALUE => value = words(),
                _ => {}
            }
        }
        out.push((key, value));
    }
    Some(out)
}
