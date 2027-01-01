//! `CardRepository.sync` and `check`: when the pool is fetched again, and what is kept beside it.
//!
//! The decisions are Kotlin's, step for step; what is asked of the network is a [`PoolSource`], so this crate never
//! reaches a network package (the dependency gate refuses it) and the rules are tested with a source made up here.
//! A failure is reported, never thrown, and never clears the pool: an outdated pool beats no pool at a tournament
//! table.

pub use neue_core::data::pool_sync::PoolCheck;
use neue_core::data::pool_sync::{self, PoolProgress, PoolVersion};
use neue_core::model::card::Card;
use neue_core::stored::generated::PoolRecord;
use rusqlite::Connection;

use crate::{cards, prefs};

/// Where a pool comes from: YGOPRODeck through `neue-net` in the app, a made-up one in the tests.
pub trait PoolSource {
    /// `checkVersion`: the version the database is at, and when it last changed.
    ///
    /// # Errors
    ///
    /// The source did not answer, or its answer did not read; said in words.
    fn version(&self) -> Result<PoolVersion, String>;

    /// `fetchAllCards`: every card, with the bytes received as they arrive.
    ///
    /// # Errors
    ///
    /// As [`PoolSource::version`].
    fn cards(&self, on_bytes: &mut dyn FnMut(i64)) -> Result<Vec<Card>, String>;
}

/// `SyncResult`: what an update came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncResult {
    /// The pool was young enough to keep: how many cards it holds.
    UpToDate(i64),
    /// The pool was replaced: how many cards, and the version it was fetched at, if the source said.
    Updated {
        /// The cards now kept.
        cards: usize,
        /// The version asked for before the fetch.
        version: Option<String>,
    },
    /// The fetch failed, and the pool there is kept.
    Failed {
        /// Why, in words.
        why: String,
        /// The cards still kept.
        cards: i64,
        /// Whether the source answered at all: one that did is not asked again soon (`PoolAgain`).
        answered: bool,
    },
}

/// Why the pool could not be read or written here. A source's failure is not one: it is a [`SyncResult::Failed`].
#[derive(Debug)]
pub enum PoolError {
    /// SQLite failed.
    Sqlite(rusqlite::Error),
    /// The record beside the pool could not be written.
    Record(prefs::SaveError),
}

impl From<rusqlite::Error> for PoolError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl std::fmt::Display for PoolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sqlite(error) => write!(f, "the pool could not be kept: {error}"),
            Self::Record(error) => write!(f, "the pool's record could not be kept: {error:?}"),
        }
    }
}

impl std::error::Error for PoolError {}

/// `CardRepository.check`: whether the pool is current, asked of the source without fetching. A pool too old to have
/// its version written down is judged by its age, and a current one then adopts the version.
///
/// # Errors
///
/// SQLite fails.
pub fn check(connection: &Connection, source: &dyn PoolSource, now: i64) -> Result<PoolCheck, PoolError> {
    let (count, synced) = cards::status(connection)?;
    let Ok(remote) = source.version() else { return Ok(PoolCheck::Unreachable { cards: count, checked_at: now }) };
    let record = prefs::pool_record(connection)?;
    let misc = record.as_ref().is_some_and(|record| record.misc);
    let local = record.as_ref().and_then(|record| record.version.clone());
    if count != 0 && misc && pool_sync::is_current(local.as_deref(), synced, &remote) {
        if local.is_none() {
            let (bytes, misc) = record.map_or((0, false), |record| (record.bytes, record.misc));
            let kept = PoolRecord { version: Some(remote.database.clone()), bytes, misc };
            prefs::save_pool_record(connection, &kept).map_err(PoolError::Record)?;
        }
        Ok(PoolCheck::Current { version: local.or(Some(remote.database)), cards: count, checked_at: now })
    } else {
        // Without release data its version vouches for nothing.
        Ok(PoolCheck::Behind { local: local.filter(|_| misc), remote: remote.database, cards: count, checked_at: now })
    }
}

/// More than this is no page of a hotel's network in the source's place.
const A_PAGE: i64 = 200_000;

/// How far another device's clock may run on, or this one be put right.
const AN_HOUR_MS: i64 = 60 * 60 * 1000;

/// How many cards make a pool that an answer is held against: the game has had more for twenty years.
const WHOLE: i64 = 1_000;

/// `CardRepository.sync`: the pool fetched again unless it is younger than `max_age_ms` (or `force`), whole or not at
/// all, with the record beside it. A pool stored without release data is fetched again whatever its age.
///
/// # Errors
///
/// SQLite fails, or the record cannot be written. A source's failure, or an answer of no cards, is a
/// [`SyncResult::Failed`], and the pool there is kept.
pub fn sync(
    connection: &mut Connection,
    source: &dyn PoolSource,
    now: i64,
    force: bool,
    max_age_ms: i64,
    on_progress: &mut dyn FnMut(PoolProgress),
) -> Result<SyncResult, PoolError> {
    let (count, synced) = cards::status(connection)?;
    // A pool stored without release data is fetched again once, whatever its age. One fetched in a time still to come, while the clock
    // stood ahead, is not young (B1307); where the clock was put right by a little it is.
    let young = synced.is_some_and(|synced| (-AN_HOUR_MS..max_age_ms).contains(&now.wrapping_sub(synced)));
    if !force && count != 0 && young && prefs::pool_record(connection)?.is_some_and(|record| record.misc) {
        return Ok(SyncResult::UpToDate(count));
    }

    // The version first, so what is written down is never newer than what was fetched.
    on_progress(PoolProgress::Asking);
    let version = source.version().ok().map(|version| version.database);
    let record = prefs::pool_record(connection)?;
    let expected = pool_sync::expected(record.as_ref(), i32::try_from(count).unwrap_or(i32::MAX));
    let mut received = 0;
    let fetched = source.cards(&mut |bytes| {
        received = bytes;
        on_progress(PoolProgress::Downloading { bytes, expected });
    });
    let cards = match fetched {
        Ok(cards) => cards,
        Err(why) => {
            let answered = version.is_some() || received > A_PAGE;
            return Ok(SyncResult::Failed { why, cards: count, answered });
        }
    };
    on_progress(PoolProgress::Reading);
    if cards.is_empty() {
        let why = String::from("The card database returned no cards.");
        return Ok(SyncResult::Failed { why, cards: count, answered: true });
    }
    // Cards are added to the game and seldom taken out: an answer with fewer than half of those here is a part of it, and decks would lose the
    // names and the pictures of the rest.
    let sent = i64::try_from(cards.len()).unwrap_or(i64::MAX);
    if count >= WHOLE && sent < count / 2 {
        let why = format!("The card database returned {sent} cards, where there were {count}.");
        return Ok(SyncResult::Failed { why, cards: count, answered: true });
    }

    let total = i32::try_from(cards.len()).unwrap_or(i32::MAX);
    cards::replace_all_reporting(connection, &cards, now, &mut |done| {
        on_progress(PoolProgress::Saving { done: i32::try_from(done).unwrap_or(i32::MAX), total });
    })?;
    let bytes = if received > 0 { received } else { record.map_or(0, |record| record.bytes) };
    prefs::save_pool_record(connection, &PoolRecord { version: version.clone(), bytes, misc: true })
        .map_err(PoolError::Record)?;
    Ok(SyncResult::Updated { cards: cards.len(), version })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use neue_core::model::card::CardId;

    use super::*;

    const DAY: i64 = 24 * 60 * 60 * 1000;

    /// A source made up here: what it answers, and how often it was asked for the cards.
    struct MadeUp {
        version: Result<PoolVersion, String>,
        cards: Result<Vec<Card>, String>,
        fetched: Cell<usize>,
    }

    impl MadeUp {
        fn new(database: &str, cards: usize) -> Self {
            let pool = (1..=cards).map(|id| card(i32::try_from(id).expect("small"))).collect();
            Self {
                version: Ok(PoolVersion { database: database.into(), updated: "2026-09-28 00:05:08".into() }),
                cards: Ok(pool),
                fetched: Cell::new(0),
            }
        }
    }

    impl PoolSource for MadeUp {
        fn version(&self) -> Result<PoolVersion, String> {
            self.version.clone()
        }

        fn cards(&self, on_bytes: &mut dyn FnMut(i64)) -> Result<Vec<Card>, String> {
            self.fetched.set(self.fetched.get() + 1);
            on_bytes(700);
            on_bytes(1_400);
            self.cards.clone()
        }
    }

    fn card(id: i32) -> Card {
        Card { id: CardId(id), name: format!("Made-up Card {id}"), ..Card::default() }
    }

    fn database() -> Connection {
        let mut connection = Connection::open_in_memory().expect("an in-memory database");
        crate::schema::bring_up(&mut connection).expect("the schema");
        connection
    }

    fn run(connection: &mut Connection, source: &MadeUp, now: i64, force: bool) -> (SyncResult, Vec<PoolProgress>) {
        let mut steps = Vec::new();
        let result = sync(connection, source, now, force, pool_sync::DEFAULT_MAX_AGE_MS, &mut |step| steps.push(step))
            .expect("kept");
        (result, steps)
    }

    #[test]
    fn a_first_fetch_keeps_the_pool_and_its_record() {
        let mut connection = database();
        let source = MadeUp::new("147.20", 1_201);
        let (result, steps) = run(&mut connection, &source, 10 * DAY, false);
        assert_eq!(result, SyncResult::Updated { cards: 1_201, version: Some("147.20".into()) });
        assert_eq!(cards::status(&connection).expect("status"), (1_201, Some(10 * DAY)));
        let record = prefs::pool_record(&connection).expect("read").expect("kept");
        assert_eq!(record, PoolRecord { version: Some("147.20".into()), bytes: 1_400, misc: true });
        let expected = pool_sync::FIRST_GUESS;
        assert_eq!(
            steps,
            [
                PoolProgress::Asking,
                PoolProgress::Downloading { bytes: 700, expected },
                PoolProgress::Downloading { bytes: 1_400, expected },
                PoolProgress::Reading,
                PoolProgress::Saving { done: 0, total: 1_201 },
                PoolProgress::Saving { done: 500, total: 1_201 },
                PoolProgress::Saving { done: 1_000, total: 1_201 },
                PoolProgress::Saving { done: 1_201, total: 1_201 },
            ]
        );
    }

    #[test]
    fn a_young_pool_is_kept_and_an_old_one_fetched() {
        let mut connection = database();
        let source = MadeUp::new("147.20", 3);
        run(&mut connection, &source, 10 * DAY, false);
        let young = 10 * DAY + pool_sync::DEFAULT_MAX_AGE_MS - 1;
        assert_eq!(run(&mut connection, &source, young, false), (SyncResult::UpToDate(3), Vec::new()));
        assert_eq!(source.fetched.get(), 1);
        assert!(matches!(run(&mut connection, &source, young, true).0, SyncResult::Updated { .. }), "forced");
        let old = young + 1 + pool_sync::DEFAULT_MAX_AGE_MS;
        assert!(matches!(run(&mut connection, &source, old, false).0, SyncResult::Updated { .. }));
        assert_eq!(source.fetched.get(), 3);
    }

    /// B1307: a pool fetched while the clock stood a year ahead was not fetched again for that year.
    #[test]
    fn a_pool_fetched_in_a_time_still_to_come_is_fetched_again() {
        let mut connection = database();
        let source = MadeUp::new("147.20", 3);
        run(&mut connection, &source, 1_365 * DAY, false);
        assert!(matches!(run(&mut connection, &source, 1_000 * DAY, false).0, SyncResult::Updated { .. }));
        assert_eq!(
            run(&mut connection, &source, 1_000 * DAY - 60_000, false).0,
            SyncResult::UpToDate(3),
            "a minute put right"
        );
    }

    #[test]
    fn a_pool_without_release_data_is_fetched_whatever_its_age() {
        let mut connection = database();
        cards::replace_all(&mut connection, &[card(1)], 10 * DAY).expect("saved");
        prefs::save_pool_record(&connection, &PoolRecord { version: Some("147.20".into()), bytes: 9, misc: false })
            .expect("saved");
        let source = MadeUp::new("147.20", 2);
        assert!(matches!(run(&mut connection, &source, 10 * DAY + 1, false).0, SyncResult::Updated { cards: 2, .. }));
    }

    #[test]
    fn a_failure_or_an_empty_answer_keeps_the_pool_there() {
        let mut connection = database();
        let source = MadeUp::new("147.20", 2);
        run(&mut connection, &source, 10 * DAY, false);
        let failing = MadeUp { cards: Err("no signal".into()), ..MadeUp::new("147.21", 0) };
        let (result, steps) = run(&mut connection, &failing, 10 * DAY, true);
        assert_eq!(result, SyncResult::Failed { why: "no signal".into(), cards: 2, answered: true });
        let nobody = MadeUp { version: Err("no signal".into()), ..failing };
        let (result, _) = run(&mut connection, &nobody, 10 * DAY, true);
        assert_eq!(result, SyncResult::Failed { why: "no signal".into(), cards: 2, answered: false });
        assert!(!steps.contains(&PoolProgress::Reading), "nothing read from a failed fetch");
        let empty = MadeUp::new("147.21", 0);
        let (result, _) = run(&mut connection, &empty, 10 * DAY, true);
        let why = "The card database returned no cards.".to_string();
        assert_eq!(result, SyncResult::Failed { why, cards: 2, answered: true });
        assert_eq!(cards::status(&connection).expect("status"), (2, Some(10 * DAY)), "the pool kept");
        let record = prefs::pool_record(&connection).expect("read").expect("kept");
        assert_eq!(record.version.as_deref(), Some("147.20"), "the record kept with it");
    }

    #[test]
    fn a_part_of_the_pool_never_replaces_the_whole() {
        let mut connection = database();
        run(&mut connection, &MadeUp::new("147.20", 1_200), 10 * DAY, false);
        let (result, _) = run(&mut connection, &MadeUp::new("147.21", 500), 10 * DAY, true);
        let why = "The card database returned 500 cards, where there were 1200.".to_string();
        assert_eq!(result, SyncResult::Failed { why, cards: 1_200, answered: true });
        assert_eq!(cards::status(&connection).expect("status"), (1_200, Some(10 * DAY)), "the pool kept");
        let (result, _) = run(&mut connection, &MadeUp::new("147.21", 1_190), 10 * DAY, true);
        assert!(matches!(result, SyncResult::Updated { cards: 1_190, .. }), "a few may go");
        let (result, _) = run(&mut connection, &MadeUp::new("147.22", 700), 10 * DAY, true);
        assert!(
            matches!(result, SyncResult::Updated { cards: 700, .. }),
            "and many: another region's pool, or cards taken out"
        );
    }

    #[test]
    fn a_version_that_does_not_answer_is_not_written_down() {
        let mut connection = database();
        let source = MadeUp { version: Err("no answer".into()), ..MadeUp::new("", 2) };
        let (result, _) = run(&mut connection, &source, 10 * DAY, false);
        assert_eq!(result, SyncResult::Updated { cards: 2, version: None });
        assert_eq!(prefs::pool_record(&connection).expect("read").expect("kept").version, None);
    }

    #[test]
    fn a_check_says_current_behind_or_unreachable() {
        let mut connection = database();
        let at = 10 * DAY;
        let unreachable = MadeUp { version: Err("no answer".into()), ..MadeUp::new("", 0) };
        assert_eq!(
            check(&connection, &unreachable, at).expect("asked"),
            PoolCheck::Unreachable { cards: 0, checked_at: at }
        );
        let behind = PoolCheck::Behind { local: None, remote: "147.20".into(), cards: 0, checked_at: at };
        assert_eq!(check(&connection, &MadeUp::new("147.20", 0), at).expect("asked"), behind, "no pool is behind");

        run(&mut connection, &MadeUp::new("147.20", 2), at, false);
        let current = PoolCheck::Current { version: Some("147.20".into()), cards: 2, checked_at: at };
        assert_eq!(check(&connection, &MadeUp::new("147.20", 0), at).expect("asked"), current);
        let moved =
            PoolCheck::Behind { local: Some("147.20".into()), remote: "147.21".into(), cards: 2, checked_at: at };
        assert_eq!(check(&connection, &MadeUp::new("147.21", 0), at).expect("asked"), moved);

        // A pool with no version written down is judged by its age: current only once fetched a day after the
        // database last changed, and then it adopts the version.
        prefs::save_pool_record(&connection, &PoolRecord { version: None, bytes: 9, misc: true }).expect("saved");
        let unversioned = PoolCheck::Behind { local: None, remote: "147.20".into(), cards: 2, checked_at: at };
        assert_eq!(check(&connection, &MadeUp::new("147.20", 0), at).expect("asked"), unversioned, "fetched before");
        let changed = pool_sync::parse_utc("2026-09-28 00:05:08").expect("a time");
        cards::replace_all(&mut connection, &[card(1), card(2)], changed + DAY - 1).expect("saved");
        assert_eq!(check(&connection, &MadeUp::new("147.20", 0), at).expect("asked"), unversioned, "a moment early");
        cards::replace_all(&mut connection, &[card(1), card(2)], changed + DAY).expect("saved");
        let adopted = PoolCheck::Current { version: Some("147.20".into()), cards: 2, checked_at: at };
        assert_eq!(check(&connection, &MadeUp::new("147.20", 0), at).expect("asked"), adopted);
        assert_eq!(prefs::pool_record(&connection).expect("read").expect("kept").version.as_deref(), Some("147.20"));
        assert_eq!(prefs::pool_record(&connection).expect("read").map(|is| (is.bytes, is.misc)), Some((9, true)));
        // A pool that is gone is behind, whatever its record says and however new it was.
        let gone =
            PoolCheck::Behind { local: Some("147.20".into()), remote: "147.20".into(), cards: 0, checked_at: at };
        connection.execute("DELETE FROM cardEntity", []).expect("gone");
        connection.execute("UPDATE cardSyncState SET cardCount = 0", []).expect("gone");
        assert_eq!(check(&connection, &MadeUp::new("147.20", 0), at).expect("asked"), gone);
        assert!(matches!(run(&mut connection, &MadeUp::new("147.20", 2), at, false).0, SyncResult::Updated { .. }));
        let unreachable = MadeUp { version: Err("no answer".into()), ..MadeUp::new("", 0) };
        assert!(matches!(check(&connection, &unreachable, at), Ok(PoolCheck::Unreachable { cards: 2, .. })));

        // Without release data its version vouches for nothing.
        prefs::save_pool_record(&connection, &PoolRecord { version: Some("147.20".into()), bytes: 9, misc: false })
            .expect("saved");
        let unvouched = PoolCheck::Behind { local: None, remote: "147.20".into(), cards: 2, checked_at: at };
        assert_eq!(check(&connection, &MadeUp::new("147.20", 0), at).expect("asked"), unvouched);
    }
}
