//! **Simulated matches that a swarm asks for wait here** (LATER 99): it works beside the person, and the page they look at is theirs. A yes opens the
//! comparison filled in, on the Mapper's page, as Ai's offer in the panel does at once. It plays nothing: that is a press of theirs there.

use neue_core::ai::questions::asking::{Ask, Held};
use neue_core::ai::questions::reading::{self, Reading};
use neue_core::ai::questions::telling;
use neue_core::ai::questions::tray::{Asker, Deed, Question};
use neue_core::duel::mapper::compare::version_compare::DeckChange;
use neue_core::kotlinx::{self, Config};
use neue_core::kotlinx_class;
use neue_core::model::card::CardId;
use neue_core::search::card_index::CardIndex;

use super::deeds::{Kind, UNKNOWN};
use crate::library;
use crate::mapper::Mappers;
use crate::mapper::series::Asked;
use crate::shell::{App, PageId};
use crate::tools;
use crate::webs;

/// The kind of change.
pub(super) const KIND: &str = "matches";

/// What a yes to it does.
pub(super) const ROW: Kind = Kind {
    name: KIND,
    says,
    does,
    // The comparison was opened, and what was played of it since is the person's own press.
    undoes: |_, _, _, _| Ok(()),
    refuses: None,
    elsewhere: |_, _| None,
    lasting: false,
};

kotlinx_class! {
    /// What is to be compared, as the question keeps it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Data {
        /// Another saved deck, by its id; empty for a change.
        "deck" => deck: String = String::new(),
        /// The card cut.
        "cut" => cut: Option<i32> = None,
        /// The card added.
        "add" => add: Option<i32> = None,
        /// How many copies.
        "copies" => copies: i32 = 1,
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
/// As much of a deck's name as stands in the question's own sentence.
const NAME: usize = 60;

impl Data {
    fn of(asked: &Asked) -> Self {
        match asked {
            Asked::Deck(deck) => Data { deck: deck.clone(), cut: None, add: None, copies: 1 },
            Asked::Change(c) => Data { deck: String::new(), cut: c.out, add: c.into, copies: c.copies },
        }
    }

    fn asked(&self) -> Option<Asked> {
        if !self.deck.is_empty() {
            return Some(Asked::Deck(self.deck.clone()));
        }
        DeckChange::new(self.cut, self.add, self.copies).ok().map(Asked::Change)
    }
}

fn read(q: &Question) -> Option<Asked> {
    kotlinx::decode::<Data>(&q.does.as_ref()?.data, &JSON).ok()?.asked()
}

/// `words` with what is compared after them: another deck by its name, or the change by its cards.
fn against(words: Reading, cards: &CardIndex, asked: &Asked, other: Option<&str>) -> Reading {
    let copies = |id: i32, n: i32| vec![CardId(id); usize::try_from(n.clamp(1, 3)).unwrap_or(1)];
    match asked {
        Asked::Deck(_) => match other {
            Some(name) => words.and(" with ").quotes(name),
            None => words.and(" with a deck that is not in the library any more"),
        },
        Asked::Change(c) => {
            let out = c.out.map(|id| copies(id, c.copies));
            let words = match &out {
                Some(out) => words.and(" with itself after a change: out ").cards(cards, out),
                None => words.and(" with itself after a change"),
            };
            match c.into {
                Some(id) => {
                    words.and(if out.is_some() { "; in " } else { ": in " }).cards(cards, &copies(id, c.copies))
                }
                None => words,
            }
        }
    }
}

/// What a yes opens, as the app reads it.
pub(super) fn reads(cards: &CardIndex, deck: &str, asked: &Asked, other: Option<&str>) -> Reading {
    against(Reading::says("Opens a comparison by simulated matches on the Mapper: ").quotes(deck), cards, asked, other)
        .and(". Nothing is played until you press Play the matches there.")
}

fn other(app: &App, asked: &Asked) -> Option<String> {
    let Asked::Deck(id) = asked else { return None };
    super::name_of(app, id)
}

fn says(app: &App, q: &Question) -> Reading {
    let Some(asked) = read(q) else { return Reading::says(UNKNOWN) };
    // The deck is the one whose tray it is in: its name goes with the question, as the app found it.
    let name = q.does.as_ref().map(|d| d.was.clone()).unwrap_or_default();
    reads(&app.builder.cards, &name, &asked, other(app, &asked).as_deref())
}

/// A comparison of `deck` held for the person: what Ai is told, and whether it waits for them.
///
/// # Errors
///
/// They said no to it, there is no room, or the tray does not read: in words.
pub(crate) fn asks(
    app: &mut App,
    deck: &str,
    asked: &Asked,
    (by, outside): (Asker, Vec<String>),
) -> Result<(String, bool), String> {
    let stored = tools::stored(app, deck)?.ok_or("That deck is not in the library any more.")?;
    let print = tools::print(&app.builder.cards, webs::deck_of(app, &stored));
    let name = super::name_of(app, deck).unwrap_or_default();
    let data = kotlinx::encode(&Data::of(asked), &JSON).map_err(|why| why.what)?;
    let short = reading::quote(&name, NAME);
    let other = other(app, asked).map(|name| name.chars().take(NAME).collect::<String>());
    let cards = &app.builder.cards;
    let versus = against(Reading::says(""), cards, asked, other.as_deref());
    let ask = Ask {
        claim: format!("Compare {short}{}, by simulated matches?", versus.text()),
        why: "Ai gave no reason. What is measured is a simulation, under the app\u{2019}s own limits.".into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "Nothing of the deck. The comparison opens, filled in, and you see what it costs before you play it."
            .into(),
        does: Some(Deed {
            kind: KIND.into(),
            of: data.clone(),
            // With the deck as it is: once it is another, the same comparison is a new one.
            key: format!("{print}/{data}"),
            data,
            was: name,
            deck: print,
        }),
        by,
        outside,
        unlike: "It compares something else, or the deck was changed since.".into(),
    };
    let (was, held) = super::hold(app, deck, &ask)?;
    let words = telling::held(&was, &held);
    match held {
        Held::New(..) | Held::Waits(..) => Ok((
            format!(
                "The person is asked, and no page of theirs was turned. {words} Say in your report that it waits. If they play it, match_results has it."
            ),
            true,
        )),
        Held::Answered(..) => Ok((format!("{words} What they played is in match_results."), false)),
        Held::Alike(_) | Held::Refused(_) => Err(words),
    }
}

/// The deck on the builder, since a series plays the one there, and the comparison open over the Mapper's page.
fn does(app: &mut App, deck: &str, q: &Question) -> Result<Vec<String>, String> {
    let asked = read(q).ok_or(UNKNOWN)?;
    if let Asked::Deck(id) = &asked
        && tools::stored(app, id)?.is_none()
    {
        return Err("The deck to compare with is not in the library any more.".into());
    }
    if !library::step_to(app, deck) {
        return Err(
            "Its deck could not be opened: the one on the builder could not be saved first, or it is gone.".into()
        );
    }
    // Going to a page closes what is open over it, so the dialog waits for the page.
    app.go(PageId::Mapper, None);
    app.with(|m: &mut Mappers, _| (m.comparing, m.matches) = (true, Some(asked)));
    Ok(vec![KIND.into()])
}
