//! What the crews keep on this device (`neue/ai/crew`), read and changed without one running: the schedules a desk said yes to
//! ([`schedules`]) and the writes that wait for the person's Keep ([`reviews`]). The crews' own runs are R6.7d's.

pub mod reviews;
pub mod schedules;

/// A random UUID's shape (`UUID.randomUUID()`), of the system's own random numbers.
///
/// # Errors
///
/// The system gave none.
pub fn uuid() -> Result<String, String> {
    let mut bits = [0; 16];
    getrandom::fill(&mut bits).map_err(|why| why.to_string())?;
    bits[6] = bits[6] & 0x0f | 0x40;
    bits[8] = bits[8] & 0x3f | 0x80;
    let digit = |n: u8| char::from(b"0123456789abcdef"[usize::from(n)]);
    let mut out = String::new();
    for (at, byte) in bits.into_iter().enumerate() {
        if [4, 6, 8, 10].contains(&at) {
            out.push('-');
        }
        out.extend([digit(byte >> 4), digit(byte & 0x0f)]);
    }
    Ok(out)
}
