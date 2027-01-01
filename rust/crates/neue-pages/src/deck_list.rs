//! A deck written as people write one in a chat: a line a card, `3 Name`, `3x Name` or `Name x3`, under a heading a
//! section, as Neue's own text list has it. New here (`docs/usability/first-deck.md`): Kotlin's app writes such a list and
//! cannot read it.

use neue_core::ai::vision::read_cards::{self, Read};
use neue_core::kotlin;
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::search::card_index::CardIndex;

/// How many lines are read at most, and how long one may be: a deck is far under both, and a page copied whole by mistake
/// is not searched for card names line by line.
const LINES: usize = 200;
const LONG: usize = 80;
/// So many lines more that name no card than do, and it reads as no list: from there on a line with no count beside it is a card
/// only by its very name. Weighing a line of prose against every name there is takes a tenth of a second, and the window waits.
const ODD: usize = 5;
/// The most copies one line may ask for.
const COPIES: usize = 3;

/// A list as read.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Listed {
    /// Its cards.
    pub deck: Deck,
    /// The lines that name no card, as written.
    pub unknown: Vec<String>,
}

/// A line's heading, where it is one: the section it opens, or none for one inside the Main Deck (`Monsters`).
fn heading(line: &str) -> Option<DeckSection> {
    let plain = line.trim_start_matches(['#', '!', '*', '=', '-', ' ']);
    let plain = plain.split(['(', ':', '[']).next().unwrap_or_default().trim_end_matches(['*', '=', '-', ' ']);
    // `Monsters 20`: a count after it.
    let plain = kotlin::trim(plain.trim_end_matches(|c: char| c.is_ascii_digit())).to_lowercase();
    match plain.as_str() {
        "main" | "main deck" | "monster" | "monsters" | "spell" | "spells" | "trap" | "traps" => {
            Some(DeckSection::Main)
        }
        "extra" | "extra deck" => Some(DeckSection::Extra),
        "side" | "side deck" => Some(DeckSection::Side),
        _ => None,
    }
}

/// `3 Name`, `3x Name` and `Name x3`, taken apart: how many, and the name.
fn counted(line: &str) -> (usize, &str) {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=2).contains(&digits) {
        let rest = &line[digits..];
        let name = rest.strip_prefix(['x', 'X', '\u{d7}']).filter(|r| r.starts_with(' ')).unwrap_or(rest);
        if name.starts_with(' ') {
            return (line[..digits].parse().unwrap_or(1), kotlin::trim(name));
        }
    }
    if let Some((name, times)) = line.rsplit_once(' ')
        && let Some(times) = times.strip_prefix(['x', 'X', '\u{d7}'])
        && let Ok(times) = times.parse()
    {
        return (times, kotlin::trim(name));
    }
    (1, line)
}

/// The deck `text` lists, or none when it is no list of cards: at least half of its lines must name one.
pub fn read(text: &str, cards: &CardIndex) -> Option<Listed> {
    let mut listed = Listed::default();
    let (mut section, mut named, mut listing) = (DeckSection::Main, 0, false);
    let lines = kotlin::lines(text);
    for line in lines.iter().map(|line| kotlin::trim(line)).filter(|line| !line.is_empty()).take(LINES) {
        // A card may be called what a heading is, or begin with a number: its whole name goes first.
        let whole = cards.by_name(line);
        if whole.is_none()
            && let Some(opens) = heading(line)
        {
            section = opens;
            listing = true;
            continue;
        }
        let (count, name) = if whole.is_some() { (1, line) } else { counted(line) };
        let card = whole.or_else(|| {
            let read = Read { name: name.to_string(), count: 1, section: None };
            let prose = name == line && listed.unknown.len() >= named + ODD;
            let found = (!prose && name.chars().count() <= LONG).then(|| read_cards::resolve(&read, cards))?;
            found.sure().then_some(found.card).flatten()
        });
        let Some(card) = card.filter(|_| count > 0) else {
            listed.unknown.push(line.to_string());
            continue;
        };
        named += 1;
        // A name alone is a name; a count beside it, a heading over it or another under it makes a list.
        listing |= name != line || named > 1;
        let into = if section == DeckSection::Side { DeckSection::Side } else { card.required_section() };
        let into = match into {
            DeckSection::Main => &mut listed.deck.main,
            DeckSection::Extra => &mut listed.deck.extra,
            DeckSection::Side => &mut listed.deck.side,
        };
        into.extend(std::iter::repeat_n(card.id, count.min(COPIES)));
    }
    (listing && named > 0 && named >= listed.unknown.len()).then_some(listed)
}
