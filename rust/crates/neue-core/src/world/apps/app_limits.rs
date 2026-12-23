//! `core/world/apps/AppLimits.kt`: what bounds an app a model wrote, never what Ai knows.
//!
//! Parity lane: `world-apps`.

/// `CODE`: `main.js`, in characters.
pub const CODE: usize = 512 * 1024;
/// `STATE`: `state.json`, in characters.
pub const STATE: usize = 1024 * 1024;
/// `NODES`: a view's parts in all,
pub const NODES: i32 = 3_000;
/// `DEPTH`: and how deep.
pub const DEPTH: i32 = 24;
/// `STRING`: the longest string a widget holds.
pub const STRING: usize = 20_000;
/// `ROWS`: a table's rows on one page.
pub const ROWS: usize = 2_000;
/// `OPTIONS`: a select's options.
pub const OPTIONS: usize = 200;
/// `APPS`: apps in one world.
pub const APPS: usize = 32;
/// `WINDOWS`: of them, open at once.
pub const WINDOWS: usize = 8;
/// `VERSIONS`: earlier versions kept beside the code.
pub const VERSIONS: usize = 3;
/// `NAME`: a name, in characters.
pub const NAME: usize = 32;
/// `DESCRIPTION`: a description, in characters.
pub const DESCRIPTION: usize = 140;
/// `SHOWS`: pages an app may pin in one event.
pub const SHOWS: usize = 4;
/// `INIT_MS`: `init`'s wall clock.
pub const INIT_MS: i64 = 2_000;
/// `VIEW_MS`: `view`'s.
pub const VIEW_MS: i64 = 1_000;
/// `ON_MS`: `on`'s.
pub const ON_MS: i64 = 10_000;
/// `VIEW_STEPS`: a view's steps.
pub const VIEW_STEPS: i64 = 50_000_000;
/// `CALL_STEPS`: `init`'s and `on`'s.
pub const CALL_STEPS: i64 = 400_000_000;
/// `HEAP_MB`: an app's heap, a call.
pub const HEAP_MB: i64 = 128;
/// `QUEUE`: events waiting for an app.
pub const QUEUE: usize = 8;
/// `LIVE_PER_SECOND`: a live widget's changes a second.
pub const LIVE_PER_SECOND: i64 = 8;
/// `BUSY_MS`: a call past this shows that it is under way.
pub const BUSY_MS: i64 = 150;
/// `SAVE_AFTER_MS`: the state is written this long after the last event.
pub const SAVE_AFTER_MS: i64 = 500;
