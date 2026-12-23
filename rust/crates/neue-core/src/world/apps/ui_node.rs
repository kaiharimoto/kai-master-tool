//! `core/world/apps/UiNode.kt`: the widgets of an app's screen, and what a person's press sends it.
//!
//! Parity lane: `world-ui`.

use crate::json::{self, Element, EncodingError};
use crate::kotlin;
use crate::world::desk::world_address::{self, SCHEME, WorldAddress};
use crate::world::world::BoardKind;
use crate::world::world_show::entries;

/// `UiOption`: what the app gets back, and what it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiOption {
    /// What the app gets back.
    pub value: String,
    /// What is shown.
    pub label: String,
}

/// `Tone`: how a line of words reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// As the body.
    Body,
    /// Quiet.
    Muted,
    /// Strong.
    Strong,
}

/// `UiNode`: a widget, and its share of a row or a column, 1 to 12.
#[derive(Debug, Clone, PartialEq)]
pub struct UiNode {
    /// `weight`.
    pub weight: Option<i32>,
    /// Which widget.
    pub ui: Ui,
}

/// `UiNode`'s kinds.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub enum Ui {
    /// One under another.
    Col { children: Vec<UiNode>, gap: i32 },
    /// Side by side.
    Row { children: Vec<UiNode>, gap: i32 },
    /// In columns.
    Grid { children: Vec<UiNode>, columns: i32, gap: i32 },
    /// A title and its children.
    Section { title: String, children: Vec<UiNode> },
    /// A rule.
    Divider,
    /// Room.
    Space { size: i32 },
    /// Words.
    Text { text: String, tone: Tone, mono: bool },
    /// Label and value rows.
    Kv { rows: Vec<(String, String)> },
    /// A big number and its label.
    Stat { value: String, label: String, note: String },
    /// A hint line.
    Note { text: String },
    /// The chat's markdown.
    Markdown { text: String },
    /// A button; `copy` and `open` are done by the desktop.
    Button { id: String, label: String, primary: bool, copy: Option<String>, open: Option<String>, disabled: bool },
    /// A text or number field.
    Input {
        id: String,
        label: String,
        value: String,
        number: bool,
        placeholder: String,
        min: Option<f64>,
        max: Option<f64>,
        live: bool,
        hint: String,
    },
    /// A number with its two buttons.
    Stepper { id: String, label: String, value: f64, min: f64, max: f64, step: f64, hint: String },
    /// A slider.
    Slider { id: String, label: String, value: f64, min: f64, max: f64, step: f64, live: bool, hint: String },
    /// One of many.
    Select { id: String, label: String, value: Option<String>, options: Vec<UiOption> },
    /// Two to five choices side by side.
    Segmented { id: String, label: String, value: Option<String>, options: Vec<UiOption> },
    /// On or off.
    Toggle { id: String, label: String, value: bool },
    /// Several of a list.
    Checks { id: String, label: String, options: Vec<UiOption>, values: Vec<String> },
    /// The pool's own search.
    CardPicker { id: String, label: String, value: Option<i32> },
    /// The library's decks.
    DeckPicker { id: String, label: String, value: Option<String> },
    /// The World's table; rows past a page are counted in `more`.
    Table {
        id: Option<String>,
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
        more: usize,
        pickable: bool,
        open: Vec<Option<String>>,
        card_columns: Vec<i32>,
    },
    /// One card as its art.
    Card { card: String, large: bool, label: String, id: Option<String>, pickable: bool },
    /// A strip of card art.
    Cards { id: Option<String>, cards: Vec<String>, pickable: bool },
    /// A board's payload.
    Board { kind: BoardKind, payload: String, title: String },
    /// A meter, 0 to 1.
    Progress { value: f64, label: String },
    /// Nothing here yet.
    Empty { text: String },
    /// A node that did not read, and why.
    Broken { kind: String, why: String },
    /// A widget from a newer build.
    Unknown { kind: String },
}

impl From<Ui> for UiNode {
    fn from(ui: Ui) -> Self {
        Self { weight: None, ui }
    }
}

/// `UiEvent.PRESS`.
pub const PRESS: &str = "press";
/// `UiEvent.CHANGE`.
pub const CHANGE: &str = "change";
/// `UiEvent.PICK`.
pub const PICK: &str = "pick";

/// `UiEvent`: a person's press, change or pick, sent to the app's `on`.
#[derive(Debug, Clone, PartialEq)]
pub struct UiEvent {
    /// The widget.
    pub id: String,
    /// `type`: [`PRESS`], [`CHANGE`] or [`PICK`].
    pub kind: String,
    /// What was chosen.
    pub value: Element,
    /// The app's number for it, which its chance is seeded from.
    pub seq: i64,
}

impl UiEvent {
    /// `json()`: no value and the number nought are left out.
    ///
    /// # Errors
    ///
    /// A number in the value that is not finite.
    pub fn json(&self) -> Result<String, EncodingError> {
        let mut out = vec![("id", Element::string(self.id.as_str())), ("type", Element::string(self.kind.as_str()))];
        if self.value != Element::Null {
            out.push(("value", self.value.clone()));
        }
        if self.seq != 0 {
            out.push(("seq", Element::literal(self.seq.to_string())));
        }
        json::write(&entries(out))
    }
}

/// `AppLinks.allowed(url)`: an app's words link to `world://` addresses that are real ones, and nothing else.
#[must_use]
pub fn allowed(url: &str) -> bool {
    let head: String = kotlin::trim(url).chars().take(SCHEME.len()).collect();
    kotlin::equals_ignore_case(&head, SCHEME) && !matches!(world_address::parse(url), WorldAddress::Unknown(..))
}
