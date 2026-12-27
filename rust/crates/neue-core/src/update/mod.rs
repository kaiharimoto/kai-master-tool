//! What a release is to the updater (`core/update` in the Kotlin tree).

pub mod app_version;
pub mod download;
pub mod github_release_api;
pub mod mac_install;
pub mod notes_text;
pub mod release_track;
pub mod update_checker;

pub use app_version::AppVersion;
