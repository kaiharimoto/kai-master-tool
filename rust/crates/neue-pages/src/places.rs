//! Where a setting is, said as Settings draws it: *Settings › Assistant › Permissions* (B950).
//!
//! Kotlin's sentences name places Settings does not have, and the studio's pictures were drawn with them. So a sentence that
//! stands in one of those gives Kotlin's words as well, and only the tests that hold a window to its picture ask for them
//! ([`as_the_studio`]). At the switch the pictures are ours and both go.

use std::cell::Cell;

use neue_core::settings::settings_catalog::SettingsTopic;

thread_local! {
    static STUDIO: Cell<bool> = const { Cell::new(false) };
}

/// The place of `topic`, and of its row `row`; `kotlins` is what Kotlin calls it after *Settings ›*.
#[must_use]
pub fn to(topic: SettingsTopic, row: Option<&str>, kotlins: &str) -> String {
    if STUDIO.get() {
        return format!("Settings \u{203a} {kotlins}");
    }
    let row = row.map_or_else(String::new, |row| format!(" \u{203a} {row}"));
    format!("Settings \u{203a} {} \u{203a} {}{row}", topic.family().title(), topic.title())
}

/// Says places as Kotlin does on this thread, for a window held to the studio's picture of it.
pub fn as_the_studio(on: bool) {
    STUDIO.set(on);
}
