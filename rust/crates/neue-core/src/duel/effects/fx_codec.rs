//! `core/duel/effects/FxCodec.kt`: the compiled scripts' JSON, written compact and read forgivingly. The forgiving
//! families themselves (`LenientOp` and the rest) are the vocabulary's readers, in [`super::card_script`].
//!
//! Parity lane: `fx-codec`.

use crate::json::{self, Element, Object};
use crate::kotlinx::{self, Config, Typed};
use crate::sync::sha256;

use super::card_script::{CardScript, FxVocab};

/// `FxCodec.RAW`: the key a family's word that is no object is kept under.
pub const RAW: &str = "raw";

/// `FxRead`: what reading a compiled script came to.
#[derive(Debug, Clone, PartialEq)]
pub enum FxRead {
    /// `Script`.
    Script(CardScript),
    /// `Newer`: a newer vocabulary's script, kept as it is, never decoded.
    Newer {
        /// `vocab`.
        vocab: i32,
        /// `raw`.
        raw: Object,
    },
    /// `Bad`: not a script this build can read, and why.
    Bad(String),
}

/// `FxCodec`.
pub struct FxCodec;

impl FxCodec {
    /// `MAX_BYTES`: a script at most this many bytes.
    pub const MAX_BYTES: usize = 64 * 1024;

    /// `FxCodec.json`: unknown keys skipped, defaults and nulls left out, a sealed class's kind under `"t"`.
    pub const JSON: Config = Config {
        ignore_unknown_keys: true,
        encode_defaults: false,
        explicit_nulls: false,
        is_lenient: false,
        coerce_input_values: false,
        pretty_print: false,
        class_discriminator: "t",
        special_floats: false,
        tree: false,
    };

    /// `encode(s)`: compact.
    ///
    /// # Panics
    ///
    /// Never: [`Self::read`] takes no script with a number that is not finite.
    #[must_use]
    pub fn encode(s: &CardScript) -> String {
        kotlinx::encode(s, &Self::JSON).expect("a script writes")
    }

    /// `read(text)`.
    #[must_use]
    pub fn read(text: &str) -> FxRead {
        if text.len() > Self::MAX_BYTES {
            return FxRead::Bad("The script is larger than 64 KB.".to_string());
        }
        let element = match json::parse_strict(text) {
            Ok(element) => element,
            Err(e) => return FxRead::Bad(format!("Not JSON: {e}")),
        };
        let Element::Object(object) = element else {
            return FxRead::Bad("A script is one JSON object.".to_string());
        };
        let vocab = object.get("vocab").and_then(Element::int_or_null).unwrap_or(FxVocab::VERSION);
        if vocab > FxVocab::VERSION {
            return FxRead::Newer { vocab, raw: object };
        }
        match kotlinx::from_tree::<CardScript>(&Element::Object(object), &Self::JSON) {
            // One that could not be written again could be neither kept nor named by its hash.
            Ok(script) if kotlinx::encode(&script, &Self::JSON).is_ok() => FxRead::Script(script),
            Ok(_) => FxRead::Bad("A number in it is out of range.".to_string()),
            Err(failure) => FxRead::Bad(failure.what),
        }
    }

    /// `decode(text)`: the script, or none when it is newer or unreadable.
    #[must_use]
    pub fn decode(text: &str) -> Option<CardScript> {
        match Self::read(text) {
            FxRead::Script(s) => Some(s),
            _ => None,
        }
    }

    /// `hash(s)`: the first 12 hex digits of the SHA-256 of the script as written, its source's hash left out.
    #[must_use]
    pub fn hash(s: &CardScript) -> String {
        let text = if s.source.is_empty() {
            Self::encode(s)
        } else {
            Self::encode(&CardScript { source: String::new(), ..s.clone() })
        };
        Self::short(&text)
    }

    /// `short(text)`: 12 hex of the SHA-256 of `text` as written.
    #[must_use]
    pub fn short(text: &str) -> String {
        sha256::hex_text(text).chars().take(12).collect()
    }

    /// `textOf(printed)`: a card's printed text's hash, line endings and the ends' spaces aside.
    #[must_use]
    pub fn text_of(printed: &str) -> String {
        Self::short(crate::kotlin::trim(&printed.replace("\r\n", "\n")))
    }

    /// `file(s)`: the compiled file as the library writes it, its vocabulary written out after its card.
    ///
    /// # Panics
    ///
    /// Never: a script writes an object.
    #[must_use]
    pub fn file(s: &CardScript) -> String {
        let Ok(Element::Object(o)) = s.write(&Self::JSON) else { panic!("a script writes an object") };
        let mut head = Object::default();
        if let Some(card) = o.get("card") {
            head.put("card", card.clone());
        }
        head.put("vocab", Element::literal(s.vocab.to_string()));
        for (k, v) in o.entries() {
            if k != "card" && k != "vocab" {
                head.put(k, v.clone());
            }
        }
        json::to_text(&Element::Object(head))
    }
}
