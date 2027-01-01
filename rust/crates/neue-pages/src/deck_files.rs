//! A deck written out: as a file, a code or a list (`CardActions.exportMenu`, `exportEntry`, `shareEntries`, `export`), the
//! builder's and any deck's of the library.
//!
//! What only the window can do, a file kept where the person says, words put on the clipboard, a share sheet, is an
//! [`Ask`], left on the app for it. The window says that it is done once it is.

use neue_core::deck::deck_groups_codec;
use neue_core::deck::untitled::in_a_file;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::model::deck::Deck;
use neue_core::ydk::{
    deck_exports,
    ydk_codec::{self, YdkDocument},
};
use neue_store::decks;

use crate::library;
use crate::menus::Ask;
use crate::qr_dialog::QrDialog;
use crate::shell::{App, Menu, Row};

/// What a deck file says made it.
const MADE_BY: &str = "kai's master tool";

/// How a deck may be written out (`DeckExportFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// A `.ydk` file.
    Ydk,
    /// A `.ydkx` file, with groups.
    Ydkx,
    /// A `ydke://` code.
    Ydke,
    /// A list a person reads.
    Text,
    /// A QR code to scan.
    Qr,
}

impl Format {
    /// Every one, in the menu's order.
    pub const ALL: [Format; 5] = [Format::Ydk, Format::Ydkx, Format::Ydke, Format::Text, Format::Qr];

    /// Its words in the menu (`label`).
    pub fn label(self) -> &'static str {
        match self {
            Format::Ydk => "YDK file",
            Format::Ydkx => "YDKX file, with groups",
            Format::Ydke => "YDKe code",
            Format::Text => "Text list",
            Format::Qr => "QR code to scan",
        }
    }

    /// Where it goes.
    fn hint(self) -> &'static str {
        match self {
            Format::Ydk => ".ydk",
            Format::Ydkx => ".ydkx",
            Format::Ydke | Format::Text => "Copies",
            Format::Qr => "Shows",
        }
    }

    /// What its row is called.
    fn key(self) -> &'static str {
        match self {
            Format::Ydk => "ydk",
            Format::Ydkx => "ydkx",
            Format::Ydke => "ydke",
            Format::Text => "text",
            Format::Qr => "qr",
        }
    }
}

/// Which deck is written out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Which {
    /// The one on the builder, as it stands there.
    Builder,
    /// One of the library, by its id.
    Stored(String),
}

/// A deck to be written out: its name, its cards and its payload.
struct Out {
    name: String,
    deck: Deck,
    extended: Option<Object>,
}

impl Out {
    fn of(app: &App, which: &Which) -> Option<Out> {
        match which {
            Which::Builder => {
                let state = &app.builder;
                let extended = deck_groups_codec::write(state.extended.as_ref(), &state.stored_groups());
                Some(Out { name: state.name.clone(), deck: state.deck.clone(), extended })
            }
            Which::Stored(id) => {
                let stored = decks::by_id(app.library.as_deref()?, id).ok()??;
                Some(Out { name: stored.entry.name, deck: stored.entry.deck, extended: stored.extended })
            }
        }
    }

    /// The deck file and what it is called: with its payload, or without.
    fn file(&self, payload: bool, extension: &str) -> Option<(String, String)> {
        let extended = self.extended.as_ref().filter(|_| payload);
        let text = ydk_codec::write(&self.deck, Some(MADE_BY), extended).ok()?;
        let base = if kotlin::is_blank(&self.name) { "deck".to_string() } else { in_a_file(&self.name) };
        Some((format!("{base}.{extension}"), text))
    }
}

/// Export (`exportMenu`): the five ways, and a share sheet's two where the system has one. A row of the library writes the
/// deck as it is saved, and shows or shares the `live` one, which is another when the deck is on the builder.
pub fn export_menu(app: &App, which: &Which, live: &Which, at: (f32, f32)) -> Menu {
    let empty = Out::of(app, which).is_none_or(|out| out.deck.is_empty());
    let mut rows: Vec<Row> = Format::ALL
        .into_iter()
        .map(|format| {
            let which = if format == Format::Qr { live.clone() } else { which.clone() };
            Row::new(format.key(), format.label(), move |app: &mut App| export(app, &which, format))
                .hint(format.hint())
                .apart(matches!(format, Format::Ydke | Format::Qr))
                .unless(format == Format::Qr && empty, "The deck is empty")
        })
        .collect();
    if app.shares {
        let (code, file) = (live.clone(), live.clone());
        rows.push(
            Row::new("share-code", "Share YDKe code\u{2026}", move |app: &mut App| share_code(app, &code)).apart(true),
        );
        rows.push(Row::new("share-file", "Share .ydkx file\u{2026}", move |app: &mut App| share_file(app, &file)));
    }
    Menu::new("export", at, rows)
}

/// A deck written out in one of the ways.
pub fn export(app: &mut App, which: &Which, format: Format) {
    let Some(out) = Out::of(app, which) else { return };
    match format {
        Format::Ydk | Format::Ydkx => {
            let groups = format == Format::Ydkx;
            if let Some((name, text)) = out.file(groups, if groups { "ydkx" } else { "ydk" }) {
                app.asked.push(Ask::Keep { name, text });
            }
        }
        Format::Ydke => {
            let text = deck_exports::ydke_encode(&out.deck);
            app.asked.push(Ask::Copy { text, said: "YDKe code copied".into() });
        }
        Format::Text => {
            let named = |id| app.builder.cards.by_id(id).map(|card| card.name.clone());
            let text = deck_exports::deck_text(&out.deck, named);
            app.asked.push(Ask::Copy { text, said: "Decklist copied as text".into() });
        }
        Format::Qr => {
            let id = match which {
                Which::Builder => app.builder.deck_id.as_deref(),
                Which::Stored(id) => Some(id.as_str()),
            };
            let covers = id.map_or(&[][..], |id| library::covers(app, id));
            let document = YdkDocument { deck: out.deck, created_by: None, extended: out.extended };
            if let Ok(dialog) = QrDialog::of(&out.name, &document, covers) {
                app.open_dialog(dialog);
            }
        }
    }
}

/// The builder's deck as it stands, whole, as a `.ydkx` holds it.
pub fn whole(app: &App) -> Option<String> {
    Out::of(app, &Which::Builder)?.file(true, "ydkx").map(|(_, text)| text)
}

fn share_code(app: &mut App, which: &Which) {
    let Some(out) = Out::of(app, which) else { return };
    let name = if kotlin::is_blank(&out.name) { "Deck".to_string() } else { out.name };
    app.asked.push(Ask::ShareText { text: deck_exports::ydke_encode(&out.deck), name });
}

fn share_file(app: &mut App, which: &Which) {
    let Some(out) = Out::of(app, which) else { return };
    let extension = if out.extended.is_some() { "ydkx" } else { "ydk" };
    if let Some((name, text)) = out.file(true, extension) {
        app.asked.push(Ask::ShareFile { name, text });
    }
}
