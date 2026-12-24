//! What runs a world's JavaScript (`docs/world/DESKTOP.md`, `docs/rust/R7.md` R7.6b): `core/world/JsRuntime.kt`,
//! `JsData.kt`, `apps/JsApp.kt` and `apps/AppStore.kt`. Kotlin's engine is Mozilla Rhino; this one is `QuickJS`, through
//! `rquickjs`. What the two answer differently is listed in `tests/scripts.rs`.
//!
//! - **One door**: `ygo.*` over [`neue_core::world::world_api::WorldApi`], and `print`. No file, no network, no process, no
//!   module, and no clock but `Date`.
//! - **A budget** ([`Limits`]): the engine asks every ten thousand steps whether to go on, inside a loop, a call, a
//!   regular expression or one of its own long walks. A script cannot catch that it was stopped.
//! - **Its own thread**, so the app never waits on a script. One that will not end in time is given up on.
//!
//! The Lounge's page draws with the pages that hold a world, and runs none: there is no engine in it (`none`).

#[cfg(not(target_os = "emscripten"))]
pub mod app;
mod asked;
#[cfg(not(target_os = "emscripten"))]
mod data;
#[cfg(not(target_os = "emscripten"))]
mod door;
#[cfg(not(target_os = "emscripten"))]
mod engine;
#[cfg(target_os = "emscripten")]
mod none;
#[cfg(not(target_os = "emscripten"))]
mod old;
pub mod python;
#[cfg(not(target_os = "emscripten"))]
mod run;
pub mod store;

pub use asked::{Ears, Host, Limits, Ran, Script};
#[cfg(target_os = "emscripten")]
pub use none::{app, run};
#[cfg(not(target_os = "emscripten"))]
pub use run::run;
