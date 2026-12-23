//! `core/world/WorldPrelude.kt` and `FxPrelude.kt`: the `ygo` a world's scripts see, in JavaScript built over the one
//! door an engine binds, and in Python a module of its own reading the data written beside it. The texts are Kotlin's,
//! with what it writes into them written in.
//!
//! Parity lane: `world-prelude`.

/// `WorldPrelude.SHOW_MARK`: a Python run's line that pins a board begins so.
pub const SHOW_MARK: &str = "@@ygo-show ";
/// `WorldPrelude.PY_DATA`: the data a Python run reads.
pub const PY_DATA: &str = "ygo_data.json";
/// `WorldPrelude.PY_MODULE`.
pub const PY_MODULE: &str = "ygo.py";

/// `WorldPrelude.JS`, the effect builder and every instrument's name in it.
pub const JS: &str = include_str!("prelude/world.js");
/// `WorldPrelude.PYTHON`.
pub const PYTHON: &str = include_str!("prelude/world.py");
/// `FxPrelude.JS`: `ygo.fx`, the words a card's effects are written in.
pub const FX_JS: &str = include_str!("prelude/fx.js");
