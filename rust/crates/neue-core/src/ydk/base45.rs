//! Base45 (RFC 9285), ported from `core/ydk/Base45.kt`: bytes as the 45 characters a QR code's alphanumeric mode
//! holds in 5.5 bits each. Two bytes are three characters, and a last odd byte is two. A deck's QR code is zlib,
//! then this, behind `NMT1:`.
//!
//! Parity lane: `base45`.

/// The 45 characters, in the order of their values.
pub const ALPHABET: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

/// [`ALPHABET`] as bytes. There is one alphabet: the lane that holds `encode` and `decode` holds the constant too.
const SYMBOLS: &[u8; 45] = {
    assert!(ALPHABET.len() == 45, "Base45 has 45 characters");
    match ALPHABET.as_bytes().first_chunk() {
        Some(symbols) => symbols,
        None => unreachable!(),
    }
};

/// `Base45.encode`.
#[must_use]
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(2) * 3);
    let mut pairs = bytes.chunks_exact(2);
    for pair in &mut pairs {
        let n = usize::from(pair[0]) * 256 + usize::from(pair[1]);
        out.push(char::from(SYMBOLS[n % 45]));
        out.push(char::from(SYMBOLS[n / 45 % 45]));
        out.push(char::from(SYMBOLS[n / 2025]));
    }
    if let [last] = pairs.remainder() {
        let n = usize::from(*last);
        out.push(char::from(SYMBOLS[n % 45]));
        out.push(char::from(SYMBOLS[n / 45]));
    }
    out
}

/// `Base45.decode`: the bytes, or `None` when `text` is not Base45.
///
/// It is not when a character is outside the alphabet (lower case is), when one character is left over after the
/// threes, when three characters make more than two bytes hold, or when a last two make more than one byte holds.
#[must_use]
pub fn decode(text: &str) -> Option<Vec<u8>> {
    // Kotlin measures the length in UTF-16 units and refuses on it before it looks at a character. Either way the
    // answer is `None`: a text with a character outside the alphabet is refused, and a text inside it is ASCII, a
    // byte to a unit. So the digits are read first here, which also makes the byte length the Kotlin length.
    let digits: Vec<u32> = text.bytes().map(value).collect::<Option<_>>()?;
    if digits.len() % 3 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(digits.len() / 3 * 2 + usize::from(digits.len() % 3 == 2));
    let mut threes = digits.chunks_exact(3);
    for three in &mut threes {
        let n = three[0] + three[1] * 45 + three[2] * 2025;
        let [high, low] = u16::try_from(n).ok()?.to_be_bytes();
        out.push(high);
        out.push(low);
    }
    if let [first, second] = threes.remainder() {
        out.push(u8::try_from(first + second * 45).ok()?);
    }
    Some(out)
}

fn value(symbol: u8) -> Option<u32> {
    SYMBOLS.iter().position(|s| *s == symbol).and_then(|at| u32::try_from(at).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rfcs_examples() {
        assert_eq!(encode(b"AB"), "BB8");
        assert_eq!(encode(b"Hello!!"), "%69 VD92EX0");
        assert_eq!(encode(b"base-45"), "UJCLQE7W581");
        assert_eq!(decode("QED8WEX0").as_deref(), Some(b"ietf!".as_slice()));
    }

    #[test]
    fn what_is_not_base45_is_refused() {
        assert_eq!(decode(""), Some(Vec::new()));
        assert_eq!(decode("A"), None, "one character left over");
        assert_eq!(decode("ABCD"), None);
        assert_eq!(decode("abc"), None, "lower case is outside the alphabet");
        assert_eq!(decode("GGW"), None, "65,536: more than two bytes hold");
        assert_eq!(decode("FGW"), Some(vec![0xff, 0xff]));
        assert_eq!(decode(":6"), None, "more than one byte holds");
        assert_eq!(decode("U5"), Some(vec![0xff]));
        assert_eq!(decode("\u{1f600}"), None);
    }

    #[test]
    fn every_byte_string_comes_back() {
        let mut bytes = Vec::new();
        for n in 0..=600_u32 {
            assert_eq!(decode(&encode(&bytes)).as_deref(), Some(bytes.as_slice()), "{n} bytes");
            bytes.push(u8::try_from(n.wrapping_mul(197) % 251).expect("below 251"));
        }
    }
}
