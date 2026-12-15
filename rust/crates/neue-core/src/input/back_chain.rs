//! What Esc and Android's Back unwind, and in what order: ported from `core/input/BackChain.kt`.
//!
//! The two read one chain and differ on purpose. Esc may also drop focus, an isolated group and the selection, one more
//! thing the key clears on a desk. Back never does, since a selection is not a place; instead, from any page but the
//! builder, it goes to the builder before it leaves the app.
//!
//! Parity lane: `back-chain`.

kotlin_enum! {
    /// `Unwind`: one thing Esc or Back closes.
    pub enum Unwind {
        /// The update dialog.
        UpdateDialog = "UPDATE_DIALOG",
        /// An overlay.
        Overlay = "OVERLAY",
        /// What `dismissTop` closes: a menu, the viewer, the palette, a confirm, help, a drawer, the search pop-out.
        Top = "TOP",
        /// Settings' own navigation, back a level.
        SettingsNavigation = "SETTINGS_NAVIGATION",
        /// The cover picker.
        CoverPicker = "COVER_PICKER",
        /// The goal editor.
        Goal = "GOAL",
        /// A group being drafted.
        Draft = "DRAFT",
        /// The focus.
        Focus = "FOCUS",
        /// The siding editor, back to its web.
        Siding = "SIDING",
        /// The Groups panel's palettes, left out.
        Palettes = "PALETTES",
        /// An isolated group.
        Isolation = "ISOLATION",
        /// The selection.
        Selection = "SELECTION",
        /// Immersive mode.
        Immersive = "IMMERSIVE",
        /// From another page, to the builder.
        ToBuilder = "TO_BUILDER",
    }
}

/// `BackFlags`: what is open, as the chain reads it. By default nothing.
#[allow(clippy::struct_excessive_bools)] // Kotlin's data class: fourteen things that may be open, each read alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackFlags {
    /// The update dialog is open.
    pub update_dialog: bool,
    /// An overlay is open.
    pub overlay: bool,
    /// Anything `dismissTop` closes is open.
    pub top: bool,
    /// The cover picker is open.
    pub cover_picker: bool,
    /// The goal editor is open.
    pub goal: bool,
    /// A group is being drafted.
    pub draft: bool,
    /// Something has the focus.
    pub focus: bool,
    /// The siding editor is open.
    pub siding: bool,
    /// The Groups panel's palettes are out.
    pub palettes: bool,
    /// A group is isolated.
    pub isolation: bool,
    /// Something is selected.
    pub selection: bool,
    /// The window is immersive.
    pub immersive: bool,
    /// A page other than the builder is on screen.
    pub off_builder: bool,
    /// Settings is below its first level.
    pub settings_navigation: bool,
}

/// Esc's chain, first to last.
const ESC: &[Unwind] = &[
    Unwind::UpdateDialog,
    Unwind::Overlay,
    Unwind::Top,
    Unwind::SettingsNavigation,
    Unwind::CoverPicker,
    Unwind::Goal,
    Unwind::Draft,
    Unwind::Focus,
    Unwind::Siding,
    Unwind::Palettes,
    Unwind::Isolation,
    Unwind::Selection,
    Unwind::Immersive,
];

/// Back's chain, first to last.
const BACK: &[Unwind] = &[
    Unwind::UpdateDialog,
    Unwind::Overlay,
    Unwind::Top,
    Unwind::SettingsNavigation,
    Unwind::CoverPicker,
    Unwind::Goal,
    Unwind::Draft,
    Unwind::Siding,
    Unwind::Palettes,
    Unwind::Immersive,
    Unwind::ToBuilder,
];

/// `esc`: what Esc closes next, or nothing.
#[must_use]
pub fn esc(flags: &BackFlags) -> Option<Unwind> {
    ESC.iter().copied().find(|step| has(flags, *step))
}

/// `back`: what Back closes next, or nothing, where the system's own back (home, with its preview) is right.
#[must_use]
pub fn back(flags: &BackFlags) -> Option<Unwind> {
    BACK.iter().copied().find(|step| has(flags, *step))
}

/// Whether `step` has something to close.
fn has(flags: &BackFlags, step: Unwind) -> bool {
    match step {
        Unwind::UpdateDialog => flags.update_dialog,
        Unwind::Overlay => flags.overlay,
        Unwind::Top => flags.top,
        Unwind::SettingsNavigation => flags.settings_navigation,
        Unwind::CoverPicker => flags.cover_picker,
        Unwind::Goal => flags.goal,
        Unwind::Draft => flags.draft,
        Unwind::Focus => flags.focus,
        Unwind::Siding => flags.siding,
        Unwind::Palettes => flags.palettes,
        Unwind::Isolation => flags.isolation,
        Unwind::Selection => flags.selection,
        Unwind::Immersive => flags.immersive,
        Unwind::ToBuilder => flags.off_builder,
    }
}
