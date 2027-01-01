//! `WorldMount.kt`: a folder of the app's own that every world sees under one name (the effects library at `lib/effects/`).
//! A path under it is read, listed, written and deleted there, so no world keeps a copy of its own.

use crate::shell::App;

/// The seam for whoever owns the folder.
pub trait WorldMount {
    /// The name its paths begin with, `lib/effects/`.
    fn prefix(&self) -> &str;

    /// The app as it stands, before a world is used: a folder that goes with the deck on the builder follows it.
    fn follow(&self, _app: &App) {}

    /// From now on `deck` is gone by in place of the one on the builder, by such a folder; none is the builder's again.
    fn keeps_to(&self, _deck: Option<&str>) {}

    /// Where its files live, in the app's folder.
    fn dir(&self) -> String;

    /// Whether `rel`, a path under its name, may be read through a world.
    fn readable(&self, rel: &str) -> bool;

    /// Whether `rel` may be written or deleted through a world, by anyone.
    fn writable(&self, rel: &str) -> bool;

    /// Why `by` may not write `rel` now, when they may not.
    fn refuse(&self, _rel: &str, _by: &str) -> Option<String> {
        None
    }

    /// What a world lists of it: paths under its name, in order.
    fn listed(&self, app: &App) -> Vec<String>;

    /// `rel` was written or deleted by `by`: a line for whoever did it.
    fn changed(&self, _app: &mut App, _rel: &str, _by: &str, _deleted: bool) -> Option<String> {
        None
    }
}
