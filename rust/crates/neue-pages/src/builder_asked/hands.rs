//! A press on a card, its menus and the keys that act on it (`hands.json`): `CardActions` and the window's `run`, held to
//! [`desk`](crate::desk), [`card_menu`](crate::card_menu) and [`Desk::run`].

use neue_core::input::desk_mouse::MouseAction;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::model::card::Card;
use neue_core::model::deck::DeckSection;
use neue_kit::layout::{Bias, Constraints, Node, measure};
use serde_json::{Map, Value, json};

use super::{Played, number, section, text};
use crate::builder::{Arrangement, Frame, Selection};
use crate::desk::{Desk, Outcome, Target, View, act};
use crate::shell::Row;
use crate::{card_menu, fingers};

/// Whose card a step is about: a place of the pool's, or a section and a place in it.
fn target(of: &[Value]) -> Target {
    let place = |of: &Value| usize::try_from(number(of)).expect("a place");
    if of[0].is_string() { Target::Deck(section(&of[0]), place(&of[1])) } else { Target::Pool(place(&of[0])) }
}

fn mouse(of: &Value) -> MouseAction {
    let name = of.as_str().expect("an action");
    *MouseAction::ENTRIES.iter().find(|action| action.name() == name).expect("one of the mouse's")
}

impl Played<'_> {
    fn menu(&self, of: &[Value]) -> Option<Vec<Row>> {
        let target = target(of);
        let card: Card = target.card(&self.app.builder)?;
        Some(match target {
            Target::Pool(_) => card_menu::of_the_pool(&self.app, &card),
            Target::Deck(section, at) => card_menu::of_the_deck(&self.app, &card, section, at),
        })
    }

    /// One step of `hands.json`, and what it answers.
    pub(super) fn handed(&mut self, step: &Value) -> Value {
        let of = step.as_array().expect("a step");
        match of[0].as_str().expect("a step") {
            "search" => {
                self.app.builder.query = text(&of[1]);
                self.app.builder.pool_cursor = 0;
            }
            "pool" | "deck" => {
                let target = target(&of[2..]);
                if let Some(card) = target.card(&self.app.builder) {
                    let mut viewing = self.app.desk.viewing;
                    act(&mut self.app.builder, &mut viewing, target, &card, mouse(&of[1]));
                    self.app.desk.viewing = viewing;
                }
            }
            "finger" => {
                let target = target(&of[2..]);
                let Some(card) = target.card(&self.app.builder) else { return Value::Null };
                let (before, mut viewing) = (self.app.builder.deck.clone(), self.app.desk.viewing);
                let state = &mut self.app.builder;
                let did = act(state, &mut viewing, target, &card, mouse(&of[1]));
                let seen = did.and_then(|did| fingers::seen(&before, &state.deck, target, did));
                let seen = seen.filter(|(section, at)| *at < state.deck.section(*section).len());
                return seen.map_or(Value::Null, |(section, at)| json!([section.name(), at]));
            }
            "menu" => {
                let Some(rows) = self.menu(&of[1..]) else { return Value::Null };
                let said = |row: &Row| {
                    let entry = &row.entry;
                    json!([entry.label, entry.hint, row.reason, !entry.disabled, entry.chosen, row.does.is_some()])
                };
                return rows.iter().map(said).collect();
            }
            "choose" => {
                let at = usize::try_from(number(&of[1])).expect("a place");
                let Some(row) = self.menu(&of[2..]).and_then(|rows| rows.into_iter().nth(at)) else {
                    return Value::Null;
                };
                if let Some(does) = row.does.filter(|_| !row.entry.disabled && row.entry.label != "Copy name") {
                    does(&mut self.app);
                }
                return row.entry.label.into();
            }
            "to side" => self.app.update_settings(|s| s.pool_to_side = of[1] == true),
            "shown" => self.app.update_settings(|s| (s.extra_visible, s.side_visible) = (of[1] == true, of[2] == true)),
            "cancel" => self.app.builder.draft = None,
            "nothing chosen" => self.app.builder.selection = None,
            "key" => {
                let name = of[1].as_str().expect("an action");
                let action =
                    *DeskAction::ENTRIES.iter().find(|action| action.name() == name).expect("one of the desk's");
                // A page with nothing on it: what is asked here is what the key does, and a pool walked a card at a time.
                let page = measure(&Node::column(0, Bias::START, Vec::new()), Constraints::up_to(1920, 1080));
                let frame = Frame::of(&self.app.builder, 1920, 1080, 1.0);
                let mut desk = std::mem::replace(&mut self.app.desk, Desk::new());
                desk.run(&mut self.app.builder, &View { page: &page, frame: &frame }, action, &mut Outcome::default());
                self.app.desk = desk;
                // As the shell does after every key.
                self.app.follow_builder();
            }
            other => panic!("no such step: {other}"),
        }
        Value::Null
    }

    /// The builder as it stands, what is chosen in it, and what the settings keep of it.
    pub(super) fn chosen(&mut self) -> Map<String, Value> {
        let mut out = self.stands();
        for key in ["copies", "held", "lands", "issues"] {
            out.remove(key);
        }
        let state = &self.app.builder;
        let settings = self.app.settings();
        let chosen = state.selection.map(|on| match on {
            Selection::InDeck(id, section, at) => json!([id.0, DeckSection::name(section), at]),
            Selection::InPool(id, row) => json!([id.0, row]),
        });
        let covers = state
            .deck_id
            .as_ref()
            .and_then(|id| settings.covers.0.iter().find(|(own, _)| own == id).map(|(_, ids)| ids));
        let stands = match state.prefs.arrangement {
            Arrangement::AsIs => "AS_IS",
            Arrangement::Fitted => "FITTED",
            Arrangement::Separate => "SEPARATE",
        };
        let more = json!({
            "chosen": chosen,
            "read": self.app.desk.viewing.map(|id| id.0),
            "cursor": state.pool_cursor,
            "stands": stands,
            "covers": covers,
            "lists": settings.card_lists.iter().map(|list| json!([list.name, list.ids])).collect::<Vec<_>>(),
        });
        let Value::Object(more) = more else { unreachable!() };
        out.extend(more);
        out
    }
}
