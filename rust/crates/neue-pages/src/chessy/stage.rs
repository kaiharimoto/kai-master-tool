//! What of Chessy stands over the whole window (`NeueApp.kt`'s last layers): her copies, over the page and its menus. The
//! window asks here and nowhere else.

use neue_kit::kit::Kit;
use neue_kit::layout::Node;

use super::crew::Crew;
use super::pictures::Pictures;
use crate::shell::App;

/// Her layers over a window `size` pixels, the lowest first.
pub fn draw(kit: &Kit, app: &App, size: (i32, i32)) -> Vec<Node> {
    let all = app.held::<Pictures>().and_then(Pictures::here);
    app.held::<Crew>().and_then(|crew| crew.draw(kit, all, size.0)).into_iter().collect()
}

/// A tick at `time`. Whether anything of her is to be drawn again.
pub fn tick(app: &mut App, time: i64) -> bool {
    if app.held::<Crew>().is_none_or(Crew::is_empty) {
        return false;
    }
    let came = app.with(|pictures: &mut Pictures, _| pictures.follow());
    came | app.with(|crew: &mut Crew, app| crew.tick(time, &app.ambient))
}

/// When she next wants one.
pub fn wakes(app: &App, time: i64) -> Option<i64> {
    app.held::<Crew>()?.wakes(time, &app.ambient)
}
