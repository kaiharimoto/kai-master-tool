//! What the settings come to where the app reads them (`NeuePreferences.lookInForce`, `textScaleOn`, `zoomedIn` and
//! `zoomedOut`), written by hand, since no serializer says it.
//!
//! Parity lane: `settings-in-force`.

use crate::stored::generated::{NeuePreferences, NeueTheme};

/// `NeuePreferences.SCALES`: the sizes the interface comes in.
pub const SCALES: [f32; 7] = [0.875, 1.0, 1.125, 1.25, 1.5, 1.75, 2.0];

/// `NeuePreferences.TEXT_SCALES`: the sizes words come in.
pub const TEXT_SCALES: [f32; 3] = [1.0, 1.15, 1.3];

/// `NeuePreferences.TABLET_TEXT_SCALE`: a size up on a tablet, held at arm's length.
pub const TABLET_TEXT_SCALE: f32 = 1.15;

/// How far apart two scales are the same step.
const SAME: f32 = 0.001;

impl NeuePreferences {
    /// `lookInForce`: the look in force by its word, `light` or `dark` from the theme, or the look chosen where this
    /// build has it (`built`).
    #[must_use]
    pub fn look_in_force(&self, built: impl Fn(&str) -> bool) -> &str {
        match self.look.as_deref().filter(|look| built(look)) {
            Some(look) => look,
            None if self.theme == NeueTheme::Ink => "dark",
            None => "light",
        }
    }

    /// `textScaleOn`: the text size in force: the chosen one, else a size up on a tablet and none on a phone.
    #[must_use]
    pub fn text_scale_on(&self, touch: bool, phone: bool) -> f32 {
        self.text_scale.unwrap_or(Self::own_text_scale(touch, phone))
    }

    /// The size a form has until another is chosen: a size up on a tablet and none on a phone.
    #[must_use]
    pub const fn own_text_scale(touch: bool, phone: bool) -> f32 {
        if touch && !phone { TABLET_TEXT_SCALE } else { 1.0 }
    }

    /// `zoomedIn`: one step larger on [`SCALES`], or as it is at the top.
    #[must_use]
    pub fn zoomed_in(self) -> Self {
        let next = SCALES.iter().copied().find(|step| *step > self.scale + SAME);
        Self { scale: next.unwrap_or(SCALES[SCALES.len() - 1]), ..self }
    }

    /// `zoomedOut`: one step smaller, or as it is at the bottom.
    #[must_use]
    pub fn zoomed_out(self) -> Self {
        let next = SCALES.iter().copied().rev().find(|step| *step < self.scale - SAME);
        Self { scale: next.unwrap_or(SCALES[0]), ..self }
    }
}
