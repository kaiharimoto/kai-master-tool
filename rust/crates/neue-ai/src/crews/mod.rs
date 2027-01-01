//! Ai's crews (`neue/ai/crew`): agents a conversation starts to work at once. An engine at work ([`hosted`]), every crew of the
//! app's ([`running`], [`asked`]), one agent of one ([`agent`]), the crews' tools ([`tools`]), an Ai vs Ai seat as a task
//! ([`seat`]), the questions that wait for the person ([`tray`]); and what is kept of them on this device: the schedules a desk
//! said yes to ([`schedules`]), the writes that wait for the person's Keep ([`reviews`]) and what was read from outside
//! ([`outside`]). Old ones are cleared once a day ([`clearing`]).

pub mod agent;
pub mod asked;
mod beside;
pub mod carry_on;
pub mod clearing;
pub mod cut_calls;
mod handing;
pub mod hosted;
pub mod keeper;
pub mod outside;
pub mod reviews;
pub mod running;
pub mod schedule_runs;
pub mod schedules;
pub mod seat;
pub mod start;
pub mod tools;
pub mod tray;

pub use beside::LookedAt;

/// `take(n)`: its first `n` UTF-16 units.
pub(crate) fn take(text: &str, n: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&units)
}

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
