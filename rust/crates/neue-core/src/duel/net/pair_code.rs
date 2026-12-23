//! `core/duel/net/PairCode.kt`: how a guest finds a host on the same network: its IPv4 address, its port and a secret of
//! sixteen bits, in thirteen characters to read out, or as a QR code. Crockford's base 32.
//!
//! Parity lane: `duel-wire`.

use crate::kotlin;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const DIGITS: usize = 13;
const QR: &str = "NMTDUEL:";

/// `PairCode.Table`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// `host`.
    pub host: String,
    /// `port`.
    pub port: i32,
    /// `secret`.
    pub secret: i32,
}

/// `encode(t)`: the code of a table, or none for one no code can name.
#[must_use]
pub fn encode(table: &Table) -> Option<String> {
    let byte = |part: &str| kotlin::to_int_or_null(part).and_then(|n| u8::try_from(n).ok());
    let parts: Vec<u8> = table.host.split('.').filter_map(byte).collect();
    let host: [u8; 4] = parts.try_into().ok()?;
    let port = u16::try_from(table.port).ok().filter(|p| *p > 0)?;
    let secret = u64::from(table.secret.cast_unsigned() & 0xffff);
    let mut left = (u64::from(u32::from_be_bytes(host)) << 32) | (u64::from(port) << 16) | secret;
    let mut digits = [0; DIGITS];
    for digit in digits.iter_mut().rev() {
        *digit = left % 32;
        left /= 32;
    }
    let mut out = String::new();
    for (i, digit) in digits.into_iter().enumerate() {
        if i == 4 || i == 8 {
            out.push('-');
        }
        out.push(char::from(*ALPHABET.get(usize::try_from(digit).ok()?)?));
    }
    Some(out)
}

/// `decode(code)`: the table a code names; a typed I, L or O reads as 1, 1 or 0.
#[must_use]
pub fn decode(code: &str) -> Option<Table> {
    let upper = kotlin::uppercase(code);
    let mut left: u64 = 0;
    let mut digits = 0;
    for unit in upper.encode_utf16().filter(|u| kotlin::is_letter_or_digit(*u)) {
        let read = match u8::try_from(unit).ok()? {
            b'I' | b'L' => b'1',
            b'O' => b'0',
            other => other,
        };
        let value = u64::try_from(ALPHABET.iter().position(|c| *c == read)?).ok()?;
        // Thirteen digits are 65 bits; the first may carry only the top four.
        if digits == DIGITS || (digits == 0 && value > 15) {
            return None;
        }
        left = (left << 5) | value;
        digits += 1;
    }
    let [host @ .., port_high, port_low, high, low] = left.to_be_bytes();
    let port = i32::from(u16::from_be_bytes([port_high, port_low]));
    (digits == DIGITS && port != 0).then(|| Table {
        host: host.map(|b| b.to_string()).join("."),
        port,
        secret: i32::from(u16::from_be_bytes([high, low])),
    })
}

/// `qr(code)`: a code's QR text.
#[must_use]
pub fn qr(code: &str) -> String {
    format!("{QR}{code}")
}

/// `fromQr(text)`.
#[must_use]
pub fn from_qr(text: &str) -> Option<Table> {
    let text = kotlin::trim(text);
    decode(text.strip_prefix(QR).unwrap_or(text))
}
