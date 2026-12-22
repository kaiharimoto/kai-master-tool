//! The duel's words (R7.3a): a card's coordinate. The shapes are `ParityDuelText.kt`'s.

use neue_core::duel::action::Place;
use neue_core::duel::state::PileKind;
use neue_core::duel::text::notation;
use serde_json::{Value, json};

use crate::duel::{field, place_word, start, text};
use crate::duel_tables::{screaming, words};

// ---- duel-notation --------------------------------------------------------------------------------------------------

/// `DuelNotation.Kind.entries`.
const KINDS: [notation::Kind; 9] = {
    use notation::Kind::{Banished, Deck, Emz, Extra, Field, Gy, Hand, Monster, Spell};
    [Hand, Monster, Spell, Emz, Field, Gy, Banished, Extra, Deck]
};

/// `allPlaces`.
fn all_places() -> Vec<Place> {
    use neue_core::duel::state::ZoneKind;
    let mut out = Vec::new();
    for seat in 0..2 {
        for k in ZoneKind::ENTRIES {
            out.extend([0, 1, 4].map(|i| Place::zone(seat, *k, i)));
        }
        for k in PileKind::ENTRIES {
            out.extend([None, Some(0), Some(3), Some(-1)].map(|at| Place::pile(seat, *k, at)));
        }
    }
    out.push(Place::Under(neue_core::duel::action::Under { host: 1, index: -1 }));
    out.push(Place::Void);
    out
}

/// `duel-notation`: a coordinate read, said and asked of a table.
pub fn duel_notation(input: &Value) -> Value {
    match text(input, "op") {
        "parse" => words(input, "words")
            .iter()
            .map(|w| {
                notation::parse(w).map_or(Value::Null, |c| {
                    json!([
                        c.to_string(),
                        c.mine,
                        screaming(&c.kind),
                        c.index,
                        notation::label(&c),
                        notation::spoken(&c),
                        place_word(Some(notation::to_place(&c, 0))),
                        place_word(Some(notation::to_place(&c, 1))),
                    ])
                })
            })
            .collect(),
        "zones" => {
            let texts = |list: Vec<notation::Coord>| json!(list.iter().map(ToString::to_string).collect::<Vec<_>>());
            json!({
                "zones true": texts(notation::zones(true)), "piles true": texts(notation::piles(true)),
                "zones false": texts(notation::zones(false)), "piles false": texts(notation::piles(false)),
                "made": KINDS.iter().flat_map(|k| [true, false].map(|mine| (*k, mine))).flat_map(|(k, mine)| {
                    [None, Some(0), Some(4), Some(9), Some(10)].map(|i| {
                        let c = notation::Coord { mine, kind: k, index: i };
                        let place = place_word(Some(notation::to_place(&c, 1)));
                        format!("{c} | {} | {} | {place}", notation::label(&c), notation::spoken(&c))
                    })
                }).collect::<Vec<_>>(),
                "within": json!([true, false].map(|mine| notation::zones(mine).iter().map(|z| z.index).collect::<Vec<_>>())),
                "kinds": KINDS.iter().map(|k| json!([screaming(k), k.short(), k.pile().map(PileKind::serial_name), k.on_field()])).collect::<Vec<_>>(),
                "places": all_places().iter().map(|p| json!([notation::slot_coord(p, 0), notation::slot_coord(p, 1)])).collect::<Vec<_>>(),
            })
        }
        "table" => {
            let s = start(input);
            let secret = field(input, "secret").as_i64().expect("a secret");
            let asked = words(input, "words");
            (0..2)
                .map(|viewer| {
                    json!({
                        "at": asked.iter().map(|w| notation::at_word(&s, w, viewer, secret).expect("no throw")).collect::<Vec<_>>(),
                        "coords": s.cards.uids().iter().map(|u| notation::coord_of(&s, *u, viewer, secret)).collect::<Vec<_>>(),
                        "hands": (0..2).map(|seat| notation::hand_order(&s, seat, viewer, secret)).collect::<Vec<_>>(),
                    })
                })
                .collect()
        }
        other => panic!("no op {other:?}"),
    }
}
