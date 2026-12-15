//! Neue's pages as the Kotlin app lays them out (`docs/rust/R3.md`), each a pure function of a state that holds no
//! toolkit, built from the kit's components ([`neue_kit::kit`]) into a tree its layout places ([`neue_kit::layout`]).
//! Every position and order Kotlin computes comes from the ported logic (`neue_core::layout`, `neue_core::search`),
//! never from numbers written here; what is placed by hand is what Kotlin's own composables place, modifier for
//! modifier.
//!
//! - [`scene`]: a pool and a deck read from their files with the ported codecs, as the studio's `--scene` reads them.
//! - [`faces`]: a card's face, its picture decoded and drawn as Coil and Compose draw it, and its copy count.
//! - [`decode`]: the sizes a picture is decoded at and drawn in (`DecodeSize`, Coil's own steps).
//! - [`builder`]: the builder page (`BuilderPage.kt`, `DeckColumn.kt`, `PoolPane.kt`, `Inspector.kt`).

pub mod builder;
pub mod decode;
pub mod faces;
pub mod scene;
