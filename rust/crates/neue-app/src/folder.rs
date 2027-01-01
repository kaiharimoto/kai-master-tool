//! The data folder this program has open, which there is one of. Every part of the app that reads or writes it has it from here: a folder on a
//! share knows whether it is held by the one that held it (B1601), and one opened a second time would know nothing of that.

use std::sync::OnceLock;

use neue_profile::{DataRoot, Refusal};

static OPEN: OnceLock<DataRoot> = OnceLock::new();

/// `root` is the one from now on, held or not.
pub fn is(root: &DataRoot) {
    let _ = OPEN.set(root.clone());
}

/// It, or the one that is to be opened where none is yet.
///
/// # Errors
///
/// As [`DataRoot::open`]'s.
pub fn own() -> Result<DataRoot, Refusal> {
    OPEN.get().map_or_else(DataRoot::open, |root| Ok(root.clone()))
}

#[cfg(test)]
mod tests {
    /// Nobody else in the app opens it.
    #[test]
    fn the_folder_is_opened_in_one_place() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let all = std::fs::read_dir(here).expect("the sources").map(|file| file.expect("a file").path());
        for file in all.filter(|file| file.is_file() && !file.ends_with("folder.rs")) {
            let text = std::fs::read_to_string(&file).expect("a source");
            let shipped = text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
            assert!(!shipped.contains("DataRoot::open()"), "{}", file.display());
        }
    }
}
