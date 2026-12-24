//! What a seminar needs of this computer (`neue_pages::seminars::ways`). This version has neither a microphone nor a voice model:
//! a seminar records what the person does and says that it has no voice, and nothing is written out.

use neue_core::ai::seminar::seminar_listening::Raw;
use neue_pages::library::now;
use neue_pages::seminars::ways::{Ear, Microphone, Ways};

/// This computer's ways.
pub struct Desk;

impl Ways for Desk {
    fn microphone(&self, _: Option<&str>) -> Option<Box<dyn Microphone>> {
        None
    }

    fn taken(&self) -> bool {
        false
    }

    fn ear(&self, _: &str) -> Ear {
        Ear::None
    }

    fn segments(&self, _: &str, _: &[f32], _: &str, _: &str) -> Result<Vec<Raw>, String> {
        Err("this version cannot write sound out yet".into())
    }

    fn event(&self, words: &str) {
        crate::crashes::event(words);
    }

    fn now(&self) -> i64 {
        now()
    }
}
