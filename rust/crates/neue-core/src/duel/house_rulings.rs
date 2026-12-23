//! `core/duel/HouseRulings.kt`: how the players of this table agreed a card works here, kept with the table's other files
//! and shown when that card comes up.
//!
//! Parity lane: `duel-table`.

use crate::kotlinx::{self, Config};
use crate::kotlinx_class;

kotlinx_class! {
    /// `HouseRuling`: one agreement; about a card, or about the table.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct HouseRuling {
        /// `id`.
        "id" => pub id: String,
        /// `text`.
        "text" => pub text: String,
        /// `code`: the card's passcode, none for the table's.
        "code" => pub code: Option<i32> = None,
        /// `card`: its name, for reading.
        "card" => pub card: Option<String> = None,
        /// `at`.
        "at" => pub at: i64 = 0,
    }
}

kotlinx_class! {
    /// `HouseRulingBook`.
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct HouseRulingBook {
        /// `rulings`.
        "rulings" => pub rulings: Vec<HouseRuling> = Vec::new(),
    }
}

/// `HouseRulingCodec.PATH`.
pub const PATH: &str = "rulings.json";

const JSON: Config = Config {
    ignore_unknown_keys: true,
    encode_defaults: false,
    explicit_nulls: true,
    is_lenient: true,
    coerce_input_values: false,
    pretty_print: true,
    class_discriminator: "type",
    special_floats: false,
    tree: false,
};

impl HouseRulingBook {
    /// `forCode(code)`: what was agreed about a card.
    #[must_use]
    pub fn for_code(&self, code: i32) -> Vec<&HouseRuling> {
        self.rulings.iter().filter(|r| r.code == Some(code)).collect()
    }

    /// `about(codes)`: what was agreed about these cards, and about the table.
    #[must_use]
    pub fn about(&self, codes: &[i32]) -> Vec<&HouseRuling> {
        self.rulings.iter().filter(|r| r.code.is_none_or(|c| codes.contains(&c))).collect()
    }

    /// `add(r)`.
    #[must_use]
    pub fn add(&self, r: HouseRuling) -> Self {
        let mut rulings = self.rulings.clone();
        rulings.push(r);
        Self { rulings }
    }

    /// `remove(id)`.
    #[must_use]
    pub fn remove(&self, id: &str) -> Self {
        Self { rulings: self.rulings.iter().filter(|r| r.id != id).cloned().collect() }
    }

    /// `HouseRulingCodec.encode(book)`.
    ///
    /// # Panics
    ///
    /// Never: a book holds no number JSON cannot write.
    #[must_use]
    pub fn encode(&self) -> String {
        kotlinx::encode(self, &JSON).expect("a book writes")
    }

    /// `HouseRulingCodec.decode(text)`: an empty book where the text is none.
    #[must_use]
    pub fn decode(text: &str) -> Self {
        Self::read(text).unwrap_or_default()
    }

    /// The same, none where the text is no book: a file that cannot be read is told from an empty one, and left alone.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        kotlinx::decode(text, &JSON).ok()
    }
}
