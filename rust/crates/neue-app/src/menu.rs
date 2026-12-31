//! The Mac's menu bar (`MacChrome.kt`): every item an action of the shortcut table, every accelerator the table's own
//! chord, read off `core/input/DeskMenuBar.kt`'s menus. What it says is worked out here for any system, so it is tested on
//! each; only the Mac draws it (`mac`). A press goes to the window as [`neue_pages::desk::Input::Chosen`], which answers it
//! where its key would have worked, and once when the menu and the window both heard one chord.
//!
//! The application's own menu is the system's: its About and its Settings go to the Settings page, which carries the
//! version, and its Quit keeps what waits to be kept, as closing the window does.

use neue_core::input::desk_menu_bar::{self, DeskMenuItem};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::key_chord::KeyChord;

/// One item, as the system is told it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// What it does.
    pub action: DeskAction,
    /// What it says.
    pub label: &'static str,
    /// Its accelerator, written as the menus are told one: `Cmd+Shift+KeyZ`.
    pub accelerator: Option<String>,
    /// Whether a rule stands under it.
    pub ruled: bool,
}

/// The menus and their items. Ai's own are left out until it is brought over (R7.8).
pub fn menus() -> Vec<(&'static str, Vec<Item>)> {
    let item = |item: &DeskMenuItem| Item {
        action: item.action,
        label: item.label,
        accelerator: desk_menu_bar::accelerated(item).and_then(|chord| accelerator(&chord)),
        ruled: item.rule_after,
    };
    desk_menu_bar::menus(false).iter().map(|menu| (menu.title, menu.items.iter().map(item).collect())).collect()
}

/// `chord` as the menus are told one, the table's Ctrl being the Mac's Command; none for a key a menu has no name for.
pub fn accelerator(chord: &KeyChord<'_>) -> Option<String> {
    let mut keys = chord.key.chars();
    let key = match (chord.key, keys.next(), keys.next()) {
        (_, Some(letter @ 'a'..='z'), None) => format!("Key{}", letter.to_ascii_uppercase()),
        (_, Some(digit @ '0'..='9'), None) => format!("Digit{digit}"),
        ("slash", ..) => "Slash".into(),
        ("comma", ..) => "Comma".into(),
        ("period", ..) => "Period".into(),
        ("equals", ..) => "Equal".into(),
        ("minus", ..) => "Minus".into(),
        ("bracketleft", ..) => "BracketLeft".into(),
        ("bracketright", ..) => "BracketRight".into(),
        ("backquote", ..) => "Backquote".into(),
        ("up", ..) => "ArrowUp".into(),
        ("down", ..) => "ArrowDown".into(),
        ("left", ..) => "ArrowLeft".into(),
        ("right", ..) => "ArrowRight".into(),
        ("enter", ..) => "Enter".into(),
        ("space", ..) => "Space".into(),
        ("delete", ..) => "Delete".into(),
        ("backspace", ..) => "Backspace".into(),
        ("escape", ..) => "Escape".into(),
        ("tab", ..) => "Tab".into(),
        ("f1", ..) => "F1".into(),
        ("f5", ..) => "F5".into(),
        ("f11", ..) => "F11".into(),
        _ => return None,
    };
    let held = [(chord.ctrl, "Cmd"), (chord.shift, "Shift"), (chord.alt, "Alt")];
    let mut words: Vec<&str> = held.into_iter().filter(|(on, _)| *on).map(|(_, word)| word).collect();
    words.push(&key);
    Some(words.join("+"))
}

#[cfg(target_os = "macos")]
pub use mac::MenuBar;

#[cfg(target_os = "macos")]
mod mac {
    use muda::accelerator::Accelerator;
    use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
    use neue_core::input::desk_shortcuts::DeskAction;

    /// The bar on screen, kept while the app runs: the system lets go of a menu its app has let go of.
    pub struct MenuBar {
        _menu: Menu,
    }

    impl MenuBar {
        /// The bar put up, each press handed to `chosen` on the system's own thread. None where the system would not have it:
        /// every action in it has its key and its place in the palette all the same.
        pub fn up(name: &str, chosen: impl Fn(DeskAction) + Send + Sync + 'static) -> Option<Self> {
            match Self::made(name) {
                Ok((menu, actions)) => {
                    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
                        let at = event.id().0.parse::<usize>().ok();
                        if let Some(action) = at.and_then(|at| actions.get(at)) {
                            chosen(*action);
                        }
                    }));
                    menu.init_for_nsapp();
                    Some(MenuBar { _menu: menu })
                }
                Err(why) => {
                    eprintln!("{name}: the menu bar: {why}");
                    None
                }
            }
        }

        /// The menu, and what the item numbered so does.
        fn made(name: &str) -> muda::Result<(Menu, Vec<DeskAction>)> {
            let (menu, mut actions) = (Menu::new(), Vec::new());
            let mut item = |label: &str, action: DeskAction, keys: Option<&str>| {
                actions.push(action);
                let keys = keys.and_then(|keys| keys.parse::<Accelerator>().ok());
                MenuItem::with_id((actions.len() - 1).to_string(), label, true, keys)
            };
            let app = Submenu::new(name, true);
            app.append(&item(&format!("About {name}"), DeskAction::GoSettings, None))?;
            app.append(&PredefinedMenuItem::separator())?;
            app.append(&item("Settings\u{2026}", DeskAction::GoSettings, Some("Cmd+Comma")))?;
            app.append(&PredefinedMenuItem::separator())?;
            app.append(&PredefinedMenuItem::hide(None))?;
            app.append(&PredefinedMenuItem::hide_others(None))?;
            app.append(&PredefinedMenuItem::show_all(None))?;
            app.append(&PredefinedMenuItem::separator())?;
            app.append(&PredefinedMenuItem::quit(None))?;
            menu.append(&app)?;
            for (title, items) in super::menus() {
                let under = Submenu::new(title, true);
                for one in items {
                    under.append(&item(one.label, one.action, one.accelerator.as_deref()))?;
                    if one.ruled {
                        under.append(&PredefinedMenuItem::separator())?;
                    }
                }
                menu.append(&under)?;
            }
            Ok((menu, actions))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_menu_is_the_tables_and_every_accelerator_is_written() {
        let menus = menus();
        assert_eq!(menus.iter().map(|(title, _)| *title).collect::<Vec<_>>(), ["File", "Edit", "View", "Help"]);
        let items: Vec<&Item> = menus.iter().flat_map(|(_, items)| items).collect();
        assert!(items.iter().all(|item| !DeskAction::AI.contains(&item.action)), "nothing of Ai's");
        let of = |action| items.iter().find(|item| item.action == action).expect("an item");
        assert_eq!(of(DeskAction::Undo).accelerator, None, "a field has an undo of its own");
        assert_eq!(of(DeskAction::Save).accelerator.as_deref(), Some("Cmd+KeyS"));
        assert_eq!(of(DeskAction::GoBuilder).accelerator.as_deref(), Some("Cmd+Digit1"));
        assert_eq!(of(DeskAction::Palette).accelerator.as_deref(), Some("Cmd+KeyK"));
        assert!(of(DeskAction::Undo).label == "Undo" && of(DeskAction::Redo).ruled && !of(DeskAction::Undo).ruled);
        // A key alone would be taken from whoever is typing: such a row has no accelerator, and every other has one.
        for item in &items {
            let row = DeskMenuItem { action: item.action, label: item.label, rule_after: item.ruled };
            assert_eq!(item.accelerator.is_some(), desk_menu_bar::accelerated(&row).is_some(), "{}", item.label);
            if let Some(keys) = &item.accelerator {
                assert!(keys.starts_with("Cmd+") || keys.contains("Alt+"), "{keys}");
            }
        }
    }

    #[test]
    fn a_chord_is_written_with_its_keys_in_the_menus_order() {
        let chord = |key, ctrl, shift, alt| KeyChord { key, ctrl, shift, alt };
        assert_eq!(accelerator(&chord("z", true, true, false)).as_deref(), Some("Cmd+Shift+KeyZ"));
        assert_eq!(accelerator(&chord("left", false, false, true)).as_deref(), Some("Alt+ArrowLeft"));
        assert_eq!(accelerator(&chord("5", true, false, false)).as_deref(), Some("Cmd+Digit5"));
        assert_eq!(accelerator(&chord("comma", true, false, false)).as_deref(), Some("Cmd+Comma"));
        assert_eq!(accelerator(&chord("no such key", true, false, false)), None);
        assert_eq!(accelerator(&chord("", true, false, false)), None);
    }
}
