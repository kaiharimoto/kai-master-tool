//! The Lounge (`docs/LOUNGE.md`, `docs/rust/LOUNGE-PAGE.md`): friends duel at the person's tables from a browser. The rooms
//! ([`host`]) are kept on the person's own computer and nowhere else; [`center`] opens and closes them there, and a member's
//! side ([`client`], [`lobby`]) is the same in a friend's browser and in the app's own window.

mod aloud;
pub mod cards;
pub mod center;
pub mod client;
pub(crate) mod desk;
pub use desk::open as open_desk;
pub mod guest;
mod guest_decks;
pub mod host;
pub mod lobby;
pub(crate) mod sides;
pub mod speaker;
