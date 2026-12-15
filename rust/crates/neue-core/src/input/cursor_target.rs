//! What the pointer means over a thing on screen: ported from `core/input/CursorTarget.kt`.
//!
//! The screen declares each target's intent, as the web kit reads its `data-cursor*` hooks, and
//! [`crate::input::triangle_cursor`] answers what the cursor shows over it.
//!
//! Parity lane: `triangle-cursor`.

kotlin_enum! {
    /// `CursorMode`: what a target is to the pointer.
    pub enum CursorMode {
        /// Nothing to press: the plain triangle.
        Default = "DEFAULT",
        /// Something to press.
        Pointer = "POINTER",
        /// Text to type into.
        Text = "TEXT",
        /// Something to drag: a rule, a slider.
        Drag = "DRAG",
        /// Something that cannot be pressed now, for a reason.
        No = "NO",
        /// The app at work: over everything.
        Busy = "BUSY",
        /// The system's own pointer.
        Native = "NATIVE",
        /// Chessy's petting mode: a soft paw in place of the triangle, with the target's caption.
        Paw = "PAW",
    }
}

/// `CursorBox`: a rectangle in window pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CursorBox {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// Its width.
    pub w: f32,
    /// Its height.
    pub h: f32,
}

impl CursorBox {
    /// `right`: its left edge and its width.
    #[must_use]
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    /// `bottom`: its top edge and its height.
    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// `contains`: whether the point is in it, its left and top edges in and its right and bottom ones out.
    #[must_use]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }

    /// `area`.
    #[must_use]
    pub fn area(&self) -> f32 {
        self.w * self.h
    }
}

/// `CursorTarget`: one target and what the pointer means over it.
#[allow(clippy::struct_excessive_bools)] // Kotlin's data class: what a caption and a caret read, each alone.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorTarget {
    /// What it is to the pointer.
    pub mode: CursorMode,
    /// Where it is.
    pub bounds: CursorBox,
    /// `data-cursor-caption`: what a press does.
    pub caption: Option<String>,
    /// `aria-label`: captioned only when the target shows no words of its own.
    pub label: Option<String>,
    /// `showsWords`: the target shows its own words, so its label is not said again.
    pub shows_words: bool,
    /// `data-cursor-reason`: why a [`CursorMode::No`] target cannot be pressed.
    pub reason: Option<String>,
    /// `data-cursor-value`: a [`CursorMode::Drag`] target's live value.
    pub value: Option<String>,
    /// A text field's size of type, for its caret.
    pub font_size: f32,
    /// A text field of one line.
    pub single_line: bool,
    /// A text field with the typing.
    pub focused: bool,
    /// A text field that cannot be typed into.
    pub read_only: bool,
    /// A horizontal range.
    pub slider: bool,
    /// A card: a picture, whose caption is placed by the pointer rather than at the card's foot.
    pub emphasis: bool,
}

impl CursorTarget {
    /// `CursorTarget(mode, bounds)`: everything else Kotlin's defaults, a single line of 14 and nothing said.
    #[must_use]
    pub fn new(mode: CursorMode, bounds: CursorBox) -> Self {
        Self {
            mode,
            bounds,
            caption: None,
            label: None,
            shows_words: false,
            reason: None,
            value: None,
            font_size: 14.0,
            single_line: true,
            focused: false,
            read_only: false,
            slider: false,
            emphasis: false,
        }
    }
}

/// `CursorBusy`: `setBusy(…)`, a label and a percentage, both optional.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CursorBusy {
    /// What the app is doing.
    pub label: Option<String>,
    /// How far it is, in percent.
    pub pct: Option<f32>,
}

/// `CursorCaption`: the caption's words, its text and a value after it (a drag's live value, a key).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorCaption {
    /// The words.
    pub text: String,
    /// What follows them, or nothing.
    pub value: String,
}

impl CursorCaption {
    /// `CursorCaption(text)`: the words alone.
    #[must_use]
    pub fn of(text: &str) -> Self {
        Self { text: text.to_string(), value: String::new() }
    }

    /// `shown`: as it is drawn, the text, then the value after a space; either alone when the other is empty.
    #[must_use]
    pub fn shown(&self) -> String {
        if self.value.is_empty() {
            self.text.clone()
        } else if self.text.is_empty() {
            self.value.clone()
        } else {
            format!("{} {}", self.text, self.value)
        }
    }
}
