//! A pool and a deck read from their files' words, as the studio's `--scene` seeds them (`fixtures/ui/builder/`): the
//! pool as YGOPRODeck answers `cardinfo.php`, each card read by R1's decoder, and the deck through R1's `.ydk` codec. The
//! files are read by whoever calls; nothing here touches the disk.

use neue_core::deck::deck_groups_codec::StoredGroups;
use neue_core::model::card::Card;
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::remote::card_dto;
use neue_core::ydk::ydk_codec::{self, YdkDocument};

use neue_kit::kit::Kit;
use neue_kit::tokens::Look;

use crate::builder::{self, Arrangement, BuilderState, Selection};
use crate::faces::Faces;

/// The studio's shots of the scene (`fixtures/ui/builder/shots/`), each the builder in one state, by the name of its
/// picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shot {
    /// The builder in Light with the groups off.
    Plain,
    /// The groups out, As is (`--groups=true --arrange=as_is`).
    GroupsAsIs,
    /// Fitted, the arrangement's default (`--arrange=fitted`).
    GroupsFitted,
    /// Separate (`--arrange=separate`).
    GroupsSeparate,
    /// The plain builder in Dark (`--theme=ink`).
    Dark,
    /// The Main Deck's fourth card selected (`--select=main:3`): raised over its neighbours, and the side column reading it.
    Selected,
}

impl Shot {
    /// Every shot, in the order they are drawn.
    pub const ALL: [Shot; 6] =
        [Shot::Plain, Shot::GroupsAsIs, Shot::GroupsFitted, Shot::GroupsSeparate, Shot::Dark, Shot::Selected];

    /// Its picture's name.
    pub fn name(self) -> &'static str {
        match self {
            Shot::Plain => "plain",
            Shot::GroupsAsIs => "groups-as-is",
            Shot::GroupsFitted => "groups-fitted",
            Shot::GroupsSeparate => "groups-separate",
            Shot::Dark => "dark",
            Shot::Selected => "selected",
        }
    }

    /// The look it is drawn in.
    pub fn look(self) -> Look {
        if self == Shot::Dark { Look::Dark } else { Look::Light }
    }

    /// The builder as the studio shoots it in a window `width` × `height` pixels: opened on the scene and settled as it
    /// opens, its first frames deciding how wide each face's box has reached (a box keeps its sharpest decode), then set
    /// as the shot's flags set it.
    pub fn settle(self, kit: &Kit, state: &mut BuilderState, faces: &Faces, width: i32, height: i32) {
        drop(builder::page(kit, state, faces, width, height));
        self.set(state);
    }

    /// The builder set as the shot's flags set it.
    pub fn set(self, state: &mut BuilderState) {
        let arrangement = match self {
            Shot::Plain | Shot::Dark => return,
            Shot::Selected => {
                state.selection = Some(Selection::InDeck(state.deck.main[3], DeckSection::Main, 3));
                return;
            }
            Shot::GroupsAsIs => Arrangement::AsIs,
            Shot::GroupsFitted => Arrangement::Fitted,
            Shot::GroupsSeparate => Arrangement::Separate,
        };
        state.groups_on = true;
        state.prefs.arrangement = arrangement;
    }
}

/// The name of a deck that was never named (`DeckBuilderState.deckName`'s first value).
pub const UNTITLED: &str = "Untitled Deck";

/// The cards of a `cardinfo.php` answer, `{"data": [...]}`, in its order, each as the Kotlin app decodes it.
pub fn cards_of(pool: &str) -> Result<Vec<Card>, String> {
    let answer: serde_json::Value = serde_json::from_str(pool).map_err(|e| e.to_string())?;
    let data = answer["data"].as_array().ok_or("the pool has no data array")?;
    data.iter().map(|card| card_dto::decode(&card.to_string()).map_err(|e| e.to_string())).collect()
}

/// A deck file's words, read as the Kotlin app reads a `.ydk` or `.ydkx`.
pub fn deck_of(text: &str) -> YdkDocument {
    ydk_codec::parse(text).document
}

/// A deck's name from its file's name, as an import names it: the name without its extension.
pub fn name_of(file: &str) -> String {
    let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
    match base.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => base.to_string(),
    }
}

/// The builder as the studio opens it on a scene on `today`: the pool's `cardinfo.php` words, the deck file's words and
/// name, and `art` giving each card's picture by passcode (none where it has no picture). The deck is imported, so undo can take
/// that step back, and the faces have no foil, as the studio draws a scene.
pub fn builder(
    pool: &str,
    deck: &str,
    file: &str,
    today: &str,
    mut art: impl FnMut(i32) -> Option<Vec<u8>>,
) -> Result<(BuilderState, Faces), String> {
    let cards = cards_of(pool)?;
    let document = deck_of(deck);
    let mut faces = Faces::new();
    for card in &cards {
        if let Some(bytes) = art(card.id.0) {
            faces.add(card.id.0, &bytes)?;
        }
    }
    // The builder opens on no deck, and the import is a step undo can take back.
    let mut state = BuilderState::new(cards, Deck::default(), UNTITLED, StoredGroups::default(), today);
    state.adopt(document.deck, &name_of(file), document.extended);
    // Auto save has written it, and its note has gone, by the time the studio shoots.
    state.dirty = false;
    state.toast = None;
    state.prefs.foil = false;
    Ok((state, faces))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deck_is_named_by_its_file() {
        assert_eq!(name_of("fixtures/ui/builder/deck.ydkx"), "deck");
        assert_eq!(name_of("lab"), "lab");
        assert_eq!(name_of(".ydk"), ".ydk");
    }

    #[test]
    fn a_pool_with_no_data_does_not_read() {
        assert!(cards_of("{}").is_err());
        assert_eq!(cards_of(r#"{"data": []}"#), Ok(Vec::new()));
    }
}

/// The windows the studio shot the Duel Companion in (`fixtures/ui/companion/`), inside the system bars: a phone upright, as
/// CI's `pixel_7` emulator holds Kotlin's, and lying down; each by its script's name, its size in pixels and its density.
pub const COMPANION_FORMS: [(&str, (i32, i32), f32); 2] =
    [("phone", (1080, 2201), 2.625), ("lying", (2201, 954), 2.625)];
