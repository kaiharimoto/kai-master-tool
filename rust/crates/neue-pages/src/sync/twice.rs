//! A deck that was changed on two devices: both versions are kept, the one that lost under a name that says which device it is from. Here
//! that is said once, on each device whose own version it was, with a press that opens the one beside it (B1724). The Kotlin app says
//! it of the deck on the builder alone.
//!
//! The device that settles the two makes the copy; the other one meets it as any deck that comes, in the same sync as the version that took
//! its own one's place. So what is told is made of what the window put where during a sync, whoever settled it.

use neue_core::kotlin;
use neue_store::decks::{self, StoredDeck};

use crate::library::{begins, named};
use crate::shell::{App, Held, Note, PageId};

/// What the id of a copy begins with, as [`super::window::copy`] makes it.
pub(super) const COPY: &str = "copy-";
/// Long enough to read, and to come back to the window for.
const LASTS: i64 = 20_000;

/// What the window did with decks since a sync was last over.
#[derive(Default)]
pub(super) struct Twice {
    /// Each that was put in the library: its id, and what the one it took the place of was called; none where there was none.
    put: Vec<(String, Option<String>)>,
    /// Each copy that is new here: its id, and whether it was made here.
    copies: Vec<(String, bool)>,
}

impl Held for Twice {
    fn make(_app: &App) -> Self {
        Self::default()
    }
}

/// Deck `id` came and was put in the place of `was`, or is new.
pub(super) fn came(app: &mut App, id: &str, was: Option<&str>) {
    let is_copy = was.is_none() && id.starts_with(COPY);
    app.with(|twice: &mut Twice, _| {
        twice.put.push((id.to_string(), was.map(str::to_string)));
        if is_copy {
            twice.copies.push((id.to_string(), false));
        }
    });
}

/// A copy was made here, and is kept as `id`.
pub(super) fn made(app: &mut App, id: &str) {
    app.with(|twice: &mut Twice, _| twice.copies.push((id.to_string(), true)));
}

/// A deck there are two of: what it is called, the other one, and whether that is this device's own version, in whose place
/// another's stands, as the deck of this id.
struct Two {
    name: String,
    copy: StoredDeck,
    own: Option<String>,
}

/// A sync is over, however it ended: what it made two of is said, and one's own version of the deck on the builder is a step of Undo there.
/// That puts it back on every device, and then the copy is one's own too: so what came is kept among the deck's versions first.
///
/// `here` is what this device is called.
pub(super) fn say(app: &mut App, here: &str) {
    let Twice { put, copies } = app.with(|twice: &mut Twice, _| std::mem::take(twice));
    let two: Vec<Two> = copies.iter().filter_map(|(id, made)| two(app, here, &put, (id, *made))).collect();
    for Two { name, copy, own } in &two {
        if let Some(own) = own {
            begins(app, own);
            app.builder.another_devices(own, name, copy);
        }
    }
    let note = match two.as_slice() {
        [] => return,
        [Two { name, copy, own }] => {
            let whose = if own.is_some() { "yours" } else { "the other" };
            let (deck, other) = (named(name), named(&copy.entry.name));
            let id = copy.entry.id.clone();
            // Where it is open, which is where Undo is.
            let undo = own.is_some() && app.builder.deck_id == *own;
            let undo = if undo { " Undo puts yours back in its place." } else { "" };
            let words = format!(
                "\u{201c}{deck}\u{201d} was changed on two devices. Both are kept: {whose} is \u{201c}{other}\u{201d}.{undo}"
            );
            Note::new(words).with("Open it", move |app| crate::library::open_kept(app, &id))
        }
        all => Note::new(format!(
            "{} decks were changed on two devices. Both versions of each are kept, and one of the two is named for its device.",
            all.len()
        ))
        .with("Show decks", |app| app.go(PageId::Decks, None)),
    };
    app.notes.beside(note.lasting(LASTS));
}

fn two(app: &App, here: &str, put: &[(String, Option<String>)], (id, made): (&str, bool)) -> Option<Two> {
    let library = app.library.as_deref()?;
    let copy = decks::by_id(library, id).ok()??;
    let (name, from) = copy.entry.name.strip_suffix(')')?.rsplit_once(" (from ")?;
    let (name, from) = (name.to_string(), from.to_string());
    let own = put.iter().find(|(_, was)| was.as_deref() == Some(name.as_str())).map(|(id, _)| id.clone());
    if own.is_some() {
        // Another's, met by a device that took both as they came and had no version of its own.
        return (made || kotlin::trim(&from) == kotlin::trim(here)).then_some(Two { name, copy, own });
    }
    // It did not come just now itself: a device that is new here meets the copies of old, and there is nothing to say of those.
    let stands = decks::all(library).ok()?.into_iter().any(|deck| {
        deck.entry.name == name && deck.entry.id != id && put.iter().all(|(came, _)| *came != deck.entry.id)
    });
    stands.then_some(Two { name, copy, own: None })
}
