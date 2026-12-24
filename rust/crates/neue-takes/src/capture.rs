//! What takes are recorded with (`neue/platform/Capture.kt`): the cameras and the microphones there are, and one of each opened.

use std::sync::Arc;

use neue_core::present::record::camera_names;

use crate::camera::{Camera, Woken};
use crate::microphone::{Ear, Ears, Microphone};
use crate::program::Program;
use crate::video::{Cutting, Studio};

/// The camera and the microphone for recording a take. Each of these takes as long as it takes, and is called away from the
/// window's thread; one no longer `wanted` ends within a tenth of a second or so.
pub trait Capture: Send + Sync {
    /// The cameras here, by name: the system's first first.
    ///
    /// # Errors
    ///
    /// Why they could not be listed, in words.
    fn cameras(&self, wanted: &dyn Fn() -> bool) -> Result<Vec<String>, String>;

    /// The camera called `name`, else the first, opened.
    ///
    /// # Errors
    ///
    /// Why it was not, in words.
    fn camera(&self, name: Option<&str>, woken: Woken, wanted: &dyn Fn() -> bool) -> Result<Camera, String>;

    /// The microphones here, by name: the system's own first.
    fn microphones(&self) -> Vec<String>;

    /// The microphone called `name`, else the system's own, being opened ([`Microphone::open`]).
    ///
    /// # Errors
    ///
    /// Why it could not be begun.
    fn microphone(&self, name: Option<&str>, woken: Woken, wanted: &dyn Fn() -> bool) -> Result<Microphone, String>;

    /// The same microphone's sound as it comes, for a seminar, which writes it by its own clock; none where it cannot be had so.
    /// It is asked away from the window's thread.
    fn ear(&self, _name: Option<&str>) -> Option<Ear> {
        None
    }

    /// What makes a take's video here, where something does (`TakeVideo.canRender`).
    fn studio(&self) -> Option<Arc<dyn Studio>> {
        None
    }
}

/// A desk's: its cameras through `FFmpeg` beside the app, and its microphones.
pub struct Desk {
    /// `EncoderPick`'s name for the system.
    pub os: &'static str,
    /// `FFmpeg`, when it is there.
    pub program: Option<Program>,
    /// The microphones.
    pub ears: Arc<dyn Ears>,
}

const NO_PROGRAM: &str = "FFmpeg is not beside the app, so no camera can be opened";

impl Capture for Desk {
    fn cameras(&self, wanted: &dyn Fn() -> bool) -> Result<Vec<String>, String> {
        let devices = self.program.as_ref().ok_or(NO_PROGRAM)?.cameras(self.os, wanted)?;
        Ok(devices.into_iter().map(|device| device.name).collect())
    }

    fn camera(&self, name: Option<&str>, woken: Woken, wanted: &dyn Fn() -> bool) -> Result<Camera, String> {
        let program = self.program.as_ref().ok_or(NO_PROGRAM)?;
        let devices = program.cameras(self.os, wanted)?;
        let device = camera_names::choose(&devices, name).ok_or("No camera was found")?;
        let source = program.camera(self.os, &device.input, wanted).map_err(|why| {
            let allowed = ". Is it allowed in System Settings \u{203a} Privacy & Security \u{203a} Camera?";
            let mac = self.os == neue_core::present::record::encoder_pick::MAC;
            format!("{} would not open: {why}{}", device.name, if mac { allowed } else { "" })
        })?;
        Camera::new(&device.name, source, woken).map_err(|why| why.to_string())
    }

    fn microphones(&self) -> Vec<String> {
        self.ears.names()
    }

    fn microphone(&self, name: Option<&str>, woken: Woken, _: &dyn Fn() -> bool) -> Result<Microphone, String> {
        Microphone::new(self.ears.listen(name), woken).map_err(|why| why.to_string())
    }

    fn ear(&self, name: Option<&str>) -> Option<Ear> {
        Some(self.ears.listen(name))
    }

    fn studio(&self) -> Option<Arc<dyn Studio>> {
        self.program.clone().map(|program| Arc::new(Cutting { os: self.os, program }) as Arc<dyn Studio>)
    }
}
