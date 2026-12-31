//! A question about a deck's cards: what a change to them comes to, so that a no holds for it in any words; and which earlier noes are about a
//! card that a new question or a proposal is about too.
//!
//! **A no in words alone binds nothing by itself.** Code reads no meaning out of a sentence. What it can see is that both name one card, and then
//! the person sees their no beside what is new: nothing is refused for it.
//!
//! Held by `tests/questions.rs`: no Kotlin came before it.

use crate::ai::chat::{AiSession, ChatTurn, MODE_CHAT, Role};
use crate::ai::distinct;
use crate::ai::questions::reading::Reading;
use crate::ai::questions::tray::{Deed, Question, State, Tray};
use crate::ai::web::one_line;
use crate::kotlin;
use crate::kotlinx::{self, Config};
use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::model::card_identity;
use crate::model::deck::{Deck, DeckSection};
use crate::search::card_index::CardIndex;

/// The kind of change. **A yes to it changes no deck**: Ai may propose it then, and Apply stays the person's.
pub const KIND: &str = "cards";

/// How long a name is looked for, in characters. The longest printed is far shorter.
const NAME: usize = 120;

kotlinx_class! {
    /// A card's copies in one section, before and after.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Moved {
        /// The card's own passcode, whichever printing the deck holds.
        "card" => pub card: i32,
        /// "main", "extra" or "side".
        "section" => pub section: String,
        /// Its copies there now.
        "was" => pub was: i32,
        /// And after the change.
        "now" => pub now: i32,
    }
}

kotlinx_class! {
    /// The change whole.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Change {
        /// Each card once a section, in an order of their own.
        "moved" => moved: Vec<Moved>,
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

const SECTIONS: [(DeckSection, &str); 3] =
    [(DeckSection::Main, "main"), (DeckSection::Extra, "extra"), (DeckSection::Side, "side")];

/// What `after` has otherwise than `before`, card by card: the order they stand in and the printings chosen say nothing.
#[must_use]
pub fn moved(before: &Deck, after: &Deck, cards: &CardIndex) -> Vec<Moved> {
    let mut out = Vec::new();
    for (section, name) in SECTIONS {
        let own = |deck: &Deck| card_identity::canonicalised(deck.section(section), |id| cards.by_id(id));
        let (was, now) = (own(before), own(after));
        let copies = |of: &[CardId], id: CardId| i32::try_from(of.iter().filter(|c| **c == id).count()).unwrap_or(0);
        let mut ids = distinct(was.iter().chain(&now).copied());
        ids.sort_unstable_by_key(|id| id.0);
        let counted = ids.into_iter().map(|id| (id, copies(&was, id), copies(&now, id)));
        out.extend(counted.filter(|(_, was, now)| was != now).map(|(id, was, now)| Moved {
            card: id.0,
            section: name.to_string(),
            was,
            now,
        }));
    }
    out
}

/// The change as a question keeps it, for the deck of the print `deck`; none for one that changes nothing.
#[must_use]
pub fn deed(moved: &[Moved], deck: &str) -> Option<Deed> {
    if moved.is_empty() {
        return None;
    }
    let mut touched = distinct(moved.iter().map(|m| m.card));
    touched.sort_unstable();
    let joined = |all: Vec<String>| all.join(" ");
    let one = |m: &Moved| format!("{} {} {}>{}", m.section, m.card, m.was, m.now);
    Some(Deed {
        kind: KIND.to_string(),
        of: joined(touched.iter().map(i32::to_string).collect()),
        data: kotlinx::encode(&Change { moved: moved.to_vec() }, &JSON).ok()?,
        key: moved.iter().map(one).collect::<Vec<_>>().join(", "),
        was: String::new(),
        deck: deck.to_string(),
    })
}

/// The change `deed` is; none where it is another kind's, or does not read.
#[must_use]
pub fn read(deed: &Deed) -> Option<Vec<Moved>> {
    let change: Change = (deed.kind == KIND).then_some(&deed.data).and_then(|t| kotlinx::decode(t, &JSON).ok())?;
    // The key is what a no holds for: words of a file that say another change than that are no change.
    let same = self::deed(&change.moved, &deed.deck).is_some_and(|d| (&d.of, &d.key) == (&deed.of, &deed.key));
    same.then_some(change.moved)
}

/// The change as the app reads it out.
#[must_use]
pub fn says(moved: &[Moved], cards: &CardIndex) -> Reading {
    let mut out: Option<Reading> = None;
    for (_, section) in SECTIONS {
        for (label, less) in [("Out of the ", true), ("Into the ", false)] {
            let of = moved.iter().filter(|m| m.section == section && (m.now < m.was) == less);
            let ids: Vec<CardId> = of
                .flat_map(|m| {
                    // A file may say any number: no deck holds more of a card than a few.
                    let n = usize::try_from(m.was.abs_diff(m.now)).unwrap_or(0).min(60);
                    std::iter::repeat_n(CardId(m.card), n)
                })
                .collect();
            if !ids.is_empty() {
                let line = Reading::says(label).and(section).and(" deck: ").cards(cards, &ids);
                out = Some(out.map_or(line.clone(), |all| all.line(&line)));
            }
        }
    }
    let last = Reading::says("A yes changes no deck by itself: it may be proposed to you then, and Apply is yours.");
    out.map_or_else(|| Reading::says("Nothing is changed."), |all| all.line(&last))
}

/// The cards `text` names, each by its own passcode: **as printed and whole**, so that no part of a longer name counts. Copies may be spoken
/// of ("two Made-up Lanterns"), as long as no card is called so.
#[must_use]
pub fn named(text: &str, cards: &CardIndex) -> Vec<CardId> {
    let text: Vec<char> = text.chars().collect();
    let edge =
        |at: usize| at == 0 || at == text.len() || !(text[at - 1].is_alphanumeric() && text[at].is_alphanumeric());
    let card = |from: usize, to: usize| {
        let words: String = text[from..to].iter().collect();
        cards.by_name(&words).filter(|card| one_line::flat(&card.name, NAME) == words).map(|card| card.id)
    };
    let mut out = Vec::new();
    let mut from = 0;
    while from < text.len() {
        // A name may begin and end with a mark, so a word's edge is asked for only where letters meet.
        if kotlin::is_whitespace_char(text[from]) || !edge(from) {
            from += 1;
            continue;
        }
        let mut ends = (from + 1..=text.len().min(from + NAME)).rev().filter(|to| edge(*to));
        let whole = |to: usize| {
            let many = to > from + 1 && text[to - 1] == 's';
            card(from, to).or_else(|| card(from, to - 1).filter(|_| many)).map(|id| (id, to))
        };
        match ends.find_map(whole) {
            Some((id, to)) => {
                out.push(id);
                from = to;
            }
            None => from += 1,
        }
    }
    distinct(out)
}

/// The cards a question is about: those its claim names, and those its change moves.
fn about(claim: &str, does: Option<&Deed>, cards: &CardIndex) -> Vec<CardId> {
    let moved = does.and_then(read).unwrap_or_default();
    let own = |id: i32| card_identity::canonical(CardId(id), |id| cards.by_id(id));
    distinct(named(claim, cards).into_iter().chain(moved.iter().map(|m| own(m.card))))
}

/// The person's noes that are about a card which `claim` names or `does` moves, the newest question first. Not one that answers it already.
#[must_use]
pub fn noes<'a>(tray: &'a Tray, claim: &str, does: Option<&Deed>, cards: &CardIndex) -> Vec<&'a Question> {
    let mine = about(claim, does, cards);
    if mine.is_empty() {
        return Vec::new();
    }
    let is = |q: &&Question| {
        tray.state(q) == State::No
            && !does.is_some_and(|deed| q.changes_as(deed))
            && about(&q.claim, q.does.as_ref(), cards).iter().any(|id| mine.contains(id))
    };
    let mut all: Vec<&Question> = tray.all().filter(is).collect();
    all.reverse();
    all
}

/// The person's no to the very change `deed`, or the question that waits on it: what a proposal of it is held against.
#[must_use]
pub fn asked<'a>(tray: &'a Tray, deed: &Deed) -> Option<(&'a Question, State)> {
    let same = || tray.all().filter(|q| q.changes_as(deed)).map(|q| (q, tray.state(q)));
    same().find(|(_, s)| *s == State::No).or_else(|| same().find(|(_, s)| *s == State::Open))
}

/// Whether Ai is asked for a word on how `q` is another than what stands beside it, and has given none: the person is shown that it has not.
#[must_use]
pub fn says_nothing(q: &Question) -> bool {
    let asked = q.does.as_ref().is_none_or(|deed| deed.kind == KIND);
    asked && !q.like.is_empty() && kotlin::is_blank(&q.unlike)
}

/// Whether what is being answered now is the person's own word: the last that was said in `session` is a message of theirs, or words they sent
/// while Ai worked. Never a turn that Claude, a crew's supervisor or a schedule spoke ([`ChatTurn::by`]), never one the app wrote, and never the
/// brief that a conversation with a task of its own begins with. Code reads it off the turns, whatever a model says of them.
#[must_use]
pub fn answers_the_person(session: &AiSession) -> bool {
    let said = |t: &ChatTurn| t.role == Role::User && !(t.is_tool_results() && t.person_words().is_empty());
    let Some(at) = session.turns.iter().rposition(said) else { return false };
    let brief = session.mode != MODE_CHAT && !session.turns[..at].iter().any(said);
    !brief && !session.turns[at].person_words().is_empty()
}
