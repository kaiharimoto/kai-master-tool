//! The question tray: what Ai is unsure of, held until the person says yes or no, while the work goes on (IMPROVEMENTS 126).
//! [`tray`] is how a question is kept, [`asking`] how one comes in and is answered, [`telling`] what of it is told, [`doing`] what the answers
//! given on this device do, [`reading`] the change as the app reads it out,
//! [`cards`] what a question about a deck's cards is about, [`siding`] a siding plan as the change a question makes, and [`taught`] whether an
//! entry is what the person said.
//!
//! Three rules hold it together. **A no is never asked again**: a question's id is made of what it asks, so the same one has the same
//! id on every device. **Nothing in it is ever changed or taken out**: what became of a question is added under it, so two devices are
//! joined by laying their lines together. **Only the person answers**: what calls [`asking::answer`] and [`asking::take_back`] is
//! named by a law's test.

pub mod asking;
pub mod cards;
pub mod chapters;
pub mod doing;
pub mod reading;
pub mod siding;
pub mod taught;
pub mod telling;
pub mod tray;
