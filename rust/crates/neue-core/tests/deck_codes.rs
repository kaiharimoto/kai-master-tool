//! What no kept answer held of the codes a deck goes through (a `ydke://` code in a message, a QR code and its parts, a `.ydk`'s lines):
//! each was a small mistake planted in the code that every lane let through (`tools/mistakes`, 1 January 2027). Every number is made up.

use neue_core::json::{self, Element, Object};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::ydk::deck_exports::{read_codes, unbase64, ydke_encode};
use neue_core::ydk::deck_qr::{self, DeckQrCode, DeckQrParts, Miniz, Offer, Zlib};
use neue_core::ydk::ydk_codec::{self, YdkDocument};

const ONE: CardId = CardId(900_000_001);

fn main_of(ids: &[CardId]) -> Deck {
    Deck { main: ids.to_vec(), ..Deck::default() }
}

/// The deck a message holds.
fn held(text: &str) -> Option<Deck> {
    read_codes(text, &Miniz).map(|read| read.parsed.document.deck)
}

/// A number whose code holds a `+`, and one whose code holds a `/`: either is a part of the code, and not its end.
#[test]
fn a_code_is_found_whole_in_a_message() {
    for sign in ['+', '/'] {
        let id = (900_000_001..900_001_000).map(CardId).find(|id| ydke_encode(&main_of(&[*id]))[7..].contains(sign));
        let deck = main_of(&[id.expect("one of a thousand")]);
        assert_eq!(held(&format!("Look: {} what now", ydke_encode(&deck))), Some(deck), "{sign}");
    }
}

/// What only begins as a code is passed by, and of two the first is read.
#[test]
fn the_first_code_that_is_one_is_read() {
    let (first, second) = (main_of(&[ONE]), main_of(&[CardId(900_000_002)]));
    let (one, two) = (ydke_encode(&first), ydke_encode(&second));
    for begun in ["ydke:// is how they begin: ", "ydke://ydke://", "ydke://AAAA! and ", "ydke://AAAA!AAAA "] {
        assert_eq!(held(&format!("{begun}{one}")), Some(first.clone()), "{begun}");
    }
    assert_eq!(held(&format!("{one} {two}")), Some(first));
    assert_eq!(held("ydke:// is how they begin"), None);
}

/// Base64 is whole fours, padded by two at most and at the end alone.
#[test]
fn padding_stands_at_the_end_of_a_code() {
    assert_eq!(unbase64("AAA="), Some(vec![0, 0]));
    for wrong in ["AAA", "AAAAA", "A===", "====", "AAA=AAAA", "AA==AAAA"] {
        assert_eq!(unbase64(wrong), None, "{wrong}");
    }
}

/// A section's marker may stand in from the edge, and an Extra Deck alone is a deck.
#[test]
fn a_list_of_an_extra_deck_alone_is_a_deck() {
    let deck = Deck { extra: vec![ONE], ..Deck::default() };
    assert_eq!(held("  #extra \n900000001"), Some(deck));
    assert_eq!(held("#extra\n"), None);
}

/// Only `#created by` says who made a deck; and a line cut in the middle of a sign is said with a `?` for it.
#[test]
fn a_files_lines_say_what_they_are() {
    let read = |line: &str| ydk_codec::parse(&format!("{line}\n#main\n900000001\n"));
    assert_eq!(read("#created by someone").document.created_by.as_deref(), Some("someone"));
    assert_eq!(read("#created before breakfast").document.created_by, None);
    let long = format!("{}\u{1f600}", "x".repeat(59));
    assert_eq!(read(&long).warnings, [format!("Skipped unrecognised line: \"{}?\"", "x".repeat(59))]);
}

fn object(text: &str) -> Object {
    let Ok(Element::Object(object)) = json::parse(text) else { panic!("not an object: {text}") };
    object
}

/// So many groups, and so many goals of them.
fn groups(n: usize, goals: usize) -> String {
    let group = |i| format!("{{\"id\":\"g{i}\",\"name\":\"Group {i}\"}}");
    let goal = |i| format!("{{\"id\":\"h{i}\"}}");
    let some = |n: usize, one: &dyn Fn(usize) -> String| (0..n).map(one).collect::<Vec<_>>().join(",");
    format!("{{\"defs\":[{}],\"cards\":{{}},\"goals\":[{}]}}", some(n, &group), some(goals, &goal))
}

fn coded(extended: Option<&str>, covers: &[i32], limits: Option<(usize, usize, usize)>) -> DeckQrCode {
    let document = YdkDocument { deck: main_of(&[ONE]), extended: extended.map(object), ..YdkDocument::default() };
    deck_qr::write("Made-up", &document, covers, &Miniz, limits).expect("written").expect("it fits")
}

/// Words that no compression makes short.
fn noise(length: u32) -> String {
    let mut n: u32 = 7;
    let mut next = || {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        char::from_digit(n >> 27, 32).expect("below 32")
    };
    (0..length).map(|_| next()).collect()
}

/// A deck too large for its codes leaves behind what is no group first, and says it in words; the groups and their sets stay.
#[test]
fn a_deck_too_large_keeps_its_groups_and_their_sets() {
    let extras = format!("{{\"groups\":{},\"groupSets\":[],\"URLNotes\":\"{}\"}}", groups(1, 0), noise(900));
    let code = coded(Some(&extras), &[], Some((1, 600, 600)));
    assert_eq!(code.left_out, ["urlnotes"]);
    let read = deck_qr::read(&code.parts[0], &Miniz).expect("read").parsed.document.extended.expect("its groups");
    assert_eq!(read.keys().collect::<Vec<_>>(), ["groups", "groupSets"]);
    // One with no groups at all is then the cards alone, with no empty block under them.
    let code = coded(Some(&format!("{{\"sidingPatterns\":\"{}\"}}", noise(900))), &[], Some((1, 600, 600)));
    assert_eq!(code.left_out, ["siding patterns"]);
    assert_eq!(deck_qr::read(&code.parts[0], &Miniz).expect("read").parsed.document.extended, None);
}

/// What a code carries is counted: one group and one goal, and neither where there is none.
#[test]
fn one_group_is_a_group() {
    let carries =
        |n, goals| coded(Some(&format!("{{\"groups\":{}}}", groups(n, goals))), &[], None).carries[2..].to_vec();
    assert!(carries(0, 0).is_empty());
    assert_eq!(carries(1, 1), ["1 group", "1 hand goal"]);
    assert_eq!(carries(2, 2), ["2 groups", "2 hand goals"]);
}

/// A code that fills its place to the last character is one; a character more and it is two, never one part of one.
#[test]
fn a_code_that_just_fits_is_one() {
    let length = coded(None, &[], None).parts[0].len();
    assert_eq!(coded(None, &[], Some((24, length, 10_000))).parts.len(), 1);
    assert_eq!(coded(None, &[], Some((24, length - 1, 10_000))).parts.len(), 2);
}

/// Inflates anything to the words it holds.
struct Says(&'static str);

impl Zlib for Says {
    fn deflate(&self, bytes: &[u8]) -> Vec<u8> {
        bytes.to_vec()
    }

    fn inflate(&self, _: &[u8], _: usize) -> Option<Vec<u8>> {
        Some(self.0.as_bytes().to_vec())
    }
}

/// The name and the covers stand in the first three lines; an empty name is none, and a cover is a card's number.
#[test]
fn a_codes_first_lines_are_its_name_and_covers() {
    let read = |body| {
        let read = deck_qr::read("NMT1:BB8", &Says(body)).expect("read");
        (read.name, read.covers)
    };
    assert_eq!(read("#main\n#extra\n#name Third"), (Some("Third".into()), vec![]));
    assert_eq!(read("#main\n#extra\n!side\n#name Fourth"), (None, vec![]));
    assert_eq!(read("#name  \n#covers 900000001, 900000002 ,0,-3,x"), (None, vec![900_000_001, 900_000_002]));
    // The prefix may stand in the code's own characters as well: the first is the one.
    assert!(deck_qr::read("NMT1:NMT1:0", &Says("#main")).is_some());
}

/// The parts of a code are taken in any order, one deck's at a time.
#[test]
fn a_part_belongs_to_its_deck() {
    let part = |have, of, new| Offer::Part { have, of, new };
    let mut parts = DeckQrParts::default();
    assert_eq!(parts.offer("NMT1P:0/2/AB:x"), part(0, 0, false), "there is no part nought");
    assert_eq!(parts.offer("NMT1P:001/003/AB:x\r"), part(1, 3, true), "numbers of three digits");
    assert_eq!(parts.offer("NMT1P:2/3/AB:y"), part(2, 3, true));
    assert_eq!(parts.offer("NMT1P:4/3/AB:y"), part(2, 3, false), "nor a fourth of three");
    assert_eq!(parts.offer("NMT1P:2/3/CD:y"), part(1, 3, true), "another deck's in as many parts");
    assert_eq!(parts.offer("NMT1P:3/4/CD:y"), part(1, 4, true), "one that was split another way");
    // All there are, and they are not the deck they say: begun again.
    assert_eq!(parts.offer("NMT1P:1/1/CD:y"), part(0, 1, false));
    assert_eq!(parts.offer("NMT1P:0/2/CD:y"), part(0, 0, false), "nothing is kept of it");
}

/// What is not quite a part is a text of its own.
#[test]
fn what_is_no_part_is_whole() {
    let whole = |text: &str| DeckQrParts::default().offer(text) == Offer::Whole(text.to_string());
    assert!(!whole("NMT1P:1/2/A:x") && !whole("NMT1P:1/2/ABCDEFGH:x"), "a tag of one sign, and of eight");
    for text in ["NMT1P:1/2/:x", "NMT1P:1/2/ABCDEFGHI:x", "NMT1P:0001/2/AB:x", "NMT1P:/2/AB:x"] {
        assert!(whole(text), "{text}");
    }
    for end in ['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'] {
        assert!(whole(&format!("NMT1P:1/2/AB:x{end}y")), "{end:?}");
    }
}

/// Codes stand beside each other only where a camera can still read each.
#[test]
fn a_code_is_never_drawn_too_small_to_read() {
    let columns = |width| deck_qr::grid_columns(2, (width, 100.0), 10.0, 0.0, 100.0);
    assert_eq!(columns(210.0), 2, "two of a hundred, and the gap between them");
    assert_eq!(columns(209.0), 1);
    let of_three = |width| deck_qr::grid_columns(3, (width, 100.0), 10.0, 0.0, 100.0);
    assert_eq!((of_three(320.0), of_three(310.0)), (3, 2), "three have two gaps between them");
}
