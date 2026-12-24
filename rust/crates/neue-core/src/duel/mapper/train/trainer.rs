//! `neue/mapper/MapperTrainer.kt`: the trainer on the person's own computer, as the page asks for it: their Python and what it
//! has, what this machine trains on, the process of a round, and a network it made loaded to be asked. The desktop's app fills
//! it; a phone has none.

use std::path::Path;
use std::rc::Rc;

use super::hardware_plan::HardwareProbe;
use super::net_prior::PriorNet;
use super::train_loop::TrainHelper;

/// `Found`: a Python that answered, how it is started and the version it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The program, and what goes before a script of its own.
    pub command: Vec<String>,
    /// "Python 3.12.3".
    pub version: String,
}

/// `MapperTrainer`. Everything here may take its time: none of it is asked on the frame's thread but [`Trainer::close`], as the
/// app ends.
pub trait Trainer: Send + Sync {
    /// `python(path)`: the one at `path`, or with none the first on the PATH.
    fn python(&self, path: &str) -> Option<Found>;
    /// `missing(python)`: the modules it lacks of those the trainer needs.
    ///
    /// # Errors
    ///
    /// It could not be asked.
    fn missing(&self, python: &Found) -> Result<Vec<&'static str>, String>;
    /// `probe(python, install(home))`: what this machine trains on, measured. The trainer's files are kept under `home`.
    ///
    /// # Errors
    ///
    /// Why there is no answer.
    fn probe(&self, python: &Found, home: &Path) -> Result<HardwareProbe, String>;
    /// `helper(python, install(home))`: the process a round is trained by.
    ///
    /// # Errors
    ///
    /// The trainer's files could not be laid out.
    fn helper(&self, python: &Found, home: &Path) -> Result<Box<dyn TrainHelper>, String>;
    /// `load(file, version)`.
    ///
    /// # Errors
    ///
    /// Why it cannot be run.
    fn load(&self, file: &Path, version: i32) -> Result<Rc<dyn PriorNet>, String>;
    /// The app ends: every process of its own is asked to stop, and none is left when this returns.
    fn close(&self);
}
