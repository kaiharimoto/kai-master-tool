//! The Mac's menu bar (`MacChrome.kt`): every item an action of the shortcut table, every accelerator the table's own
//! chord, read off `core/input/DeskMenuBar.kt`'s menus. What it says is worked out here for any system, so it is tested on
//! each; only the Mac draws it (`mac`). A press goes to the window as [`neue_pages::desk::Input::Chosen`], which answers it
//! where its key would have worked, and once when the menu and the window both heard one chord.
//!
//! The application's own menu is the system's: its About and its Settings go to the Settings page, which carries the
//! version, and its Quit closes the app as closing its window does, with what is asked first then.

use neue_core::input::desk_menu_bar::{self, DeskMenuItem};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::key_chord::KeyChord;
use neue_core::stored::generated::NeuePreferences;

/// What of the app the bar is drawn from. It is drawn again when that is another (`MacMenuBar`'s own reading of the settings).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shows {
    /// What the assistant is called, while Ai is on; none while it is off, and nothing of Ai's is in the bar then.
    pub assistant: Option<String>,
}

impl Shows {
    /// As the settings say, `assistant` what the app calls it now: Chessy, while she is.
    pub fn of(settings: &NeuePreferences, assistant: &str) -> Self {
        Shows { assistant: settings.ai.enabled.then(|| assistant.to_string()) }
    }
}

/// One item, as the system is told it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// What it does.
    pub action: DeskAction,
    /// What it says.
    pub label: String,
    /// Its accelerator, written as the menus are told one: `Cmd+Shift+KeyZ`.
    pub accelerator: Option<String>,
    /// Whether a rule stands under it.
    pub ruled: bool,
}

/// The menus and their items: Ai's own while it is on, the panel's under the assistant's name.
pub fn menus(shows: &Shows) -> Vec<(&'static str, Vec<Item>)> {
    let named = |item: &DeskMenuItem| match &shows.assistant {
        Some(name) if item.action == DeskAction::AiPanel => name.clone(),
        _ => item.label.to_string(),
    };
    let item = |item: &DeskMenuItem| Item {
        action: item.action,
        label: named(item),
        accelerator: desk_menu_bar::accelerated(item).and_then(|chord| accelerator(&chord)),
        ruled: item.rule_after,
    };
    desk_menu_bar::menus(shows.assistant.is_some())
        .iter()
        .map(|menu| (menu.title, menu.items.iter().map(item).collect()))
        .collect()
}

/// What Quit is known to the system by: no action of the table's has the name.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // Only a Mac has the bar.
pub const QUIT: &str = "quit";

/// What an item is known to the system by: its action's own name, the same in every bar that is drawn.
pub fn id_of(action: DeskAction) -> &'static str {
    action.name()
}

/// What the item called `id` does.
pub fn action_of(id: &str) -> Option<DeskAction> {
    DeskAction::ENTRIES.iter().copied().find(|action| action.name() == id)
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

    use super::Shows;

    /// The bar on screen, kept while the app runs: the system lets go of a menu its app has let go of.
    pub struct MenuBar {
        name: &'static str,
        shows: Shows,
        _menu: Menu,
    }

    impl MenuBar {
        /// The bar put up, each press handed to `chosen` on the system's own thread, none for Quit. None where the system would not have it:
        /// every action in it has its key and its place in the palette all the same.
        pub fn up(
            name: &'static str,
            shows: Shows,
            chosen: impl Fn(Option<DeskAction>) + Send + Sync + 'static,
        ) -> Option<Self> {
            let menu = Self::put_up(name, &shows)?;
            // Heard once and for every bar after this one, since the library takes no second handler: so an item is its action's name.
            MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
                let id = &event.id().0;
                let action = super::action_of(id);
                if action.is_some() || id == super::QUIT {
                    chosen(action);
                }
            }));
            Some(MenuBar { name, shows, _menu: menu })
        }

        /// The bar drawn again, where what it shows is another. One the system would not have leaves the last one up.
        pub fn follow(&mut self, shows: Shows) {
            if self.shows == shows {
                return;
            }
            match Self::put_up(self.name, &shows) {
                Some(menu) => *self = MenuBar { name: self.name, shows, _menu: menu },
                None => self.shows = shows,
            }
        }

        fn put_up(name: &str, shows: &Shows) -> Option<Menu> {
            match Self::made(name, shows) {
                Ok(menu) => {
                    menu.init_for_nsapp();
                    Some(menu)
                }
                Err(why) => {
                    eprintln!("{name}: the menu bar: {why}");
                    None
                }
            }
        }

        fn made(name: &str, shows: &Shows) -> muda::Result<Menu> {
            let menu = Menu::new();
            let item = |label: &str, action: DeskAction, keys: Option<&str>| {
                let keys = keys.and_then(|keys| keys.parse::<Accelerator>().ok());
                MenuItem::with_id(super::id_of(action), label, true, keys)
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
            // Ours and not the system's own, which ends the app and asks nobody: somebody may be at the person's table.
            let keys = "Cmd+KeyQ".parse::<Accelerator>().ok();
            app.append(&MenuItem::with_id(super::QUIT, format!("Quit {name}"), true, keys))?;
            menu.append(&app)?;
            for (title, items) in super::menus(shows) {
                let under = Submenu::new(title, true);
                for one in items {
                    under.append(&item(&one.label, one.action, one.accelerator.as_deref()))?;
                    if one.ruled {
                        under.append(&PredefinedMenuItem::separator())?;
                    }
                }
                menu.append(&under)?;
            }
            Ok(menu)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ai_as(name: &str) -> Shows {
        Shows { assistant: Some(name.to_string()) }
    }

    /// B1551: Kotlin's bar has them while Ai is on, by the name the assistant goes by, and nothing of them while it is off.
    #[test]
    fn ais_items_are_in_the_bar_while_it_is_on_and_under_its_name() {
        let of_ai = |shows: &Shows| -> Vec<(&str, String)> {
            let all =
                menus(shows).into_iter().flat_map(|(title, items)| items.into_iter().map(move |item| (title, item)));
            all.filter(|(_, item)| DeskAction::AI.contains(&item.action))
                .map(|(title, item)| (title, item.label))
                .collect()
        };
        assert_eq!(of_ai(&ai_as("Mira")), [("View", "Mira".to_string())]);
        assert_eq!(of_ai(&Shows { assistant: None }), []);
        // Nothing else is another for it.
        let rest = |shows: &Shows| {
            let all = menus(shows).into_iter().flat_map(|(_, items)| items);
            all.filter(|item| !DeskAction::AI.contains(&item.action)).collect::<Vec<_>>()
        };
        assert_eq!(rest(&ai_as("Mira")), rest(&Shows { assistant: None }));
    }

    /// What the bar is drawn again for: Ai turned on or off, renamed, or Chessy in its place. No name is told of while it is off.
    #[test]
    fn the_bar_is_another_when_ai_is_turned_on_or_off_or_called_otherwise() {
        let mut settings: NeuePreferences = neue_core::kotlinx::constant("{}");
        settings.ai.enabled = true;
        let shown = Shows::of(&settings, "Ai");
        assert_eq!(shown, ai_as("Ai"));
        assert_ne!(shown, Shows::of(&settings, "Chessy"));
        assert_eq!(shown, Shows::of(&settings.clone(), "Ai"));
        settings.ai.enabled = false;
        let off = Shows::of(&settings, "Ai");
        assert_ne!(off, shown);
        assert_eq!(off, Shows::of(&settings, "Chessy"));
    }

    /// A press is heard by one handler for as long as the app runs, whichever bar it came from.
    #[test]
    fn every_item_is_known_by_its_action_in_every_bar() {
        for item in menus(&ai_as("Mira")).iter().flat_map(|(_, items)| items) {
            assert_eq!(action_of(id_of(item.action)), Some(item.action));
        }
        assert_eq!(action_of(id_of(DeskAction::GoSettings)), Some(DeskAction::GoSettings));
        assert_eq!((action_of("0"), action_of(QUIT)), (None, None));
    }

    #[test]
    fn every_menu_is_the_tables_and_every_accelerator_is_written() {
        let menus = menus(&ai_as("Ai"));
        assert_eq!(menus.iter().map(|(title, _)| *title).collect::<Vec<_>>(), ["File", "Edit", "View", "Help"]);
        let items: Vec<&Item> = menus.iter().flat_map(|(_, items)| items).collect();
        let of = |action| items.iter().find(|item| item.action == action).expect("an item");
        assert_eq!(of(DeskAction::Undo).accelerator, None, "a field has an undo of its own");
        assert_eq!(of(DeskAction::Save).accelerator.as_deref(), Some("Cmd+KeyS"));
        assert_eq!(of(DeskAction::GoBuilder).accelerator.as_deref(), Some("Cmd+Digit1"));
        assert_eq!(of(DeskAction::Palette).accelerator.as_deref(), Some("Cmd+KeyK"));
        assert!(of(DeskAction::Undo).label == "Undo" && of(DeskAction::Redo).ruled && !of(DeskAction::Undo).ruled);
        // A key alone would be taken from whoever is typing: such a row has no accelerator, and every other has one.
        for item in &items {
            let row = DeskMenuItem { action: item.action, label: "", rule_after: item.ruled };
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
