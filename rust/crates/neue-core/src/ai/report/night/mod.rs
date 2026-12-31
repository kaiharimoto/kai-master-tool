//! The morning report: what a night of Ai's work came to for a deck, made by code as each run ends (IMPROVEMENTS 129).
//! [`report`] is how one is kept, [`taking`] makes it out of the app's own records, [`own`] is what this device remembers of those it
//! wrote, and [`telling`] lays several into the one page the person reads.
//!
//! Four rules hold it together. **Everything in it is worked out from a record**, and each line says which. The only words of others are the
//! names of things, kept apart from the app's and shown as quotations; of what was written after reading outside the app there is no name at
//! all. **What could not be read is said**, and never counts as nothing. **A record is told once**: each report goes on from the record the
//! last one stopped at, by its number and not by the clock. **The file shows, and sets nothing going**: it is written once and never
//! changed, and what may be undone from it is judged by [`own`], which is in no sync.
//!
//! It stands in a folder of its own and not beside the Fine Tuning reports in `ai/reports/`: every version there is reads whatever is there as
//! one of those, and holds back from a sync what does not read as one.

pub mod own;
pub mod report;
pub mod taking;
pub mod telling;
