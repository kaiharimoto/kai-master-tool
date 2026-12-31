//! What stands over the page and is laid out by nobody, painted after it: the words by the pointer, and the mark of what has the keys.
//! And with them which part of the window is to be painted again (`neue_kit::part`, `docs/rust/handoff/painted-in-part.md`).

use neue_core::stored::generated::MaterialSettings;
use neue_kit::kit::Kit;
use neue_kit::layout::Placed;
use neue_kit::part;
use skia_safe::{Canvas, IRect};

use crate::cursor::{self, Caption};
use crate::ground::WindowGround;
use crate::shell::{App, Shell};

/// What stood over the page as it was last painted, and how far each of it reached.
#[derive(Default, PartialEq)]
pub struct Above {
    caption: Option<Caption>,
    focus: Option<[f32; 4]>,
    reach: Vec<IRect>,
}

/// Draws it.
pub fn draw(canvas: &Canvas, kit: &Kit, (shell, app): (&Shell, &App), placed: &Placed, size: (i32, i32)) {
    if let Some(at) = shell.focus_mark(placed) {
        cursor::draw_focus(canvas, kit, at);
    }
    if let Some(caption) = shell.caption(app) {
        cursor::draw_caption(canvas, kit, caption, size);
    }
}

impl Above {
    /// What stands over `placed` now.
    pub fn of(kit: &Kit, (shell, app): (&Shell, &App), placed: &Placed, size: (i32, i32)) -> Self {
        let (caption, focus) = (shell.caption(app), shell.focus_mark(placed));
        let of = |draws: &dyn Fn(&Canvas)| part::whole_pixels(part::reach(draws));
        let words = caption.map(|c| of(&|canvas| cursor::draw_caption(canvas, kit, c, size)));
        let mark = focus.map(|at| of(&|canvas| cursor::draw_focus(canvas, kit, at)));
        Above { caption: caption.cloned(), focus, reach: words.into_iter().chain(mark).collect() }
    }

    /// Whether the same stands over `placed` now. A press takes the keys' mark away, and lays nothing out.
    pub fn is_as(&self, (shell, app): (&Shell, &App), placed: &Placed) -> bool {
        self.caption.as_ref() == shell.caption(app) && self.focus == shell.focus_mark(placed)
    }
}

/// Where the window, `placed` on its `ground` and what stands `above` it, is another than when this was last asked; none where all of it
/// may be. `above` is none for a page that was not painted yet, or was by somebody who did not ask; `was` is then the page painted before
/// it by the same kit, with what stood over that, where there is one.
pub fn changed(
    ground: &mut WindowGround,
    above: &mut Option<Above>,
    (kit, material): (&Kit, Option<&MaterialSettings>),
    of: (&Shell, &App),
    (placed, was): (&Placed, Option<(&Placed, Above)>),
    size: (i32, i32),
) -> Option<Vec<IRect>> {
    let (before, page) = match (above.take(), was) {
        (Some(above), _) => (Some(above), Some(placed)),
        (None, Some((page, above))) => (Some(above), Some(page)),
        (None, None) => (None, None),
    };
    let lights = of.1.faces.lights();
    lights.asks();
    let changed = ground.changed(kit, material, size, (placed, page));
    if !ground.is_told() {
        lights.is_not_told();
    }
    let (now, was) = match before {
        Some(before) if before.is_as(of, placed) => (before, Vec::new()),
        before => {
            let now = Above::of(kit, of, placed, size);
            let was = before.into_iter().flat_map(|before| before.reach).chain(now.reach.iter().copied()).collect();
            (now, was)
        }
    };
    *above = Some(now);
    let mut boxes = changed?;
    for one in was {
        part::join(&mut boxes, one);
    }
    let window = IRect::from_size(size);
    boxes = boxes.iter().filter_map(|one| IRect::intersect(one, &window)).collect();
    // Past a quarter of it the whole is no dearer: it is painted where it stands, and not copied there.
    let area = |r: &IRect| i64::from(r.width()) * i64::from(r.height());
    (boxes.iter().map(area).sum::<i64>() * 4 <= area(&window)).then_some(boxes)
}
