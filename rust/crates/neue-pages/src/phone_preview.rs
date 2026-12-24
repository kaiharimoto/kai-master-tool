//! A phone's layout in a window of its own beside the desk's (`PhonePreview.kt`, `PhoneViewport.kt`): the same app, its deck,
//! its settings and its library, with the page on show, what is chosen, what is open over it and the hands each window's own.

use crate::builder::{BuilderState, Form};
use crate::shell::App;
use crate::zen::Zen;

/// `PhoneViewport`: the page's own size in dp, without the window's caption and edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    width: u16,
    height: u16,
}

impl Default for Viewport {
    fn default() -> Self {
        Viewport { width: 390, height: 780 }
    }
}

impl Viewport {
    /// `width` × `height` dp; none for a size no phone is.
    pub fn new(width: u16, height: u16) -> Option<Self> {
        let phone = (280..600).contains(&width.min(height)) && (480..=1_280).contains(&width.max(height));
        phone.then_some(Viewport { width, height })
    }

    /// Turned on its side, or back up.
    #[must_use]
    pub fn rotated(self) -> Self {
        Viewport { width: self.height, height: self.width }
    }

    /// Its size in dp.
    pub fn size(self) -> (u16, u16) {
        (self.width, self.height)
    }

    /// What the builder is laid out for in it.
    pub fn form(self) -> Form {
        Form::Phone { tall: self.height > self.width }
    }

    /// The title of its window, after the app's own.
    pub fn title(self, app: &str) -> String {
        format!("{app} \u{b7} Phone preview \u{b7} {} \u{d7} {}", self.width, self.height)
    }

    /// Its window on a screen whose room begins at `at` and is `room` wide and high, all in dp: how much smaller than itself
    /// it is drawn, so that a tall phone stands on a small screen and is laid out as it would be; its size; and where it
    /// stands, at the screen's right.
    pub fn stands(self, at: (f32, f32), room: (f32, f32)) -> (f32, (u32, u32), (f32, f32)) {
        let (width, height) = (f32::from(self.width), f32::from(self.height));
        let scale = ((room.0 - 32.0) / width).min((room.1 - 64.0) / height).clamp(0.25, 1.0);
        let size = ((width * scale).round(), (height * scale).round());
        let left = at.0 + room.0 - size.0 - 20.0;
        (scale, (size.0 as u32, size.1 as u32), (left.max(at.0), at.1 + 8.0))
    }
}

/// Everything that is one window's own, of the window that is not the one being drawn or pressed now.
#[derive(Default)]
pub struct Beside {
    pub(crate) app: crate::shell::Own,
    pub(crate) builder: crate::builder::Own,
    pub(crate) faces: crate::faces::Boxes,
}

impl Beside {
    /// A preview's, of `view`, before it was drawn.
    pub fn preview(view: Viewport) -> Self {
        let mut own = Beside::default();
        own.app.previewing = true;
        own.builder.form = view.form();
        own.app.zen = Zen::on(own.builder.zen());
        own
    }

    /// This window's put in `app`, and the other's kept here.
    pub fn swap(&mut self, app: &mut App) {
        app.swap_own(&mut self.app);
        app.builder.swap_own(&mut self.builder);
        app.faces.swap_boxes(&mut self.faces);
    }
}

/// The preview's builder, while it stands in `state`, laid out for `view` from now on.
pub fn turned_to(state: &mut BuilderState, view: Viewport) {
    state.form = view.form();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_no_phone_is_makes_no_window() {
        assert_eq!(Viewport::new(390, 780), Some(Viewport::default()));
        for (width, height) in [(279, 780), (600, 780), (390, 1_281), (300, 479), (900, 900)] {
            assert_eq!(Viewport::new(width, height), None, "{width} x {height}");
        }
        for (width, height) in [(280, 480), (599, 1_280), (1_280, 599)] {
            assert!(Viewport::new(width, height).is_some(), "{width} x {height}");
        }
        let lying = Viewport::default().rotated();
        assert_eq!((lying.size(), lying.form()), ((780, 390), Form::Phone { tall: false }));
        assert_eq!(lying.rotated(), Viewport::default());
        assert_eq!(Viewport::default().title("Neue"), "Neue \u{b7} Phone preview \u{b7} 390 \u{d7} 780");
    }

    #[test]
    fn it_stands_at_the_screens_right_and_is_drawn_smaller_on_a_small_one() {
        let view = Viewport::default();
        assert_eq!(view.stands((0.0, 0.0), (1_920.0, 1_040.0)), (1.0, (390, 780), (1_510.0, 8.0)));
        let (scale, size, at) = view.stands((1_920.0, 25.0), (1_280.0, 687.0));
        assert!((scale - 623.0 / 780.0).abs() < 1e-6);
        assert_eq!((size, at), ((312, 623), (2_868.0, 33.0)));
        assert!((view.stands((0.0, 0.0), (100.0, 100.0)).0 - 0.25).abs() < f32::EPSILON, "never too small to see");
    }
}
