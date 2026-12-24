//! Seminars on screen (`seminar/SeminarViews.kt`): the [`bar`] of the one being recorded or written out, the card before one is
//! begun ([`start`]), the [`list`] of those kept and Ai's lesson from one ([`learn`]). Recording, writing out and keeping them is [`crate::seminars`].

pub mod bar;
pub(super) mod learn;
pub mod list;
pub mod start;

use neue_core::ai::seminar::seminar::Seminar;
use neue_core::kotlin;

/// What it is called.
fn called(s: &Seminar) -> &str {
    let named = [&s.title, &s.deck_name].into_iter().find(|name| !kotlin::is_blank(name));
    named.map_or("A seminar", String::as_str)
}
