//! When the soft keyboard put away lets go of the text field it served: ported from `core/input/KeyboardLetGo.kt`.
//!
//! Only a keyboard that was settled up and is put away lets go, and only of the typing it served. It serves the typing
//! session in force while it stands up; a close lets go only if that same session still holds; a slide changes
//! nothing. A keyboard seen standing while no field of the app's has the typing is not the app's, and serves nobody
//! until it has gone down.
//!
//! A session is a number each new focus takes, from the app's registry of text fields: none while no field has focus.
//!
//! Parity lane: `keyboard-let-go`.

kotlin_enum! {
    /// `KeyboardState`: the soft keyboard as the window sees it.
    pub enum KeyboardState {
        /// Settled up.
        Shown = "SHOWN",
        /// Settled down.
        Hidden = "HIDDEN",
        /// Sliding between, a show that may yet fail.
        Moving = "MOVING",
    }
}

/// `KeyboardLetGo`: the rule, and the session it serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyboardLetGo {
    served: Option<i64>,
    foreign: bool,
}

impl KeyboardLetGo {
    /// `KeyboardLetGo()`: serving nobody.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `next`: the keyboard is `state` and `session` is in force; true when the field should let go now.
    pub fn next(&mut self, state: KeyboardState, session: Option<i64>) -> bool {
        match state {
            KeyboardState::Shown => {
                if session.is_none() {
                    self.foreign = true;
                }
                self.served = if self.foreign { None } else { session };
                false
            }
            KeyboardState::Hidden => {
                let let_go = self.served.is_some() && self.served == session;
                self.served = None;
                self.foreign = false;
                let_go
            }
            KeyboardState::Moving => false,
        }
    }

    /// `words`: what the rule holds, for the focus trace.
    #[must_use]
    pub fn words(&self) -> String {
        if self.foreign {
            "serves nobody (it stood with no typing)".to_string()
        } else if let Some(session) = self.served {
            format!("serves typing {session}")
        } else {
            "serves nobody".to_string()
        }
    }
}
