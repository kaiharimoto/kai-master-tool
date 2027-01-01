//! What a study takes where a field is left empty (LATER 94): the deck's own groups and its saved combos, and the event's field. The form says them, a
//! group or a combo can be left out by a press, and whoever wants to write them begins with what would have been sent. Of the deck that the form
//! names, and not of the one on the builder (B1779).

use neue_core::duel::ai::combos::{self, ComboBook};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::prep::test_stats;
use neue_core::world::goals;

use crate::prep::Prep;
use crate::saved_groups;
use crate::shell::App;
use crate::webs::Webs;
use crate::world::snapshot;

/// One thing that is taken: what it is called, what stands beside that, and how it is sent.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct One {
    pub name: String,
    pub beside: String,
    /// A group that no hand can hold a card of: it is left out from the start.
    pub empty: bool,
    sent: Element,
}

/// What a field is when nothing is written in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Own {
    Groups,
    Combos,
    Field,
}

impl Own {
    /// Of the argument called `name`, where it has any.
    pub fn of(name: &str) -> Option<Self> {
        match name {
            "groups" => Some(Own::Groups),
            "combos" => Some(Own::Combos),
            "shares" => Some(Own::Field),
            _ => None,
        }
    }

    /// What they are called, and what is said where there are none.
    pub fn words(self, none: bool) -> &'static str {
        match (self, none) {
            (Own::Groups, false) => "The deck's own groups",
            (Own::Groups, true) => "This deck has no groups",
            (Own::Combos, false) => "The deck's saved combos",
            (Own::Combos, true) => "This deck has no saved combos",
            (Own::Field, false) => "The event's field",
            (Own::Field, true) => "No event has a field yet",
        }
    }

    /// Whether one of them may be left out.
    pub fn leaves_out(self) -> bool {
        self != Own::Field
    }
}

/// All three, of one deck.
#[derive(Debug, Default)]
pub(super) struct Owned {
    groups: Vec<One>,
    combos: Vec<One>,
    field: Vec<One>,
    /// Whose combos were read from the disk: as a deck is chosen, and before anything is made of them.
    read: Option<String>,
}

impl Owned {
    pub fn all(&self, own: Own) -> &[One] {
        match own {
            Own::Groups => &self.groups,
            Own::Combos => &self.combos,
            Own::Field => &self.field,
        }
    }

    /// The combos are read from the disk again by the next [`Owned::follow`]: a tool of Ai's or a sync may have kept one since.
    pub fn reread(&mut self) {
        self.read = None;
    }

    /// Read again for the deck called `deck`, the one on the builder where that is empty. Whether anything is another.
    pub fn follow(&mut self, app: &mut App, deck: &str, combos: bool) -> bool {
        let of = app.with(|webs: &mut Webs, app| {
            let open = app.builder.deck_id.as_deref().unwrap_or("open");
            if deck.is_empty() || deck == open {
                return (open.to_string(), app.builder.deck.clone(), snapshot::named(&app.builder.groups));
            }
            let stored = webs.deck(deck);
            let groups = stored.map(|d| {
                let of = saved_groups::stored(&app.builder.cards, &d.entry.deck, d.extended.as_ref());
                snapshot::named(&of)
            });
            (deck.to_string(), stored.map(|d| d.entry.deck.clone()).unwrap_or_default(), groups.unwrap_or_default())
        });
        let groups = of.2.iter().map(|(name, cards)| group(app, &of.1, name, cards)).collect();
        let web = app.with(|prep: &mut Prep, _| prep.active().and_then(|e| e.web_id.clone()));
        let entries = app.with(|webs: &mut Webs, _| {
            webs.library()
                .webs
                .iter()
                .find(|w| Some(&w.id) == web.as_ref())
                .map(|w| w.entries.clone())
                .unwrap_or_default()
        });
        let field = test_stats::field(&entries).into_iter().map(|(name, share)| One {
            name,
            beside: share.to_string(),
            empty: false,
            sent: Element::literal(share.to_string()),
        });
        let field = field.collect();
        let mut changed = self.groups != groups || self.field != field;
        (self.groups, self.field) = (groups, field);
        if combos && self.read.as_ref() != Some(&of.0) {
            let text = app.folder.as_ref().and_then(|root| root.read(&format!("duel/{}", combos::path(&of.0))).ok());
            let book = text.map(|text| ComboBook::decode(&kotlin::decode_to_string(&text)).combos).unwrap_or_default();
            let one = |c: combos::Combo| One {
                beside: c.needs.join(", "),
                empty: false,
                sent: list(c.needs.iter().map(String::as_str)),
                name: c.name,
            };
            self.combos = book.into_iter().map(one).collect();
            self.read = Some(of.0);
            changed = true;
        }
        changed
    }

    /// Whether the group or the combo `one` is left out before anybody pressed it. Where no group has a card in the Main Deck all of them are asked
    /// for, and the answer says so.
    pub fn begins_out(&self, own: Own, one: &One) -> bool {
        one.empty && self.all(own).iter().any(|other| !other.empty)
    }

    /// What is sent in place of nothing where those of `out` are left out: as it would be written.
    pub fn written(&self, own: Own, out: &[String]) -> String {
        let kept = self.all(own).iter().filter(|one| !out.contains(&one.name));
        let all = if own == Own::Combos {
            Element::Array(kept.map(|one| combo(&one.name, &one.sent)).collect())
        } else {
            let mut all = Object::default();
            kept.for_each(|one| {
                all.put(&one.name, one.sent.clone());
            });
            Element::Object(all)
        };
        json::write(&all).unwrap_or_default()
    }
}

fn list<'n>(names: impl IntoIterator<Item = &'n str>) -> Element {
    Element::Array(names.into_iter().map(Element::string).collect())
}

fn combo(name: &str, needs: &Element) -> Element {
    let mut one = Object::default();
    one.put("name", Element::string(name));
    one.put("needs", needs.clone());
    Element::Object(one)
}

/// A group of `deck`'s: how many of the Main Deck are in it, which is what a hand is drawn from, and its cards by their names, whatever printing
/// the deck has.
fn group(app: &App, deck: &Deck, name: &str, cards: &[i32]) -> One {
    let called = |id: i32| app.builder.cards.by_id(CardId(id)).map(|card| card.name.as_str());
    let mut names: Vec<&str> = Vec::new();
    for card in cards.iter().filter_map(|id| called(*id)) {
        if !names.contains(&card) {
            names.push(card);
        }
    }
    let many = deck
        .main
        .iter()
        .filter(|id| cards.contains(&id.0) || called(id.0).is_some_and(|name| names.contains(&name)))
        .count();
    One { name: name.to_string(), beside: many.to_string(), empty: many == 0, sent: list(names) }
}

/// The names of the groups that the text of a JSON field has, where it is an object.
pub(super) fn names_in(written: &str) -> Option<Vec<String>> {
    match json::parse(written) {
        Ok(Element::Object(all)) => Some(all.keys().map(str::to_string).collect()),
        _ => None,
    }
}

/// Whether a condition names the group `name`, by itself or in an `any(…)` or a `reach(…)`. One that does not read names nothing: its run says why.
pub(super) fn in_condition(condition: &str, name: &str) -> bool {
    goals::parse(condition).is_ok_and(|goal| goal.words().into_iter().any(|word| in_word(word, name)))
}

fn in_word(word: &str, name: &str) -> bool {
    let word = kotlin::trim(word);
    let is = |one: &str| kotlin::equals_ignore_case(one, name);
    if is(word) {
        return true;
    }
    let inner = word
        .strip_suffix(')')
        .and_then(|word| word.split_once('('))
        .filter(|(before, _)| ["any", "reach"].contains(&kotlin::lowercase(kotlin::trim(before)).as_str()));
    inner.is_some_and(|(_, inner)| goals::listed(inner, &is).iter().any(|one| in_word(one, name)))
}

/// Whether a list of combos, as it is written or sent, needs the group `name`.
pub(super) fn needed(combos: &str, name: &str) -> bool {
    let Ok(Element::Array(all)) = json::parse(combos) else { return false };
    let needs = all.iter().filter_map(|one| one.as_object()?.get("needs")).filter_map(|needs| match needs {
        Element::Array(needs) => Some(needs),
        _ => None,
    });
    needs
        .flatten()
        .any(|need| matches!(need, Element::Primitive { content, .. } if kotlin::equals_ignore_case(content, name)))
}
