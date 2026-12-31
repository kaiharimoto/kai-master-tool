//! `core/data/CardRepository.kt`'s table: the card pool kept whole, so the app works with no signal.
//!
//! The pool is replaced whole after each fetch, in one transaction, with the time it was saved and its count beside
//! it in `cardSyncState`. Fetching is the app's, with its network (R3).

use neue_core::data::card_mapper::{self, CardRow};
use neue_core::model::card::Card;
use rusqlite::{Connection, OptionalExtension, Row, params};

fn row(r: &Row<'_>) -> rusqlite::Result<CardRow> {
    Ok(CardRow {
        id: r.get("id")?,
        name: r.get("name")?,
        type_name: r.get("type")?,
        frame_type: r.get("frameType")?,
        description: r.get("description")?,
        race: r.get("race")?,
        attribute: r.get("attribute")?,
        atk: r.get("atk")?,
        def: r.get("def")?,
        level: r.get("level")?,
        link_value: r.get("linkValue")?,
        link_markers: r.get("linkMarkers")?,
        pendulum_scale: r.get("pendulumScale")?,
        archetype: r.get("archetype")?,
        image_url: r.get("imageUrl")?,
        image_url_small: r.get("imageUrlSmall")?,
        tcg_ban_status: r.get("tcgBanStatus")?,
        ocg_ban_status: r.get("ocgBanStatus")?,
        alternate_ids: r.get("alternateIds")?,
        konami_id: r.get("konamiId")?,
        tcg_date: r.get("tcgDate")?,
        ocg_date: r.get("ocgDate")?,
        formats: r.get("formats")?,
        genesys_points: r.get("genesysPoints")?,
    })
}

/// `loadFromCache`'s read: every card kept, in the table's order.
///
/// # Errors
///
/// SQLite fails.
pub fn all(connection: &Connection) -> rusqlite::Result<Vec<Card>> {
    let mut statement = connection.prepare("SELECT * FROM cardEntity")?;
    statement.query_map([], |r| row(r).map(|row| card_mapper::to_domain(&row)))?.collect()
}

/// `status`: how many cards are kept, and when the pool was last saved (epoch milliseconds), if ever.
///
/// # Errors
///
/// SQLite fails.
pub fn status(connection: &Connection) -> rusqlite::Result<(i64, Option<i64>)> {
    let count = connection.query_row("SELECT count(*) FROM cardEntity", [], |r| r.get(0))?;
    let saved =
        connection.query_row("SELECT lastSyncEpochMs FROM cardSyncState WHERE id = 1", [], |r| r.get(0)).optional()?;
    Ok((count, saved))
}

/// `replaceAll`: the pool replaced by `cards` at `now`, whole or not at all.
///
/// # Errors
///
/// SQLite fails; nothing is changed then.
pub fn replace_all(connection: &mut Connection, cards: &[Card], now: i64) -> rusqlite::Result<()> {
    replace_all_reporting(connection, cards, now, &mut |_| {})
}

/// Cards written between two reports of the saving's progress (`CardRepository.SAVE_STEP`).
const SAVE_STEP: usize = 500;

/// [`replace_all`], telling how many cards are written as it goes: before every five hundredth, and all of them once
/// the pool is kept, as `CardRepository.replaceAll` tells it.
///
/// # Errors
///
/// SQLite fails; nothing is changed then.
pub fn replace_all_reporting(
    connection: &mut Connection,
    cards: &[Card],
    now: i64,
    on_saved: &mut dyn FnMut(usize),
) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute("DELETE FROM cardEntity", [])?;
    {
        let mut insert = transaction.prepare(
            "INSERT OR REPLACE INTO cardEntity(
                id, name, type, frameType, description, race, attribute, atk, def, level,
                linkValue, linkMarkers, pendulumScale, archetype, imageUrl, imageUrlSmall,
                tcgBanStatus, ocgBanStatus, alternateIds, konamiId, tcgDate, ocgDate, formats, genesysPoints
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )?;
        for (i, card) in cards.iter().enumerate() {
            if i % SAVE_STEP == 0 {
                on_saved(i);
            }
            let r = card_mapper::to_row(card);
            insert.execute(params![
                r.id,
                r.name,
                r.type_name,
                r.frame_type,
                r.description,
                r.race,
                r.attribute,
                r.atk,
                r.def,
                r.level,
                r.link_value,
                r.link_markers,
                r.pendulum_scale,
                r.archetype,
                r.image_url,
                r.image_url_small,
                r.tcg_ban_status,
                r.ocg_ban_status,
                r.alternate_ids,
                r.konami_id,
                r.tcg_date,
                r.ocg_date,
                r.formats,
                r.genesys_points,
            ])?;
        }
    }
    let count = i64::try_from(cards.len()).unwrap_or(i64::MAX);
    transaction.execute(
        "INSERT OR REPLACE INTO cardSyncState(id, lastSyncEpochMs, cardCount) VALUES (1, ?, ?)",
        params![now, count],
    )?;
    transaction.commit()?;
    on_saved(cards.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::model::card::{Attribute, BanStatus, CardId};

    #[test]
    fn a_pool_written_reads_back_as_it_was() {
        let mut connection = Connection::open_in_memory().expect("an in-memory database");
        crate::schema::bring_up(&mut connection).expect("the schema");
        let card = |id: i32| Card {
            id: CardId(id),
            name: format!("Made-up Card {id}"),
            type_name: "Effect Monster".to_string(),
            frame_type: "effect".to_string(),
            ..Card::default()
        };
        let cards = vec![
            card(1),
            Card {
                race: Some("Dragon".to_string()),
                attribute: Attribute::Light,
                atk: Some(-1),
                def: Some(i32::MAX),
                level: Some(12),
                link_value: Some(4),
                pendulum_scale: Some(13),
                archetype: Some("Made-up".to_string()),
                image_url_small: Some("https://example.invalid/small/2.jpg".to_string()),
                ocg_date: Some("2001-03-08".to_string()),
                link_markers: vec!["Top".to_string(), "Bottom-Left".to_string()],
                tcg_ban_status: BanStatus::Forbidden,
                ocg_ban_status: BanStatus::SemiLimited,
                alternate_ids: vec![CardId(3), CardId(-4)],
                konami_id: Some(4007),
                tcg_date: Some("2002-03-08".to_string()),
                formats: vec!["TCG".to_string(), "Master Duel".to_string()],
                genesys_points: Some(30),
                image_url: Some("https://example.invalid/2.jpg".to_string()),
                ..card(2)
            },
            Card { id: CardId(i32::MIN), name: String::new(), description: "a,b".to_string(), ..card(0) },
        ];
        replace_all(&mut connection, &cards, 1234).expect("saved");
        let mut read = all(&connection).expect("read");
        read.sort_by_key(|card| card.id);
        let mut expected = cards.clone();
        expected.sort_by_key(|card| card.id);
        assert_eq!(read, expected);
        assert_eq!(status(&connection).expect("status"), (3, Some(1234)));
        replace_all(&mut connection, &cards[..1], 2000).expect("saved again");
        assert_eq!(status(&connection).expect("status"), (1, Some(2000)), "replaced whole");
    }
}
