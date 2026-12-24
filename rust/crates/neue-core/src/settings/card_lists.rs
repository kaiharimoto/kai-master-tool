//! `core/prefs/NeuePreferences.kt`'s `CardLists`: the lists of cards kept for consideration, as they are changed.

use crate::stored::generated::CardList;

/// `toggle`: `list` with `id` at its end, or without it if it was on it.
#[must_use]
pub fn toggle(list: &CardList, id: i32) -> CardList {
    if list.ids.contains(&id) {
        let mut out = list.clone();
        // `List - element`: its first alone.
        if let Some(at) = out.ids.iter().position(|kept| *kept == id) {
            out.ids.remove(at);
        }
        out
    } else {
        add(list, id)
    }
}

/// `add`: `list` with `id` on it.
#[must_use]
pub fn add(list: &CardList, id: i32) -> CardList {
    let mut out = list.clone();
    if !out.ids.contains(&id) {
        out.ids.push(id);
    }
    out
}

/// `newId`: an id none of `lists` has.
#[must_use]
pub fn new_id(lists: &[CardList]) -> String {
    let mut n = lists.len() + 1;
    while lists.iter().any(|list| list.id == format!("list-{n}")) {
        n += 1;
    }
    format!("list-{n}")
}

/// `newName`: "Considering", then "List 2", "List 3": never one already taken.
#[must_use]
pub fn new_name(lists: &[CardList]) -> String {
    let taken = |name: &str| lists.iter().any(|list| list.name == name);
    if !taken("Considering") {
        return "Considering".to_string();
    }
    let mut n = 2;
    while taken(&format!("List {n}")) {
        n += 1;
    }
    format!("List {n}")
}

/// `replace`: `lists` with `changed` in the place of the one with its id.
#[must_use]
pub fn replace(lists: &[CardList], changed: &CardList) -> Vec<CardList> {
    lists.iter().map(|list| if list.id == changed.id { changed.clone() } else { list.clone() }).collect()
}
