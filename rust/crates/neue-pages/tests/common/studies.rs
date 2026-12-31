//! A study that reads what is kept of a course and opens nothing, for a window whose tools are asked.

use std::sync::Arc;

use neue_core::ai::course::transcript::Line;
use neue_core::ai::course::web_surface::{Fault, WebSurface};
use neue_pages::library;
use neue_pages::shell::App;
use neue_pages::study;
use neue_pages::study::halt::Halt;
use neue_pages::study::ways::{Model, Wanted, Ways};
use neue_profile::DataRoot;

use super::window::Window;

/// `w` given its study, as the app gives it as it opens.
pub fn given(w: &mut Window) {
    given_to(&mut w.hands.app);
}

/// The same for an app with no window yet.
pub fn given_to(app: &mut App) {
    study::opened_by(app, Arc::new(Kept));
}

/// The lab given what it runs trials with, which here is nothing: what is kept of them is read and picked all the same.
#[allow(dead_code)] // Not every binary with a study has a lab.
pub fn lab(w: &mut Window) {
    neue_pages::lab::opened_by(&mut w.hands.app, Arc::new(Kept));
}

struct Kept;

impl Ways for Kept {
    fn missing(&self, _: &str) -> Option<String> {
        Some("no browser here".into())
    }
    fn launch(&self, _: &DataRoot, _: &str, _: &str, _: &Halt) -> Result<Box<dyn WebSurface>, Fault> {
        Err(Fault::Said("no browser here".into()))
    }
    fn model(&self, _: Wanted) -> Result<Model, String> {
        Err("no model here".into())
    }
    fn deaf(&self, _: &str) -> Option<String> {
        Some("nothing is heard here".into())
    }
    fn transcribe(&self, _: &[u8], _: &str, _: f64, _: &Halt) -> (Vec<Line>, Option<String>) {
        (Vec::new(), Some("nothing is heard here".into()))
    }
    fn event(&self, _: &str) {}
    fn now(&self) -> i64 {
        library::now()
    }
    fn chance(&self) -> f64 {
        0.5
    }
}
