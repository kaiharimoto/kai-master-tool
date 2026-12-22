//! `core/ai/rules`: the rules Ai plays by and where its rulings come from: the primer always in its prompt
//! ([`rules_primer`]) and the edge cases ([`game_rules_skill`]); Konami's OCG documentation ([`ygo_org`]); and Yugipedia's
//! pages ([`yugipedia`]), their wikitext read as words ([`wikitext`]). The addresses and the reading only: fetching is
//! the app's.
//!
//! Parity lanes: `ai-skills`, `ai-rules`, and `banlist-store` (Yugipedia's titles).

pub mod game_rules_skill;
pub mod rules_primer;
pub mod wikitext;
pub mod ygo_org;
pub mod yugipedia;
