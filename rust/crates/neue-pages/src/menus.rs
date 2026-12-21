//! The builder's menus on a touch screen (R5.2, `docs/rust/R5.md`): Import as Kotlin's `CardActions.importMenu` offers
//! it on a phone or a tablet, a file, the camera or a picture of a code, opened at the bottom-left corner of what
//! opened it (`importAt`, `boundsInWindow().bottomLeft + Offset(0, 4)`); and a phone's More, whose file entries hold
//! Import (`NeuePalette`'s `fileEntries`, "File, QR code"), opening the Import menu where More opened.
//!
//! What a finger chose is [`Ask`], left on the state for the window, which alone can reach the platform's pickers and
//! the camera. The rest of a phone's overflow, and Export, are R7's.

use neue_kit::kit::{Kit, MENU_MIN, MenuEntry, Role};
use neue_kit::layout::{Bias, Modifier, Node};

use crate::builder::BuilderState;

/// A bar's action a finger can tap, by what it does: `action:import`, `action:more`.
pub const ACTION: &str = "action:";
/// The Import action.
pub const IMPORT: &str = "action:import";
/// The More action.
pub const MORE: &str = "action:more";
/// A row of the menu open: `menu:<menu>:<row>`.
pub const MENU: &str = "menu:";

/// How far under what opened it a menu opens (`Offset(0f, 4f)`), in dp.
const BELOW_DP: f32 = 4.0;

/// The menus a finger opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    /// A phone's More (`phoneMenu`), and a tablet's when its bar is narrow (`builderMore`): its file entries.
    More,
    /// Import (`importMenu`).
    Import,
}

impl MenuKind {
    /// Its name on the page.
    pub fn name(self) -> &'static str {
        match self {
            MenuKind::More => "more",
            MenuKind::Import => "import",
        }
    }
}

/// A menu open, and where its top-left corner stands, in pixels of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenMenu {
    /// Which.
    pub kind: MenuKind,
    /// Where.
    pub at: (f32, f32),
}

/// What a finger asked of the platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// A `.ydk` or `.ydkx` file, from the system's picker (`importFile`).
    ImportFile,
    /// A deck's QR code, with the camera (`scan(QrSource.CAMERA)`).
    ScanCamera,
    /// A picture of a deck's QR code, from the system's picker (`scan(QrSource.PICTURE)`).
    ScanPicture,
}

/// A menu's rows: each its name on the page and its entry.
pub fn entries(kind: MenuKind) -> Vec<(&'static str, MenuEntry)> {
    let entry = |label: &str, hint: Option<&str>| MenuEntry {
        label: label.to_string(),
        hint: hint.map(str::to_string),
        ..MenuEntry::default()
    };
    match kind {
        MenuKind::More => vec![("import", entry("Import", Some("File, QR code")))],
        MenuKind::Import => vec![
            ("file", entry("A .ydk or .ydkx file", None)),
            ("camera", MenuEntry { separator_before: true, ..entry("Scan a QR code", Some("Camera")) }),
            ("picture", entry("A picture of a QR code", None)),
        ],
    }
}

/// The menu open, over the page `width` × `height` pixels: its rows on the menu's ground, each named for a finger, its
/// corner where it opened, kept on the page.
pub fn overlay(kit: &Kit, state: &BuilderState, width: i32, height: i32) -> Option<Node> {
    let open = state.menu?;
    let rows = entries(open.kind);
    // As wide as its widest row asks, and no narrower than a menu is: where the page keeps it whole.
    let widest = rows
        .iter()
        .map(|(_, e)| {
            let hint = e.hint.as_deref().map_or(0, |h| kit.width_of(h, Role::Label) + kit.px(16.0));
            kit.width_of(&e.label, Role::Text) + hint
        })
        .max()
        .unwrap_or(0)
        + kit.px(2.0 * 16.0);
    let wide = widest.max(kit.px(MENU_MIN));
    let left = (open.at.0.round() as i32).min(width - wide).max(0);
    let top = (open.at.1.round() as i32).clamp(0, height.max(0));
    let mut named = Vec::new();
    for (i, (row, entry)) in rows.iter().enumerate() {
        if entry.separator_before && i > 0 {
            named.push(Node::space().with(Modifier::Height(kit.px(12.0))));
        }
        named.push(kit.menu_row(entry).named(format!("{MENU}{}:{row}", open.kind.name())));
    }
    let pad = kit.px(8.0);
    let menu = Node::column(0, Bias::START, named).outside(vec![
        Modifier::Ground(kit.colors.paper),
        Modifier::Padding(pad, pad, pad, pad),
        Modifier::WidthIn(wide, wide),
    ]);
    Some(
        Node::stack((Bias::START, Bias::START), vec![menu.outside(vec![Modifier::Padding(left, top, 0, 0)])])
            .with(Modifier::FillMaxSize),
    )
}

/// A finger lifted on `name`, a bar's action or a menu's row, whose box is `rect` on the page at `density`: the menu it
/// opens, or what it asks of the platform. Whether it was one of these.
pub fn tap(state: &mut BuilderState, name: &str, rect: [f32; 4], density: f32) -> bool {
    let below = (rect[0], rect[3] + BELOW_DP * density);
    let opened = |kind| Some(OpenMenu { kind, at: below });
    match name {
        IMPORT => state.menu = opened(MenuKind::Import),
        MORE => state.menu = opened(MenuKind::More),
        _ => {
            let Some(row) = name.strip_prefix(MENU) else { return false };
            let at = state.menu.map_or(below, |m| m.at);
            state.menu = None;
            match row {
                // A second menu opens where the first did.
                "more:import" => state.menu = Some(OpenMenu { kind: MenuKind::Import, at }),
                "import:file" => state.asked = Some(Ask::ImportFile),
                "import:camera" => state.asked = Some(Ask::ScanCamera),
                "import:picture" => state.asked = Some(Ask::ScanPicture),
                _ => return false,
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;

    fn state() -> BuilderState {
        BuilderState::new(Vec::new(), Deck::default(), "deck", StoredGroups::default(), "2026-12-21")
    }

    #[test]
    fn import_opens_its_menu_under_it_and_a_row_asks_the_platform() {
        let mut s = state();
        assert!(tap(&mut s, IMPORT, [100.0, 10.0, 180.0, 58.0], 2.0));
        assert_eq!(s.menu, Some(OpenMenu { kind: MenuKind::Import, at: (100.0, 66.0) }));
        assert!(tap(&mut s, "menu:import:picture", [0.0; 4], 2.0));
        assert_eq!((s.menu, s.asked), (None, Some(Ask::ScanPicture)));
        let rows = entries(MenuKind::Import);
        let names: Vec<&str> = rows.iter().map(|(_, e)| e.label.as_str()).collect();
        assert_eq!(names, ["A .ydk or .ydkx file", "Scan a QR code", "A picture of a QR code"]);
    }

    #[test]
    fn a_phones_more_holds_import_which_opens_where_more_did() {
        let mut s = state();
        assert!(tap(&mut s, MORE, [900.0, 0.0, 1000.0, 40.0], 1.0));
        assert!(tap(&mut s, "menu:more:import", [880.0, 44.0, 1000.0, 92.0], 1.0));
        assert_eq!(s.menu, Some(OpenMenu { kind: MenuKind::Import, at: (900.0, 44.0) }));
        assert!(tap(&mut s, "menu:import:camera", [0.0; 4], 1.0));
        assert_eq!(s.asked, Some(Ask::ScanCamera));
        assert!(!tap(&mut s, "field:search", [0.0; 4], 1.0), "not a menu's");
    }
}
