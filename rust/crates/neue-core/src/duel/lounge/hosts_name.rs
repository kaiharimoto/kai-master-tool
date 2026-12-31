//! What the host of a Lounge is called: the name they gave, and *the host* where they gave none (IMPROVEMENTS 107).
//!
//! Every install holds the same name until its owner types one, and both apps store it, so what is stored says nothing by itself of who is
//! there. No lane: this is the Rust app's alone, held by `neue-core/tests/hosts_name.rs`.

use super::rooms::Lounge;
use crate::kotlin;

/// What a host who gave no name is called at a table.
pub const NONE: &str = "Host";

/// The stored default.
const NOBODYS: &str = "kai";

/// The name the host gave, of what is stored for it; none where nothing was typed.
#[must_use]
pub fn given(stored: &str) -> Option<&str> {
    (stored != NOBODYS && !kotlin::is_blank(stored)).then_some(kotlin::trim(stored))
}

/// What is stored for the name typed: nothing typed is the default again, and the default typed is kept with a blank after it, which is
/// how [`given`] tells the two apart. Kotlin's Lounge takes the blank off, so it reads the same name.
#[must_use]
pub fn stored(typed: &str) -> String {
    match kotlin::trim(typed) {
        "" => NOBODYS.to_string(),
        NOBODYS => format!("{NOBODYS} "),
        name => name.to_string(),
    }
}

/// Whether `nick` is [`NONE`].
#[must_use]
pub fn is_none(nick: &str) -> bool {
    kotlin::equals_ignore_case(nick, NONE)
}

/// Whether a guest called `nick` would pass for the host: [`NONE`] or *the host* in any case, with a number or anything but letters
/// about them. The host who gave no name bears no mark of their own, so nobody else is let in under such a name.
#[must_use]
pub fn reads_as_host(nick: &str) -> bool {
    let letters: String = nick.chars().filter(|c| c.is_alphabetic()).collect();
    matches!(kotlin::lowercase(&letters).as_str(), "host" | "thehost")
}

/// Whose Lounge it is, in words that stand inside a sentence. A friend's app reads it off the same list, so everyone is told of the same
/// person.
#[must_use]
pub fn of(l: &Lounge) -> &str {
    let named = l.members.iter().find(|m| m.host).map(|m| m.nick.as_str());
    named.filter(|nick| !is_none(nick)).unwrap_or("the host")
}
