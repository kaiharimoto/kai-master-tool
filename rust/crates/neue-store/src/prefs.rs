//! `Preference.sq`: the app's settings, one JSON document a row by key, and each document the port reads typed.
//!
//! The rows are the Kotlin app's: `neue.ui`, `neue.webs`, `neue.prep`, `card.pool`, and `deckbuilder.ui`, the classic
//! tablet's, of which Neue reads and writes only the format played and whether search reads the cards' text. Those two
//! are written into it key by key; the rest of it is never written, nor is a row the port does not know.
//!
//! The preview writes a typed document only over one it read whole (the pool's record, a note about a cache, apart). Kotlin answers a document that does not read with
//! its defaults and saves those over it; and it reads a document a newer build wrote by leaving out the keys it does
//! not know, then saves it without them. The preview does neither: a save over such a document is refused
//! ([`SaveError::Unreadable`], [`SaveError::Unknown`]), so what kai's newer or broken settings hold is never lost to it.

use neue_core::json::{self, Element};
use neue_core::kotlinx::{self, Config, Failure, Typed};
use neue_core::model::card::Format;
use neue_core::stored::documents::{self, Read};
use neue_core::stored::generated::{NeuePreferences, PoolRecord, PrepDoc, UiPreferences, WebLibrary};
use rusqlite::{Connection, OptionalExtension, params};

/// `selectByKey`: a row's document, if the row is there.
///
/// # Errors
///
/// SQLite fails.
pub fn get(connection: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    connection.query_row("SELECT prefValue FROM preferenceEntity WHERE prefKey = ?", [key], |row| row.get(0)).optional()
}

/// `upsert`: a row's document, written whole.
///
/// # Errors
///
/// SQLite fails.
pub fn upsert(connection: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    // One that says the same is not written again: a slow disk would be waited for with nothing to keep.
    let changed = "INSERT OR REPLACE INTO preferenceEntity(prefKey, prefValue) SELECT ?1, ?2 WHERE NOT EXISTS \
                   (SELECT 1 FROM preferenceEntity WHERE prefKey = ?1 AND prefValue = ?2)";
    connection.execute(changed, params![key, value]).map(|_| ())
}

/// Every row's key, in order.
///
/// # Errors
///
/// SQLite fails.
pub fn keys(connection: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut statement = connection.prepare("SELECT prefKey FROM preferenceEntity ORDER BY prefKey")?;
    statement.query_map([], |row| row.get(0))?.collect()
}

/// Why a document was not saved.
#[derive(Debug)]
pub enum SaveError {
    /// SQLite failed.
    Sqlite(rusqlite::Error),
    /// The document holds a float that is not finite.
    Encoding(Failure),
    /// The row's document does not read, and saving would put the defaults over it.
    Unreadable,
    /// The row's document holds keys this build does not know, and saving would drop them.
    Unknown,
}

impl SaveError {
    /// The one of a write that ended before its end, for the reason nobody was told: it is owed as what the disk refused is.
    #[must_use]
    pub fn broke_down() -> Self {
        Self::Sqlite(rusqlite::Error::UnwindingPanic)
    }
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sqlite(why) => write!(f, "{}", crate::said(why)),
            Self::Encoding(_) => write!(f, "a number in it cannot be written"),
            Self::Unreadable => write!(f, "this version cannot read what is kept here, and leaves it as it is"),
            Self::Unknown => write!(f, "a newer version wrote what is kept here, and it is left as it is"),
        }
    }
}

impl From<rusqlite::Error> for SaveError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// Whether the stored text reads with every key known: the same settings as `config`, refusing a key it lacks.
fn whole<T: Typed>(text: &str, config: &Config) -> bool {
    kotlinx::decode::<T>(text, &Config { ignore_unknown_keys: false, ..*config }).is_ok()
}

/// Writes `text` over the row `key` only when what is there was read whole: nothing, or a document that reads with
/// every key known.
fn save_over<T: Typed>(
    connection: &Connection,
    key: &str,
    readable: impl Fn(&str) -> bool,
    config: &Config,
    text: Result<String, Failure>,
) -> Result<(), SaveError> {
    if let Some(stored) = get(connection, key)? {
        if !readable(&stored) {
            return Err(SaveError::Unreadable);
        }
        if !whole::<T>(&stored, config) {
            return Err(SaveError::Unknown);
        }
    }
    upsert(connection, key, &text.map_err(SaveError::Encoding)?)?;
    Ok(())
}

/// Why the preview keeps the row `key` holding `text` as it is and never saves a document of its own over it, or none
/// when it saves the row as it reads it: the one rule every save here keeps.
#[must_use]
pub fn kept_as_it_is(key: &str, text: &str) -> Option<&'static str> {
    let prep = Config {
        ignore_unknown_keys: true,
        is_lenient: true,
        coerce_input_values: true,
        encode_defaults: true,
        ..Config::DEFAULT
    };
    let (readable, whole) = match key {
        documents::NEUE_UI => (documents::neue_ui(Some(text)).readable, whole::<NeuePreferences>(text, &PREFERENCES)),
        documents::WEBS => (documents::webs(Some(text)).readable, whole::<WebLibrary>(text, &PREFERENCES)),
        documents::PREP => (documents::prep(Some(text)).readable, whole::<PrepDoc>(text, &prep)),
        documents::POOL => return documents::pool_record(Some(text)).is_none().then_some("it does not read"),
        documents::CLASSIC_UI => return Some("the preview writes only the format and the effect search into it"),
        _ => return Some("this build does not know it"),
    };
    if !readable {
        Some("it does not read")
    } else if !whole {
        Some("it holds keys this build does not know")
    } else {
        None
    }
}

/// Whether the classic settings read, with every key known; a blank row is none.
pub(crate) fn classic_is_whole(text: &str) -> bool {
    neue_core::kotlin::is_blank(text) || whole::<UiPreferences>(text, &PREFERENCES)
}

/// `PreferencesRepository`'s settings for kotlinx.
const PREFERENCES: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// `loadNeue`.
///
/// # Errors
///
/// SQLite fails.
pub fn neue_ui(connection: &Connection) -> rusqlite::Result<Read<NeuePreferences>> {
    let stored = get(connection, documents::NEUE_UI)?;
    let mut read = documents::neue_ui(stored.as_deref());
    // The name a document leaves out is the one of whoever the app was first made for, and goes on being theirs. A home with no
    // document yet is somebody's who has not said what friends at the Lounge call them.
    if stored.is_none() {
        read.value.lounge.nick = String::new();
    }
    Ok(read)
}

/// `saveNeue`, over settings read whole only.
///
/// # Errors
///
/// SQLite fails, the stored settings were not read whole, or a float is not finite.
pub fn save_neue_ui(connection: &Connection, preferences: &NeuePreferences) -> Result<(), SaveError> {
    save_over::<NeuePreferences>(
        connection,
        documents::NEUE_UI,
        |text| documents::neue_ui(Some(text)).readable,
        &PREFERENCES,
        documents::neue_ui_text(preferences),
    )
}

/// `loadWebs`.
///
/// # Errors
///
/// SQLite fails.
pub fn webs(connection: &Connection) -> rusqlite::Result<Read<WebLibrary>> {
    Ok(documents::webs(get(connection, documents::WEBS)?.as_deref()))
}

/// `saveWebs`, over a library read whole only.
///
/// # Errors
///
/// SQLite fails, the stored library was not read whole, or a float is not finite.
pub fn save_webs(connection: &Connection, library: &WebLibrary) -> Result<(), SaveError> {
    save_over::<WebLibrary>(
        connection,
        documents::WEBS,
        |text| documents::webs(Some(text)).readable,
        &PREFERENCES,
        documents::webs_text(library),
    )
}

/// `loadPrep`.
///
/// # Errors
///
/// SQLite fails.
pub fn prep(connection: &Connection) -> rusqlite::Result<Read<PrepDoc>> {
    Ok(documents::prep(get(connection, documents::PREP)?.as_deref()))
}

/// `savePrep`, over a document read whole only.
///
/// # Errors
///
/// SQLite fails, the stored document was not read whole, or a float is not finite.
pub fn save_prep(connection: &Connection, doc: &PrepDoc) -> Result<(), SaveError> {
    let config = Config {
        ignore_unknown_keys: true,
        is_lenient: true,
        coerce_input_values: true,
        encode_defaults: true,
        ..Config::DEFAULT
    };
    save_over::<PrepDoc>(
        connection,
        documents::PREP,
        |text| documents::prep(Some(text)).readable,
        &config,
        documents::prep_text(doc),
    )
}

/// `CardRepository.record`.
///
/// # Errors
///
/// SQLite fails.
pub fn pool_record(connection: &Connection) -> rusqlite::Result<Option<PoolRecord>> {
    Ok(documents::pool_record(get(connection, documents::POOL)?.as_deref()))
}

/// `CardRepository.keep`: written whatever was there, as Kotlin writes it. It is a note about a cache, not kai's work:
/// a record this build cannot read only costs a newer build one more fetch of the pool, where refusing it would cost
/// this one a fetch at every launch.
///
/// # Errors
///
/// SQLite fails, or a float is not finite.
pub fn save_pool_record(connection: &Connection, record: &PoolRecord) -> Result<(), SaveError> {
    upsert(connection, documents::POOL, &documents::pool_record_text(record).map_err(SaveError::Encoding)?)?;
    Ok(())
}

/// `load`: the classic settings, of which Neue uses two.
///
/// # Errors
///
/// SQLite fails.
pub fn classic_ui(connection: &Connection) -> rusqlite::Result<Read<UiPreferences>> {
    Ok(documents::classic_ui(get(connection, documents::CLASSIC_UI)?.as_deref()))
}

/// The two choices Neue keeps in the classic settings, written into them key by key, over settings that read only: what this build does
/// not know stays there by itself, such as the `cardBack` that the tablet app of v1.2.12 to v1.2.42 kept. A new row is the defaults with
/// the two set.
///
/// # Errors
///
/// SQLite fails, or the stored settings do not read.
pub fn save_classic_choices(connection: &Connection, format: Format, search_effects: bool) -> Result<(), SaveError> {
    let text = if let Some(stored) = get(connection, documents::CLASSIC_UI)? {
        if !documents::classic_ui(Some(&stored)).readable {
            return Err(SaveError::Unreadable);
        }
        let Ok(Element::Object(mut object)) = json::parse_strict(&stored) else {
            return Err(SaveError::Unreadable);
        };
        object.put("format", Element::string(format.serial_name()));
        object.put("searchEffects", Element::literal(if search_effects { "true" } else { "false" }));
        json::write(&Element::Object(object)).map_err(|e| SaveError::Encoding(Failure::new(e.to_string())))?
    } else {
        let ui = UiPreferences { format, search_effects, ..documents::classic_ui(None).value };
        kotlinx::encode(&ui, &PREFERENCES).map_err(SaveError::Encoding)?
    };
    upsert(connection, documents::CLASSIC_UI, &text)?;
    Ok(())
}

/// The classic settings replaced by `text`, as a restore replaces them (Kotlin's `layout.update`), over settings that read
/// only. A key of theirs that this build does not know and `text` does not say goes over into it.
///
/// # Errors
///
/// SQLite fails, or the stored settings do not read.
pub fn replace_classic_ui(connection: &Connection, text: &str) -> Result<(), SaveError> {
    let mut text = text.to_string();
    if let Some(stored) = get(connection, documents::CLASSIC_UI)? {
        let read = documents::classic_ui(Some(&stored));
        if !read.readable {
            return Err(SaveError::Unreadable);
        }
        let known = kotlinx::encode(&read.value, &PREFERENCES).map_err(SaveError::Encoding)?;
        let parsed = (json::parse_strict(&stored), json::parse_strict(&known), json::parse_strict(&text));
        if let (Ok(Element::Object(stored)), Ok(Element::Object(known)), Ok(Element::Object(mut next))) = parsed {
            let unknown: Vec<_> =
                stored.entries().filter(|(key, _)| known.get(key).is_none() && next.get(key).is_none()).collect();
            if !unknown.is_empty() {
                for (key, value) in unknown {
                    next.put(key, value.clone());
                }
                text = json::write(&Element::Object(next))
                    .map_err(|e| SaveError::Encoding(Failure::new(e.to_string())))?;
            }
        }
    }
    upsert(connection, documents::CLASSIC_UI, &text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_says_the_same_is_not_written_again() {
        let connection = database();
        let writes = |value: &str| {
            let before = connection.total_changes();
            upsert(&connection, "made.up", value).expect("written");
            (connection.total_changes() - before, get(&connection, "made.up").expect("read"))
        };
        assert_eq!(writes("one"), (1, Some("one".to_string())));
        assert_eq!(writes("one"), (0, Some("one".to_string())));
        assert_eq!(writes("two").1, Some("two".to_string()));
        assert_eq!(writes("").1, Some(String::new()));
    }

    fn database() -> Connection {
        let mut connection = Connection::open_in_memory().expect("an in-memory database");
        crate::schema::bring_up(&mut connection).expect("the schema");
        connection
    }

    #[test]
    fn settings_saved_read_back_as_they_were() {
        let connection = database();
        assert!(get(&connection, documents::NEUE_UI).expect("asked").is_none());
        let mut preferences = neue_ui(&connection).expect("read").value;
        preferences.scale = 1.25;
        preferences.ai.name = String::from("Made-up");
        save_neue_ui(&connection, &preferences).expect("saved");
        let read = neue_ui(&connection).expect("read");
        assert!(read.readable);
        assert_eq!(read.value, preferences);
        save_neue_ui(&connection, &read.value).expect("saved again over what it read");
    }

    #[test]
    fn settings_that_do_not_read_are_never_saved_over() {
        let connection = database();
        upsert(&connection, documents::NEUE_UI, r#"{"scale":"big"}"#).expect("a row");
        let read = neue_ui(&connection).expect("read");
        assert!(!read.readable);
        assert!(matches!(save_neue_ui(&connection, &read.value), Err(SaveError::Unreadable)));
        assert_eq!(get(&connection, documents::NEUE_UI).expect("asked").as_deref(), Some(r#"{"scale":"big"}"#));
    }

    #[test]
    fn settings_a_newer_build_wrote_are_never_saved_without_its_keys() {
        let connection = database();
        let newer = r#"{"scale":1.5,"aSettingFromLater":true}"#;
        upsert(&connection, documents::NEUE_UI, newer).expect("a row");
        let read = neue_ui(&connection).expect("read");
        assert!(read.readable, "read, its unknown key left out, as Kotlin reads it");
        assert!((read.value.scale - 1.5).abs() < f32::EPSILON);
        assert!(matches!(save_neue_ui(&connection, &read.value), Err(SaveError::Unknown)));
        assert_eq!(get(&connection, documents::NEUE_UI).expect("asked").as_deref(), Some(newer));
    }

    #[test]
    fn a_row_the_port_does_not_type_is_kept_as_it_is() {
        let connection = database();
        upsert(&connection, "deckbuilder.ui", r#"{"classic":true}"#).expect("a row");
        save_webs(&connection, &webs(&connection).expect("read").value).expect("saved");
        save_prep(&connection, &prep(&connection).expect("read").value).expect("saved");
        assert_eq!(keys(&connection).expect("keys"), ["deckbuilder.ui", "neue.prep", "neue.webs"]);
        assert_eq!(get(&connection, "deckbuilder.ui").expect("asked").as_deref(), Some(r#"{"classic":true}"#));
    }

    /// What a backup and a copy hold as it is stored: each document this build cannot read whole, and each it does not write itself.
    #[test]
    fn what_is_kept_as_it_is_is_said_of_each_document() {
        let prep = r#"{"active":"e1","games":[],"events":[]}"#;
        for (key, good, bad) in [
            (documents::NEUE_UI, r#"{"scale":1.25}"#, r#"{"scale":"big"}"#),
            (documents::WEBS, r#"{"webs":[]}"#, r#"{"webs":"none"}"#),
            (documents::PREP, prep, r#"{"events":"cut o"#),
        ] {
            assert_eq!(kept_as_it_is(key, good), None, "{key}");
            assert_eq!(kept_as_it_is(key, bad), Some("it does not read"), "{key}");
            let newer = good.replacen('{', r#"{"fromLater":1,"#, 1);
            assert_eq!(kept_as_it_is(key, &newer), Some("it holds keys this build does not know"), "{key}");
        }
        // Prep is read more freely than the rest, and what it reads it may write again.
        assert_eq!(kept_as_it_is(documents::PREP, "{active:e1,games:null}"), None);
        assert_eq!(kept_as_it_is(documents::POOL, r#"{"bytes":5}"#), None);
        assert!(kept_as_it_is(documents::POOL, "cut o").is_some());
        assert!(kept_as_it_is(documents::CLASSIC_UI, "{}").is_some() && kept_as_it_is("made.up", "{}").is_some());
        let connection = database();
        upsert(&connection, documents::PREP, "{active:e1,games:null}").expect("a row");
        save_prep(&connection, &prep_of(&connection)).expect("saved over what it read");
        assert_eq!(prep_of(&connection).active.as_deref(), Some("e1"));
        for (key, text) in [(documents::WEBS, r#"{"webs":"none"}"#), (documents::PREP, r#"{"events":"cut o"#)] {
            upsert(&connection, key, text).expect("a row");
            let saved = match key {
                documents::WEBS => save_webs(&connection, &WebLibrary { webs: Vec::new() }),
                _ => save_prep(&connection, &prep_of(&connection)),
            };
            assert!(matches!(saved, Err(SaveError::Unreadable)), "{key}");
            assert_eq!(get(&connection, key).expect("asked").as_deref(), Some(text));
        }
    }

    fn prep_of(connection: &Connection) -> PrepDoc {
        prep(connection).expect("read").value
    }

    #[test]
    fn the_classic_settings_are_replaced_only_over_what_reads() {
        let connection = database();
        let backed = r#"{"format":"OCG"}"#;
        let here = r#"{"format":"MD"}"#;
        upsert(&connection, documents::CLASSIC_UI, here).expect("a row");
        let why = replace_classic_ui(&connection, backed).expect_err("it stays");
        assert_eq!(
            (format!("{why:?}"), get(&connection, documents::CLASSIC_UI)),
            ("Unreadable".into(), Ok(Some(here.into())))
        );
        // A key of a later version's is no reason to refuse, and is not lost.
        let later = [
            (r#"{"format":"TCG"}"#, backed),
            (r#"{"format":"TCG","fromLater":1}"#, r#"{"format":"OCG","fromLater":1}"#),
        ];
        for (here, after) in later {
            upsert(&connection, documents::CLASSIC_UI, here).expect("a row");
            replace_classic_ui(&connection, backed).expect("replaced");
            assert_eq!(get(&connection, documents::CLASSIC_UI).expect("asked").as_deref(), Some(after));
        }
    }

    #[test]
    fn the_classic_choices_are_written_key_by_key() {
        let connection = database();
        for search_effects in [true, false] {
            connection.execute("DELETE FROM preferenceEntity", []).expect("none");
            save_classic_choices(&connection, Format::Ocg, search_effects).expect("a new row");
            assert_eq!(classic_ui(&connection).expect("read").value.search_effects, search_effects);
            save_classic_choices(&connection, Format::Ocg, !search_effects).expect("over it");
            assert_eq!(classic_ui(&connection).expect("read").value.search_effects, !search_effects);
        }
        connection.execute("DELETE FROM preferenceEntity", []).expect("none");
        save_classic_choices(&connection, Format::Ocg, false).expect("a new row");
        let read = classic_ui(&connection).expect("read");
        assert_eq!((read.value.format, read.value.search_effects), (Format::Ocg, false));
        upsert(&connection, documents::CLASSIC_UI, r#"{"searchColumns":7,"format":"OCG"}"#).expect("a row");
        save_classic_choices(&connection, Format::Tcg, true).expect("written over what it read");
        assert_eq!(
            get(&connection, documents::CLASSIC_UI).expect("asked").as_deref(),
            Some(r#"{"searchColumns":7,"format":"TCG","searchEffects":true}"#),
            "the rest left as it was"
        );
        upsert(&connection, documents::CLASSIC_UI, OF_AUGUST).expect("a row");
        save_classic_choices(&connection, Format::Tcg, true).expect("written beside it");
        assert_eq!(
            get(&connection, documents::CLASSIC_UI).expect("asked").as_deref(),
            Some(r#"{"themeMode":"SYSTEM","cardBack":"OVAL","format":"TCG","searchEffects":true}"#)
        );
        upsert(&connection, documents::CLASSIC_UI, r#"{"format":"MD"}"#).expect("a row");
        assert!(matches!(save_classic_choices(&connection, Format::Tcg, true), Err(SaveError::Unreadable)));
        assert_eq!(get(&connection, documents::CLASSIC_UI).expect("asked").as_deref(), Some(r#"{"format":"MD"}"#));
    }

    /// As the tablet app of August kept it, with a key that no later version has.
    const OF_AUGUST: &str = r#"{"themeMode":"SYSTEM","cardBack":"OVAL","format":"OCG"}"#;

    #[test]
    fn the_classic_settings_are_replaced_and_keep_a_key_no_later_version_has() {
        let connection = database();
        let replaced = |stored: &str, text: &str| {
            upsert(&connection, documents::CLASSIC_UI, stored).expect("a row");
            let said = replace_classic_ui(&connection, text).map_err(|why| format!("{why:?}"));
            (said, get(&connection, documents::CLASSIC_UI).expect("asked").expect("a row"))
        };
        let restored = r#"{"format":"TCG","searchColumns":7}"#;
        // The key goes over, and `themeMode`, which this version knows, is as the backup has it.
        let beside = r#"{"format":"TCG","searchColumns":7,"cardBack":"OVAL"}"#;
        assert_eq!(replaced(OF_AUGUST, restored), (Ok(()), beside.to_string()));
        // A backup that says the key itself is what comes back, and one over a row with none is written as it is.
        let says = r#"{"format":"TCG","cardBack":"PLAIN"}"#;
        assert_eq!(replaced(OF_AUGUST, says), (Ok(()), says.to_string()));
        assert_eq!(replaced(r#"{"format":"OCG"}"#, restored), (Ok(()), restored.to_string()));
        let unread = r#"{"format":"MD","cardBack":"OVAL"}"#;
        assert_eq!(replaced(unread, restored), (Err("Unreadable".to_string()), unread.to_string()));
    }

    #[test]
    fn the_pool_record_is_written_over_one_it_cannot_read() {
        let connection = database();
        upsert(&connection, documents::POOL, r#"{"version":"made-up","fromLater":1}"#).expect("a row");
        let record = PoolRecord { version: Some(String::from("made-up 2")), bytes: 5, misc: true };
        save_pool_record(&connection, &record).expect("written all the same");
        assert_eq!(pool_record(&connection).expect("read"), Some(record));
    }

    #[test]
    fn the_pool_record_is_written_without_its_defaults() {
        let connection = database();
        let record = PoolRecord { version: Some(String::from("made-up")), bytes: 0, misc: false };
        save_pool_record(&connection, &record).expect("saved");
        assert_eq!(get(&connection, documents::POOL).expect("asked").as_deref(), Some(r#"{"version":"made-up"}"#));
        assert_eq!(pool_record(&connection).expect("read"), Some(record));
    }
}
