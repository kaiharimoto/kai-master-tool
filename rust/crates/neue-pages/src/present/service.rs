//! What a presentation is made from and kept whole with (`ProfileService.kt`): a deck as it stands, its guide, and the print of
//! every card. Each is a job away from the window, one at a time, which says what it is at and what came of it. Nothing here asks
//! a model or a service.

use std::collections::HashMap;
use std::sync::Arc;

use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::kotlin::random::Random;
use neue_core::kotlinx::Map;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::present::edit::present_edits::{self, Taken};
use neue_core::present::guide_profile::{self, Unmade};
use neue_core::present::present_model::{DeckSnapshot, Presentation};
use neue_core::present::profile_brief;
use neue_core::present::profile_plan::{OFF, ProfileInputs, ProfilePlan, picture_cards};
use neue_core::present::stage::webcam_layout::WebcamZone;
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;
use neue_store::decks::StoredDeck;

use super::archive::{self, Input, Talk};
use super::files::{Files, media_name};
use super::holder::Presentations;
use super::out::safe_name;
use super::stand;
use crate::library::now;
use crate::saved_groups;
use crate::shell::App;
use crate::{art_library, faces, markers, own_art};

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
    /// A file read and checked, for its talk to be made of.
    Read(Box<Input>),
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
    pub fn stored(cards: &CardIndex, stored: &StoredDeck) -> Self {
        Source {
            id: Some(stored.entry.id.clone()),
            name: stored.entry.name.clone(),
            deck: stored.entry.deck.clone(),
            groups: saved_groups::of(cards, &stored.entry.deck, stored.extended.as_ref()),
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

/// What a profile of the deck `name` is called until somebody says otherwise: a deck called "Lamp deck" does not say it twice.
#[must_use]
pub fn titled(name: &str) -> String {
    let says = name.rsplit(' ').next().is_some_and(|last| last.eq_ignore_ascii_case("deck"));
    if says { format!("{name} profile") } else { format!("{name} deck profile") }
}

/// The library's deck called `id`.
pub fn saved(app: &App, id: &str) -> Option<Source> {
    let stored = neue_store::decks::by_id(app.library.as_deref()?, id).ok()??;
    Some(Source::stored(&app.builder.cards, &stored))
}

/// `book(id)`: a deck's guide, every part of it with an id. A profile is for other people, so what a campaign wrote for its
/// owner alone is not in it.
pub fn book(app: &App, id: Option<&str>) -> Option<GuideBook> {
    let id = id.filter(|id| !neue_core::kotlin::is_blank(id))?;
    let bytes = app.folder.as_ref()?.read(&format!("ai/{}", guide_book::path(id))).ok()?;
    guide_book::read(Some(&String::from_utf8(bytes).ok()?))
        .map(|book| neue_core::ai::swarm::swarm_book::shared(&book).with_ids())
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

/// `wantArt(p)`: the originals of every card `p` draws are fetched before the rest of the library, but of those whose print is with
/// it. Until the library is whole, a card drawn large came first as its small render, slide after slide.
pub fn wants_art(app: &App, p: &Presentation) {
    let arts = p.deck.as_ref().map(|deck| deck.arts.0.as_slice()).unwrap_or_default();
    let with_it = |id: &i32| p.card_media.0.iter().any(|(of, _)| of == id);
    let cards = picture_cards(p).into_iter().filter(|id| !with_it(id)).map(|id| (id, stand::printed(arts, id)));
    art_library::asks(app, &cards.collect::<Vec<_>>());
}

/// How many of the prints it draws are not with it.
pub fn missing(p: &Presentation) -> usize {
    picture_cards(p).len().saturating_sub(p.card_media.0.len())
}

/// `forDefaultPrint(id)`: `p` with the card `id` as it is printed, every other picture left as it is.
///
/// # Errors
///
/// The card is not one drawn with a picture of the person's own.
fn for_default_print(p: &Presentation, id: i32) -> Result<Presentation, String> {
    let deck = p.deck.as_ref().filter(|_| picture_cards(p).contains(&id));
    let deck = deck.filter(|deck| deck.arts.0.iter().any(|(of, choice)| *of == id && *choice < 0));
    let deck = deck.ok_or("Choose a custom card picture.")?;
    let without = |arts: &[(i32, i32)]| Map(arts.iter().filter(|(of, _)| *of != id).copied().collect());
    let media = p.card_media.0.iter().filter(|(of, _)| *of != id).cloned().collect();
    let deck = DeckSnapshot { arts: without(&deck.arts.0), ..deck.clone() };
    Ok(Presentation { deck: Some(deck), card_media: Map(media), ..p.clone() })
}

/// The prints `p` draws, wherever each is kept, as its own deck has them.
fn prints(app: &App, p: &Presentation) -> Prints {
    let arts = p.deck.as_ref().map(|deck| deck.arts.0.clone()).unwrap_or_default();
    Prints::of(app, &picture_cards(p), &arts)
}

/// `usePrint(p, id)`: the default print in this talk alone, and only once it is here and can be drawn: until then the person's own
/// stays where it is.
pub fn use_print(app: &App, present: &mut Presentations, id: i32) {
    let Some(p) = present.open().cloned() else { return };
    let next = for_default_print(&p, id);
    let prints = next.as_ref().map(|next| prints(app, next)).unwrap_or_default();
    let files = present.files().clone();
    present.job("Preparing card picture", move || {
        let next = attach(next?, &files, &prints)?;
        let name = next.card_media.0.iter().find(|(of, _)| *of == id).map(|(_, name)| name);
        let bytes = name.filter(|name| files.intact(name)).and_then(|name| files.media(name));
        let drawn = bytes.and_then(|bytes| faces::pixels(&bytes));
        if drawn.is_none() {
            return Err("The default card picture is unavailable. Your custom picture is still in place.".into());
        }
        Ok(Made::Changed(p, Box::new(next), "Use default card picture", None))
    });
}

/// `repair(p)`: every print that is here kept with the talk, and said when some are not.
pub fn repair(app: &App, present: &mut Presentations) {
    let Some(p) = present.open().cloned() else { return };
    let (files, prints) = (present.files().clone(), prints(app, &p));
    present.job("Attaching card pictures", move || {
        let pinned = attach((*p).clone(), &files, &prints)?;
        let lacks = missing(&pinned);
        let said = "card pictures are unavailable. Check the HD art library and try again.";
        let said = (lacks > 0).then(|| format!("{lacks} {said}"));
        Ok(Made::Changed(p, Box::new(pinned), "Attach card pictures", said))
    });
}

/// `travel(p)`: `p` and its pictures in one file, to be opened on another device and edited there.
pub fn travel(app: &App, present: &mut Presentations, p: &Arc<Presentation>) {
    let (p, files, prints) = (Arc::clone(p), present.files().clone(), prints(app, p));
    present.job("Packing a travel copy", move || {
        let portable = attach((*p).clone(), &files, &prints)?;
        let bytes = archive::pack(&portable, &|key| files.media(key))?;
        Ok(Made::File(format!("{}.{}", safe_name(&p.name), archive::EXT), bytes))
    });
}

/// `cues(p)`: the speaker's own copy of the notes.
pub fn cues(present: &mut Presentations) {
    let Some(p) = present.open().cloned() else { return };
    present.job("Preparing speaker notes", move || {
        Ok(Made::File(format!("{}.speaker.txt", safe_name(&p.name)), profile_brief::cues(&p).into_bytes()))
    });
}

/// A deck as it is saved now, with its guide and the cards there are, for whoever reads them away from the window.
pub struct Live {
    /// The deck.
    pub deck: DeckSnapshot,
    /// Its guide, every part of it with an id.
    pub guide: Option<GuideBook>,
    /// Every card there is: a slide may show one the list does not hold, an opponent's.
    cards: Arc<CardIndex>,
}

impl Live {
    /// `reads` with what an outline is compiled against.
    ///
    /// # Errors
    ///
    /// A chapter holds a number that is not finite.
    pub fn read<R>(&self, reads: impl FnOnce(&ProfileInputs<'_>) -> R) -> Result<R, String> {
        let card = |id: i32| self.cards.by_id(CardId(id));
        let data = ProfileInputs::new(self.deck.clone(), self.guide.as_ref(), &card).map_err(|why| why.to_string())?;
        Ok(reads(&data))
    }
}

/// `live(p)`: the deck `p` was made of, as it is saved now; none when it was never saved, or is not here.
pub fn live(app: &App, p: &Presentation) -> Option<Live> {
    live_deck(app, p.deck.as_ref()?.deck_id.as_deref()?)
}

/// `saved(id)`: the library's deck called `id` with its guide.
pub fn live_deck(app: &App, id: &str) -> Option<Live> {
    let deck = saved(app, id)?.snapshot(app);
    let guide = book(app, deck.deck_id.as_deref());
    Some(Live { deck, guide, cards: Arc::clone(&app.builder.cards) })
}

/// `outline(p, includeReference)`: the talk's deck and guide as an outline to begin from, or as what an assistant is given.
pub fn outline(app: &App, present: &mut Presentations, brief: bool) {
    let Some(p) = present.open().cloned() else { return };
    let live = live(app, &p);
    present.job("Preparing an outline", move || {
        let live = live.ok_or("An outline needs a saved deck. Save or sync the deck first.")?;
        let text = live.read(|data| written(&p, data, brief))??;
        let kind = if brief { "brief" } else { "profile" };
        Ok(Made::File(format!("{}.{kind}.json", safe_name(&p.name)), text.into_bytes()))
    });
}

fn written(p: &Presentation, data: &ProfileInputs<'_>, brief: bool) -> Result<String, String> {
    let camera = match p.webcam.preset.as_str() {
        _ if !p.webcam.enabled => OFF,
        WebcamZone::CUSTOM => WebcamZone::BOTTOM_RIGHT,
        preset => preset,
    };
    let chapters: Vec<String> = data.book.iter().flat_map(|book| &book.chapters).map(|c| c.id.clone()).collect();
    let ask = guide_profile::Asked {
        name: &p.name,
        creator: &p.creator,
        theme: &p.theme,
        camera,
        individual: true,
        chapters: &chapters,
    };
    let draft = guide_profile::outline(data, &ask).map_err(|(Unmade::Argument(why) | Unmade::State(why))| why)?;
    let text = if brief { profile_brief::prepare(data, &draft) } else { draft.write() };
    text.map_err(|why| why.to_string())
}

/// A file read and checked, away from the window ([`imported`] makes a talk of it).
pub fn import(present: &mut Presentations, bytes: Vec<u8>) {
    present.job("Reading profile", move || Ok(Made::Read(Box::new(archive::read(&bytes)?))));
}

/// The cards an outline speaks of. It may name one the list does not hold, and says so in its own words; a page's partner
/// and a point's card are ones like any other.
fn named(plan: &ProfilePlan) -> Vec<i32> {
    plan.pages
        .iter()
        .flat_map(|page| {
            page.cards.iter().copied().chain(page.partner).chain(page.points.iter().filter_map(|it| it.card))
        })
        .collect()
}

/// `fromFile(bytes)`'s second half: the whole of what was read is a talk before any of it is kept.
pub fn imported(app: &App, present: &mut Presentations, input: Input) {
    let deck = match &input.talk {
        Talk::Plan(plan) => saved(app, &plan.deck_id).map(|source| source.snapshot(app)),
        Talk::Document(_) => None,
    };
    let guide = deck.as_ref().and_then(|deck| book(app, deck.deck_id.as_deref()));
    let named = match &input.talk {
        Talk::Plan(plan) => named(plan),
        Talk::Document(_) => Vec::new(),
    };
    let ids: Vec<i32> = deck.iter().flat_map(DeckSnapshot::distinct).chain(named).collect();
    let arts = deck.as_ref().map(|deck| deck.arts.0.clone()).unwrap_or_default();
    let (cards, prints) = (cards(app, ids.iter().copied()), Prints::of(app, &ids, &arts));
    let mut random = Random::new(present.random().next_long());
    let (files, id) = (present.files().clone(), present.new_id());
    present.job("Reading profile", move || {
        let (now, keys) = (now(), input.keys()?);
        let made = match input.talk {
            Talk::Document(p) => Presentation { id, created_at: now, updated_at: now, ..*p },
            Talk::Plan(plan) => {
                plan.require_evidence()?;
                let deck = deck.ok_or("Sync the original deck first, or open a travel copy instead.")?;
                let card = |id: i32| cards.get(&id);
                let data = ProfileInputs::new(deck, guide.as_ref(), &card).map_err(|why| why.to_string())?;
                data.compile(&plan, &id, now, &keys, &mut random)?
            }
        };
        for (name, bytes) in keys.0.iter().map(|(_, name)| name).zip(input.assets.iter().map(|(_, bytes)| bytes)) {
            files.put_media(name, bytes)?;
        }
        // A travel copy has every print it draws; an outline's are the ones here.
        Ok(Made::New(Box::new(attach(made, &files, &prints)?)))
    });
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

/// The deck profile the dialog makes, as a job of the holder's.
pub fn profile(app: &App, present: &mut Presentations, deck: DeckSnapshot, guide: Option<GuideBook>, asked: Profile) {
    let building = building(app, present, deck, guide, asked);
    present.job("Building the profile", move || Ok(Made::New(Box::new(building()?))));
}

/// A deck profile planned from the deck and its guide, compiled, and its prints attached: for a thread to do.
pub fn building(
    app: &App,
    present: &mut Presentations,
    deck: DeckSnapshot,
    guide: Option<GuideBook>,
    asked: Profile,
) -> impl FnOnce() -> Result<Presentation, String> + Send + use<> {
    let ids = deck.distinct();
    let (cards, prints) = (Arc::clone(&app.builder.cards), Prints::of(app, &ids, &deck.arts.0));
    // Ids of its own: drawn on from where the holder's stand, the next element made here would be called what one of these is.
    let mut random = Random::new(present.random().next_long());
    let (files, id) = (present.files().clone(), present.new_id());
    move || {
        let card = |id: i32| cards.by_id(CardId(id));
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
        attach(data.compile(&plan, &id, now(), &Map::default(), &mut random)?, &files, &prints)
    }
}

/// An outline of `deck`'s compiled, and its prints attached: for a thread to do.
pub fn compiling(
    app: &App,
    present: &mut Presentations,
    plan: ProfilePlan,
    deck: DeckSnapshot,
) -> impl FnOnce() -> Result<Presentation, String> + Send + use<> {
    let guide = book(app, deck.deck_id.as_deref());
    let ids: Vec<i32> = deck.distinct().into_iter().chain(named(&plan)).collect();
    let (cards, prints) = (Arc::clone(&app.builder.cards), Prints::of(app, &ids, &deck.arts.0));
    let mut random = Random::new(present.random().next_long());
    let (files, id) = (present.files().clone(), present.new_id());
    move || {
        let card = |id: i32| cards.by_id(CardId(id));
        let data = ProfileInputs::new(deck, guide.as_ref(), &card).map_err(|why| why.to_string())?;
        attach(data.compile(&plan, &id, now(), &Map::default(), &mut random)?, &files, &prints)
    }
}

#[cfg(test)]
mod tests {
    use super::titled;

    #[test]
    fn a_profile_says_deck_once() {
        assert_eq!(titled("Lamp of Tin"), "Lamp of Tin deck profile");
        assert_eq!((titled("deck"), titled("Lamp Deck")), ("deck profile".into(), "Lamp Deck profile".into()));
        assert_eq!(titled("Sundeck"), "Sundeck deck profile");
    }
}
