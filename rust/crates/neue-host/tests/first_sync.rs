//! A new install's first sync with a folder that somebody has used for a year: what is said then is of what the person chose here, and never of
//! what the app wrote by itself as it was set up and looked round in (B1856).

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::stored::generated::NeueTheme;
use neue_core::sync::http::Http;
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::ai::face::hold_still;
use neue_pages::desk::{Button, Input};
use neue_pages::prep::Prep;
use neue_pages::shell::PageId;
use neue_pages::start;
use neue_pages::sync::{self, Drive, Ways};
use neue_profile::DataRoot;
use neue_store::folder_place::FolderPlace;
use neue_store::secrets::Secrets;

struct Folder;

impl Ways for Folder {
    fn folder(&self, folder: &str, device: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        Ok(Box::new(FolderPlace::new(Path::new(folder)).of(device)))
    }
    fn folder_label(&self, folder: &str) -> String {
        folder.into()
    }
    fn web_dav(&self, _: &str) -> Result<Box<dyn Http>, String> {
        Err("None here.".into())
    }
    fn drive(&self) -> Option<Drive> {
        None
    }
    fn come_back(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> Result<String, SyncError> {
        Err(SyncError::said("Nobody."))
    }
    fn random(&self, length: usize) -> Result<String, SyncError> {
        Ok("r".repeat(length))
    }
}

/// The app as it opens on a folder with nothing in it.
struct New {
    _dir: tempfile::TempDir,
    root: DataRoot,
    host: Host,
    surface: skia_safe::Surface,
}

impl New {
    fn opened(name: &str, android: bool) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
        hold_still(&mut host.app, true);
        (host.app.android, host.app.version, host.app.device) = (android, "2.0.0".into(), name.into());
        if android {
            host.set_window(1080, 2340, 2.625);
        } else {
            host.set_window(1600, 900, 1.0);
        }
        sync::reached_by(&mut host.app, Arc::new(Folder), Secrets::new(root.clone(), None));
        let surface = skia_safe::surfaces::raster_n32_premul((64, 64)).expect("a canvas");
        let mut new = New { _dir: dir, root, host, surface };
        new.turns(3);
        new
    }

    fn turns(&mut self, times: usize) {
        for _ in 0..times {
            self.host.dispatch(Input::Tick);
            self.host.invalidate();
            self.host.tick();
            self.host.lay_out().expect("a page");
            self.host.paint(self.surface.canvas());
        }
    }

    fn press(&mut self, name: &str) -> bool {
        self.host.lay_out().expect("a page");
        let Some(at) = self.host.laid().and_then(|laid| laid.placed.press_at(name)) else { return false };
        let (x, y) = (at[0].midpoint(at[2]), at[1].midpoint(at[3]));
        self.host.dispatch(Input::Pressed(x, y, Button::Primary, false));
        self.host.dispatch(Input::Released(x, y, Button::Primary));
        self.turns(2);
        true
    }

    fn says(&mut self) -> Vec<String> {
        self.host.lay_out().expect("a page").placed.readings().into_iter().map(|read| read.value).collect()
    }

    /// The setup gone through as it is, but for what `chooses` presses where it is offered; then every page looked at, and the window resized.
    fn set_up(&mut self, chooses: &[&str]) {
        start::offer(&mut self.host.app, false);
        self.turns(1);
        let mut steps = 0;
        while start::open(&self.host.app) {
            steps += 1;
            assert!(steps < 30, "it never ends");
            for name in chooses {
                self.press(name);
            }
            assert!(
                self.press("start:next") || self.press("start:enough"),
                "no way on from step {steps}: {:?}",
                self.says()
            );
        }
        assert!(steps > 3, "{steps} steps");
        for page in PageId::ALL {
            self.host.app.go(page, None);
            self.turns(3);
        }
        self.host.app.go(PageId::Builder, None);
        if !self.host.app.android {
            self.host.set_window(1100, 760, 1.0);
        }
        self.turns(3);
    }

    fn syncs(&mut self, folder: &Path) {
        sync::folder_chosen(&mut self.host.app, &folder.display().to_string());
        let begun = Instant::now();
        while sync::last_at(&self.host.app).is_none() || sync::running(&self.host.app) {
            assert!(begun.elapsed() < Duration::from_mins(1), "{}", sync::status(&self.host.app));
            std::thread::sleep(Duration::from_millis(2));
            self.turns(1);
        }
    }

    fn said(&self) -> String {
        self.host.app.notes.said().map(|note| note.words().to_string()).unwrap_or_default()
    }

    fn kept(&self) -> Vec<String> {
        self.root.files("sync/kept").unwrap_or_default()
    }
}

/// A folder with a year of somebody's in it: every setting that setup asks for is other than it is on a new device.
fn a_year(folder: &Path) {
    let mut old = New::opened("Old", false);
    old.host.app.update_settings(|s| {
        (s.theme, s.foil, s.genesys, s.genesys_cap) = (NeueTheme::Ink, "off".into(), true, 200);
        (s.contrast, s.shot_style, s.ai.name) = ("high".into(), "list".into(), "Nova".into());
    });
    old.host.app.with(|prep: &mut Prep, app| {
        let mut doc = prep.doc().clone();
        doc.profile.name = "Rowan".into();
        prep.commit(app, doc, false);
    });
    old.turns(2);
    old.syncs(folder);
    assert!(old.kept().is_empty(), "{:?}", old.kept());
}

#[test]
fn a_new_install_is_greeted_with_nothing_it_did_not_choose() {
    let folder = tempfile::tempdir().expect("a folder");
    a_year(folder.path());
    for android in [false, true] {
        let mut new = New::opened("New", android);
        new.set_up(&[]);
        new.syncs(folder.path());
        assert!(
            !new.said().contains("not the same") && new.kept().is_empty(),
            "{android}: {} {:?}",
            new.said(),
            new.kept()
        );
        let settings = new.host.app.settings();
        assert_eq!((settings.theme, settings.ai.name.as_str()), (NeueTheme::Ink, "Nova"));
        // Once it has met them, and after the app is opened again on them, there is nothing more to say.
        new.turns(5);
        assert!(!new.said().contains("not the same"), "{}", new.said());
    }
}

#[test]
fn what_the_person_chose_in_setup_is_kept_and_said() {
    let folder = tempfile::tempdir().expect("a folder");
    a_year(folder.path());
    let mut new = New::opened("New", false);
    new.set_up(&["start:foil:1"]);
    assert_eq!(new.host.app.settings().foil, "classic");
    new.syncs(folder.path());
    assert!(new.said().starts_with("Some of your settings were not the same here"), "{}", new.said());
    assert!(
        matches!(new.kept().as_slice(), [one] if one.starts_with("sync/kept/prefs/neue (from ")),
        "{:?}",
        new.kept()
    );
}
