//! The host of a Lounge's name: what of the one they typed they go by, and the name nobody but they go by (IMPROVEMENTS 107). A host who has said no name is [`NAMELESS`] in the list and *the
//! host* in a sentence ([`Lounge::host`]), so a guest of such a name would pass for them.
//!
//! No lane: this is the Rust app's alone, held by `neue-core/tests/hosts_name.rs`.
//!
//! [`NAMELESS`]: super::rooms::NAMELESS
//! [`Lounge::host`]: super::rooms::Lounge::host

use super::lounge_rules::{NICK_MAX, in_a_name};
use super::lounge_words::{self, TABLE};
use crate::kotlin;

/// Whether a guest called `nick` would pass for the host: *Host* or *the host* in any case, with a number or anything but letters about
/// them. Nobody else is let in under such a name.
#[must_use]
pub fn reads_as_host(nick: &str) -> bool {
    let letters: String = nick.chars().filter(|c| c.is_alphabetic()).collect();
    matches!(kotlin::lowercase(&letters).as_str(), "host" | "thehost")
}

/// Whether what a guest called `nick` says in the talk would read as the app's own: *Neue* and *Neue Master Tool*, as [`reads_as_host`] reads a name.
/// (*Ai* is a name that people have.)
#[must_use]
pub fn reads_as_app(nick: &str) -> bool {
    let letters: String = nick.chars().filter(|c| c.is_alphabetic()).collect();
    matches!(kotlin::lowercase(&letters).as_str(), "neue" | "neuemastertool")
}

/// What the host is called of the name they typed: without what no name in the Lounge has in it (an apostrophe, a sign of wonder), for they would not
/// be let into their own. Empty, which is no name given, where nothing is left or the name is the table's.
#[must_use]
pub fn fitting(typed: &str) -> String {
    let fits: Vec<u16> = lounge_words::plain(typed).encode_utf16().filter(|u| in_a_name(*u)).collect();
    let name = lounge_words::plain(&String::from_utf16_lossy(&fits));
    let name = lounge_words::plain(&String::from_utf16_lossy(&name.encode_utf16().take(NICK_MAX).collect::<Vec<_>>()));
    if kotlin::equals_ignore_case(&name, TABLE) { String::new() } else { name }
}
