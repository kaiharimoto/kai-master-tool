//! What a presentation is made from and kept whole with (`ProfileService.kt`): a deck as it stands, its guide, and the print of
//! every card. Each is a job away from the window, one at a time, which says what it is at and what came of it. Nothing here asks
//! a model or a service.

use std::collections::HashMap;
use std::sync::Arc;

use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::deck::deck_groups_codec;
use neue_core::kotlin::random::Random;
use neue_core::kotlinx::Map;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::present::edit::present_edits::{self, Taken};
use neue_core::present::guide_profile::{self, Unmade};
use neue_core::present::present_model::{DeckSnapshot, Presentation};
use neue_core::present::profile_plan::{ProfileInputs, picture_cards};
use neue_profile::DataRoot;
use neue_store::decks::StoredDeck;

use super::files::{Files, media_name};
use super::holder::Presentations;
use crate::library::now;
use crate::shell::App;
use crate::{markers, own_art};

/// The largest a print may be, in bytes.
const LARGEST: usize = 16_777_216;

/// What came of a job.
#[derive(Debug)]
pub enum Made {
    /// A presentation of its own, for the library.
    New(Box<Presentation>),
    /// The one it began with, changed: one step of Undo, called this, and what is said when not every picture was there.
    Changed(Arc<Presentation>, Box<Presentation>, &'static str, Option<String>),
    /// A document for the person to keep, by its name.
    File(String, Vec<u8>),
}

/// The deck on the builder, saved or not, or one saved.
#[derive(Debug, Clone)]
pub struct Source {
    /// Its library id.
    pub id: Option<String>,
    /// Its name.
    pub name: String,
    /// The deck.
    pub deck: Deck,
    /// Its groups.
    pub groups: DeckGroups,
}

impl Source {
    /// The builder's, as it stands.
    pub fn builder(app: &App) -> Self {
        let state = &app.builder;
        let name = if neue_core::kotlin::is_blank(&state.name) { "Untitled deck" } else { &state.name };
        Source {
            id: state.deck_id.clone(),
            name: name.to_string(),
            deck: state.deck.clone(),
            groups: state.groups.groups.clone(),
        }
    }

    /// One saved.
    pub fn stored(stored: &StoredDeck) -> Self {
        Source {
            id: Some(stored.entry.id.clone()),
            name: stored.entry.name.clone(),
            deck: stored.entry.deck.clone(),
            groups: deck_groups_codec::read(stored.extended.as_ref()).groups,
        }
    }

    /// `PresentEdits.snapshot(…)`, by the app's own settings.
    pub fn snapshot(&self, app: &App) -> DeckSnapshot {
        let (settings, deck) = (app.settings(), &self.deck);
        let held = |id: &i32| [&deck.main, &deck.extra, &deck.side].into_iter().flatten().any(|card| card.0 == *id);
        let palette = markers::PALETTES.iter().position(|p| p.id == settings.group_palette).unwrap_or(0);
        let taken = Taken {
            name: self.name.clone(),
            deck_id: self.id.clone(),
            arrangement: settings.group_arrangement.clone(),
            arts: Map(settings.arts.0.iter().filter(|(id, _)| held(id)).copied().collect()),
            palette: i32::try_from(palette).unwrap_or(0),
            now: now(),
        };
        present_edits::snapshot(deck, &self.groups, taken)
    }
}

/// The library's deck called `id`.
pub fn saved(app: &App, id: &str) -> Option<Source> {
    let stored = neue_store::decks::by_id(app.library.as_ref()?, id).ok()??;
    Some(Source::stored(&stored))
}

/// `book(id)`: a deck's guide, every part of it with an id.
pub fn book(app: &App, id: Option<&str>) -> Option<GuideBook> {
    let id = id.filter(|id| !neue_core::kotlin::is_blank(id))?;
    let bytes = app.folder.as_ref()?.read(&format!("ai/{}", guide_book::path(id))).ok()?;
    guide_book::read(Some(&String::from_utf8(bytes).ok()?)).map(|book| book.with_ids())
}

/// Where each card's print may be found, the best first: files of the app's folder.
#[derive(Debug, Clone, Default)]
pub struct Prints {
    root: Option<DataRoot>,
    files: HashMap<i32, Vec<String>>,
}

impl Prints {
    /// For the cards `ids`, drawn as `arts` has them: the person's own picture, or a printing's original and then its small
    /// render.
    pub fn of(app: &App, ids: &[i32], arts: &[(i32, i32)]) -> Self {
        let files = |id: &i32| {
            let choice = arts.iter().find(|(of, _)| of == id).map(|(_, choice)| *choice);
            if let Some(own) = choice.filter(|choice| *choice < 0) {
                return (*id, own_art::file(app, *id, own).into_iter().collect());
            }
            let worn = app.settings().arts.0.iter().find(|(of, art)| of == id && *art > 0).map(|(_, art)| *art);
            let print = choice.or(worn).unwrap_or(*id);
            (*id, ["cards", "cards_small"].map(|of| format!("pictures/{of}/{print}.jpg")).to_vec())
        };
        Prints { root: app.folder.clone(), files: ids.iter().map(files).collect() }
    }

    fn read(&self, id: i32) -> Option<(String, Vec<u8>)> {
        let root = self.root.as_ref()?;
        self.files.get(&id)?.iter().find_map(|file| {
            let bytes = root.read(file).ok().filter(|bytes| (1..=LARGEST).contains(&bytes.len()))?;
            let (_, extension) = file.rsplit_once('.')?;
            Some((media_name(&bytes, extension).ok()?, bytes))
        })
    }
}

/// `attach(p)`: every card's print kept with the presentation, by what it is. One that is not here stays missing, which Check
/// says; another's is never put in its place.
///
/// # Errors
///
/// A print that could not be written.
pub fn attach(p: Presentation, files: &Files, prints: &Prints) -> Result<Presentation, String> {
    let mut media: Vec<(i32, String)> = Vec::new();
    for id in picture_cards(&p) {
        let kept = p.card_media.0.iter().find(|(of, name)| *of == id && files.intact(name));
        if let Some((_, name)) = kept {
            media.push((id, name.clone()));
        } else if let Some((name, bytes)) = prints.read(id) {
            files.put_media(&name, &bytes)?;
            media.push((id, name));
        }
    }
    Ok(Presentation { card_media: Map(media), ..p })
}

/// How many of the prints it draws are not with it.
pub fn missing(p: &Presentation) -> usize {
    picture_cards(p).len().saturating_sub(p.card_media.0.len())
}

/// The cards a deck and a guide speak of, out of the pool, for a thread to read.
pub fn cards(app: &App, ids: impl IntoIterator<Item = i32>) -> HashMap<i32, Card> {
    ids.into_iter().filter_map(|id| Some((id, app.builder.cards.by_id(CardId(id))?.clone()))).collect()
}

/// How a guide profile is asked for.
#[derive(Debug, Clone)]
pub struct Profile {
    /// The talk's name.
    pub name: String,
    /// Who speaks.
    pub creator: String,
    /// The look.
    pub theme: String,
    /// Where the camera stands, or [`OFF`](neue_core::present::profile_plan::OFF).
    pub camera: String,
    /// Whether each card has a slide of its own.
    pub individual: bool,
    /// The chapters toured.
    pub chapters: Vec<String>,
}

/// The deck profile the dialog makes: planned from the deck and its guide, compiled, and its prints attached.
pub fn profile(app: &App, present: &mut Presentations, deck: DeckSnapshot, guide: Option<GuideBook>, asked: Profile) {
    let ids = deck.distinct();
    let (cards, prints) = (cards(app, ids.iter().copied()), Prints::of(app, &ids, &deck.arts.0));
    // Ids of its own: drawn on from where the holder's stand, the next element made here would be called what one of these is.
    let mut random = Random::new(present.random().next_long());
    let (files, id) = (present.files().clone(), present.new_id());
    present.job("Building the profile", move || {
        let card = |id: i32| cards.get(&id);
        let data = ProfileInputs::new(deck, guide.as_ref(), &card).map_err(|why| why.to_string())?;
        let ask = guide_profile::Asked {
            name: &asked.name,
            creator: &asked.creator,
            theme: &asked.theme,
            camera: &asked.camera,
            individual: asked.individual,
            chapters: &asked.chapters,
        };
        let plan = guide_profile::outline(&data, &ask).map_err(|(Unmade::Argument(why) | Unmade::State(why))| why)?;
        let draft = data.compile(&plan, &id, now(), &Map::default(), &mut random)?;
        Ok(Made::New(Box::new(attach(draft, &files, &prints)?)))
    });
}
