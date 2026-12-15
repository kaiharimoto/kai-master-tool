//! A key and the modifiers held with it: the `KeyChord` class of `core/input/ShortcutTable.kt`, the one piece of
//! that file (the old tablet's table) the desk's keyboard is written in.
//!
//! Its `label`, the way the tablet's help sheet writes a chord (`Ctrl+K`), is not ported: the desk writes a chord
//! with [`crate::input::desk_shortcuts::kbd`].
//!
//! Parity lane: `desk-shortcuts`, whose every row, resolve and `kbd` is asked of a chord.

/// `KeyChord`: a key by its name, and whether Ctrl, Shift and Alt are held with it.
///
/// `ctrl` is the platform's primary modifier, Control on Windows and Linux and Command on a Mac. No shortcut tells
/// the two apart, so the window folds them together before a chord is made. The key is borrowed, so the table's
/// chords are constants and a chord made from a key event is compared with them as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyChord<'a> {
    /// The key's name, as the window names it: `k`, `5`, `escape`, `left`, `f5`, `bracketleft`.
    pub key: &'a str,
    /// Ctrl, or Command on a Mac.
    pub ctrl: bool,
    /// Shift.
    pub shift: bool,
    /// Alt, or Option on a Mac.
    pub alt: bool,
}
