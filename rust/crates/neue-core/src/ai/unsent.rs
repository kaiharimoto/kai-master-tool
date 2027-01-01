//! `core/ai/Unsent.kt`'s place: what is half written to Ai while the app is not there. The file is the same in both apps; what is
//! done with it here is `neue-pages`' (`ai/unsent.rs`).

/// Where it is kept, in Ai's folder (B790): this device's alone, as all of `run/` is.
pub const UNSENT_PATH: &str = "run/unsent.json";

/// Where a lesson is kept while it is open, in Ai's folder: what the files it writes said before it. This device's alone as well, and this
/// app's: the Kotlin one passes it over.
pub const LESSON_PATH: &str = "run/lesson.json";
