//! What the builder makes of what the platform hands it (R5.2): a deck file opened (`DeckBuilderState.importFromFile`),
//! and the codes read by the camera or out of pictures (`CardActions.readCode`, then `DeckBuilderState.importFrom`). Each
//! returns the words Kotlin shows in its note or toast, which the shell says in its log. Pure, so the host's tests hold
//! it.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::kotlin;
use neue_core::library::deck_library::deck_covers;
use neue_core::search::card_index::CardIndex;
use neue_core::web::web_codec;
use neue_core::ydk::deck_exports;
use neue_core::ydk::deck_file;
use neue_core::ydk::deck_qr::{DeckQrParts, Miniz, Offer};
use neue_core::ydk::ydk_codec::{self, YdkParseResult};

use crate::builder::BuilderState;
use crate::deck_list;
use crate::shell::{App, PageId};
use crate::unsaved::{self, Took};
use crate::{start, webs};

/// `importFrom`'s name for a scanned deck that carried none.
pub const SCANNED: &str = "Scanned deck";
/// `importFromFile`'s name for a file whose name is nothing before its extension.
pub const IMPORTED: &str = "Imported Deck";
/// `readCode`'s note for a picture with no code in it.
pub const NOT_FOUND: &str = "No QR code found in that picture";
/// `readCode`'s note for a camera that could not be opened.
pub const NO_CAMERA: &str = "The camera could not be opened. Allow it in the app's settings";
/// `importFrom`'s toast for a code with no deck in it.
pub const NO_DECK: &str = "That code holds no deck.";

/// The words of `cards` brought in, `warning` after them.
pub(crate) fn imported(cards: usize, warning: &str) -> String {
    format!("Imported {cards} card{}{warning}.", if cards == 1 { "" } else { "s" })
}

/// `adopt`: the deck read put in place of the builder's, as one step undo takes back, and the toast it shows, the lines
/// that were no card counted.
fn adopt(state: &mut BuilderState, parsed: YdkParseResult, name: &str) -> String {
    let skipped = parsed.warnings.len();
    state.adopt(parsed.document.deck, name, parsed.document.extended);
    let warning = match skipped {
        0 => String::new(),
        1 => " (1 line skipped)".to_string(),
        n => format!(" ({n} lines skipped)"),
    };
    let said = imported(state.deck.total_cards(), &warning);
    state.say_undo(said.clone());
    said
}

/// Whether a file called `name` is one a deck, or a web of them, is kept in.
pub fn is_deck(name: &str) -> bool {
    let kind = name.rsplit_once('.').map(|(_, kind)| kind.to_lowercase());
    kind.is_some_and(|kind| ["ydk", "ydkx", "ydkw"].contains(&&*kind))
}

/// `importFromFile`: a file's words, named `name`, made the builder's deck, and the builder turned to; a web of decks is
/// opened, and the Format page turned to. What was said, for the log.
pub fn document(app: &mut App, name: &str, text: &str) -> String {
    if web_codec::is_web(text) {
        webs::open_text(app, text);
        return format!("{name} is a web of decks");
    }
    // `substringBeforeLast('.').ifBlank { "Imported Deck" }`.
    let base = name.rfind('.').map_or(name, |at| &name[..at]);
    let deck_name = if kotlin::is_blank(base) { IMPORTED } else { base };
    let parsed = ydk_codec::parse(text);
    // Nor does one with far more cards than a deck has.
    if let Some(why) = parsed.document.deck.too_many() {
        app.builder.say(why.clone());
        return why;
    }
    // A file with no deck in it takes nobody's place (B870).
    if let Some(refusal) = deck_file::refusal(name, &parsed) {
        app.builder.say(&refusal);
        return refusal;
    }
    let name = deck_name.to_string();
    taken(app, true, move |app| {
        to_builder(app);
        adopt(&mut app.builder, parsed, &name)
    })
}

/// A copy of a deck nobody had saved, made as the app closed, put on the builder as a deck of its own called `name`. One with a
/// name and no card yet is taken too: it was somebody's.
pub fn recovered(app: &mut App, name: &str, text: &str) -> String {
    let (parsed, name) = (ydk_codec::parse(text), name.to_string());
    if let Some(why) = parsed.document.deck.too_many() {
        app.builder.say(why.clone());
        return why;
    }
    taken(app, true, move |app| {
        to_builder(app);
        adopt(&mut app.builder, parsed, &name)
    })
}

/// A code read from a picture or by the camera made the builder's deck, what stood there kept first. What was said, for the log.
pub fn scanned(app: &mut App, text: &str) -> String {
    // A code with no deck in it takes nobody's place.
    if deck_exports::read_codes(text, &Miniz).is_none_or(|read| read.parsed.document.deck.too_many().is_some()) {
        to_builder(app);
        return code(&mut app.builder, text);
    }
    let text = text.to_string();
    taken(app, false, move |app| {
        to_builder(app);
        code(&mut app.builder, &text)
    })
}

/// The page turned to what was brought in: with the deck and not before, since a page turned to puts away the question of the one
/// there. A deck opened from the setup is opened under it, and the setup goes on (`importFromFile` turns no page).
fn to_builder(app: &mut App) {
    if !start::open(app) {
        app.go(PageId::Builder, None);
    }
}

/// A deck read, from a `file` or not, made the builder's by `take`, once the one there is kept. What was said, for the log.
fn taken(app: &mut App, file: bool, take: impl FnOnce(&mut App) -> String + 'static) -> String {
    let said = Rc::new(RefCell::new(String::new()));
    let says = Rc::clone(&said);
    let (by, then) = ("Importing a deck", move |app: &mut App| *says.borrow_mut() = take(app));
    let took = if file { unsaved::replace_from_file(app, by, then) } else { unsaved::replace(app, by, then) };
    match took {
        Took::Place => said.take(),
        Took::Nothing => "not taken in: the deck on the builder was not saved".to_string(),
        Took::Question => {
            "not taken in yet: the deck on the builder was never saved, and the person is asked".to_string()
        }
    }
}

/// `importFrom`'s reading: a code's whole text made the builder's deck, under the name it carried, else
/// [`SCANNED`]; a code with no deck in it is said so.
pub fn code(state: &mut BuilderState, text: &str) -> String {
    match deck_exports::read_codes(text, &Miniz) {
        None => {
            state.say(NO_DECK);
            NO_DECK.to_string()
        }
        Some(found) => {
            if let Some(why) = found.parsed.document.deck.too_many() {
                state.say(why.clone());
                return why;
            }
            let name = found.name.clone().unwrap_or_else(|| SCANNED.to_string());
            let said = adopt(state, found.parsed, &name);
            state.owes = found.covers.into_iter().take(deck_covers::MAX).collect();
            said
        }
    }
}

/// A pasted list's name.
pub const PASTED: &str = "Pasted deck";
/// Said when what was copied is no deck.
pub const NOTHING_PASTED: &str =
    "What you copied is not a deck. Copy its ydke code or its list of cards, then paste again.";

/// [`PASTED`], or the first of `Pasted deck 2` and on that no deck in the library is called.
fn free_name(app: &App) -> String {
    let kept = app.library.as_ref().and_then(|library| neue_store::decks::all(library).ok()).unwrap_or_default();
    let (mut name, mut next) = (PASTED.to_string(), 2);
    while kept.iter().any(|deck| deck.entry.name == name) {
        name = format!("{PASTED} {next}");
        next += 1;
    }
    name
}

/// A deck as it was read out of words, its name, and the lines that name no card.
type InWords = (YdkParseResult, Option<String>, Vec<String>);

/// A deck in words copied elsewhere: a code or a deck file's lines as [`code`] reads them, else a list of card names ([`deck_list`]). With
/// it its name, where it has one, and the lines that name no card for certain; none where they are no deck, and why not where they are far
/// more cards than one has.
pub(crate) fn in_words(text: &str, cards: &CardIndex) -> Option<Result<InWords, String>> {
    let read = deck_exports::read_codes(text, &Miniz).map(|found| (found.parsed, found.name, Vec::new()));
    let read = read.or_else(|| {
        let listed = deck_list::read(text, cards)?;
        let mut parsed = YdkParseResult::default();
        parsed.document.deck = listed.deck;
        Some((parsed, None, listed.unknown))
    })?;
    Some(read.0.document.deck.too_many().map_or(Ok(read), Err))
}

/// Said of those lines, the first three of them as they were written; none where there are none.
pub(crate) fn not_found(unknown: &[String]) -> Option<String> {
    let first = unknown.iter().take(3).map(|line| format!("\u{201c}{line}\u{201d}")).collect::<Vec<_>>().join(", ");
    let more = if unknown.len() > 3 { format!(" and {} more", unknown.len() - 3) } else { String::new() };
    (!unknown.is_empty()).then(|| format!("Not found: {first}{more}."))
}

/// Words copied elsewhere made the builder's deck ([`in_words`]), what stood there kept first. What was said, for the log; none where they
/// are no deck, and nothing was said or changed.
pub fn pasted(app: &mut App, text: &str) -> Option<String> {
    let (parsed, name, unknown) = match in_words(text, &app.builder.cards)? {
        Ok(read) => read,
        Err(why) => {
            app.builder.say(why.clone());
            return Some(why);
        }
    };
    // One's own code pasted back, to see that it works, is no second deck.
    if parsed.document.deck == app.builder.deck {
        let said = format!("That is the deck you have open: {} cards.", app.builder.deck.total_cards());
        app.note(said.clone());
        return Some(said);
    }
    Some(taken(app, false, move |app| {
        to_builder(app);
        // Named only now: the deck that gave way may have been kept as the last pasted one.
        let name = name.unwrap_or_else(|| free_name(app));
        let said = adopt(&mut app.builder, parsed, &name);
        let Some(unknown) = not_found(&unknown) else { return said };
        let said = format!("{said} {unknown}");
        app.builder.say_undo(said.clone());
        said
    }))
}

/// `readCode`'s parts, across the pictures a split deck takes: how many are in, of how many.
#[derive(Debug, Default)]
pub struct Reading {
    parts: DeckQrParts,
    have: usize,
    of: usize,
}

impl Reading {
    /// The codes read from one picture or one scan, every one offered (`map { parts.offer(it) }`): the first whole
    /// code among them, or none while a part is missing.
    pub fn read(&mut self, texts: &[String]) -> Option<String> {
        let mut whole = None;
        for text in texts {
            match self.parts.offer(text) {
                Offer::Whole(joined) => {
                    whole.get_or_insert(joined);
                }
                Offer::Part { have, of, .. } => (self.have, self.of) = (have, of),
            }
        }
        whole
    }

    /// The note while parts are missing: another picture is asked for.
    pub fn more(&self) -> String {
        format!("{} of {} codes read. Pick a picture of the rest", self.have, self.of)
    }

    /// The note when the reading is put away with parts read; none when none were.
    pub fn put_away(&self) -> Option<String> {
        (self.have > 0).then(|| format!("The deck needs all {} codes: {} were read", self.of, self.have))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::faces::Faces;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;
    use neue_core::ydk::deck_qr;

    fn state() -> BuilderState {
        BuilderState::new(Vec::new(), Deck::default(), "deck", StoredGroups::default(), "2026-12-21")
    }

    fn scene_deck() -> String {
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/ui/builder/deck.ydkx"))
            .expect("the scene's deck")
    }

    #[test]
    fn a_file_is_the_builders_deck_named_by_its_file() {
        let mut app = App::new(state(), Faces::new());
        assert_eq!(
            document(&mut app, "made-up.ydk", "#main\n900000001\n900000002\nnot a card\n"),
            "Imported 2 cards (1 line skipped)."
        );
        assert_eq!(app.builder.name, "made-up");
        assert_eq!(app.builder.deck.main.len(), 2);
        assert!(app.builder.history.can_undo());
        assert_eq!(document(&mut app, ".ydk", "#main\n900000001\n"), "Imported 1 card.");
        assert_eq!(app.builder.name, IMPORTED);
        assert!(is_deck("a.b.YDKX") && !is_deck("ydk") && !is_deck("a.txt"));
        assert!(document(&mut app, "w.ydkw", "#ydkw\n").ends_with("is a web of decks"));
        assert_eq!(app.builder.deck.main.len(), 1, "a web is left");
    }

    /// Three cards, one of the Extra Deck, by made-up names.
    fn named() -> App {
        let card = |id: i32, name: &str, kind: &str, frame: &str| {
            format!(r#"{{"id":{id},"name":"{name}","type":"{kind}","frameType":"{frame}","desc":"","race":"Fiend"}}"#)
        };
        let cards = [
            card(900_000_001, "Made-up Lantern", "Effect Monster", "effect"),
            card(900_000_002, "7 Paper Boats", "Effect Monster", "effect"),
            card(900_000_003, "Made-up Harbour Wyrm", "Fusion Monster", "fusion"),
        ];
        let cards = crate::scene::cards_of(&format!(r#"{{"data":[{}]}}"#, cards.join(","))).expect("the cards");
        App::new(BuilderState::new(cards, Deck::default(), "deck", StoredGroups::default(), "2026-12-21"), Faces::new())
    }

    fn held(app: &App) -> [Vec<i32>; 3] {
        let deck = &app.builder.deck;
        [&deck.main, &deck.extra, &deck.side].map(|ids| ids.iter().map(|id| id.0 - 900_000_000).collect())
    }

    #[test]
    fn a_code_a_file_s_lines_or_a_list_is_pasted_and_undone() {
        let mut app = named();
        let code = deck_exports::ydke_encode(&Deck {
            main: vec![neue_core::model::card::CardId(900_000_001); 2],
            ..Deck::default()
        });
        assert_eq!(pasted(&mut app, &format!("my deck: {code} have fun")).as_deref(), Some("Imported 2 cards."));
        assert_eq!((held(&app)[0].clone(), app.builder.name.as_str()), (vec![1, 1], PASTED));
        assert_eq!(pasted(&mut app, "#main\n900000002\n").as_deref(), Some("Imported 1 card."));
        assert!(app.builder.history.can_undo());
        // As Neue writes one, a name that begins with a number and an Extra Deck card under no heading of its own included.
        let list = "Main Deck (4)\n3 Made-up Lantern\n1x 7 Paper Boats\nMade-up Harbour Wyrm\n\nSide Deck (2)\nMade-up Lantern x2";
        assert_eq!(pasted(&mut app, list).as_deref(), Some("Imported 7 cards."));
        assert_eq!(held(&app), [vec![1, 1, 1, 2], vec![3], vec![1, 1]]);
        assert_eq!(
            pasted(&mut app, "7 Paper Boats\n2 7 Paper Boats").as_deref(),
            Some("Imported 3 cards."),
            "a name before a count"
        );
    }

    #[test]
    fn a_line_that_names_no_card_is_said_and_words_that_are_no_deck_change_nothing() {
        let mut app = named();
        let said = pasted(&mut app, "3 Made-up Lantern\n2 Zzyzx Qqq");
        assert_eq!(said.as_deref(), Some("Imported 3 cards. Not found: \u{201c}2 Zzyzx Qqq\u{201d}."));
        for words in
            ["", "Made-up Lantern", "see you on friday\nbring the mat", "ydke://broken", "https://example.com/deck"]
        {
            assert_eq!(pasted(&mut app, words), None, "{words}");
        }
        assert_eq!(held(&app)[0], [1, 1, 1], "the deck is as it was");
    }

    #[test]
    fn a_split_deck_is_read_across_pictures_and_opened() {
        let document = ydk_codec::parse(&scene_deck()).document;
        let parts = deck_qr::write("Made-up scene", &document, &[], &Miniz, Some((24, 200, 200)))
            .expect("writes")
            .expect("fits")
            .parts;
        assert!(parts.len() > 2, "{} parts", parts.len());
        let mut reading = Reading::default();
        assert_eq!(reading.read(&parts[..1]), None);
        assert_eq!(reading.more(), format!("1 of {} codes read. Pick a picture of the rest", parts.len()));
        assert!(reading.put_away().is_some());
        let whole = reading.read(&parts[1..]).expect("whole");
        let mut s = state();
        assert_eq!(code(&mut s, &whole), "Imported 70 cards.");
        assert_eq!(
            (s.name.as_str(), s.deck.main.len(), s.deck.extra.len(), s.deck.side.len()),
            ("Made-up scene", 40, 15, 15)
        );
        assert_eq!(code(&mut s, "no deck here"), NO_DECK);
        assert_eq!(Reading::default().put_away(), None);
    }
}
