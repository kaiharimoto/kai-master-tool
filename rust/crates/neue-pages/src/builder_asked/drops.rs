//! A card carried and let go (`drops.json`): `NeueDrag` over the sections of a deck as they were laid out, held to [`Carry`].

use serde_json::{Map, Value, json};

use neue_core::model::card::CardId;
use neue_core::model::deck::DeckSection;

use super::{Played, codes, number, section};
use crate::builder::Places;
use crate::card_menu;
use crate::carry::{Carry, Grid, Preview, Targets};

/// Where a carried card may be let go, as the script laid it out.
#[derive(Default)]
pub(super) struct Laid(Option<Targets>);

fn point(of: &Value) -> (f32, f32) {
    (float(&of[0]), float(&of[1]))
}

fn float(of: &Value) -> f32 {
    of.as_f64().expect("a number") as f32
}

fn rect(of: &Value) -> [f32; 4] {
    [0, 1, 2, 3].map(|at| float(&of[at]))
}

/// A section as it is laid out: its name, its pane, its grid's corner, a card's size, where each rests, their codes, and in bands
/// each one's group and the order of the sets.
fn grid(of: &Value) -> Grid {
    let of = of.as_array().expect("a section");
    let groups = |keys: &Value| keys.as_array().map(|all| all.iter().map(|k| k.as_str().map(str::to_string)).collect());
    Grid {
        places: Places {
            section: section(&of[0]),
            card_width: float(&of[3]),
            card_height: float(&of[4]),
            rests: of[5].as_array().expect("places").iter().map(point).collect(),
            ids: codes(&of[6]).into_iter().map(|id| id.0).collect(),
            band_keys: groups(&of[7]),
            band_sets: of[8].as_array().map(|all| all.iter().map(number).collect()),
        },
        bounds: rect(&of[1]),
        origin: point(&of[2]),
    }
}

impl Played<'_> {
    /// One step of `drops.json`, and what it answers.
    pub(super) fn carried(&mut self, step: &Value) -> Value {
        if step[0] == "ai edits" {
            self.ai_edits(&step[1], "Ai: changed");
            return Value::Null;
        }
        let targets = self.laid.0.take();
        let mut answer = Value::Null;
        let state = &mut self.app.builder;
        let mut laid = targets;
        match (step[0].as_str().expect("a step"), &laid) {
            ("lay", _) => {
                state.carry = None;
                let pool = (!step[2].is_null()).then(|| rect(&step[2]));
                let grids = step[1].as_array().expect("sections").iter().map(grid).collect();
                laid = Some(Targets { grids, pool, density: float(&step[3]) });
            }
            ("carry", Some(targets)) => {
                // What the pool does not know is no card a hand can take, and one in another picture is held as the card it is.
                if let Some(id) = state.cards.by_id(CardId(number(&step[2]))).map(|card| card.id) {
                    let from = (!step[1].is_null()).then(|| section(&step[1]));
                    let size = (number(&step[4][0]), number(&step[4][1]));
                    let held = (id, from, usize::try_from(number(&step[3])).expect("a place"), size);
                    state.carry = Some(Carry::start_by(state, targets, held, point(&step[6]), step[5] == true));
                }
            }
            ("to", Some(targets)) => {
                let slot = state.carry.take().is_some_and(|mut carry| {
                    let slot = carry.move_to(state, targets, point(&step[1]));
                    state.carry = Some(carry);
                    slot
                });
                answer = slot.into();
            }
            ("drop", _) => {
                if let Some(carry) = state.carry.take() {
                    let (leaves, finger, stands) = (carry.over_pool(), carry.finger, carry.stands());
                    let done = carry.drop(state);
                    answer = if !done {
                        Value::Null
                    } else if leaves {
                        "REMOVED".into()
                    } else {
                        "DROPPED".into()
                    };
                    if finger {
                        let there = stands.filter(|(section, at)| done && *at < state.deck.section(*section).len());
                        answer = json!([answer, there.map(|(section, at)| json!([section.name(), at]))]);
                    }
                }
            }
            ("cancel", _) => state.carry = None,
            ("undo", _) => state.undo(),
            ("new", _) => state.new_deck(),
            ("groups", _) => state.set_groups(step[1] == true),
            ("add", _) => {
                let card = state.cards.by_id(CardId(number(&step[1]))).expect("a card").clone();
                card_menu::add(state, &card, false);
            }
            (other, _) => panic!("no such step: {other}"),
        }
        self.laid.0 = laid;
        answer
    }

    /// The deck as it stands, and the card in the air.
    pub(super) fn in_the_air(&mut self) -> Map<String, Value> {
        let kept = ["main", "extra", "side", "payload", "undo", "redo", "unsaved"];
        let mut out: Map<String, Value> =
            self.stands().into_iter().filter(|(key, _)| kept.contains(&key.as_str())).collect();
        let bands =
            self.laid.0.as_ref().is_some_and(|laid| laid.grids.iter().any(|grid| grid.places.band_keys.is_some()));
        let carry = self.app.builder.carry.as_ref();
        let hover = carry.and_then(|carry| carry.hover);
        let preview = carry.and_then(|carry| carry.preview.as_ref()).map(|preview| match preview {
            Preview::Cells(section, order) => json!(["cells", section.name(), order]),
            Preview::Sets(section, sets) => json!(["sets", section.name(), sets]),
        });
        let air = json!({
            "held": carry.map(|carry| carry.card.0),
            "lands": hover.map(|to| json!([to.section.map(DeckSection::name), to.index, to.accepted])),
            "preview": preview,
            "mark": carry.and_then(|carry| carry.mark).map(|(at, after)| json!([at, after])),
            "words": carry.map_or_else(String::new, |carry| carry.destination(&self.app.builder, bands)),
            "leaves": carry.is_some_and(Carry::over_pool),
            "refused": hover.is_some_and(|to| !to.accepted),
        });
        let Value::Object(air) = air else { unreachable!() };
        out.extend(air);
        out
    }
}

/// What Kotlin says of a step, as it is felt: a card refused is felt as nothing.
pub(super) fn felt(said: &Value) -> Value {
    match said {
        Value::Array(both) if both.first().is_some_and(|said| said == "DROP_REFUSED") => json!([Value::Null, both[1]]),
        said if said == "DROP_REFUSED" => Value::Null,
        said => said.clone(),
    }
}
