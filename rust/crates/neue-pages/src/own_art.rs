//! Which of a card's artworks is drawn, and the pictures the person adds to a card themselves (`art/CustomArt.kt`,
//! `NeueState.stepArt`, `chooseArt`, `artChoices`): any card can be given more, each a file kept in the preview's own folder
//! under `custom-art/<passcode>/`. A choice is kept in the settings as a number, a passcode for an artwork the pool knows
//! and `-k` for the card's k-th own picture, and is only ever a picture: the deck keeps the passcode it was built with.

use std::collections::HashMap;

use neue_core::model::card::{Card, CardId};
use neue_core::model::card_art;

use crate::faces;
use crate::shell::{App, Confirm, Held};

/// The pictures' folder, in the preview's own.
const FOLDER: &str = "custom-art";

/// The kinds of picture that are kept, by their files' extensions.
pub const EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

/// The person's own pictures, by the card each is of: their files' whole relative names, in the order they were added.
pub struct OwnArt(HashMap<i32, Vec<String>>);

impl Held for OwnArt {
    fn make(app: &App) -> Self {
        let mut all: HashMap<i32, Vec<String>> = HashMap::new();
        let files = app.folder.as_ref().and_then(|folder| folder.files(FOLDER).ok()).unwrap_or_default();
        for file in files {
            let mut parts = file.split('/').skip(1);
            let (Some(card), Some(name), None) = (parts.next(), parts.next(), parts.next()) else { continue };
            let known = name.rsplit_once('.').is_some_and(|(_, kind)| EXTENSIONS.contains(&&*kind.to_lowercase()));
            if let (Ok(card), true) = (card.parse(), known) {
                all.entry(card).or_default().push(file.clone());
            }
        }
        for files in all.values_mut() {
            files.sort();
        }
        OwnArt(all)
    }
}

/// The person's own pictures as they are kept, by the card each is of.
pub(crate) fn files(app: &App) -> HashMap<i32, Vec<String>> {
    app.held::<OwnArt>().map(|own| own.0.clone()).unwrap_or_default()
}

/// Every artwork `card` can be drawn with, as choices: the pool's passcodes, its own first, then the person's pictures of
/// it as -1, -2 and on.
pub fn choices(app: &App, card: &Card) -> Vec<i32> {
    let own = app.held::<OwnArt>().and_then(|own| own.0.get(&card.id.0)).map_or(0, Vec::len);
    let own = (1..=own).filter_map(|k| i32::try_from(k).ok()).map(|k| -k);
    card_art::arts(card).into_iter().map(|id| id.0).chain(own).collect()
}

/// The file of the person's own picture `choice` (-1, -2 and on) of `card`.
pub(crate) fn file(app: &App, card: i32, choice: i32) -> Option<String> {
    let at = usize::try_from(choice.checked_neg()?).ok()?.checked_sub(1)?;
    app.held::<OwnArt>()?.0.get(&card)?.get(at).cloned()
}

/// The artwork chosen for `card`, one of `all`; its own when none is.
pub fn chosen(app: &App, card: &Card, all: &[i32]) -> i32 {
    let arts = &app.settings().arts.0;
    let kept = arts.iter().find(|(of, _)| *of == card.id.0).map(|(_, choice)| *choice);
    kept.filter(|choice| all.contains(choice)).unwrap_or(card.id.0)
}

/// `card` drawn with artwork `choice` from now on; its own is kept as no choice.
pub fn choose(app: &mut App, card: &Card, choice: i32) {
    let of = card.id.0;
    app.update_settings(|s| {
        let arts = &mut s.arts.0;
        let at = arts.iter().position(|(card, _)| *card == of);
        match (at, choice == of) {
            (Some(at), true) => drop(arts.remove(at)),
            (Some(at), false) => arts[at].1 = choice,
            (None, true) => {}
            (None, false) => arts.push((of, choice)),
        }
    });
}

/// `card`'s artwork `by` along from the one showing, round to the other end; a card with one says so.
pub fn step(app: &mut App, card: &Card, by: i32) {
    let all = choices(app, card);
    let now = chosen(app, card, &all);
    let at = all.iter().position(|choice| *choice == now).unwrap_or(0) as i32;
    if all.len() < 2 {
        app.note(format!("{} has one artwork", card.name));
        return;
    }
    choose(app, card, all[(at + by).rem_euclid(all.len() as i32) as usize]);
}

/// A picture's kind by its first bytes: a PNG, a JPEG or a WebP.
pub(crate) fn kind(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xFF, 0xD8, ..] => Some("jpg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', _, ..] => Some("webp"),
        _ => None,
    }
}

/// Whether these are a picture's bytes.
pub fn is_picture(bytes: &[u8]) -> bool {
    kind(bytes).is_some()
}

/// A picture kept for `card` as one more of its own, added at `now`: its choice.
///
/// # Errors
///
/// Why it was not kept; of no words where it is no picture, or there is nowhere to keep it.
pub fn keep(app: &mut App, card: i32, bytes: &[u8], now: i64) -> Result<i32, String> {
    let folder = format!("{FOLDER}/{card}");
    let file = format!("{folder}/{now}.{}", kind(bytes).ok_or_else(String::new)?);
    let root = app.folder.as_ref().ok_or_else(String::new)?;
    root.create_dir(&folder).and_then(|()| root.write(&file, bytes)).map_err(|why| why.reason())?;
    reread(app);
    crate::sync::changed(app);
    let kept = app.held::<OwnArt>().and_then(|own| own.0.get(&card)?.iter().position(|kept| *kept == file));
    kept.and_then(|at| i32::try_from(at + 1).ok()).map(|k| -k).ok_or_else(String::new)
}

/// The person's pictures read from their folder again, and the faces dressed from them.
pub(crate) fn reread(app: &mut App) {
    app.worn = Worn::default();
    dress(app);
}

/// Which of its artworks a card is drawn with, counted from 1, of how many, and whether it is one of the person's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Artwork {
    /// Which.
    pub at: usize,
    /// Of how many.
    pub of: usize,
    /// Whether it is the person's own.
    pub own: bool,
}

impl Artwork {
    /// `card`'s, with no choice made and none of the person's own.
    pub fn printed(card: &Card) -> Self {
        Artwork { at: 1, of: card_art::arts(card).len(), own: false }
    }
}

/// Asks before the picture chosen for `card` is deleted (`confirmRemoveArt`); nothing where its artwork is the pool's.
pub fn ask_remove(app: &mut App, card: &Card) {
    let choice = chosen(app, card, &choices(app, card));
    if choice >= 0 {
        return;
    }
    let of = if app.builder.form.touch() { "device" } else { "computer" };
    let name = &card.name;
    let words =
        format!("Your picture for \u{201c}{name}\u{201d} will be deleted from this {of}. This cannot be undone.");
    let card = card.clone();
    app.open_dialog(Confirm {
        title: "Remove your picture".into(),
        words,
        does: "Remove the picture".into(),
        width: 384.0,
        deed: std::rc::Rc::new(move |app: &mut App| {
            choose(app, &card, card.id.0);
            let own = app.held::<OwnArt>().and_then(|own| own.0.get(&card.id.0));
            let file = own.and_then(|files| files.get(choice.unsigned_abs() as usize - 1));
            if let (Some(folder), Some(file)) = (&app.folder, file) {
                // One that cannot be deleted is still there to be chosen, as in Kotlin.
                let _ = folder.remove_file(file);
            }
            reread(app);
            crate::sync::changed(app);
        }),
    });
}

/// What the faces were last dressed from.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Worn {
    arts: Vec<(i32, i32)>,
    pool: usize,
    own: bool,
}

/// The faces given the artworks chosen, when a choice, the pool or the folder is another since. Whether any was.
pub(crate) fn dress(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let arts = &app.settings().arts.0;
    let pool = app.builder.cards.cards().len();
    let worn = &app.worn;
    if worn.arts == *arts && worn.pool == pool && worn.own == app.folder.is_some() {
        return false;
    }
    let next = Worn { arts: arts.clone(), pool, own: app.folder.is_some() };
    app.with(|own: &mut OwnArt, app| *own = OwnArt::make(app));
    app.with(|own: &mut OwnArt, app| {
        let mut drawn = HashMap::new();
        for (of, choice) in &next.arts {
            let Some(card) = app.builder.cards.by_id(CardId(*of)) else { continue };
            if *choice > 0 {
                if card.alternate_ids.iter().any(|id| id.0 == *choice) {
                    drawn.insert(*of, *choice);
                }
                continue;
            }
            let file = own.0.get(of).and_then(|files| files.get(choice.unsigned_abs() as usize - 1));
            let Some((folder, file)) = app.folder.as_ref().zip(file) else { continue };
            let id = app.faces.own(file);
            if !app.faces.has(id) {
                let read = folder.read(file).ok().and_then(|bytes| faces::decode(id, &bytes).ok());
                match read {
                    Some(image) => app.faces.put(id, faces::held(image)),
                    None => continue,
                }
            }
            drawn.insert(*of, id);
        }
        app.faces.wear(drawn);
    });
    // Which of how many, for the cards that are not as printed.
    let ids: Vec<i32> = next.arts.iter().map(|(of, _)| *of).collect();
    let own = app.held::<OwnArt>().map(|own| own.0.keys().copied().collect::<Vec<_>>()).unwrap_or_default();
    let mut artworks = HashMap::new();
    for id in ids.into_iter().chain(own) {
        let Some(card) = app.builder.cards.by_id(CardId(id)) else { continue };
        let all = choices(app, card);
        let now = chosen(app, card, &all);
        let at = all.iter().position(|choice| *choice == now).unwrap_or(0) + 1;
        artworks.insert(id, Artwork { at, of: all.len(), own: now < 0 });
    }
    app.builder.artworks = artworks;
    app.worn = next;
    true
}
