//! What the builder says of the deck and how its groups stand (`words.json`): the questions, History's menu, and the Main Deck's
//! bands, which hold their shapes from one edit to the next; held to [`questions`](crate::questions), [`menus`](crate::menus)
//! and [`groups`](crate::groups).

use neue_core::model::deck::DeckSection;
use serde_json::{Map, Value, json};

use super::{Played, ids, number};
use crate::builder::{Arrangement, columns_of};
use crate::groups::{BandCache, Placer};
use crate::shell::Row;
use crate::{menus, questions};

/// The room the Main Deck has, the gaps between its blocks, the columns a phone fixes, and the bands laid out in it.
pub(super) struct Room {
    pane: (f32, f32),
    gaps: (f32, f32),
    columns: Option<i32>,
    cache: BandCache,
}

impl Default for Room {
    fn default() -> Self {
        Room { pane: (900.0, 620.0), gaps: (10.0, 10.0), columns: None, cache: BandCache::default() }
    }
}

fn row(row: &Row) -> Value {
    json!([
        row.entry.label,
        row.entry.hint,
        !row.entry.disabled,
        !row.entry.disabled && row.does.is_some(),
        row.entry.separator_before
    ])
}

/// `toRawBits().toString(16)`, whose sign stands before it.
fn bits(x: f32) -> String {
    let bits = x.to_bits().cast_signed();
    format!("{}{:x}", if bits < 0 { "-" } else { "" }, bits.unsigned_abs())
}

impl Played<'_> {
    /// One step of `words.json`, and what it answers.
    pub(super) fn told(&mut self, step: &Value) -> Value {
        let float = |at: usize| step[at].as_f64().expect("a number") as f32;
        match step[0].as_str().expect("a step") {
            "room" => {
                let columns = (!step[5].is_null()).then(|| number(&step[5]));
                (self.room.pane, self.room.gaps, self.room.columns) =
                    ((float(1), float(2)), (float(3), float(4)), columns);
            }
            "stand" => {
                self.app.builder.prefs.arrangement = match step[1].as_str().expect("a name") {
                    "FITTED" => Arrangement::Fitted,
                    "SEPARATE" => Arrangement::Separate,
                    _ => Arrangement::AsIs,
                };
            }
            "shown" => {
                let prefs = &mut self.app.builder.prefs;
                (prefs.extra_visible, prefs.side_visible) = (step[1] == true, step[2] == true);
            }
            _ => return self.edit(step),
        }
        Value::Null
    }

    /// What is said of the deck as it stands, and where its groups stand.
    pub(super) fn said_of(&mut self) -> Map<String, Value> {
        // What is made is named as it is met.
        self.stands();
        let state = &self.app.builder;
        let room = &mut self.room;
        let keying = state.keying(DeckSection::Main);
        let bands = state.main_bands(&mut room.cache, &keying, room.pane, room.gaps, room.columns);
        let rests = bands.as_ref().map(|bands| {
            let pieces = bands.pieces();
            let placer = Placer {
                columns: bands.columns,
                card_width: 53.5,
                card_height: 78.0,
                gap: room.gaps.0,
                gap_y: room.gaps.1,
                pieces: &pieces,
                crack: 1.0,
                label_room: 21.0,
            };
            let all = (0..).take(state.deck.main.len()).map(|p| format!("{},{}", bits(placer.x(p)), bits(placer.y(p))));
            all.collect::<Vec<_>>().join(" ")
        });
        let bands = bands.map(|b| {
            let keys: Vec<_> = b.blocks.iter().map(|block| block.key.as_ref().map(|key| self.named(key))).collect();
            json!([b.columns, b.rows, b.row, b.col, b.block, keys])
        });
        let wide = |x: f64| format!("{:x}", x.to_bits());
        let odds = questions::counted(&self.app.builder).into_iter().map(|(name, odds)| {
            let said = odds.map(|odds| questions::pair(&odds));
            json!([name, said, odds.map(|odds| wide(odds.first)), odds.map(|odds| wide(odds.second))])
        });
        let out = json!({
            "main": ids(&self.app.builder.deck.main),
            "headline": questions::headline(&self.app.builder),
            "questions": odds.collect::<Vec<_>>(),
            "history": menus::history_menu(&self.app, (0.0, 0.0)).rows.iter().map(row).collect::<Vec<_>>(),
            "history to a finger": self.for_a_finger(),
            "bands": bands,
            "rests": rests,
            "columns": DeckSection::ENTRIES.map(columns_of),
        });
        let Value::Object(out) = out else { unreachable!() };
        out
    }

    /// The first of History's menu as a finger has it.
    fn for_a_finger(&mut self) -> Value {
        let was = std::mem::replace(&mut self.app.builder.form, crate::builder::Form::Tablet);
        let rows = menus::history_menu(&self.app, (0.0, 0.0)).rows.iter().take(2).map(row).collect();
        self.app.builder.form = was;
        rows
    }
}
