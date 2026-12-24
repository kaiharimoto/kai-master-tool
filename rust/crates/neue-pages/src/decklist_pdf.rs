//! The decklist to hand in, as a document (`prep/DecklistPdf.kt`): the core's own sheet, set in the faces the app's plain
//! sheets are set in.

use std::rc::Rc;

use neue_core::pdf::decklist_page::{self, Decklist, Row};
use neue_core::pdf::true_type::TrueType;
use neue_core::pdf::typeset::SheetFonts;
use neue_core::prep::decklist_sheet::{self, Content, Line};
use neue_core::ydk::deck_qr::Miniz;

const REGULAR: &[u8] = include_bytes!("../../../../app/table/src/commonMain/composeResources/font/inter_regular.ttf");
const BOLD: &[u8] = include_bytes!("../../../../app/table/src/commonMain/composeResources/font/inter_bold.ttf");
const MONO: &[u8] =
    include_bytes!("../../../../app/table/src/commonMain/composeResources/font/jetbrainsmono_regular.ttf");

/// What the sheet's page is painted from.
fn sheet(content: &Content) -> Decklist {
    let rows = |lines: &[Line]| -> Vec<Row> {
        lines.iter().map(|l| (i32::try_from(l.count).unwrap_or(i32::MAX), l.name.clone())).collect()
    };
    let (first_name, last_name) = decklist_sheet::split_name(&content.player_name);
    Decklist {
        first_name,
        last_name,
        card_game_id: content.card_game_id.clone(),
        country: content.country.clone(),
        event_name: content.event_name.clone(),
        event_date: content.event_date.clone(),
        deck_name: content.deck_name.clone(),
        monsters: rows(&content.monsters),
        spells: rows(&content.spells),
        traps: rows(&content.traps),
        side: rows(&content.side),
        extra: rows(&content.extra),
    }
}

/// The faces of the app's plain sheets; none when one cannot be read.
pub(crate) fn faces() -> Option<SheetFonts> {
    let face = |bytes: &'static [u8]| TrueType::new(bytes.to_vec()).ok().map(Rc::new);
    Some(SheetFonts { regular: face(REGULAR)?, bold: face(BOLD)?, mono: face(MONO)? })
}

/// The sheet's file; none when a face cannot be read.
pub(crate) fn write(content: &Content) -> Option<Vec<u8>> {
    let fonts = faces()?;
    Some(decklist_page::write(&sheet(content), &fonts, Some(Rc::new(Miniz))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_of_the_list_is_put_in_its_own_place() {
        let one = |count, name: &str| vec![Line { count, name: name.to_string() }];
        let content = Content {
            player_name: "Robin Q Example".into(),
            card_game_id: "0412".into(),
            country: "USA".into(),
            event_name: "Regional".into(),
            event_date: "2026-12-27".into(),
            deck_name: "Lantern".into(),
            monsters: one(3, "a"),
            spells: one(2, "b"),
            traps: one(1, "c"),
            side: one(3, "d"),
            extra: one(2, "e"),
        };
        let row = |n: i32, name: &str| vec![(n, name.to_string())];
        let expected = Decklist {
            first_name: "Robin Q".into(),
            last_name: "Example".into(),
            card_game_id: "0412".into(),
            country: "USA".into(),
            event_name: "Regional".into(),
            event_date: "2026-12-27".into(),
            deck_name: "Lantern".into(),
            monsters: row(3, "a"),
            spells: row(2, "b"),
            traps: row(1, "c"),
            side: row(3, "d"),
            extra: row(2, "e"),
        };
        assert_eq!(sheet(&content), expected);
        assert!(write(&content).is_some_and(|file| file.starts_with(b"%PDF-")));
    }
}
