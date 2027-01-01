//! Neue UI's kit drawn with Skia (`docs/rust/R3.md`): the looks' tokens, the type, and in time every component, as
//! the Kotlin kit in `app/table` draws them. The Kotlin app is the reference: what its studio draws is what this draws,
//! held by `cargo xtask specimen`, and the law Neue UI keeps (`docs/neue-ui/NEUE-UI.md` §13) is held by this crate's
//! tests before any screen is drawn.
//!
//! - [`tokens`]: the looks' colours, the type roles, the grid and the motion, read from `fixtures/ui/tokens.json`,
//!   which Kotlin writes from its own theme.
//! - [`fonts`]: Instrument Sans, the one family, carried inside the program and nothing else.
//! - [`text`]: words laid out and drawn as Compose draws them, with Compose's own raster settings.
//! - [`layout`]: constraints, modifiers, Row, Column and Box, as Compose lays them out, in whole pixels.
//! - [`kit`]: the components, words where Master UI drew boxes, and [`grounds`], the one fill.
//! - [`choosing`]: words on a page chosen to be copied.
//! - [`press`]: what can be pressed, and what the pointer and a screen reader are told of it.
//! - [`part`]: a page painted again only where it changed.
//! - [`reader`]: the page as a screen reader is told it.
//! - [`kit_page`]: the kit's own specimen page, as the studio draws it.

pub mod choosing;
pub mod fonts;
pub mod grounds;
pub mod kit;
pub mod kit_page;
pub mod layout;
pub mod letters;
pub mod part;
pub mod press;
pub mod reader;
mod set;
pub mod text;
pub mod tokens;
mod whose;
