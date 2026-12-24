//! A card's effect compiled (`core/duel/effects/FxCompile.kt`): `lib/effects/<passcode>.js` run once, shut in as any script of a
//! world's, on a small budget of its own, and its last value read as data. What comes of it is a script the rest of the app
//! reads; the code itself is run nowhere else.

use std::sync::{Arc, Mutex, PoisonError};

use neue_core::backup::paths::{helper, source_of};
use neue_core::duel::effects::card_script::FxVocab;
use neue_core::duel::effects::fx_codec::{FxCodec, FxRead};
use neue_core::duel::effects::fx_library::{self, FOLDER, FxEntry};
use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::DeckEntry;
use neue_core::search::card_index::CardIndex;
use neue_core::world::world_api::WorldHost;
use neue_profile::DataRoot;
use neue_script::{Ears, Host, Limits, Script, run};

use super::text;

/// `FxCompile.LIMITS`: steps, time, printed output and memory. A card's script builds a few kilobytes of data.
const LIMITS: Limits = Limits { steps: 400_000_000, millis: 5_000, output: 8_000, heap_mb: 64 };

/// What a card's script may read (`FxHost`): the pool, and the library's own helpers.
struct FxHost {
    pool: Arc<CardIndex>,
    root: DataRoot,
}

impl WorldHost for FxHost {
    fn card_by_id(&self, id: i32) -> Option<&Card> {
        self.pool.by_id(CardId(id))
    }

    fn card_named(&self, name: &str) -> Option<&Card> {
        self.pool.by_name(name)
    }

    fn search(&self, query: &str, limit: i32) -> Vec<&Card> {
        self.pool.by_name(query).into_iter().take(usize::try_from(limit).unwrap_or(0)).collect()
    }

    fn deck(&self, _: Option<&str>) -> Option<DeckEntry> {
        None
    }

    fn decks(&self) -> Vec<DeckEntry> {
        Vec::new()
    }

    fn file(&self, path: &str) -> Option<String> {
        let rel = fx_library::mounted(path).filter(|rel| fx_library::writable(rel))?;
        text(&self.root, rel)
    }
}

/// `compile(passcode, source, host, card)`: the compiled file to keep, or why there is none, in words.
///
/// # Errors
///
/// It does not run, or what it builds is no card's script.
pub fn compile(passcode: i32, source: &str, pool: &Arc<CardIndex>, root: &DataRoot) -> Result<String, String> {
    if source.len() > FxCodec::MAX_BYTES {
        return Err(format!("The source is {} KB; a card's script is at most 64 KB.", source.len() / 1024));
    }
    let name = format!("lib/effects/{passcode}.js");
    let host: Host = Arc::new(FxHost { pool: pool.clone(), root: root.clone() });
    let ran = run(LIMITS, Script { code: source, name: &name, data: true }, &host, &Ears::default());
    if !ran.ok {
        return Err(if kotlin::is_blank(&ran.err) { "The script failed.".into() } else { ran.err });
    }
    let data = match ran.data {
        Some(Element::Object(data)) => data,
        other => {
            let was = described(other.as_ref());
            return Err(format!(
                "{name} must end with fx.card({passcode}, {{\u{2026}}}): its last value is the card's script, and it was {was}."
            ));
        }
    };
    let built = json::to_text(&Element::Object(data));
    if built.len() > FxCodec::MAX_BYTES {
        return Err("The script it builds is larger than 64 KB.".into());
    }
    match FxCodec::read(&built) {
        FxRead::Bad(why) => Err(format!("What it built is not a card's script: {why}")),
        FxRead::Newer { vocab, .. } => {
            Err(format!("It says vocabulary {vocab}; this build writes vocabulary {}.", FxVocab::VERSION))
        }
        FxRead::Script(script) => Ok(FxCodec::file(&fx_library::fill(&script, pool.by_id(CardId(passcode)), source))),
    }
}

fn described(value: Option<&Element>) -> String {
    match value {
        None => "nothing".into(),
        Some(Element::Array(_)) => "a list".into(),
        // Kotlin's `null` is a primitive that is no word.
        Some(Element::Null) => "\u{201c}null\u{201d}".into(),
        Some(Element::Primitive { is_string: true, .. }) => "words".into(),
        Some(Element::Primitive { content, .. }) => format!("\u{201c}{content}\u{201d}"),
        Some(Element::Object(_)) => "not an object".into(),
    }
}

/// One thread writes compiled files at a time: two that read the library at once compile a card once.
static WRITING: Mutex<()> = Mutex::new(());

/// `readOne(card, index, force)`: a card as the library holds it, its source compiled first when that has changed, or when
/// `force` asks for it again; a newer build's script is left as it is.
pub(super) fn read_one(root: &DataRoot, card: i32, pool: &Arc<CardIndex>, force: bool) -> FxEntry {
    let canonical = |code: i32| pool.by_id(CardId(code)).map_or(code, |c| c.id.0);
    let (js, compiled) = (fx_library::js(card), fx_library::json(card));
    let source = text(root, &js);
    let mut why = None;
    // With no card known yet it would be kept without its card's name: the library is read again once the pool is here.
    if let Some(source) = source.as_ref().filter(|_| force || pool.size() > 0) {
        let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        let was = text(root, &compiled).map(|text| FxCodec::read(&text));
        let due = fx_library::needs_compile(Some(&FxCodec::short(source)), was.as_ref());
        if due || force && !matches!(was, Some(FxRead::Newer { .. })) {
            why = compile(card, source, pool, root)
                .and_then(|file| {
                    root.write(&format!("{FOLDER}/{compiled}"), file.as_bytes())
                        .map_err(|why| format!("It could not be kept: {why}"))
                })
                .err();
        }
    }
    let names = root.list(FOLDER).unwrap_or_default();
    let mut entry = super::entry(root, &names, card, pool, &canonical);
    if pool.size() > 0 || force {
        entry.compile_error = why;
    }
    entry
}

/// The cards whose source loads the helper `rel` (`ygo.use('lib/effects/_x.js')`).
pub(super) fn users(root: &DataRoot, rel: &str) -> Vec<i32> {
    let names = root.list(FOLDER).unwrap_or_default();
    let cards = names.iter().filter(|name| !helper(name)).filter_map(|name| source_of(name));
    cards.filter(|card| text(root, &fx_library::js(*card)).is_some_and(|source| source.contains(rel))).collect()
}
