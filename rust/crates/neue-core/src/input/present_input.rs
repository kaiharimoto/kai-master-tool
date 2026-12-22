//! The mouse and the finger on Present, as data: ported from `core/input/PresentInput.kt`. A table pair beside
//! [`super::desk_mouse`] and [`super::desk_touch`], because a slide's text box or shape is not a card: it has no
//! "open it large". The help dialog renders both.
//!
//! What a press on a slide turns into (`PresentGestures.classify`) comes with the page that reads it.
//!
//! Parity lane: `page-gestures`.

kotlin_enum! {
    /// `PresentTarget`: what the press is on, with the heading the help lists it under.
    pub enum PresentTarget {
        /// Something on a slide.
        Element = "ELEMENT",
        /// The slide around it.
        Canvas = "CANVAS",
        /// A handle on the selection.
        Handle = "HANDLE",
        /// A slide in the list.
        Sorter = "SORTER",
        /// A card in a deck slide's panel.
        StageCard = "STAGE_CARD",
        /// The slide while presenting.
        Presenting = "PRESENTING",
        /// The recording light.
        RecordLight = "RECORD_LIGHT",
        /// Stop on the recording bar.
        RecordStop = "RECORD_STOP",
    }
}

impl PresentTarget {
    /// `heading`: what the help lists the target's gestures under.
    #[must_use]
    pub fn heading(self) -> &'static str {
        match self {
            Self::Element => "Something on a slide",
            Self::Canvas => "The slide around it",
            Self::Handle => "A handle on the selection",
            Self::Sorter => "A slide in the list",
            Self::StageCard => "A card in a deck slide's panel",
            Self::Presenting => "The slide while presenting",
            Self::RecordLight => "The recording light",
            Self::RecordStop => "Stop on the recording bar",
        }
    }
}

kotlin_enum! {
    /// `PresentAction`: what a gesture does.
    pub enum PresentAction {
        /// Selected.
        Select = "SELECT",
        /// In the selection, or out of it.
        AddToSelection = "ADD_TO_SELECTION",
        /// Carried and put down.
        Move = "MOVE",
        /// A copy carried.
        DuplicateMove = "DUPLICATE_MOVE",
        /// Its words edited.
        EditText = "EDIT_TEXT",
        /// Its menu.
        Menu = "MENU",
        /// A box round several.
        Marquee = "MARQUEE",
        /// The slide larger or smaller.
        Zoom = "ZOOM",
        /// The slide moved round.
        Pan = "PAN",
        /// Sized.
        Resize = "RESIZE",
        /// Sized in its shape.
        ResizeKeepShape = "RESIZE_KEEP_SHAPE",
        /// Turned.
        Rotate = "ROTATE",
        /// The slide edited.
        OpenSlide = "OPEN_SLIDE",
        /// Moved in the show.
        Reorder = "REORDER",
        /// Talked about on this slide.
        FocusCard = "FOCUS_CARD",
        /// On.
        Next = "NEXT",
        /// Back.
        Previous = "PREVIOUS",
        /// Pointed at.
        Laser = "LASER",
        /// Record, pause, or carry on recording (1.1.13).
        Record = "RECORD",
        /// Stop recording and keep the take.
        StopRecording = "STOP_RECORDING",
        /// A chapter marked here.
        Mark = "MARK",
    }
}

/// `PresentBinding`: one row of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentBinding {
    /// What the press is on.
    pub target: PresentTarget,
    /// The words of the gesture, as the help prints them.
    pub gesture: &'static str,
    /// What it does.
    pub action: PresentAction,
    /// What the help says it does.
    pub description: &'static str,
}

/// A row of a table.
const fn bind(
    target: PresentTarget,
    gesture: &'static str,
    action: PresentAction,
    description: &'static str,
) -> PresentBinding {
    PresentBinding { target, gesture, action, description }
}

/// `PresentMouse.all`: the mouse's table, in Kotlin's order.
pub static MOUSE: &[PresentBinding] = &[
    bind(PresentTarget::Element, "Click", PresentAction::Select, "Select it"),
    bind(
        PresentTarget::Element,
        "Shift click",
        PresentAction::AddToSelection,
        "Add it to the selection, or take it out",
    ),
    bind(PresentTarget::Element, "Drag", PresentAction::Move, "Move it; guides catch edges and middles"),
    bind(PresentTarget::Element, "Alt drag", PresentAction::DuplicateMove, "Move a copy"),
    bind(PresentTarget::Element, "Double-click", PresentAction::EditText, "Edit its words"),
    bind(PresentTarget::Element, "Right-click", PresentAction::Menu, "Cut, copy, order, group, delete"),
    bind(PresentTarget::Canvas, "Drag", PresentAction::Marquee, "Select everything the box touches"),
    bind(PresentTarget::Canvas, "Right-click", PresentAction::Menu, "Paste, new slide, background"),
    bind(PresentTarget::Canvas, "Ctrl wheel", PresentAction::Zoom, "Zoom the slide round the pointer"),
    bind(PresentTarget::Canvas, "Wheel", PresentAction::Pan, "Move round a zoomed slide; Shift moves across"),
    bind(PresentTarget::Handle, "Drag", PresentAction::Resize, "Size it; Alt sizes from the middle"),
    bind(PresentTarget::Handle, "Shift drag", PresentAction::ResizeKeepShape, "Size it, keeping its shape"),
    bind(PresentTarget::Handle, "Drag the round handle", PresentAction::Rotate, "Turn it; Shift snaps to 15°"),
    bind(PresentTarget::Sorter, "Click", PresentAction::OpenSlide, "Edit the slide; Shift or Ctrl picks several"),
    bind(PresentTarget::Sorter, "Drag", PresentAction::Reorder, "Move it in the show"),
    bind(PresentTarget::Sorter, "Right-click", PresentAction::Menu, "Duplicate, hide, delete, a new slide after"),
    bind(PresentTarget::StageCard, "Click", PresentAction::FocusCard, "Talk about it on this slide, or not"),
    bind(PresentTarget::Presenting, "Click", PresentAction::Next, "Next"),
    bind(PresentTarget::Presenting, "Right-click", PresentAction::Previous, "Back"),
    bind(PresentTarget::Presenting, "Move with the laser on", PresentAction::Laser, "Point"),
    bind(PresentTarget::RecordLight, "Click", PresentAction::Record, "Record; while recording, pause or carry on"),
    bind(PresentTarget::RecordLight, "Right-click", PresentAction::Mark, "Mark a chapter here"),
    bind(PresentTarget::RecordStop, "Click", PresentAction::StopRecording, "Stop and keep the take"),
];

/// `PresentTouch.all`: the finger's table, in Kotlin's order.
pub static TOUCH: &[PresentBinding] = &[
    bind(PresentTarget::Element, "Tap", PresentAction::Select, "Select it"),
    bind(
        PresentTarget::Element,
        "Tap with Select several on",
        PresentAction::AddToSelection,
        "Add it to the selection, or take it out",
    ),
    bind(PresentTarget::Element, "Drag", PresentAction::Move, "Move it; guides catch edges and middles"),
    bind(PresentTarget::Element, "Duplicate, then drag", PresentAction::DuplicateMove, "Move a copy"),
    bind(PresentTarget::Element, "Double-tap", PresentAction::EditText, "Edit its words"),
    bind(PresentTarget::Element, "Press and hold", PresentAction::Menu, "Cut, copy, order, group, delete"),
    bind(PresentTarget::Canvas, "Drag", PresentAction::Marquee, "Select everything the box touches"),
    bind(PresentTarget::Canvas, "Press and hold", PresentAction::Menu, "Paste, new slide, background"),
    bind(PresentTarget::Canvas, "Pinch", PresentAction::Zoom, "Zoom the slide"),
    bind(PresentTarget::Canvas, "Two-finger drag", PresentAction::Pan, "Move round a zoomed slide"),
    bind(PresentTarget::Handle, "Drag", PresentAction::Resize, "Size it"),
    bind(
        PresentTarget::Handle,
        "Drag a corner with Keep shape on",
        PresentAction::ResizeKeepShape,
        "Size it, keeping its shape",
    ),
    bind(PresentTarget::Handle, "Drag the round handle", PresentAction::Rotate, "Turn it"),
    bind(
        PresentTarget::Sorter,
        "Tap",
        PresentAction::OpenSlide,
        "Edit the slide; with Select several on, pick several",
    ),
    bind(
        PresentTarget::Sorter,
        "Drag by its number",
        PresentAction::Reorder,
        "Move it in the show; a drag elsewhere scrolls the list",
    ),
    bind(PresentTarget::Sorter, "Press and hold", PresentAction::Menu, "Duplicate, hide, delete, a new slide after"),
    bind(PresentTarget::StageCard, "Tap", PresentAction::FocusCard, "Talk about it on this slide, or not"),
    bind(PresentTarget::Presenting, "Tap the right half", PresentAction::Next, "Next"),
    bind(PresentTarget::Presenting, "Tap the left half", PresentAction::Previous, "Back"),
    bind(PresentTarget::Presenting, "Press and hold", PresentAction::Laser, "Point while held"),
    bind(PresentTarget::RecordLight, "Tap", PresentAction::Record, "Record; while recording, pause or carry on"),
    bind(PresentTarget::RecordLight, "Press and hold", PresentAction::Mark, "Mark a chapter here"),
    bind(PresentTarget::RecordStop, "Tap", PresentAction::StopRecording, "Stop and keep the take"),
];
