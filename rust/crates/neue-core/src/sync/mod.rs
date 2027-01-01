//! Sync between a person's devices (`core/sync` in the Kotlin tree): what two devices meet through ([`sync`]), what is done
//! with each item ([`sync_plan`], [`sync_engine`]), how two edits of one file become one ([`sync_merges`], [`json_merge`],
//! [`guide_merge`], [`guide_history`]), what travels of the settings and of a deck ([`synced_prefs`], [`synced_deck`]), and
//! the stores on a network as what they ask and what they make of the answer ([`http`], [`cloud_sign_in`],
//! [`cloud_stores`], [`web_dav_store`]). What names a file's content is [`sha256`].
//!
//! Nothing here opens a socket or a folder: the app hands both in.

pub mod cloud_sign_in;
pub mod cloud_stores;
pub mod gave_way;
pub mod guide_history;
pub mod guide_merge;
pub mod hash_order;
pub mod http;
pub mod json_merge;
pub mod kinds;
pub mod left_behind;
pub mod own_place;
mod playbook_twins;
pub mod sha256;
#[allow(clippy::module_inception)]
pub mod sync;
pub mod sync_engine;
pub mod sync_merges;
pub mod sync_plan;
pub mod synced_deck;
pub mod synced_prefs;
pub mod taken;
pub mod web_dav_store;
