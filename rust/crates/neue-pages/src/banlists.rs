//! Every Forbidden & Limited list, by date (`banlist/BanlistCenter.kt`): read from Yugipedia's list pages and kept in
//! `<data>/banlists/`, a cache of this device's alone, never synced or backed up, so a broken or missing file is only a
//! fetch away. With them, the two categories that say where a card was printed, a second opinion on the pool.
//!
//! Fetched on a thread of its own, one fetch at a time, each request after a pause: the category, then only the pages not
//! kept yet, since a list never changes once it has ended, and the one in force weekly. What failed is said in words, and
//! the lists kept stay in use. How a page is asked for is the window's to hand over ([`Banlists::fetched_by`]); a scene and
//! a test have none, and nothing is fetched.

use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use neue_core::ai::wire::unreachable::{self, Fault};
use neue_core::cards::banlist_store::{self as store, BanlistDoc};
use neue_core::cards::banlists::{self, BanlistHistory};
use neue_core::cards::region_check::{self, RegionDoc, RegionNames};
use neue_core::model::card::Format;
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

use crate::library;
use crate::shell::{App, Held};

/// How the words at an address are got, on whatever thread asks.
pub type Fetch = Arc<dyn Fn(&str) -> Result<String, Fault> + Send + Sync>;

/// `NeueHolders.banlists`: the folder, in the preview's own.
const DIR: &str = "banlists";
/// A category of 500 a page needs one; a guard against an answer that never ends (`MAX_CATEGORY_PAGES`).
const MAX_CATEGORY_PAGES: usize = 10;
/// Between two requests to Yugipedia.
const PAUSE: Duration = Duration::from_secs(1);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn at(region: Format) -> usize {
    usize::from(region == Format::Ocg)
}

/// Now, in epoch milliseconds.
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// `BanlistCenter`: what is kept, read again from Yugipedia when it is due. Safe from any thread.
pub struct BanlistCenter {
    root: Option<DataRoot>,
    fetch: Option<Fetch>,
    clock: fn() -> i64,
    /// How far ahead of UTC the device is at a moment.
    zone: fn(i64) -> i64,
    pause: Duration,
    /// Each region's lists, and whether they were read from the disk.
    docs: Mutex<[(bool, Option<BanlistDoc>); 2]>,
    one_at_a_time: Mutex<()>,
}

impl BanlistCenter {
    /// The lists kept in `root`, fetched by `fetch`, `pause` between two requests.
    pub fn new(root: Option<DataRoot>, fetch: Option<Fetch>, clock: fn() -> i64, pause: Duration) -> Self {
        BanlistCenter { root, fetch, clock, zone: |_| 0, pause, docs: Mutex::default(), one_at_a_time: Mutex::new(()) }
    }

    /// The day it is where the device is, `yyyy-MM-dd`.
    fn today(&self) -> String {
        let now = (self.clock)();
        library::day(now.saturating_add((self.zone)(now)))
    }

    fn read(&self, file: &str) -> Option<String> {
        String::from_utf8(self.root.as_ref()?.read(&format!("{DIR}/{file}")).ok()?).ok()
    }

    /// Written whole; a disk that refuses only means it is fetched again.
    fn write(&self, file: &str, text: &str) {
        if let Some(root) = &self.root {
            let _ = root.create_dir(DIR).and_then(|()| root.write(&format!("{DIR}/{file}"), text.as_bytes()));
        }
    }

    /// `stored(region)`: what is kept, read from the disk the first time.
    pub fn stored(&self, region: Format) -> Option<BanlistDoc> {
        let mut docs = lock(&self.docs);
        let (read, doc) = &mut docs[at(region)];
        if !std::mem::replace(read, true) {
            *doc = self.read(&store::file(region)).as_deref().and_then(store::decode);
        }
        doc.clone()
    }

    /// `use(region, doc)`: `doc` held as the region's lists for this run, and not written.
    pub fn hold(&self, region: Format, doc: BanlistDoc) {
        lock(&self.docs)[at(region)] = (true, Some(doc));
    }

    /// `refresh(region)`: what is due read and kept, once a fetch under way has ended; the problem in words, or none.
    pub fn refresh(&self, region: Format) -> Option<String> {
        let _turn = lock(&self.one_at_a_time);
        let before = self.stored(region);
        if !store::stale(before.as_ref(), (self.clock)()) {
            return None;
        }
        self.run(region, before.as_ref())
    }

    fn get(&self, url: &str) -> Result<String, String> {
        let got = self.fetch.as_ref().map_or_else(|| Err(offline()), |fetch| fetch(url));
        got.map_err(|fault| unreachable::of(url, &fault))
    }

    fn run(&self, region: Format, before: Option<&BanlistDoc>) -> Option<String> {
        let name = region.name();
        // The category: every list page of the region.
        let mut titles: Vec<String> = Vec::new();
        let mut from: Option<String> = None;
        for asked in 0..MAX_CATEGORY_PAGES {
            if asked > 0 {
                thread::sleep(self.pause);
            }
            let body = match self.get(&store::category_url(region, from.as_deref())) {
                Ok(body) => body,
                Err(why) => return Some(format!("Could not read Yugipedia's list of {name} banlists. {why}")),
            };
            let Some(members) = store::members(&body) else {
                let shape = "came back in a shape the app cannot read.";
                return Some(format!("Yugipedia's list of {name} banlists {shape}"));
            };
            titles.extend(members.titles);
            from = members.continue_from;
            if from.is_none() {
                break;
            }
        }
        if titles.is_empty() {
            return Some(format!("Yugipedia lists no {name} banlists just now."));
        }
        // The pages due, a batch at a time.
        let due = store::pages(before, &titles, &self.today(), (self.clock)());
        let (mut read, mut failed) = (Vec::new(), Vec::new());
        let mut problem = None;
        for batch in due.chunks(store::BATCH) {
            thread::sleep(self.pause);
            let Some(url) = store::pages_url(batch) else { break };
            let body = match self.get(&url) {
                Ok(body) => body,
                Err(why) => {
                    problem = Some(format!("Could not read every {name} banlist from Yugipedia. {why}"));
                    break;
                }
            };
            let Some(pages) = store::pages_answer(&body) else {
                problem = Some("Yugipedia's banlist pages came back in a shape the app cannot read.".to_string());
                break;
            };
            for title in batch {
                // MediaWiki answers with the title as it keeps it: matched back ignoring underscores.
                let sent = pages.iter().find(|(t, text)| t == title && text.is_some());
                let sent = sent.or_else(|| pages.iter().find(|(t, _)| t.replace('_', " ") == *title));
                let Some(text) = sent.and_then(|(_, text)| text.as_deref()) else {
                    failed.push((title.clone(), format!("Yugipedia sent no text for {title}.")));
                    continue;
                };
                let outcome = banlists::read(title, text, Some(region));
                if let Some(list) = outcome.list {
                    read.push(list);
                } else {
                    let why = outcome.problem.unwrap_or_else(|| format!("{title} could not be read."));
                    failed.push((title.clone(), why));
                }
            }
        }
        // A fetch cut short keeps what it read, but the category is not marked read: the next ask carries on.
        let whole = problem.is_none().then_some(titles.as_slice());
        let doc = store::merge(before, region, whole, &read, &failed, (self.clock)());
        if let Ok(text) = store::encode(&doc) {
            self.write(&store::file(region), &text);
        }
        self.hold(region, doc);
        problem
    }

    /// `storedRegions()`: where cards were printed, as kept.
    pub fn stored_regions(&self) -> Option<RegionDoc> {
        self.read(region_check::FILE).as_deref().and_then(region_check::decode)
    }

    /// `regions()`: the two categories, read again when a week old, about sixty requests a pause apart; none when what is
    /// kept is fresh or they could not be read whole.
    pub fn renew_regions(&self) -> Option<RegionDoc> {
        let _turn = lock(&self.one_at_a_time);
        if self.stored_regions().is_some_and(|doc| !doc.stale((self.clock)())) {
            return None;
        }
        let tcg = self.category(region_check::TCG_CATEGORY)?;
        let ocg = self.category(region_check::OCG_CATEGORY)?;
        let doc = RegionDoc { checked: (self.clock)(), tcg, ocg, ..RegionDoc::default() };
        if let Ok(text) = region_check::encode(&doc) {
            self.write(region_check::FILE, &text);
        }
        Some(doc)
    }

    /// Every title in a category; none when a page of it could not be read, or it never ends.
    fn category(&self, name: &str) -> Option<Vec<String>> {
        let mut titles = Vec::new();
        let mut from: Option<String> = None;
        for page in 0..region_check::MAX_PAGES {
            if page > 0 {
                thread::sleep(self.pause);
            }
            let body = self.get(&region_check::category_url(name, from.as_deref())).ok()?;
            let got = store::members_kept(&body, |_| true)?;
            titles.extend(got.titles);
            match got.continue_from {
                Some(next) => from = Some(next),
                None => return Some(titles),
            }
        }
        None
    }
}

/// `cards` with the regions Yugipedia agrees they were never printed in (`CardRepository.useRegions`); none when that is no
/// change to any.
pub fn confirmed(cards: &CardIndex, names: &RegionNames) -> Option<CardIndex> {
    let mut changed = false;
    let over = cards.cards().iter().map(|card| {
        let sure = names.confirm(card);
        changed |= sure.is_some();
        sure.unwrap_or_else(|| card.clone())
    });
    let over = over.collect();
    changed.then(|| CardIndex::build(over))
}

/// The pool `cards` with what is kept of the regions in `root` laid over it, as a pool loaded later is built with it; none
/// when that is no change.
pub fn with_regions(root: &DataRoot, cards: &CardIndex) -> Option<CardIndex> {
    let kept = BanlistCenter::new(Some(root.clone()), None, now, PAUSE).stored_regions()?;
    confirmed(cards, &kept.names())
}

/// What a thread found.
enum Found {
    Lists(Format, Option<BanlistDoc>, Option<String>),
    Regions(RegionDoc),
}

/// Why nothing is read where there is no way out.
pub(crate) fn offline() -> Fault {
    Fault {
        kind: Some("IOException".to_string()),
        message: Some("network is unreachable".to_string()),
        illegal_state: false,
        cause: None,
    }
}

/// The lists as the pages read them, and what is being fetched.
pub struct Banlists {
    center: Arc<BanlistCenter>,
    tell: Sender<Found>,
    found: Receiver<Found>,
    /// Each region's lists, once it was asked for and answered, and what went wrong then.
    lists: [Option<Lists>; 2],
    /// Whether it is being read now.
    asked: [bool; 2],
}

/// A region's lists as they were last read, or none, and why not.
#[derive(Clone, Default)]
pub struct Lists {
    /// The lists; none when none are kept.
    pub history: Option<Rc<BanlistHistory>>,
    /// What went wrong when they were last fetched.
    pub problem: Option<String>,
}

impl Held for Banlists {
    fn make(app: &App) -> Self {
        Banlists::over(BanlistCenter::new(app.folder.clone(), None, now, PAUSE))
    }
}

impl Banlists {
    fn over(center: BanlistCenter) -> Self {
        let (tell, found) = channel();
        Banlists { center: Arc::new(center), tell, found, lists: [None, None], asked: [false; 2] }
    }

    /// `region`'s lists, when they were read (`BanlistCenter.history`).
    pub fn of(&self, region: Format) -> Option<&Lists> {
        self.lists[at(region)].as_ref()
    }

    /// `BanlistCenter.kept`: `region`'s lists as they are kept, whatever their age: nothing is asked for.
    pub(crate) fn kept(&self, region: Format) -> Lists {
        let history = self.center.stored(region).map(|doc| BanlistHistory::new(region, &doc.lists));
        Lists { history: history.filter(|h| !h.is_empty()).map(Rc::new), problem: None }
    }

    /// `BanlistCenter.due`: whether `region`'s lists are to be read again.
    pub(crate) fn due(&self, region: Format) -> bool {
        store::stale(self.center.stored(region).as_ref(), (self.center.clock)())
    }

    /// Whether there is a way out for them.
    pub(crate) fn fetches(&self) -> bool {
        self.center.fetch.is_some()
    }

    /// `region`'s lists made `doc` for this run, and never written.
    pub fn hold(&mut self, region: Format, doc: BanlistDoc) {
        self.center.hold(region, doc.clone());
        self.keep(region, Some(doc), None);
    }

    fn keep(&mut self, region: Format, doc: Option<BanlistDoc>, problem: Option<String>) {
        let history = doc.map(|doc| BanlistHistory::new(region, &doc.lists)).filter(|h| !h.is_empty());
        self.lists[at(region)] = Some(Lists { history: history.map(Rc::new), problem });
        self.asked[at(region)] = false;
    }

    /// `region`'s lists asked for, read again first when that is due (`BanlistCenter.ensure`): on a thread, which wakes the
    /// window when they are here. Asked once until then, and answered for as long as the app is open.
    fn ask(&mut self, app: &App, region: Format) {
        if self.asked[at(region)] || self.lists[at(region)].is_some() {
            return;
        }
        self.asked[at(region)] = true;
        let (center, tell, waker) = (Arc::clone(&self.center), self.tell.clone(), app.waker.clone());
        let read = move || {
            let problem = center.refresh(region);
            let _ = tell.send(Found::Lists(region, center.stored(region), problem));
            waker.wake();
        };
        // With no way out there is nothing to wait for.
        if self.center.fetch.is_none() {
            read();
        } else if let Err(why) = thread::Builder::new().name("banlists".to_string()).spawn(read) {
            self.keep(region, self.center.stored(region), Some(why.to_string()));
        }
    }
}

/// From now on the lists are fetched by `fetch`; where cards were printed is read again now, when that is due.
pub fn fetched_by(app: &mut App, fetch: Fetch) {
    app.with(|lists: &mut Banlists, app| {
        let center = BanlistCenter::new(app.folder.clone(), Some(fetch), now, PAUSE);
        *lists = Banlists::over(BanlistCenter { zone: app.zone, ..center });
        if app.folder.is_none() {
            return;
        }
        let (center, tell, waker) = (Arc::clone(&lists.center), lists.tell.clone(), app.waker.clone());
        // One that does not start is asked for again the next time the app opens.
        let _ = thread::Builder::new().name("regions".to_string()).spawn(move || {
            if let Some(doc) = center.renew_regions() {
                let _ = tell.send(Found::Regions(doc));
                waker.wake();
            }
        });
    });
}

/// `region`'s lists asked for, so they are here when they are wanted (`BanlistCenter.warm`, `ensure`).
pub fn ask(app: &mut App, region: Format) {
    app.with(|lists: &mut Banlists, app| {
        lists.ask(app, region);
        lists.take(app);
    });
}

/// What the threads found taken in. Whether it changes anything.
pub(crate) fn follow(app: &mut App) -> bool {
    app.held::<Banlists>().is_some() && app.with(|lists: &mut Banlists, app| lists.take(app))
}

impl Banlists {
    fn take(&mut self, app: &mut App) -> bool {
        let mut any = false;
        while let Ok(found) = self.found.try_recv() {
            match found {
                Found::Lists(region, doc, problem) => {
                    self.keep(region, doc, problem);
                    any = true;
                }
                Found::Regions(doc) => {
                    if let Some(cards) = confirmed(&app.builder.cards, &doc.names()) {
                        app.builder.renew_pool(cards);
                        any = true;
                    }
                }
            }
        }
        any
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::model::card::Card;

    /// A day in 2026, by its milliseconds.
    fn noon() -> i64 {
        1_782_000_000_000
    }

    const CATEGORY: &str = r#"{"query":{"categorymembers":[
        {"ns":0,"title":"April 2026 Lists (TCG)"},{"ns":0,"title":"January 2026 Lists (TCG)"}]}}"#;

    fn page(title: &str, start: &str, name: &str) -> String {
        let text =
            format!("{{{{Limitation list\\n| medium = TCG\\n| start_date = {start}\\n| forbidden =\\n{name}\\n}}}}");
        format!(r#"{{"title":"{title}","revisions":[{{"*":"{text}"}}]}}"#)
    }

    fn center(root: &DataRoot, fetch: impl Fn(&str) -> Result<String, Fault> + Send + Sync + 'static) -> BanlistCenter {
        BanlistCenter::new(Some(root.clone()), Some(Arc::new(fetch)), noon, Duration::ZERO)
    }

    fn refused() -> Fault {
        let message = Some("yugipedia.com answered 503 Service Unavailable".to_string());
        Fault { kind: Some("IllegalStateException".into()), message, illegal_state: true, cause: None }
    }

    #[test]
    fn the_lists_are_read_once_kept_and_read_again_only_when_a_week_old() {
        let scratch = DataRoot::scratch().expect("a folder");
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&asked);
        let answer = move |url: &str| {
            lock(&seen).push(url.to_string());
            if url.contains("categorymembers") {
                return Ok(CATEGORY.to_string());
            }
            let pages = [
                page("April 2026 Lists (TCG)", "April 6, 2026", "Bell of Tin"),
                page("January 2026 Lists (TCG)", "January 5, 2026", "Lamp of Tin"),
            ];
            Ok(format!(r#"{{"query":{{"pages":[{}]}}}}"#, pages.join(",")))
        };
        let lists = center(scratch.root(), answer);
        assert_eq!(lists.refresh(Format::Tcg), None);
        assert_eq!(lock(&asked).len(), 2, "the category, and both pages at once");
        assert_eq!(lists.refresh(Format::Tcg), None);
        assert_eq!(lock(&asked).len(), 2, "fresh, so nothing more is asked");
        // Another run finds them on the disk.
        let again = center(scratch.root(), |_| panic!("nothing is due"));
        assert_eq!(again.refresh(Format::Tcg), None);
        let doc = again.stored(Format::Tcg).expect("kept");
        let history = BanlistHistory::new(Format::Tcg, &doc.lists);
        let on = |day| history.as_of(day).map(|list| list.title.clone());
        assert_eq!(on("2026-02-01").as_deref(), Some("January 2026 Lists (TCG)"));
        assert_eq!(on("2026-04-06").as_deref(), Some("April 2026 Lists (TCG)"));
        assert_eq!(again.stored(Format::Ocg).map(|d| d.lists.len()), None);
    }

    #[test]
    fn the_day_is_the_devices_own() {
        let in_zone = |zone| BanlistCenter { zone, ..BanlistCenter::new(None, None, noon, Duration::ZERO) }.today();
        assert_eq!(in_zone(|_| 0), "2026-06-21");
        assert_eq!(in_zone(|_| -3_600_000), "2026-06-20");
    }

    #[test]
    fn a_fetch_that_fails_is_said_and_keeps_what_was_there() {
        let scratch = DataRoot::scratch().expect("a folder");
        let none = center(scratch.root(), |_| Err(refused()));
        assert_eq!(
            none.refresh(Format::Ocg).as_deref(),
            Some("Could not read Yugipedia's list of OCG banlists. yugipedia.com answered 503 Service Unavailable")
        );
        assert!(none.stored(Format::Ocg).is_none());
        // The category read, its pages not: said, and asked for again, since the category is not marked read.
        let half = center(scratch.root(), |url| {
            if url.contains("categorymembers") { Ok(CATEGORY.to_string()) } else { Err(refused()) }
        });
        let said = half.refresh(Format::Tcg).expect("a problem");
        assert!(said.starts_with("Could not read every TCG banlist from Yugipedia. "), "{said}");
        assert!(store::stale(half.stored(Format::Tcg).as_ref(), noon()));
        let odd = center(scratch.root(), |_| Ok("<html>".to_string()));
        let said = odd.refresh(Format::Tcg);
        let shape = "Yugipedia's list of TCG banlists came back in a shape the app cannot read.";
        assert_eq!(said.as_deref(), Some(shape));
        let bare = center(scratch.root(), |_| Ok(r#"{"query":{"categorymembers":[]}}"#.to_string()));
        assert_eq!(bare.refresh(Format::Tcg).as_deref(), Some("Yugipedia lists no TCG banlists just now."));
    }

    #[test]
    fn where_cards_were_printed_is_read_page_by_page_and_kept_for_a_week() {
        let scratch = DataRoot::scratch().expect("a folder");
        let lists = center(scratch.root(), |url| {
            Ok(if url.contains("cmcontinue") {
                r#"{"query":{"categorymembers":[{"ns":0,"title":"Bell of Tin"}]}}"#
            } else {
                r#"{"continue":{"cmcontinue":"x"},"query":{"categorymembers":[{"ns":0,"title":"Lamp of Tin"}]}}"#
            }
            .to_string())
        });
        let doc = lists.renew_regions().expect("read");
        assert_eq!((doc.tcg.as_slice(), doc.ocg.len()), (["Lamp of Tin".into(), "Bell of Tin".into()].as_slice(), 2));
        assert!(lists.renew_regions().is_none(), "fresh");
        assert_eq!(lists.stored_regions().expect("kept").tcg.len(), 2);
        // One that breaks half way keeps nothing.
        let scratch = DataRoot::scratch().expect("a folder");
        let cut = center(scratch.root(), |url| if url.contains("OCG") { Err(refused()) } else { Ok(CATEGORY.into()) });
        assert!(cut.renew_regions().is_none() && cut.stored_regions().is_none());
    }

    #[test]
    fn regions_that_change_no_card_are_no_change() {
        let card = Card { name: "Bell of Tin".into(), ..Card::default() };
        assert!(confirmed(&CardIndex::build(vec![card]), &RegionDoc::default().names()).is_none());
    }
}
