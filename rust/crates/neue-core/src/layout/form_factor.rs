//! What the app is running on, and which way the screen may turn, ported from `core/layout/FormFactor.kt`: a phone
//! is a touch screen whose smallest width is under [`PHONE_BELOW`] dp, as Android draws the line.
//!
//! Parity lane: `panes`.

use crate::layout::min;

/// `FormFactor`: what the app is running on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormFactor {
    /// A desktop: never a phone, whatever its window.
    Desk,
    /// A tablet.
    Tablet,
    /// A phone.
    Phone,
}

/// `FormFactor.PHONE_BELOW`: the smallest width under which a touch screen is a phone, in dp.
pub const PHONE_BELOW: f32 = 600.0;

impl FormFactor {
    /// `entries`, in Kotlin's declared order.
    pub const ENTRIES: &'static [FormFactor] = &[FormFactor::Desk, FormFactor::Tablet, FormFactor::Phone];

    /// `name`: the value's Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            FormFactor::Desk => "DESK",
            FormFactor::Tablet => "TABLET",
            FormFactor::Phone => "PHONE",
        }
    }

    /// `isPhone`.
    #[must_use]
    pub fn is_phone(self) -> bool {
        self == FormFactor::Phone
    }

    /// `FormFactor.of`: a desk without touch, else a phone when the shorter side is under [`PHONE_BELOW`].
    #[must_use]
    pub fn of(width_dp: f32, height_dp: f32, touch: bool) -> FormFactor {
        if !touch {
            FormFactor::Desk
        } else if min(width_dp, height_dp) < PHONE_BELOW {
            FormFactor::Phone
        } else {
            FormFactor::Tablet
        }
    }

    /// `FormFactor.ofSmallestWidth`: the same test from Android's own `smallestScreenWidthDp`.
    #[must_use]
    pub fn of_smallest_width(smallest_dp: f32, touch: bool) -> FormFactor {
        FormFactor::of(smallest_dp, smallest_dp, touch)
    }
}

/// `ScreenOrientation`: which way the screen may turn, stored by [`ScreenOrientation::key`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenOrientation {
    /// Upright.
    Portrait,
    /// Lying down.
    Landscape,
    /// As the device is held.
    Auto,
}

impl ScreenOrientation {
    /// `entries`, in Kotlin's declared order.
    pub const ENTRIES: &'static [ScreenOrientation] =
        &[ScreenOrientation::Portrait, ScreenOrientation::Landscape, ScreenOrientation::Auto];

    /// `name`: the value's Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            ScreenOrientation::Portrait => "PORTRAIT",
            ScreenOrientation::Landscape => "LANDSCAPE",
            ScreenOrientation::Auto => "AUTO",
        }
    }

    /// `key`: how the choice is stored.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            ScreenOrientation::Portrait => "portrait",
            ScreenOrientation::Landscape => "landscape",
            ScreenOrientation::Auto => "auto",
        }
    }

    /// `label`: the setting's words.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            ScreenOrientation::Portrait => "Portrait",
            ScreenOrientation::Landscape => "Landscape",
            ScreenOrientation::Auto => "Auto",
        }
    }

    /// `next()`: the toggle's next state, Portrait, Landscape, Auto and round.
    #[must_use]
    pub fn next(self) -> ScreenOrientation {
        match self {
            ScreenOrientation::Portrait => ScreenOrientation::Landscape,
            ScreenOrientation::Landscape => ScreenOrientation::Auto,
            ScreenOrientation::Auto => ScreenOrientation::Portrait,
        }
    }

    /// `ScreenOrientation.parse`: the choice stored as `key`, or `None`.
    #[must_use]
    pub fn parse(key: Option<&str>) -> Option<ScreenOrientation> {
        ScreenOrientation::ENTRIES.iter().copied().find(|o| Some(o.key()) == key)
    }

    /// `ScreenOrientation.defaultFor`: a phone is held upright; a tablet and the desk lie down.
    #[must_use]
    pub fn default_for(form: FormFactor) -> ScreenOrientation {
        if form == FormFactor::Phone { ScreenOrientation::Portrait } else { ScreenOrientation::Landscape }
    }

    /// `ScreenOrientation.resolve(stored, form, forceLandscape)`: lying down where the page on screen lies down
    /// whatever was chosen, else the stored choice, else the device's default.
    #[must_use]
    pub fn resolve(stored: Option<&str>, form: FormFactor, force_landscape: bool) -> ScreenOrientation {
        if force_landscape {
            ScreenOrientation::Landscape
        } else {
            ScreenOrientation::parse(stored).unwrap_or_else(|| ScreenOrientation::default_for(form))
        }
    }
}
