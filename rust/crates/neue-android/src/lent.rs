//! The data folder lent to the system's Files app (`DataFolderProvider.java`), which asks whether or not the app is open: the folder
//! opened as the app opens it, and `neue_host::lent` asked. A folder the app has not made yet is not made for the asking, and
//! is lent as an empty one.

use std::fs::File;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use neue_host::lent;
use neue_profile::{DataRoot, FOLDER_LINUX, MARKER};

/// The folder, once it was there: it stands where it stands for as long as the process does.
static ROOT: Mutex<Option<DataRoot>> = Mutex::new(None);

fn folder(files: &str) -> Option<DataRoot> {
    let mut kept = ROOT.lock().unwrap_or_else(PoisonError::into_inner);
    if kept.is_none() {
        let files = Path::new(files);
        if files.join(FOLDER_LINUX).join(MARKER).is_file() {
            *kept = DataRoot::open_android(files).ok();
        }
    }
    kept.clone()
}

/// The document `id`, or what is `inside` it, a line each.
pub fn said(files: &str, id: &str, inside: bool) -> Option<String> {
    lent::said(folder(files).as_ref(), id, inside)
}

/// A file of it, opened to be read.
pub fn opened(files: &str, id: &str, mode: &str) -> Option<File> {
    lent::open(&folder(files)?, id, mode)
}
