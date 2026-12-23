//! A mouse's button on a tablet, from Android's events of it. A press comes twice, `ACTION_DOWN` to the view's touch
//! listener and `ACTION_BUTTON_PRESS` to its generic one, and `GameActivity` hands both on; so does a lift, the other way
//! round. The first of each is the click, and the second is nothing: taken for another press it made every click a
//! double-click, which adds a card from the pool and takes one out of the deck.

use neue_pages::desk::Button;

/// The button held, while one is.
#[derive(Debug, Default)]
pub struct Buttons(Option<Button>);

impl Buttons {
    /// Down, or a button pressed, with the second button among those held or not: the button now held, or none where one was
    /// held already.
    pub fn pressed(&mut self, secondary: bool) -> Option<Button> {
        if self.0.is_some() {
            return None;
        }
        self.0 = Some(if secondary { Button::Secondary } else { Button::Primary });
        self.0
    }

    /// Up, or a button let go of: the button that was held, once.
    pub fn released(&mut self) -> Option<Button> {
        self.0.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_told_twice_is_one_click() {
        let mut held = Buttons::default();
        for (secondary, button) in [(false, Button::Primary), (true, Button::Secondary)] {
            assert_eq!((held.pressed(secondary), held.pressed(secondary)), (Some(button), None));
            assert_eq!((held.released(), held.released()), (Some(button), None));
        }
    }
}
