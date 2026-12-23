//! Slides made from the app's data (`ModuleDialog`).

use crate::shell::App;

pub(super) fn open(app: &mut App, _kind: &str) {
    app.missing("A module");
}
