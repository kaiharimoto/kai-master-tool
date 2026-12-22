//! The documents the Kotlin app keeps in its preferences table, as it reads and writes them.
//!
//! `generated` declares every class they reach, written by `cargo xtask stored` from Kotlin's own serializers. What a
//! serializer does not say (`sanitised()`, a default that reads another property) is written here by hand, and
//! `documents` reads and writes each document as the app does.

pub mod documents;
pub mod generated;
pub mod in_force;
pub mod sanitise;
