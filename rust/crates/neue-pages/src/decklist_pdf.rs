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

/// The sheet's file; none when a face cannot be read.
pub(crate) fn write(content: &Content) -> Option<Vec<u8>> {
    let face = |bytes: &'static [u8]| TrueType::new(bytes.to_vec()).ok().map(Rc::new);
    let fonts = SheetFonts { regular: face(REGULAR)?, bold: face(BOLD)?, mono: face(MONO)? };
    let rows = |lines: &[Line]| -> Vec<Row> {
        lines.iter().map(|l| (i32::try_from(l.count).unwrap_or(i32::MAX), l.name.clone())).collect()
    };
    let (first_name, last_name) = decklist_sheet::split_name(&content.player_name);
    let sheet = Decklist {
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
    };
    Some(decklist_page::write(&sheet, &fonts, Some(Rc::new(Miniz))))
}
