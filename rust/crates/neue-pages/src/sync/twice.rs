//! A deck that was changed on two devices: both versions are kept, the one that lost under a name that says which device it is from. Here
//! that is said once, on each device whose own version it was, with a press that opens the one beside it (B1724). The Kotlin app says
//! it of the deck on the builder alone.
//!
//! The device that settles the two makes the copy; the other one meets it as any deck that comes, in the same sync as the version that took
//! its own one's place. So what is told is made of what the window put where during a sync, whoever settled it.

use neue_core::deck::deck_versions::Saved;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_store::decks::{self, StoredDeck};

use crate::library::{begins, holds, named, of_entry, open_kept};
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
    /// Each copy that is new here: its id, and the id of the deck it is the other of where it was made here. One that came does not say.
    copies: Vec<(String, Option<String>)>,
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
            twice.copies.push((id.to_string(), None));
        }
    });
}

/// A copy of deck `of` was made here, and is kept as `id`.
pub(super) fn made(app: &mut App, id: &str, of: &str) {
    app.with(|twice: &mut Twice, _| twice.copies.push((id.to_string(), Some(of.to_string()))));
}

/// A deck there are two of.
struct Two {
    /// The one that stands; none where nobody can say which deck of this device's it is.
    stands: Option<StoredDeck>,
    /// The one beside it, and what that was called before it was named for its device.
    copy: StoredDeck,
    called: String,
    /// Whether the one beside it is this device's own, in whose place another's stands.
    own: bool,
}

/// A sync is over, however it ended: what it made two of is said, and one's own version of the deck on the builder is a step of Undo there.
/// That puts it back on every device, and then the copy is one's own too: so what came is kept among the deck's versions first.
///
/// `here` is what this device is called.
pub(super) fn say(app: &mut App, here: &str) {
    let Twice { put, copies } = app.with(|twice: &mut Twice, _| std::mem::take(twice));
    let two: Vec<Two> = copies.iter().filter_map(|(id, of)| two(app, here, &put, (id, of.as_deref()))).collect();
    for Two { stands, copy, called, .. } in two.iter().filter(|two| two.own) {
        if let Some(stands) = stands {
            begins(app, &stands.entry.id);
            app.builder.another_devices(&stands.entry.id, called, copy);
        }
    }
    let note = match two.as_slice() {
        [] => return,
        [Two { stands, copy, own, .. }] => {
            let other = named(&copy.entry.name);
            let id = copy.entry.id.clone();
            let words = if let Some(stands) = stands {
                let (deck, whose) = (named(&stands.entry.name), if *own { "yours" } else { "the other" });
                // Where it is open, which is where Undo is.
                let undo = *own && app.builder.deck_id.as_ref() == Some(&stands.entry.id);
                let undo = if undo { " Undo puts yours back here; the other is then under History." } else { "" };
                format!(
                    "\u{201c}{deck}\u{201d} was changed on two devices. Both are kept: {whose} is \u{201c}{other}\u{201d}.{undo}"
                )
            } else {
                format!("A deck was changed on two devices. Both are kept: the other is \u{201c}{other}\u{201d}.")
            };
            Note::new(words).with("Open it", move |app| opens(app, &id))
        }
        all => Note::new(format!(
            "{} decks were changed on two devices. Both versions of each are kept, and one of the two is named for its device.",
            all.len()
        ))
        .with("Show decks", |app| app.go(PageId::Decks, None)),
    };
    app.notes.beside(note.lasting(LASTS));
}

/// The press: the copy on the builder, whatever was done to the deck since. One that was deleted meanwhile is said to be gone.
fn opens(app: &mut App, id: &str) {
    if app.library.as_deref().is_some_and(|library| decks::by_id(library, id).is_ok_and(|deck| deck.is_none())) {
        app.note("That deck was deleted since. Decks shows those there are.");
    } else {
        open_kept(app, id);
    }
}

/// What the copy `id` is the other of: of a deck the copy was made of here, `of`, or of one it came beside. What came does not say of which, and
/// each device may have given the deck another name, so it is known by its name, and else by its cards: they are among the versions of its
/// deck, which come with it.
fn two(app: &App, here: &str, put: &[(String, Option<String>)], (id, of): (&str, Option<&str>)) -> Option<Two> {
    let library = app.library.as_deref()?;
    let copy = decks::by_id(library, id).ok()??;
    let (called, from) = copy.entry.name.strip_suffix(')')?.rsplit_once(" (from ")?;
    let (called, ours) = (called.to_string(), kotlin::trim(from) == kotlin::trim(here));
    let replaced = |id: &str| put.iter().any(|(came, was)| came == id && was.is_some());
    if let Some(of) = of {
        return Some(Two { stands: decks::by_id(library, of).ok()?, copy, called, own: replaced(of) });
    }
    let was_called = |was: &Option<String>| was.as_deref() == Some(called.as_str());
    if let Some((of, _)) = put.iter().find(|(_, was)| was_called(was)) {
        // Another's, met by a device that took both as they came and had no version of its own.
        let stands = decks::by_id(library, of).ok()?.filter(|_| ours);
        return stands.map(|stands| Two { stands: Some(stands), copy, called, own: true });
    }
    let held = |deck: &StoredDeck| {
        let find = |id: CardId| app.builder.cards.by_id(id);
        let known = !app.builder.cards.cards().is_empty();
        let saved = Saved { deck_id: &deck.entry.id, ..of_entry(&copy.entry) };
        app.folder.as_ref().is_some_and(|root| holds(root, &saved, if known { Some(&find) } else { None }))
    };
    let all = decks::all(library).ok()?;
    let its = all.iter().filter(|deck| !deck.entry.id.starts_with(COPY));
    let stands = its.clone().find(|deck| deck.entry.name == called).or_else(|| its.clone().find(|deck| held(deck)));
    match stands {
        // It came just now itself: a device that is new here meets the copies of old, and there is nothing to say of those.
        Some(stands) if put.iter().any(|(came, _)| *came == stands.entry.id) => None,
        Some(stands) => Some(Two { stands: Some(stands.clone()), copy, called, own: false }),
        // Nothing came but copies, so there is a deck of this device's that it is the other of.
        None if put.iter().all(|(came, _)| came.starts_with(COPY)) => {
            Some(Two { stands: None, copy, called, own: false })
        }
        None => None,
    }
}
