//! The small pictures of the decks that an event needs, fetched in the days before it: in the hall there may be no network, and a plan, a
//! board or a guide without them is names at best (B1888).
//!
//! - **Which.** Every card of the decks of the events from today on ([`neue_core::prep::ahead`]), the person's own first, and the cards that
//!   the guide of a deck taken there names. What is here already is never asked for.
//! - **Quietly.** One at a time and slower than the library, so that whatever is on screen goes by it. Nothing is told and nobody is woken:
//!   it is a file the next time a card is drawn.
//! - **Never over a line that costs**, where the system says that it does ([`App::unmetered`]).

use neue_core::ai::report::book::guide_book;
use neue_core::json::{self, Element};
use neue_core::prep::ahead;
use neue_store::shelf::{Answer, Asked};
use neue_store::{decks, prefs};

use super::{Arc, CardId, CardIndex, DataRoot, HashSet, Library, PoisonError, card_art, is_picture, kept_as};
use crate::prep::today;
use crate::shell::App;

/// The most of them: of a field larger than any, its first decks.
const MOST: usize = 800;
/// How long after the app opened the events are first read, and how long between two readings, in milliseconds.
const FIRST: i64 = 20_000;
const AGAIN: i64 = 300_000;
/// How many times longer than the library's own pace lies between two.
const SLOWER: u32 = 3;
/// How often the wait after a failure is doubled at most.
const DOUBLED: u32 = 5;

/// One to be fetched: whose picture, where it comes from, and the folder and file it is kept as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct One {
    id: i32,
    url: String,
    kept: (String, String),
}

/// What the window knows of it.
#[derive(Default)]
pub(super) struct Ahead {
    /// When the events are next read, and their reading under way.
    next: Option<i64>,
    asked: Option<Asked<Vec<i32>>>,
    /// The cards of it, and whether the library has been handed them.
    cards: Vec<i32>,
    handed: bool,
}

impl Ahead {
    /// A look by the window's tick, while somebody is there: the events read when it is time, off its own thread, and their pictures
    /// handed on while the network costs nothing.
    pub fn looks(&mut self, app: &mut App, library: &Arc<Library>) {
        match self.asked.as_ref().map(Asked::now) {
            Some(Answer::Waits) => {}
            Some(Answer::Came(cards)) => {
                self.asked = None;
                self.handed &= cards == self.cards;
                self.cards = cards;
            }
            Some(Answer::Never) => self.asked = None,
            None => {
                let next = *self.next.get_or_insert(app.time + FIRST);
                if app.time >= next {
                    self.next = Some(app.time + AGAIN);
                    self.asks(app);
                }
            }
        }
        if self.cards.is_empty() && !self.handed {
            return;
        }
        let free = app.on_free_network();
        if free != self.handed {
            self.handed = free;
            let ones = if free { self.ones(app) } else { Vec::new() };
            library.held().ahead = ones.into();
            library.woken.notify_all();
        }
    }

    fn asks(&mut self, app: &mut App) {
        let (today, pool, root) = (today(app), Arc::clone(&app.builder.cards), app.folder.clone());
        let Some(keeps) = app.library.as_mut() else { return };
        self.asked = Some(keeps.ask_last(move |library| {
            let (Ok(doc), Ok(webs)) = (prefs::prep(library), prefs::webs(library)) else { return Vec::new() };
            let taken: HashSet<&String> = doc.value.events.iter().filter_map(|e| e.deck_id.as_ref()).collect();
            let (mut cards, mut seen) = (Vec::new(), HashSet::new());
            for id in ahead::decks(&doc.value, &webs.value, &today) {
                let Ok(Some(stored)) = decks::by_id(library, &id) else { continue };
                let deck = &stored.entry.deck;
                let own = deck.main.iter().chain(&deck.extra).chain(&deck.side).map(|card| card.0);
                let guide = root.as_ref().filter(|_| taken.contains(&id)).map(|root| named(root, &id, &pool));
                cards.extend(own.chain(guide.unwrap_or_default()).filter(|card| seen.insert(*card)));
            }
            cards.truncate(MOST);
            cards
        }));
    }

    fn ones(&self, app: &App) -> Vec<One> {
        let of = |id: &i32| {
            let worn = app.faces.worn(*id);
            let card = app.builder.cards.by_id(CardId(*id)).filter(|_| worn > 0)?;
            let card = card_art::show(card, Some(CardId(worn)));
            let url = card.image_url_small.or(card.image_url)?;
            Some(One { id: worn, kept: kept_as(&url)?, url })
        };
        self.cards.iter().filter_map(of).collect()
    }
}

/// The cards that the guide of `deck` names whole, as its boards and its lines do.
fn named(root: &DataRoot, deck: &str, pool: &CardIndex) -> Vec<i32> {
    fn of(at: &Element, pool: &CardIndex, cards: &mut Vec<i32>) {
        match at {
            Element::Array(all) => all.iter().for_each(|one| of(one, pool, cards)),
            Element::Object(all) => all.entries().for_each(|(_, one)| of(one, pool, cards)),
            Element::Null => {}
            Element::Primitive { .. } => {
                cards.extend(at.content().and_then(|name| pool.by_name(name)).map(|card| card.id.0));
            }
        }
    }
    let text = root.read(&format!("ai/{}", guide_book::path(deck))).ok();
    let book = text.and_then(|text| json::parse(std::str::from_utf8(&text).ok()?).ok());
    let mut cards = Vec::new();
    if let Some(book) = book {
        of(&book, pool, &mut cards);
    }
    cards
}

/// The thread that fetches them, one after another, for as long as the window holds the library.
pub(super) fn fetches(library: &Library) {
    let mut failed = 0;
    loop {
        let one = {
            let waits = |state: &mut super::State| {
                let behind = state.enabled && !state.urgent.is_empty();
                !state.over && (!state.scanned || behind || state.ahead.is_empty())
            };
            let state = library.woken.wait_while(library.held(), waits).unwrap_or_else(PoisonError::into_inner);
            if state.over {
                return;
            }
            // It stays the first until it is done with: what is handed on meanwhile takes its place.
            let Some(one) = state.ahead.front().cloned() else { continue };
            one
        };
        let done = |goes_last: bool| {
            let mut state = library.held();
            if let Some(one) = state.ahead.pop_front_if(|first| *first == one).filter(|_| goes_last) {
                state.ahead.push_back(one);
            }
        };
        let (folder, file) = &one.kept;
        if library.has(one.id) || library.root.size(file).is_ok() || !library.ways.may_ask(&one.url) {
            done(false);
            continue;
        }
        library.paces();
        let waits = if let Ok(came) = library.ways.picture(&one.url) {
            failed = 0;
            done(false);
            if let Some(bytes) = came.filter(|bytes| is_picture(bytes)) {
                let _ = library.root.create_dir(folder);
                if (library.keeps)(&library.root, file, &bytes).is_err() {
                    // No room, or no folder: it is no time to fill it.
                    library.held().ahead.clear();
                }
            }
            library.manners.pace * SLOWER
        } else {
            done(true);
            let waits = library.manners.again * 2_u32.pow(failed);
            failed = (failed + 1).min(DOUBLED);
            waits
        };
        let over = |state: &mut super::State| !state.over;
        drop(library.woken.wait_timeout_while(library.held(), waits, over));
    }
}
