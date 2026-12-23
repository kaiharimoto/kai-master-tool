//! What the builder makes of what the platform hands it (R5.2): a deck file opened (`DeckBuilderState.importFromFile`),
//! and the codes read by the camera or out of pictures (`CardActions.readCode`, then `DeckBuilderState.importFrom`). Each
//! returns the words Kotlin shows in its note or toast, which the shell says in its log. Pure, so the host's tests hold
//! it.

use neue_core::kotlin;
use neue_core::web::web_codec;
use neue_core::ydk::deck_exports;
use neue_core::ydk::deck_qr::{DeckQrParts, Miniz, Offer};
use neue_core::ydk::ydk_codec::{self, YdkParseResult};

use crate::builder::BuilderState;
use crate::deck_list;
use crate::shell::{App, PageId};
use crate::{library, start, webs};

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
    let said = format!("Imported {} cards{warning}.", state.deck.total_cards());
    state.say_undo(said.clone());
    said
}

/// The builder's deck kept before one read takes its place; what was said when it could not be, and then it stays. One never saved,
/// with Auto save off, is what undo takes back.
fn stays(app: &mut App) -> Option<String> {
    let library::Unkept::Failed(why) = library::keep_before_another(app) else { return None };
    let said = format!("The deck was not saved: {why}");
    app.note(said.clone());
    Some(said)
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
    // A deck opened from the setup is opened under it, and the setup goes on (`importFromFile` turns no page).
    if !start::open(app) {
        app.go(PageId::Builder, None);
    }
    // `substringBeforeLast('.').ifBlank { "Imported Deck" }`.
    let base = name.rfind('.').map_or(name, |at| &name[..at]);
    let deck_name = if kotlin::is_blank(base) { IMPORTED } else { base };
    if let Some(said) = stays(app) {
        return said;
    }
    adopt(&mut app.builder, ydk_codec::parse(text), deck_name)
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
            let name = found.name.clone().unwrap_or_else(|| SCANNED.to_string());
            adopt(state, found.parsed, &name)
        }
    }
}

/// [`code`] for a code read off a camera or a picture, once the deck it takes the place of is kept.
pub fn scanned(app: &mut App, text: &str) -> String {
    stays(app).unwrap_or_else(|| code(&mut app.builder, text))
}

/// A pasted list's name.
pub const PASTED: &str = "Pasted deck";
/// Said when what was copied is no deck.
pub const NOTHING_PASTED: &str =
    "What you copied is not a deck. Copy its ydke code or its list of cards, then paste again.";

/// [`PASTED`], or the first of `Pasted deck 2` and on that no deck in the library is called.
fn free_name(app: &App) -> String {
    let kept = app.library.as_ref().and_then(|library| neue_store::decks::all(library).ok()).unwrap_or_default();
    let mut name = PASTED.to_string();
    let mut next = 2;
    while kept.iter().any(|deck| deck.entry.name == name) {
        name = format!("{PASTED} {next}");
        next += 1;
    }
    name
}

/// Words copied elsewhere made the builder's deck: a code or a deck file's lines as [`code`] reads them, else a list of
/// card names ([`deck_list`]). The builder is turned to, unless the setup stands over it. What was said, for the log.
pub fn pasted(app: &mut App, text: &str) -> String {
    let read = deck_exports::read_codes(text, &Miniz).map(|found| (found.parsed, found.name, Vec::new()));
    let read = read.or_else(|| {
        let listed = deck_list::read(text, &app.builder.cards)?;
        let mut parsed = YdkParseResult::default();
        parsed.document.deck = listed.deck;
        Some((parsed, None, listed.unknown))
    });
    let Some((parsed, name, unknown)) = read else {
        // Words for the search go where the keys are.
        let words = kotlin::lines(text).into_iter().map(kotlin::trim).find(|line| !line.is_empty());
        if let Some(words) = words.filter(|_| app.builder.search_focused && !start::open(app)) {
            let kept = if app.builder.search_marked { String::new() } else { app.builder.query.clone() };
            app.builder.search_for(kept + words);
            return format!("{} pasted in the search", words.len());
        }
        app.note(NOTHING_PASTED);
        return NOTHING_PASTED.to_string();
    };
    if !start::open(app) {
        app.go(PageId::Builder, None);
    }
    // One's own code pasted back, to see that it works, is no second deck.
    if parsed.document.deck == app.builder.deck {
        let said = format!("That is the deck you have open: {} cards.", app.builder.deck.total_cards());
        app.note(said.clone());
        return said;
    }
    if let Some(said) = stays(app) {
        return said;
    }
    let name = name.unwrap_or_else(|| free_name(app));
    let said = adopt(&mut app.builder, parsed, &name);
    if unknown.is_empty() {
        return said;
    }
    let first = unknown.iter().take(3).map(|line| format!("\u{201c}{line}\u{201d}")).collect::<Vec<_>>().join(", ");
    let more = if unknown.len() > 3 { format!(" and {} more", unknown.len() - 3) } else { String::new() };
    let said = format!("{said} Not found: {first}{more}.");
    app.builder.say_undo(said.clone());
    said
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
        assert_eq!(document(&mut app, ".ydk", "#main\n900000001\n"), "Imported 1 cards.");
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
        assert_eq!(pasted(&mut app, &format!("my deck: {code} have fun")), "Imported 2 cards.");
        assert_eq!((held(&app)[0].clone(), app.builder.name.as_str()), (vec![1, 1], PASTED));
        assert_eq!(pasted(&mut app, "#main\n900000002\n"), "Imported 1 cards.");
        assert!(app.builder.history.can_undo());
        // As Neue writes one, a name that begins with a number and an Extra Deck card under no heading of its own included.
        let list = "Main Deck (4)\n3 Made-up Lantern\n1x 7 Paper Boats\nMade-up Harbour Wyrm\n\nSide Deck (2)\nMade-up Lantern x2";
        assert_eq!(pasted(&mut app, list), "Imported 7 cards.");
        assert_eq!(held(&app), [vec![1, 1, 1, 2], vec![3], vec![1, 1]]);
        assert_eq!(pasted(&mut app, "7 Paper Boats\n2 7 Paper Boats"), "Imported 3 cards.", "a name before a count");
    }

    #[test]
    fn a_line_that_names_no_card_is_said_and_words_that_are_no_deck_change_nothing() {
        let mut app = named();
        let said = pasted(&mut app, "3 Made-up Lantern\n2 Zzyzx Qqq");
        assert_eq!(said, "Imported 3 cards. Not found: \u{201c}2 Zzyzx Qqq\u{201d}.");
        for words in
            ["", "Made-up Lantern", "see you on friday\nbring the mat", "ydke://broken", "https://example.com/deck"]
        {
            assert_eq!(pasted(&mut app, words), NOTHING_PASTED, "{words}");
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
