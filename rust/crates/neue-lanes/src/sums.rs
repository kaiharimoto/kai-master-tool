//! The core's own sums, each told to whoever keeps the words behind them (`neue_parity::Words`).

use neue_core::sync::sha256;

/// `sha256::hex`.
pub fn hex(bytes: &[u8]) -> String {
    let sum = sha256::hex(bytes);
    neue_parity::summed(&sum, bytes);
    sum
}

/// `sha256::hex_text`.
pub fn hex_text(text: &str) -> String {
    let sum = sha256::hex_text(text);
    neue_parity::summed(&sum, text.as_bytes());
    sum
}
