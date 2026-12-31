//! The name nobody but the host of a Lounge goes by (IMPROVEMENTS 107). A host who has said no name is [`NAMELESS`] in the list and *the
//! host* in a sentence ([`Lounge::host`]), so a guest of such a name would pass for them.
//!
//! No lane: this is the Rust app's alone, held by `neue-core/tests/hosts_name.rs`.
//!
//! [`NAMELESS`]: super::rooms::NAMELESS
//! [`Lounge::host`]: super::rooms::Lounge::host

use crate::kotlin;

/// Whether a guest called `nick` would pass for the host: *Host* or *the host* in any case, with a number or anything but letters about
/// them. Nobody else is let in under such a name.
#[must_use]
pub fn reads_as_host(nick: &str) -> bool {
    let letters: String = nick.chars().filter(|c| c.is_alphabetic()).collect();
    matches!(kotlin::lowercase(&letters).as_str(), "host" | "thehost")
}
