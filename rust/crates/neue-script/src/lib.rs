//! What runs a world's JavaScript (`docs/world/DESKTOP.md`, `docs/rust/R7.md` R7.6b): `core/world/JsRuntime.kt`,
//! `JsData.kt`, `apps/JsApp.kt` and `apps/AppStore.kt`. Kotlin's engine is Mozilla Rhino; this one is `QuickJS`, through
//! `rquickjs`. What the two answer differently is listed in `tests/scripts.rs`.
//!
//! - **One door**: `ygo.*` over [`neue_core::world::world_api::WorldApi`], and `print`. No file, no network, no process, no
//!   module, and no clock but `Date`.
//! - **A budget** ([`Limits`]): the engine asks every ten thousand steps whether to go on, inside a loop, a call, a
//!   regular expression or one of its own long walks. A script cannot catch that it was stopped.
//! - **Its own thread**, so the app never waits on a script. One that will not end in time is given up on.

pub mod app;
mod data;
mod door;
mod engine;
mod old;
pub mod python;
mod run;
pub mod store;

pub use door::Host;
pub use engine::Limits;
pub use run::{Ears, Ran, Script, run};
