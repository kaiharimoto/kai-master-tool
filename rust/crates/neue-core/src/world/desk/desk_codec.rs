//! `core/world/desk/DeskCodec.kt`: a world's desk to and from `<data>/world/<id>/desk.json`. A window or a tab that will
//! not read is dropped alone, one of an app this build does not know too, and no desk at all is an empty desktop.
//!
//! Parity lane: `world-desk`.

use crate::ai::distinct_by;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::kotlinx_class;

use super::super::world_codec::JSON;
use super::browser_tabs::BrowserTabs;
use super::desk_model::{Desk, DeskWindow, IconCell};

/// `DeskCodec.FILE`.
pub const FILE: &str = "desk.json";

kotlinx_class! {
    /// What of a [`Desk`] is stored.
    struct Stored {
        "windows" => windows: Vec<DeskWindow> = Vec::new(),
        "front" => front: Option<String> = None,
        "tabs" => tabs: BrowserTabs = BrowserTabs::default(),
        "icons" => icons: Vec<IconCell> = Vec::new(),
        "turn" => turn: i32 = 0,
        "cascade" => cascade: i32 = 0,
    }
}

/// `encode(d)`.
///
/// # Errors
///
/// A window's place is no finite number, which kotlinx refuses to write.
pub fn encode(d: &Desk) -> Result<String, Failure> {
    let stored = Stored {
        windows: d.windows.clone(),
        front: d.front.clone(),
        tabs: d.tabs.clone(),
        icons: d.icons.clone(),
        turn: d.turn,
        cascade: d.cascade,
    };
    kotlinx::encode(&stored, &Config { pretty_print: true, ..JSON })
}

/// `decode(text)`: never none, since a world always has a desk.
#[must_use]
pub fn decode(text: Option<&str>) -> Desk {
    let Some(text) = text.filter(|t| !kotlin::is_blank(t)) else { return Desk::default() };
    let Some(read) = kotlinx::decode::<Stored>(text, &JSON).ok().or_else(|| salvage(text)) else {
        return Desk::default();
    };
    clean(read)
}

/// The items of the list under `key` that read, one at a time.
fn each<T: Typed>(root: &Object, key: &str) -> Vec<T> {
    let Some(Element::Array(items)) = root.get(key) else { return Vec::new() };
    items.iter().filter_map(|item| kotlinx::from_tree(item, &JSON).ok()).collect()
}

/// `(e as? JsonPrimitive)?.contentOrNull`.
fn content(e: Option<&Element>) -> Option<String> {
    e.filter(|e| !matches!(e, Element::Null)).and_then(Element::content).map(str::to_string)
}

fn whole(e: Option<&Element>) -> Option<i32> {
    e.and_then(Element::int_or_null)
}

fn salvage(text: &str) -> Option<Stored> {
    let Ok(Element::Object(root)) = json::parse(text) else { return None };
    let tabs = match root.get("tabs") {
        Some(all @ Element::Object(t)) => kotlinx::from_tree(all, &JSON).unwrap_or_else(|_| BrowserTabs {
            tabs: each(t, "tabs"),
            selected: content(t.get("selected")),
            next: whole(t.get("next")).unwrap_or(1),
        }),
        _ => BrowserTabs::default(),
    };
    Some(Stored {
        windows: each(&root, "windows"),
        front: content(root.get("front")),
        tabs,
        icons: each(&root, "icons"),
        turn: whole(root.get("turn")).unwrap_or(0),
        cascade: whole(root.get("cascade")).unwrap_or(0),
    })
}

/// One window an app this build knows; the front one open and not minimised; tab ids unique and `next` past them.
fn clean(d: Stored) -> Desk {
    let known = d.windows.into_iter().filter(|w| w.app_ref().is_some());
    let windows: Vec<DeskWindow> = distinct_by(known, |w| w.app.clone());
    let front = d.front.filter(|f| windows.iter().any(|w| w.app == *f && !w.minimised));
    let tabs = distinct_by(d.tabs.tabs, |t| t.id.clone());
    let number = |id: &str| kotlin::to_int_or_null(id.strip_prefix('t').unwrap_or(id));
    let highest = tabs.iter().filter_map(|t| number(&t.id)).max().unwrap_or(0);
    let selected =
        d.tabs.selected.filter(|s| tabs.iter().any(|t| t.id == *s)).or_else(|| tabs.first().map(|t| t.id.clone()));
    Desk {
        windows,
        front,
        tabs: BrowserTabs { tabs, selected, next: d.tabs.next.max(highest.wrapping_add(1)) },
        icons: distinct_by(d.icons, |i| i.app.clone()),
        turn: d.turn,
        cascade: d.cascade,
        ..Desk::default()
    }
}
