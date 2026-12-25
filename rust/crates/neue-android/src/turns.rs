//! When the screen is asked to turn another way (`MainActivity`'s `applyOrientation`): as the person's choice changes, or the page
//! begins or ends lying down whatever was chosen, or a folding device is another size, and never for the window. A tablet's window made as narrow as a phone's asked to
//! stand upright; Android boxed the app in for that on a screen lying down, as narrow as before, and it stayed so.

use neue_core::layout::form_factor::{FormFactor, ScreenOrientation};

/// What asks for a way: the stored choice, none for the device's own, whether the page lies down, and what the device is.
type Asked = (Option<String>, bool, Option<FormFactor>);

/// How large the display is, in pixels, as the system tells an app and as its panel is made, and its dots an inch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// The most a window may have. To an app boxed in this is its own box.
    pub most: (i32, i32),
    /// The panel's, as the device is held now. The person may have set the display to fewer pixels than it has.
    pub panel: (i32, i32),
    /// Dots an inch, 160 of them a dp of one pixel.
    pub dpi: i32,
}

impl Size {
    /// What the device is, however narrow the window is (B794): by the most a window may have, unless that is not of the panel's
    /// shape and so is a box. None where the system says nothing of it.
    pub fn form(self) -> Option<FormFactor> {
        let ((wide, tall), (across, along)) = (self.most, self.panel);
        let (most, panel) = (wide.min(tall), across.min(along));
        if self.dpi <= 0 || most.max(panel) <= 0 {
            return None;
        }
        // Of one shape to a hundredth, which is more than rounding to whole pixels moves it. An upright box on a panel lying down
        // has the panel's sides the other way about.
        let shapes = (i64::from(wide) * i64::from(along), i64::from(across) * i64::from(tall));
        let one_shape = (shapes.0 - shapes.1).abs() * 100 <= shapes.0.max(shapes.1);
        let smallest = if panel <= 0 || (most > 0 && one_shape) { most } else { panel };
        Some(FormFactor::of_smallest_width(smallest as f32 * 160.0 / self.dpi as f32, true))
    }
}

/// The way the screen was last asked to turn, and what asked for it.
#[derive(Debug, Default)]
pub struct Turns(Option<(Asked, ScreenOrientation)>);

impl Turns {
    /// The way for `asked`: `now`, which goes by the window as well, where it is asked anew.
    pub fn way(&mut self, asked: Asked, now: ScreenOrientation) -> ScreenOrientation {
        match &self.0 {
            Some((was, way)) if *was == asked => *way,
            _ => self.0.insert((asked, now)).1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FormFactor, ScreenOrientation::*, Size, Turns};

    #[test]
    fn a_window_that_changes_asks_for_no_turn() {
        let (mut turns, tablet) = (Turns::default(), Some(FormFactor::Tablet));
        assert_eq!(turns.way((None, false, tablet), Landscape), Landscape, "a tablet");
        assert_eq!(turns.way((None, false, tablet), Portrait), Landscape, "beside another app, as narrow as a phone");
        assert_eq!(turns.way((Some("auto".into()), false, tablet), Auto), Auto, "chosen");
        assert_eq!(turns.way((Some("auto".into()), true, tablet), Landscape), Landscape, "Present");
        assert_eq!(turns.way((Some("auto".into()), false, tablet), Auto), Auto);
    }

    #[test]
    fn a_folding_phone_unfolded_and_shut_is_asked_anew() {
        let mut turns = Turns::default();
        let shut = |phone| (None, false, Some(if phone { FormFactor::Phone } else { FormFactor::Tablet }));
        assert_eq!(turns.way(shut(true), Portrait), Portrait);
        assert_eq!(turns.way(shut(false), Landscape), Landscape);
        assert_eq!(turns.way(shut(true), Portrait), Portrait);
    }

    #[test]
    fn a_device_is_what_its_display_is_and_not_what_its_window_is() {
        let form = |most, panel, dpi| Size { most, panel, dpi }.form();
        assert_eq!(form((2560, 1600), (2560, 1600), 320), Some(FormFactor::Tablet), "800 dp");
        assert_eq!(form((1080, 2400), (1080, 2400), 420), Some(FormFactor::Phone), "411 dp");
        assert_eq!(form((2400, 1080), (2400, 1080), 420), Some(FormFactor::Phone), "lying down");
        // A phone of 1440 pixels set to 1080 of them, and to small words: by the panel it would be a tablet's 640 dp.
        assert_eq!(form((1080, 2316), (1440, 3088), 360), Some(FormFactor::Phone));
        // A tablet's app boxed in upright, as Android makes the box: 500 dp of its 800, and as slender as the panel.
        assert_eq!(form((1000, 1600), (2560, 1600), 320), Some(FormFactor::Tablet));
        // Nothing said of the panel, or of either.
        assert_eq!(form((1080, 2400), (0, 0), 420), Some(FormFactor::Phone));
        assert_eq!(form((0, 0), (2560, 1600), 320), Some(FormFactor::Tablet));
        assert_eq!(form((0, 0), (0, 0), 320), None);
        assert_eq!(form((1080, 2400), (1080, 2400), 0), None);
    }
}
