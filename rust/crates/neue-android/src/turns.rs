//! When the screen is asked to turn another way (`MainActivity`'s `applyOrientation`): as the person's choice changes, or the page
//! begins or ends lying down whatever was chosen, and never for the window. A tablet's window made as narrow as a phone's asked to
//! stand upright; Android boxed the app in for that on a screen lying down, as narrow as before, and it stayed so.

use neue_core::layout::form_factor::ScreenOrientation;

/// What asks for a way: the stored choice, none for the device's own, and whether the page lies down.
type Asked = (Option<String>, bool);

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
    use super::{ScreenOrientation::*, Turns};

    #[test]
    fn a_window_that_changes_asks_for_no_turn() {
        let mut turns = Turns::default();
        assert_eq!(turns.way((None, false), Landscape), Landscape, "a tablet");
        assert_eq!(turns.way((None, false), Portrait), Landscape, "beside another app, as narrow as a phone");
        assert_eq!(turns.way((Some("auto".into()), false), Auto), Auto, "chosen");
        assert_eq!(turns.way((Some("auto".into()), true), Landscape), Landscape, "Present");
        assert_eq!(turns.way((Some("auto".into()), false), Auto), Auto);
    }
}
