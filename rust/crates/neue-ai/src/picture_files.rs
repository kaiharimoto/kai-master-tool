//! `neue/ai/PictureFiles.kt`: a picture kept beside a conversation or a course, by the name written there. Such a file may
//! have come from another device, so its names are read here and nowhere else: a plain name inside the pictures' own folder,
//! on its real path once every link is followed. Any other is no picture.

use std::path::{Path, PathBuf};

use neue_core::kotlin;

const CONVERSATIONS: &str = "images/";

/// `PictureFiles.ofConversation(aiRoot, name)`: `name`, as a turn has it, under Ai's folder `ai_root`.
#[must_use]
pub fn of_conversation(ai_root: &Path, name: &str) -> Option<PathBuf> {
    inside(&ai_root.join("images"), name.strip_prefix(CONVERSATIONS)?)
}

/// `PictureFiles.inside(folder, name)`: `name` in `folder`, when it is a file there.
#[must_use]
pub fn inside(folder: &Path, name: &str) -> Option<PathBuf> {
    let plain = |part: &str| {
        !kotlin::is_blank(part)
            && part != "."
            && part != ".."
            && !part.chars().any(|c| matches!(c, '\\' | ':') || c.is_control())
    };
    if !name.split('/').all(plain) {
        return None;
    }
    let file = folder.join(name);
    let (real, folder) = (neue_profile::standing(&file).ok()?, neue_profile::standing(folder).ok()?);
    (real.starts_with(folder) && real.is_file()).then_some(file)
}
