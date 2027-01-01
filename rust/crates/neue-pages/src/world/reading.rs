//! The worlds read for the first look at them, away from the window (LATER 45): each is a file.

use neue_core::world::world::World;

use super::Worlds;
use super::files::{Kept, WorldFiles};
use crate::first_look::{First, Reads};
use crate::shell::App;

/// Each folder that may hold a world, and what its file was.
pub(super) type Read = Vec<(String, Kept<World>)>;

/// All of them, by `disk`.
pub(super) fn read(disk: &WorldFiles) -> Read {
    disk.worlds().into_iter().map(|id| (id.clone(), disk.world(&id))).collect()
}

impl First for Read {
    const NAME: &'static str = "worlds";

    fn there(app: &App) -> bool {
        app.held::<Worlds>().is_some()
    }

    fn reads(app: &App) -> Option<Reads<Self>> {
        let disk = WorldFiles::new(Some(app.folder.clone()?));
        Some(Box::new(move || read(&disk)))
    }
}

/// Whether the worlds are there to be shown.
pub(crate) fn ready(app: &mut App) -> bool {
    crate::first_look::ready::<Read>(app)
}

/// What was read, once.
pub(super) fn taken(app: &App) -> Option<Read> {
    crate::first_look::taken(app)
}

/// Other files were put in their place.
pub(crate) fn again(app: &mut App) {
    crate::first_look::again::<Read>(app);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use neue_profile::DataRoot;

    use super::*;
    use crate::first_look::held_for;
    use crate::kept_pages::{self, From};

    /// Read, and then a restore puts others in their place before the page has them: what is shown is what is there.
    #[test]
    fn what_was_read_before_a_restore_is_let_go_of() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut app = crate::sync::app_in(&root);
        let world = |title: &str| format!(r#"{{"id":"w1","title":"{title}"}}"#);
        root.create_dir("world/w1").expect("made");
        root.write("world/w1/world.json", world("Before").as_bytes()).expect("written");
        held_for(&mut app, Duration::from_mins(3));
        assert!(ready(&mut app));
        root.write("world/w1/world.json", world("Put back").as_bytes()).expect("written");
        kept_pages::read_again(&mut app, |folder| folder == "world", From::Backup);
        assert!(ready(&mut app));
        let titles = app.with(|w: &mut Worlds, _| w.list.iter().map(|w| w.title.clone()).collect::<Vec<_>>());
        assert_eq!(titles, ["Put back"]);
    }
}
