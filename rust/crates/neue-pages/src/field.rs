//! The field as last read (`field/FieldCache.kt`): the tournament lists asked for last, kept in `<data>/field/latest.json` on
//! this device alone (a cache: never synced or backed up), each reading also under its day in `field/archive/`; and what is
//! read from them: the strategies, what the field interrupts with, and a deck against the strategy it is most like.
//!
//! The lists are asked for only by a press ([`read_again`]). Asking, and grouping what came, are done on a thread, which
//! wakes the window. How a page is asked for is the window's to hand over ([`fetched_by`]); a scene and a test may hand over
//! one of their own, or none, and with none a kept field is read where it is asked for.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use neue_core::ai::meta::field_builder::{self, FieldCluster};
use neue_core::ai::meta::field_profile::{self, FieldProfile};
use neue_core::ai::meta::strategy_ratios::{self, StrategyRatios};
use neue_core::ai::meta::{field_legality, field_shares, field_store};
use neue_core::ai::wire::unreachable;
use neue_core::model::card::{Card, CardId, Format};
use neue_core::model::deck::Deck;
use neue_core::remote::real_lists;
use neue_core::remote::tournament_decks::{self, DeckFormat, TournamentDeck};
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

use crate::banlists::{self, Fetch};
use crate::library::now;
use crate::shell::{App, Held};
use crate::tournaments;

pub use field_store::FieldSnapshot;

const DIR: &str = "field";
/// `FieldCache.FILE`.
const FILE: &str = "field/latest.json";
/// `FieldCache.TOP`: the strategies read from the kept lists.
const TOP: usize = 12;
/// `FieldCache.ALIKE`: a deck at least this alike to a strategy is like its lists.
pub const ALIKE: f64 = 0.3;
/// `YgoProDeckDecks.SITE`.
const SITE: &str = "https://ygoprodeck.com";
/// `YgoProDeckDecks.MIN_INTERVAL_MS`: between two requests.
const PAUSE: Duration = Duration::from_secs(1);
/// `YgoProDeckDecks.CACHE_MS`: how long a page got is not asked for again.
const CACHE_MS: i64 = 60 * 60 * 1000;
/// `FieldCache.fetch`'s tier, days and pages.
const TIER: i32 = 2;
const DAYS: i32 = 45;
const PAGES: i32 = 6;

/// `FieldCache.Read`: a snapshot, and what its lists come to by the honest weighting.
pub struct Read {
    /// What was kept.
    pub snapshot: FieldSnapshot,
    /// The strategies.
    pub clusters: Vec<FieldCluster>,
    /// What they interrupt with and side.
    pub profile: FieldProfile,
}

/// What a thread found.
enum Found {
    /// The lists of the last weeks, or why there are none.
    Lists(DeckFormat, Result<Vec<TournamentDeck>, String>),
    /// A field grouped.
    Grouped(Box<Read>),
}

/// The pages got, by address, and when.
type Texts = HashMap<String, (i64, String)>;

/// The field, as the pages read it.
pub struct Field {
    root: Option<DataRoot>,
    fetch: Option<Fetch>,
    pause: Duration,
    /// The time, in epoch milliseconds.
    pub clock: fn() -> i64,
    tell: Sender<Found>,
    found: Receiver<Found>,
    texts: Arc<Mutex<Texts>>,
    loaded: bool,
    read: Option<Rc<Read>>,
    /// A reading under way.
    pub reading: bool,
    /// Why the last one failed.
    pub problem: Option<String>,
    /// How many times what is read here changed.
    pub revision: u64,
    /// What the builder's deck was last held against, and the pool it was read by.
    asked: Option<(u64, usize, Deck)>,
}

impl Held for Field {
    fn make(app: &App) -> Self {
        let (tell, found) = channel();
        Field {
            root: app.folder.clone(),
            fetch: None,
            pause: PAUSE,
            clock: now,
            tell,
            found,
            texts: Arc::default(),
            loaded: false,
            read: None,
            reading: false,
            problem: None,
            revision: 0,
            asked: None,
        }
    }
}

/// The cards of `cards` that the lists name, by every printing: what a thread needs of the pool.
fn named(cards: &CardIndex, decks: &[TournamentDeck]) -> CardIndex {
    of_pool(cards, decks.iter().flat_map(|d| codes(&d.deck)))
}

/// Every card of a deck, a copy at a time.
pub(crate) fn codes(deck: &Deck) -> impl Iterator<Item = &CardId> {
    deck.main.iter().chain(&deck.extra).chain(&deck.side)
}

/// The cards of `cards` with these codes, each once.
pub(crate) fn of_pool<'a>(cards: &CardIndex, ids: impl Iterator<Item = &'a CardId>) -> CardIndex {
    let mut seen: Vec<CardId> = Vec::new();
    let mut out: Vec<Card> = Vec::new();
    for id in ids {
        if let Some(card) = cards.by_id(*id).filter(|card| !seen.contains(&card.id)) {
            seen.push(card.id);
            out.push(card.clone());
        }
    }
    CardIndex::build(out)
}

/// `FieldCache.adopt`: the strategies of a snapshot, and what the field interrupts with.
fn grouped(snapshot: FieldSnapshot, cards: &CardIndex) -> Read {
    let decks = snapshot.decks();
    let weigh = field_shares::budget(&decks);
    let find = |id: CardId| cards.by_id(id);
    let clusters = field_builder::build(&decks, TOP, &find, &weigh);
    let profile = field_profile::of(&clusters, &find, &weigh);
    Read { snapshot, clusters, profile }
}

/// `YgoProDeckDecks.fetched`: an address's words, paced, and not asked for twice within the hour.
fn text(fetch: &Fetch, texts: &Mutex<Texts>, url: &str, clock: fn() -> i64, pause: Duration) -> Result<String, String> {
    let mut texts = texts.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, body)) = texts.get(url).filter(|(at, _)| (0..CACHE_MS).contains(&(clock() - at))) {
        let _ = at;
        return Ok(body.clone());
    }
    if !texts.is_empty() {
        thread::sleep(pause);
    }
    let body = fetch(url).map_err(|fault| {
        // Kotlin's own words for a status that is no success.
        let status =
            fault.message.as_deref().filter(|_| fault.illegal_state).and_then(|m| m.split(" answered ").nth(1));
        match status.and_then(|m| m.split(' ').next()) {
            Some(code) => format!("YGOPRODeck answered {code}"),
            None => unreachable::of(url, &fault),
        }
    })?;
    texts.insert(url.to_string(), (clock(), body.clone()));
    Ok(body)
}

/// [`text`] as `reads` takes it. One that does not read is not kept: asked again it may be whole, where the hour would have given the same
/// half of a page, or a page that said to come back later, each time.
fn read_as<T>(
    (fetch, texts): (&Fetch, &Mutex<Texts>),
    url: &str,
    (clock, pause): (fn() -> i64, Duration),
    reads: impl FnOnce(&str) -> Result<T, String>,
) -> Result<T, String> {
    let read = reads(&text(fetch, texts, url, clock, pause)?);
    if read.is_err() {
        texts.lock().unwrap_or_else(PoisonError::into_inner).remove(url);
    }
    read
}

impl Field {
    /// The field read from the kept lists; none until some are.
    pub fn read(&self) -> Option<&Rc<Read>> {
        self.read.as_ref()
    }

    fn write(&self, dir: &str, file: &str, s: &FieldSnapshot) {
        // A disk that refuses only means it is read again.
        if let (Some(root), Ok(text)) = (&self.root, field_store::encode(s)) {
            let _ = root.create_dir(dir).and_then(|()| root.write(file, text.as_bytes()));
        }
    }

    /// `archive(s)`: a reading kept by its day, so a past format reads the same lists again.
    fn archive(&self, s: &FieldSnapshot) {
        let dir = format!("{DIR}/{}", field_store::FOLDER);
        self.write(&dir, &format!("{dir}/{}", s.archived_as()), s);
    }

    /// `load()`: the kept snapshot read once, the first time anything asks.
    fn load(&mut self, app: &App) {
        if std::mem::replace(&mut self.loaded, true) {
            return;
        }
        let Some(root) = self.root.clone() else { return };
        let read = move || {
            let kept = root.read(FILE).ok().and_then(|b| String::from_utf8(b).ok());
            kept.as_deref().and_then(field_store::decode)
        };
        if self.fetch.is_none() {
            if let Some(snapshot) = read() {
                self.adopt(app, snapshot);
            }
            return;
        }
        // The file is read where its lists are grouped: no disk holds the window.
        let (tell, waker, cards) = (self.tell.clone(), app.waker.clone(), app.builder.cards.clone());
        let began = thread::Builder::new().name("the field".to_string()).spawn(move || {
            if let Some(snapshot) = read() {
                let own = named(&cards, &snapshot.decks());
                let _ = tell.send(Found::Grouped(Box::new(grouped(snapshot, &own))));
                waker.wake();
            }
        });
        self.loaded = began.is_ok();
    }

    /// The field made `snapshot`, grouped on a thread when a window is there to be woken.
    fn adopt(&mut self, app: &App, snapshot: FieldSnapshot) {
        let cards = named(&app.builder.cards, &snapshot.decks());
        if self.fetch.is_none() {
            self.settle(grouped(snapshot, &cards));
            return;
        }
        let (tell, waker) = (self.tell.clone(), app.waker.clone());
        // One that does not start leaves the field as it was, to be read again.
        let _ = thread::Builder::new().name("the field".to_string()).spawn(move || {
            let _ = tell.send(Found::Grouped(Box::new(grouped(snapshot, &cards))));
            waker.wake();
        });
    }

    fn settle(&mut self, read: Read) {
        self.read = Some(Rc::new(read));
        self.revision += 1;
    }

    /// `fetch(format)`: the last weeks' lists asked for.
    fn ask(&mut self, app: &App, format: DeckFormat) {
        if self.reading {
            return;
        }
        let Some(fetch) = self.fetch.clone() else {
            self.problem = Some("The field cannot be read here.".to_string());
            return;
        };
        self.reading = true;
        self.problem = None;
        let (tell, waker, texts) = (self.tell.clone(), app.waker.clone(), Arc::clone(&self.texts));
        let (clock, pause) = (self.clock, self.pause);
        let asked = move || {
            let page = |tier: i32, page: i32| {
                let url = tournaments::page_url(tier, page);
                read_as((&fetch, &texts), &url, (clock, pause), |body| tournament_decks::parse(body, tier))
            };
            let read = tournaments::recent((TIER, DAYS, Some(format), PAGES), clock(), page);
            let got = if !read.decks.is_empty() {
                Ok(read.decks)
            } else if let Some(why) = read.problems.first() {
                Err(format!("YGOPRODeck could not be read: {why}"))
            } else {
                let left = real_lists::left_words(&read.left);
                Err(format!("No {} results at tier {TIER}+ in the last {DAYS} days.{left}", format.name()))
            };
            let _ = tell.send(Found::Lists(format, got));
            waker.wake();
        };
        if let Err(why) = thread::Builder::new().name("tournament lists".to_string()).spawn(asked) {
            self.reading = false;
            self.problem = Some(format!("{SITE}: {why}"));
        }
    }

    /// The lists that came: those the list in force allows kept as the field, and every one of them archived.
    fn came(&mut self, app: &App, format: DeckFormat, decks: &[TournamentDeck]) {
        let cards = &app.builder.cards;
        let of = |region: Format| field_legality::check(decks, &|id| cards.by_id(id), region).0;
        let kept = field_legality::format_of(format).map_or_else(|| decks.to_vec(), of);
        let at = (self.clock)();
        let whole = FieldSnapshot::of(at, format, TIER, DAYS, decks);
        self.archive(&whole);
        if kept.is_empty() {
            self.problem = Some(format!("Every list read is illegal under today's {} list.", format.name()));
            return;
        }
        let s = FieldSnapshot::of(at, format, TIER, DAYS, &kept);
        self.loaded = true;
        self.write(DIR, FILE, &s);
        self.adopt(app, s);
    }

    /// What the threads found taken in. Whether it changes anything.
    fn take(&mut self, app: &App) -> bool {
        let mut any = false;
        while let Ok(found) = self.found.try_recv() {
            any = true;
            match found {
                Found::Grouped(read) => self.settle(*read),
                Found::Lists(format, got) => {
                    self.reading = false;
                    match got {
                        Ok(decks) => self.came(app, format, &decks),
                        Err(why) => self.problem = Some(why),
                    }
                }
            }
        }
        any
    }

    /// `ask(deck)`: a deck against the strategy most like it, and how alike they are; none until a field is read, or for a
    /// deck with no Main Deck.
    pub fn against(&self, cards: &CardIndex, deck: &Deck) -> Option<(StrategyRatios, f64)> {
        let read = self.read.as_ref().filter(|_| !deck.main.is_empty())?;
        let decks: Vec<TournamentDeck> = read.clusters.iter().flat_map(|c| c.decks.iter().cloned()).collect();
        let weigh = field_shares::budget(&decks);
        let find = |id: CardId| cards.by_id(id);
        let (closest, alike) = strategy_ratios::closest(&read.clusters, deck, &find)?;
        Some((StrategyRatios::of(&closest.name, &closest.decks, Some(deck), &find, &weigh), alike))
    }
}

/// What the site's pages are read with, on whichever thread wants them.
#[derive(Clone)]
pub(crate) struct Site {
    fetch: Option<Fetch>,
    texts: Arc<Mutex<Texts>>,
    clock: fn() -> i64,
    pause: Duration,
}

impl Site {
    /// `fetched(url)`: what a page says as `reads` takes it, or why it was not read, in words.
    pub fn read<T>(&self, url: &str, reads: impl FnOnce(&str) -> Result<T, String>) -> Result<T, String> {
        let Some(fetch) = &self.fetch else { return Err(unreachable::of(url, &banlists::offline())) };
        read_as((fetch, &self.texts), url, (self.clock, self.pause), reads)
    }

    /// `page(tier, page)`: a page of a tier's lists, newest first.
    pub fn page(&self, tier: i32, page: i32) -> Result<Vec<TournamentDeck>, String> {
        self.read(&tournaments::page_url(tier, page), |body| tournament_decks::parse(body, tier))
    }

    /// The time it goes by.
    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Another address found to say `body` too, so that it is not asked for again.
    pub fn also(&self, url: &str, body: &str) {
        let mut texts = self.texts.lock().unwrap_or_else(PoisonError::into_inner);
        texts.insert(url.to_string(), (self.now(), body.to_string()));
    }
}

/// The site, as the field reads it.
pub(crate) fn site(app: &mut App) -> Site {
    app.with(|field: &mut Field, _| Site {
        fetch: field.fetch.clone(),
        texts: Arc::clone(&field.texts),
        clock: field.clock,
        pause: field.pause,
    })
}

/// `keep(s, read)`: a field just read made the latest, and archived by its day with every list found, legal or not.
pub(crate) fn keep(app: &mut App, s: FieldSnapshot, read: &[TournamentDeck]) {
    app.with(|field: &mut Field, app| {
        field.archive(&s.whole(read));
        field.loaded = true;
        field.write(DIR, FILE, &s);
        field.adopt(app, s);
    });
}

/// `archive(s)`.
pub(crate) fn archive(app: &mut App, s: &FieldSnapshot) {
    app.with(|field: &mut Field, _| field.archive(s));
}

/// `archived()`: the fields kept by day, their files' names.
pub(crate) fn archived(app: &App) -> Vec<String> {
    let dir = format!("{DIR}/{}/", field_store::FOLDER);
    let files = app.folder.as_ref().and_then(|root| root.files(dir.trim_end_matches('/')).ok()).unwrap_or_default();
    files.iter().filter_map(|path| path.strip_prefix(&dir).map(String::from)).collect()
}

/// `archived(key)`: one of them read back; none when it does not read.
pub(crate) fn archived_as(app: &App, key: &field_store::Key) -> Option<FieldSnapshot> {
    let file = field_store::name(&key.day, &key.format, key.tier, key.days);
    let bytes = app.folder.as_ref()?.read(&format!("{DIR}/{}/{file}", field_store::FOLDER)).ok()?;
    field_store::decode(&String::from_utf8(bytes).ok()?)
}

/// From now on the lists are asked for by `fetch`, `pause` between two requests; a kept field is read when it is wanted.
pub fn fetched_by(app: &mut App, fetch: Fetch) {
    paced_by(app, fetch, PAUSE);
}

/// [`fetched_by`], with a pause of one's own.
pub fn paced_by(app: &mut App, fetch: Fetch, pause: Duration) {
    app.with(|field: &mut Field, _| (field.fetch, field.pause) = (Some(fetch), pause));
}

/// The kept field read, the first time a page wants it.
pub fn load(app: &mut App) {
    app.with(|field: &mut Field, app| field.load(app));
}

/// "Read the field": what is played now, asked for.
pub fn read_again(app: &mut App) {
    let format = format(app);
    app.with(|field: &mut Field, app| field.ask(app, format));
}

/// What the threads found taken in. Whether it changes anything.
pub(crate) fn follow(app: &mut App) -> bool {
    app.held::<Field>().is_some() && app.with(|field: &mut Field, app| field.take(app))
}

/// The builder's deck held against the strategy it is most like (`CardWorth`'s `field.ask`), while a card of the pool is
/// read: the kept field with it, and again only when the deck or the field is another. Whether that changed anything.
pub(crate) fn beside(app: &mut App) -> bool {
    if app.folder.is_none() || app.builder.inspected().is_none() {
        return false;
    }
    load(app);
    let like = app.with(|field: &mut Field, app| {
        let now = (field.revision, app.builder.cards.size(), &app.builder.deck);
        if field.read.is_none() || field.asked.as_ref().is_some_and(|(r, n, d)| (*r, *n, d) == now) {
            return None;
        }
        field.asked = Some((now.0, now.1, now.2.clone()));
        let found = field.against(&app.builder.cards, &app.builder.deck).filter(|(_, alike)| *alike >= ALIKE);
        Some(found.map(|(ratios, _)| ratios))
    });
    let Some(like) = like else { return false };
    app.builder.like = like;
    true
}

/// `appFormat`: what is played, as the field is read for it: Genesys is played on the TCG's region, so it is asked for by
/// name.
fn format(app: &App) -> DeckFormat {
    match app.builder.format {
        _ if app.settings().genesys => DeckFormat::Genesys,
        Format::Ocg => DeckFormat::Ocg,
        Format::Tcg => DeckFormat::Tcg,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// Half a page, or one that says to come back later, was given again for an hour, whoever asked.
    #[test]
    fn a_page_that_does_not_read_is_asked_for_again_and_one_that_does_is_not() {
        let asked = Arc::new(AtomicUsize::new(0));
        let counts = Arc::clone(&asked);
        let fetch: Fetch = Arc::new(move |_| {
            let first = counts.fetch_add(1, Ordering::SeqCst) == 0;
            Ok(if first { "[1, 2" } else { "[1, 2]" }.to_string())
        });
        let texts = Mutex::new(Texts::default());
        let whole = |body: &str| if body.ends_with(']') { Ok(body.len()) } else { Err("half of it".to_string()) };
        let reads = || read_as((&fetch, &texts), "https://made-up.example/", (|| 5, Duration::ZERO), whole);
        assert_eq!(reads(), Err("half of it".into()));
        assert_eq!((reads(), reads()), (Ok(6), Ok(6)));
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }
}
