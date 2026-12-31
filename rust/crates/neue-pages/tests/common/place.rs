//! Two devices that meet in a folder, for what a sync does to the one that did not ask.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::sync::http::Http;
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_pages::shell::App;
use neue_pages::sync;
use neue_profile::DataRoot;
use neue_store::folder_place::FolderPlace;
use neue_store::secrets::Secrets;

/// A sync's one place, a folder.
struct AFolder;

impl sync::Ways for AFolder {
    fn folder(&self, folder: &str, device: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        Ok(Box::new(FolderPlace::new(Path::new(folder)).of(device)))
    }
    fn folder_label(&self, folder: &str) -> String {
        folder.to_string()
    }
    fn web_dav(&self, _: &str) -> Result<Box<dyn Http>, String> {
        Err("Not here.".into())
    }
    fn drive(&self) -> Option<sync::Drive> {
        None
    }
    fn way_back(&self) -> Option<&'static str> {
        None
    }
    fn come_back(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> Result<String, SyncError> {
        Err(SyncError::said("Nobody came back."))
    }
    fn random(&self, length: usize) -> Result<String, SyncError> {
        Ok("r".repeat(length))
    }
}

/// A sync under way waited for.
pub fn synced(app: &mut App) {
    let begun = Instant::now();
    while sync::running(app) {
        assert!(begun.elapsed() < Duration::from_mins(1), "the sync never ends");
        sync::follow(app);
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// `app` called `name`, synced with the folder `place` for the first time.
pub fn meets(app: &mut App, name: &str, place: &Path) {
    app.device = name.into();
    let secrets = Secrets::new(app.folder.clone().expect("a folder"), None);
    sync::reached_by(app, Arc::new(AFolder), secrets);
    sync::folder_chosen(app, place.to_str().expect("its name"));
    synced(app);
}

/// The file at `path`, held so that the app can neither read it nor take it away until what this gives is let go of. On Linux and the
/// Mac it has a second name beside, which the wall refuses; on Windows, where the wall cannot count a file's names, another program has
/// it open for itself.
#[must_use]
pub fn held(root: &DataRoot, path: &str) -> std::fs::File {
    let at = root.file_path(path).expect("a path");
    #[cfg(windows)]
    let mut open = {
        use std::os::windows::fs::OpenOptionsExt;
        let mut open = std::fs::OpenOptions::new();
        open.share_mode(0);
        open
    };
    #[cfg(not(windows))]
    let mut open = {
        std::fs::hard_link(&at, root.file_path("elsewhere.json").expect("a path")).expect("a second name");
        std::fs::OpenOptions::new()
    };
    open.read(true).open(at).expect("held")
}
