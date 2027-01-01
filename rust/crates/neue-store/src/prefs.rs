//! `Preference.sq`: the app's settings, one JSON document a row by key, and each document the port reads typed.
//!
//! The rows are the Kotlin app's: `neue.ui`, `neue.webs`, `neue.prep`, `card.pool`, and `deckbuilder.ui`, the classic
//! tablet's, of which Neue reads and writes only the format played and whether search reads the cards' text. Those two
//! are written into it key by key; the rest of it is never written, nor is a row the port does not know.
//!
//! Kotlin answers a document that does not read with its defaults and saves those over it; and it reads a document a newer build
//! wrote by leaving out the keys it does not know, then saves it without them. This app does neither: a save over one that does not
//! read is refused ([`SaveError::Unreadable`]; the pool's record, a note about a cache, apart), and one over a newer build's leaves in
//! it what this build does not know ([`with_unknown`], B1531). Refused too, no setting changed here was kept, and the first that
//! another device changed ended every sync.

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

/// Writes `document` over the row `key`, only when what is there reads: with what of that this build does not know in it still.
/// `written` is a document as this build writes it.
fn save_over<T: Typed>(
    connection: &Connection,
    key: &str,
    read: impl Fn(&str) -> Read<T>,
    config: &Config,
    written: impl Fn(&T) -> Result<String, Failure>,
    document: &T,
) -> Result<(), SaveError> {
    let text = match get(connection, key)? {
        Some(stored) => over(&stored, read, config, written, document)?,
        None => written(document).map_err(SaveError::Encoding)?,
    };
    upsert(connection, key, &text)?;
    Ok(())
}

/// The text [`save_over`] writes over `stored`.
fn over<T: Typed>(
    stored: &str,
    read: impl Fn(&str) -> Read<T>,
    config: &Config,
    written: impl Fn(&T) -> Result<String, Failure>,
    document: &T,
) -> Result<String, SaveError> {
    let Read { value, readable } = read(stored);
    if !readable {
        return Err(SaveError::Unreadable);
    }
    let text = written(document).map_err(SaveError::Encoding)?;
    if whole::<T>(stored, config) {
        return Ok(text);
    }
    with_unknown(stored, &written(&value).map_err(SaveError::Encoding)?, &text)
}

/// What [`save_neue_ui`] would make of a row that holds `stored`, for a backup of what the disk did not take.
pub(crate) fn neue_ui_over(stored: &str, preferences: &NeuePreferences) -> Result<String, SaveError> {
    over(stored, |text| documents::neue_ui(Some(text)), &PREFERENCES, documents::neue_ui_text, preferences)
}

/// The same of [`save_webs`].
pub(crate) fn webs_over(stored: &str, library: &WebLibrary) -> Result<String, SaveError> {
    over(stored, |text| documents::webs(Some(text)), &PREFERENCES, documents::webs_text, library)
}

/// The same of [`save_prep`].
pub(crate) fn prep_over(stored: &str, doc: &PrepDoc) -> Result<String, SaveError> {
    over(stored, |text| documents::prep(Some(text)), &PREP, documents::prep_text, doc)
}

/// `next`, and in it what the `stored` document holds that this build does not know: what is not in `made`, which is all that this
/// build makes of the stored one.
fn with_unknown(stored: &str, made: &str, next: &str) -> Result<String, SaveError> {
    let tree = |text: &str| json::parse(text).map_err(|_| SaveError::Unreadable);
    // As it is written: each number of a newer build's by its own digits.
    Ok(json::to_text(&keeping(&tree(stored)?, &tree(made)?, tree(next)?)))
}

/// [`with_unknown`] of one value: an object's by its keys, and a list's by what each thing in it is. What was not changed here stands
/// as it did, whatever this build made of it.
fn keeping(stored: &Element, made: &Element, next: Element) -> Element {
    if next == *made {
        return stored.clone();
    }
    match (stored, made, next) {
        (Element::Object(stored), Element::Object(made), Element::Object(mut next)) => {
            for (key, there) in stored.entries() {
                let value = match (made.get(key), next.get(key)) {
                    (Some(made), Some(now)) => keeping(there, made, now.clone()),
                    // One that says nothing may be this build's own, which another of its writers leaves out.
                    (None, None) if !matches!(there, Element::Null) => there.clone(),
                    _ => continue,
                };
                next.put(key, value);
            }
            Element::Object(next)
        }
        // This build makes one thing of each in the list, in their order.
        (Element::Array(stored), Element::Array(made), Element::Array(next)) if stored.len() == made.len() => {
            let id = |of: &Element| of.as_object().and_then(|o| o.get("id").or_else(|| o.get("deckId"))).cloned();
            let was = |one: &Element| match id(one) {
                Some(id_now) => made.iter().position(|m| id(m).as_ref() == Some(&id_now)),
                None => made.iter().position(|m| m == one),
            };
            let one = |one: Element| match was(&one) {
                Some(at) => keeping(&stored[at], &made[at], one),
                None => one,
            };
            Element::Array(next.into_iter().map(one).collect())
        }
        (_, _, next) => next,
    }
}

/// Whether the row `key` is a document of this app's that does not read here, over which nothing is saved.
#[must_use]
pub fn does_not_read(key: &str, text: &str) -> bool {
    kept_as_it_is(key, text) == Some(UNREAD)
}

const UNREAD: &str = "it does not read";

/// Why a copy of the row `key` holding `text` is made of the text as it is stored and not of what this build reads of it, or none when
/// that is all of it.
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
        documents::POOL => return documents::pool_record(Some(text)).is_none().then_some(UNREAD),
        documents::CLASSIC_UI => return Some("the preview writes only the format and the effect search into it"),
        _ => return Some("this build does not know it"),
    };
    if !readable {
        Some(UNREAD)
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

/// Prep's, but not coerced: a value that is read as the default, since this build has none of its kind, is one it does not know.
const PREP: Config = Config { ignore_unknown_keys: true, is_lenient: true, encode_defaults: true, ..Config::DEFAULT };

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

/// `saveNeue`, over settings that read only, what a newer build put in them kept.
///
/// # Errors
///
/// SQLite fails, the stored settings do not read, or a float is not finite.
pub fn save_neue_ui(connection: &Connection, preferences: &NeuePreferences) -> Result<(), SaveError> {
    save_over::<NeuePreferences>(
        connection,
        documents::NEUE_UI,
        |text| documents::neue_ui(Some(text)),
        &PREFERENCES,
        documents::neue_ui_text,
        preferences,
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

/// `saveWebs`, as [`save_neue_ui`].
///
/// # Errors
///
/// SQLite fails, the stored library does not read, or a float is not finite.
pub fn save_webs(connection: &Connection, library: &WebLibrary) -> Result<(), SaveError> {
    save_over::<WebLibrary>(
        connection,
        documents::WEBS,
        |text| documents::webs(Some(text)),
        &PREFERENCES,
        documents::webs_text,
        library,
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

/// `savePrep`, as [`save_neue_ui`].
///
/// # Errors
///
/// SQLite fails, the stored document does not read, or a float is not finite.
pub fn save_prep(connection: &Connection, doc: &PrepDoc) -> Result<(), SaveError> {
    save_over::<PrepDoc>(
        connection,
        documents::PREP,
        |text| documents::prep(Some(text)),
        &PREP,
        documents::prep_text,
        doc,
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
    let stored = get(connection, documents::CLASSIC_UI)?;
    upsert(connection, documents::CLASSIC_UI, &classic_over(stored.as_deref(), format, search_effects)?)?;
    Ok(())
}

/// What [`save_classic_choices`] writes over `stored`, or where there is no row.
pub(crate) fn classic_over(stored: Option<&str>, format: Format, search_effects: bool) -> Result<String, SaveError> {
    let Some(stored) = stored else {
        let ui = UiPreferences { format, search_effects, ..documents::classic_ui(None).value };
        return kotlinx::encode(&ui, &PREFERENCES).map_err(SaveError::Encoding);
    };
    if !documents::classic_ui(Some(stored)).readable {
        return Err(SaveError::Unreadable);
    }
    let Ok(Element::Object(mut object)) = json::parse_strict(stored) else {
        return Err(SaveError::Unreadable);
    };
    object.put("format", Element::string(format.serial_name()));
    object.put("searchEffects", Element::literal(if search_effects { "true" } else { "false" }));
    json::write(&Element::Object(object)).map_err(|e| SaveError::Encoding(Failure::new(e.to_string())))
}

/// The classic settings replaced whole by `text`, as a restore replaces them (Kotlin's `layout.update`), over settings
/// that read only, what a newer build put in them kept.
///
/// # Errors
///
/// SQLite fails, or the stored settings do not read.
pub fn replace_classic_ui(connection: &Connection, text: &str) -> Result<(), SaveError> {
    let mut text = text.to_string();
    if let Some(stored) = get(connection, documents::CLASSIC_UI)? {
        let Read { value, readable } = documents::classic_ui(Some(&stored));
        if !readable {
            return Err(SaveError::Unreadable);
        }
        if !whole::<UiPreferences>(&stored, &PREFERENCES) {
            let made = kotlinx::encode(&value, &PREFERENCES).map_err(SaveError::Encoding)?;
            text = with_unknown(&stored, &made, &text)?;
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
    fn settings_a_newer_build_wrote_are_saved_with_its_keys_in_them() {
        let connection = database();
        let newer = r#"{"scale":1.5,"aSettingFromLater":true}"#;
        upsert(&connection, documents::NEUE_UI, newer).expect("a row");
        let read = neue_ui(&connection).expect("read");
        assert!(read.readable, "read, its unknown key left out, as Kotlin reads it");
        assert!((read.value.scale - 1.5).abs() < f32::EPSILON);
        let mut next = read.value;
        next.scale = 1.25;
        save_neue_ui(&connection, &next).expect("saved");
        let text = get(&connection, documents::NEUE_UI).expect("asked").expect("there");
        assert!(text.contains(r#""aSettingFromLater":true"#), "{text}");
        assert_eq!(neue_ui(&connection).expect("read").value, next, "and what was changed is there");
        // What this build knows and was cleared or taken out since is no newer build's, and is gone.
        next.default_deck_id = Some("d1".into());
        next.covers.0.push(("d1".into(), vec![1]));
        save_neue_ui(&connection, &next).expect("saved");
        next.default_deck_id = None;
        next.covers.0.clear();
        save_neue_ui(&connection, &next).expect("saved");
        assert_eq!(neue_ui(&connection).expect("read").value, next);
    }

    /// What a newer build may have kept: a key of its own at the top, in a nested object and in one of a list, and a value of a kind this
    /// build has none of. The first three come back equal, and the last is left; a key put back to its default is written so.
    #[test]
    fn what_a_newer_build_kept_comes_back_equal_wherever_it_stands() {
        let connection = database();
        let later = r#"{"a":[1,{"b":null}],"c":"\u00e9 1.50","d":1.50}"#;
        let newer = format!(
            r#"{{"scale":1.5,"later":{later},"cardLists":[{{"id":"l1","name":"Moss","cards":[1],"later":{later}}}],
            "ai":{{"name":"Kiri","later":{later},"sleep":{{"minutes":7,"later":{later}}}}}}}"#
        );
        let kept = json::parse(later).expect("words");
        let at = |tree: &Element, path: &[&str]| -> Option<Element> {
            let step = |of: Option<Element>, key: &&str| match of? {
                Element::Object(o) => o.get(key).cloned(),
                Element::Array(all) => all.get(key.parse::<usize>().ok()?).cloned(),
                _ => None,
            };
            path.iter().fold(Some(tree.clone()), step)
        };
        upsert(&connection, documents::NEUE_UI, &newer).expect("a row");
        let mut next = neue_ui(&connection).expect("read").value;
        let defaults = documents::neue_ui(None).value;
        (next.scale, next.ai.sleep.minutes) = (defaults.scale, defaults.ai.sleep.minutes);
        next.card_lists[0].name = "Reed".into();
        next.zen_labels = !next.zen_labels;
        // Twice: what is kept once is kept from then on.
        for _ in 0..2 {
            save_neue_ui(&connection, &next).expect("saved");
            let text = get(&connection, documents::NEUE_UI).expect("asked").expect("there");
            let tree = json::parse(&text).expect("words");
            let all: [&[&str]; 4] =
                [&["later"], &["cardLists", "0", "later"], &["ai", "later"], &["ai", "sleep", "later"]];
            for path in all {
                assert_eq!(at(&tree, path).as_ref(), Some(&kept), "{path:?}: {text}");
            }
            // An app that passes over what it does not know, as Kotlin's does, reads what this one was told, and no more.
            let read = documents::neue_ui(Some(&text));
            assert_eq!((read.readable, &read.value), (true, &next));
            assert_eq!((next.scale, read.value.scale), (defaults.scale, defaults.scale), "and not as it was");
        }
        // Prep is read more freely: what reads as the default since it is of no kind known here.
        let newer = r#"{"active":"e1","games":"in a form of its own","events":[{"id":"e1","name":"Lake","date":"2027-01-09"}]}"#;
        let odd =
            r#"{"active":"e1","games":null,"events":[{"id":"e1","name":"Lake","date":"2027-01-09","tier":null}]}"#;
        upsert(&connection, documents::PREP, newer).expect("a row");
        assert!(matches!(save_prep(&connection, &prep_of(&connection)), Err(SaveError::Unreadable)));
        assert_eq!(get(&connection, documents::PREP).expect("asked").as_deref(), Some(newer));
        upsert(&connection, documents::PREP, odd).expect("a row");
        let mut next = prep_of(&connection);
        next.events[0].name = "Pond".into();
        save_prep(&connection, &next).expect("saved");
        let text = get(&connection, documents::PREP).expect("asked").expect("there");
        assert!(text.contains(r#""tier":null"#) && text.contains("Pond"), "{text}");
        assert_eq!(prep_of(&connection), next);
    }

    /// B1531, at any depth: in the webs' own things, by what each is, and never one that was taken out.
    #[test]
    fn what_a_newer_build_says_of_a_web_stays_with_that_web() {
        let connection = database();
        let newer = r#"{"webs":[{"id":"w1","name":"Lake","entries":[{"deckId":"d1","later":{"a":1}}]},
            {"id":"w2","name":"Moss","later":2,"entries":[]},{"id":"w3","name":"Reed","later":3,"entries":[]}]}"#;
        upsert(&connection, documents::WEBS, newer).expect("a row");
        let mut library = webs(&connection).expect("read").value;
        library.webs.remove(1);
        library.webs[0].name = "Pond".into();
        library.webs.reverse();
        save_webs(&connection, &library).expect("saved");
        assert_eq!(webs(&connection).expect("read").value, library);
        let text = get(&connection, documents::WEBS).expect("asked").expect("there");
        let tree = json::parse(&text).expect("words");
        let of = |at: usize| match tree.as_object().and_then(|o| o.get("webs")) {
            Some(Element::Array(webs)) => webs[at].as_object().cloned().expect("a web"),
            _ => panic!("{text}"),
        };
        assert_eq!(of(0).get("later").and_then(Element::content), Some("3"));
        assert!(of(1).get("later").is_none() && text.contains(r#""later":{"a":1}"#), "{text}");
        assert!(!text.contains("Moss"), "{text}");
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
        assert!(matches!(replace_classic_ui(&connection, backed), Err(SaveError::Unreadable)));
        assert_eq!(get(&connection, documents::CLASSIC_UI).expect("asked").as_deref(), Some(here));
        upsert(&connection, documents::CLASSIC_UI, r#"{"format":"TCG","fromLater":1}"#).expect("a row");
        replace_classic_ui(&connection, backed).expect("replaced");
        let kept = r#"{"format":"OCG","fromLater":1}"#;
        assert_eq!(get(&connection, documents::CLASSIC_UI).expect("asked").as_deref(), Some(kept));
        upsert(&connection, documents::CLASSIC_UI, r#"{"format":"TCG"}"#).expect("a row");
        replace_classic_ui(&connection, backed).expect("replaced");
        assert_eq!(get(&connection, documents::CLASSIC_UI).expect("asked").as_deref(), Some(backed));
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
