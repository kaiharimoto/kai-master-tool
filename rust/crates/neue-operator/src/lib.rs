//! Claude at your desk (`docs/phases/K.md`; `:neue`'s `neue/operator/`): a server of the app's own on this computer, for Claude
//! working for the person from outside the app. It is off until the person turns it on in Settings, and nothing else can.
//!
//! What is here is its server ([`server`]), what keeps it open ([`life`]), its reading tools ([`tools`]) and its sight of the
//! window ([`sight`]). The tools that operate, Ai's word to Claude and the lock it holds, the tunnel and the updating come
//! with Ai's own rounds; `docs/rust/handoff/rust-work-r68a.md` says where each joins.
//!
//! Every rule that can be a rule without a computer is `neue_core::operator`'s. No socket is opened here: the door is
//! `neue_net`'s, on 127.0.0.1 alone.

pub mod center;
pub mod decisions;
pub mod desk;
pub mod files;
pub mod icons;
pub mod inbox;
pub mod keys;
pub mod life;
pub mod operate;
pub mod server;
pub mod sight;
pub mod tools;
pub mod tunnel;
pub mod window;
pub mod words;
