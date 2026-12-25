//! The Mac's menu bar as data read off the keyboard's table: ported from `core/input/DeskMenuBar.kt` (`DeskMenuBar` and
//! `ActionEcho`).
//!
//! Every item is a [`DeskAction`], so like the palette and the help the menu cannot name a binding that does not exist.
//! An item carries its chord as an accelerator only when the chord has a modifier and the table lets it fire in text
//! input anyway ([`accelerated`]): a Mac's accelerator takes its key before the window sees it, in every context, so a
//! bare key or one the table leaves dead while typing would eat typing.
//!
//! Two of Kotlin's members are left out: `aiShown`, a fact about the app set as the setting changes, which [`menus`]
//! is told instead, and `aiName`, which nothing in the menus reads.
//!
//! Parity lane: `desk-menu-bar`.

use crate::input::desk_shortcuts::{self, DeskAction, DeskContext};
use crate::input::key_chord::KeyChord;

/// `DeskMenu`: one menu of the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskMenu {
    /// Its title.
    pub title: &'static str,
    /// Its items, in order.
    pub items: Vec<DeskMenuItem>,
}

/// `DeskMenuItem`: one item, an action and what the menu calls it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeskMenuItem {
    /// What it does.
    pub action: DeskAction,
    /// What the menu says.
    pub label: &'static str,
    /// `ruleAfter`: a rule drawn after it, as the Mac groups its menus.
    pub rule_after: bool,
}

/// An item with no rule after it.
const fn item(action: DeskAction, label: &'static str) -> DeskMenuItem {
    DeskMenuItem { action, label, rule_after: false }
}

/// An item with a rule after it.
const fn ruled(action: DeskAction, label: &'static str) -> DeskMenuItem {
    DeskMenuItem { action, label, rule_after: true }
}

/// The menus, every item in, in Kotlin's order. The application menu (About, Settings, Quit) is the system's own.
const ALL: &[(&str, &[DeskMenuItem])] = &[
    (
        "File",
        &[
            item(DeskAction::NewDeck, "New deck"),
            ruled(DeskAction::Import, "Import\u{2026}"),
            item(DeskAction::Save, "Save"),
            item(DeskAction::Export, "Export\u{2026}"),
            item(DeskAction::Screenshot, "Picture of the deck"),
        ],
    ),
    (
        "Edit",
        &[
            item(DeskAction::Undo, "Undo"),
            ruled(DeskAction::Redo, "Redo"),
            item(DeskAction::FocusSearch, "Search the pool"),
            ruled(DeskAction::AdvancedSearch, "Advanced search"),
            item(DeskAction::NewGroup, "New group from the selection"),
            ruled(DeskAction::RemoveSelected, "Remove the selected card"),
            item(DeskAction::PresentStart, "Present from the start"),
            item(DeskAction::PresentFromHere, "Present from this slide"),
            item(DeskAction::PresentRecord, "Record a take"),
            item(DeskAction::PresentTakes, "Takes"),
        ],
    ),
    (
        "View",
        &[
            item(DeskAction::GoBuilder, "Builder"),
            item(DeskAction::GoDecks, "Decks"),
            item(DeskAction::GoSiding, "Siding"),
            item(DeskAction::GoFormat, "Format"),
            item(DeskAction::GoPrep, "Prep"),
            item(DeskAction::GoPresent, "Present"),
            item(DeskAction::GoDuel, "Duel"),
            item(DeskAction::GoWorld, "Ai World"),
            item(DeskAction::GoShootout, "Shootout"),
            ruled(DeskAction::GoMapper, "Gameplay Mapper"),
            item(DeskAction::WebPrevious, "Previous deck in the web"),
            ruled(DeskAction::WebNext, "Next deck in the web"),
            item(DeskAction::TogglePool, "Show or hide the pool"),
            item(DeskAction::ToggleInspector, "Show or hide the inspector"),
            item(DeskAction::ToggleKeys, "Show or hide the groups"),
            ruled(DeskAction::GroupArrangement, "Groups as is, fitted or separate"),
            item(DeskAction::ZoomIn, "Larger"),
            item(DeskAction::ZoomOut, "Smaller"),
            ruled(DeskAction::ZoomReset, "Actual size"),
            item(DeskAction::ToggleTheme, "Switch paper and ink"),
            item(DeskAction::Immersive, "Immersive mode"),
            ruled(DeskAction::Zen, "Zen"),
            item(DeskAction::AiPanel, "Ai"),
        ],
    ),
    ("Help", &[item(DeskAction::Palette, "Command palette"), item(DeskAction::Help, "Keyboard and mouse")]),
];

/// `menus`: the menu bar. With Ai off (`ai_shown` false) every trace of it is gone: Ai's own items are left out.
#[must_use]
pub fn menus(ai_shown: bool) -> Vec<DeskMenu> {
    ALL.iter()
        .map(|(title, items)| DeskMenu {
            title,
            items: items.iter().copied().filter(|i| ai_shown || !DeskAction::AI.contains(&i.action)).collect(),
        })
        .collect()
}

/// `accelerated`: the chord an item is labelled and accelerated with: the first of its action's rows whose chord has
/// Ctrl or Alt and which fires in text input. None for every other.
#[must_use]
pub fn accelerated(item: &DeskMenuItem) -> Option<KeyChord<'static>> {
    desk_shortcuts::ALL
        .iter()
        .filter(|row| row.action == item.action)
        .find(|row| (row.chord.ctrl || row.chord.alt) && row.allowed_in_text_input)
        .map(|row| row.chord)
}

/// `enabled`: whether `action`, chosen from the menu, may run in `context`: exactly when one of its chords would fire
/// there. A menu is another way to press the key, not a way round the table's scopes.
#[must_use]
pub fn enabled(action: DeskAction, context: &DeskContext) -> bool {
    desk_shortcuts::live(context).iter().any(|row| row.action == action)
}

/// `ActionEcho.ECHO_MS`: an action arriving again within this by the other way is the same press heard twice.
pub const ECHO_MS: i64 = 25;

/// `ActionEcho`: one key press, arriving twice. On the Mac a menu accelerator and the window's key handler can both
/// hear one chord, and neither may be dropped, so an action is admitted once per press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionEcho {
    window_ms: i64,
    last: Option<DeskAction>,
    last_at: i64,
    last_menu: bool,
}

impl ActionEcho {
    /// `ActionEcho()`: an echo is within [`ECHO_MS`].
    #[must_use]
    pub fn new() -> Self {
        Self::with_window(ECHO_MS)
    }

    /// `ActionEcho(windowMs)`.
    #[must_use]
    pub fn with_window(window_ms: i64) -> Self {
        Self { window_ms, last: None, last_at: i64::MIN, last_menu: false }
    }

    /// `admit`: whether `action`, heard at `now_ms` by the `menu` or by the window's keys, is a press, not the echo of the
    /// last one: the same action by the other way, from 0 up to the window after it. One way never hears a press twice.
    /// Kotlin's `Long`s wrap.
    pub fn admit(&mut self, action: DeskAction, now_ms: i64, menu: bool) -> bool {
        let echo = self.last == Some(action)
            && menu != self.last_menu
            && (0..self.window_ms).contains(&now_ms.wrapping_sub(self.last_at));
        if echo {
            return false;
        }
        self.last = Some(action);
        self.last_at = now_ms;
        self.last_menu = menu;
        true
    }
}

impl Default for ActionEcho {
    fn default() -> Self {
        Self::new()
    }
}
