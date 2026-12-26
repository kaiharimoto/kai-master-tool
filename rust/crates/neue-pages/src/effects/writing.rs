//! Effects written (`effects/Effects.kt`): a card's script compiled again when it is, on a thread; the library as every world sees
//! it, at `lib/effects/`; and the list of what the person asked to have written, which alone lets Ai write a card.

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::chat::Usage;
use neue_core::ai::providers::prices::Price;
use neue_core::backup::paths::{helper, source_of};
use neue_core::duel::effects::fx_asks::{FxAsked, FxMeter, FxRequest};
use neue_core::duel::effects::fx_library::{self, ASKED, FOLDER, FxEntry, MOST_SCRIPTS, MOUNT};
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::search::card_index::CardIndex;
use neue_core::world::world::AI;

use super::{Effects, canonical, compile, text, told};
use crate::shell::App;
use crate::work::{Came, Work};
use crate::world::WorldMount;

/// What is compiled.
#[derive(Clone)]
enum Does {
    Card(i32),
    /// Every card whose source loads this helper.
    Helper(String),
}

/// One thing compiled on a thread, and what it came to.
type Compiled = Vec<FxEntry>;

/// What is being compiled, what waits, and what was said of the last few.
#[derive(Default)]
pub(super) struct Compiling {
    next: u64,
    waits: VecDeque<(u64, Does)>,
    at_work: Option<(u64, Does, Work<Compiled>)>,
    said: VecDeque<(u64, Outcome)>,
    /// What a file of the library written in a world asked to have compiled, until whoever wrote it hears of it, and
    /// whether that is a tool of Ai's.
    written: Vec<(String, u64, bool)>,
}

/// What compiling came to: the words of it, and the card's entry when it was one.
#[derive(Debug, Clone)]
pub(crate) struct Outcome {
    pub words: String,
    pub entry: Option<FxEntry>,
}

/// Outcomes nobody took that are kept.
const KEPT: usize = 32;

/// A session writing what the person asked for (`Effects.Authoring`): what its cards cost is counted from its meter.
pub(super) struct Authoring {
    session: String,
    request: String,
    meter: FxMeter,
    model: Option<String>,
    price: Option<&'static Price>,
}

/// What a write to the library is judged by, shared with its place in the worlds, which has no way to the app.
#[derive(Default)]
pub(super) struct Gate {
    asked: FxAsked,
    cards: HashSet<i32>,
    pool: Arc<CardIndex>,
}

impl Effects {
    /// `compile(card)`: a card compiled and checked now, though it did not change. What it comes to is under the number given.
    pub(crate) fn compile(&mut self, app: &App, card: i32) -> u64 {
        self.compiles(app, Does::Card(canonical(app, card)))
    }

    fn compiles(&mut self, app: &App, does: Does) -> u64 {
        self.compiling.next += 1;
        let ticket = self.compiling.next;
        self.compiling.waits.push_back((ticket, does));
        self.next_compiled(app);
        ticket
    }

    fn next_compiled(&mut self, app: &App) {
        if self.compiling.at_work.is_some() {
            return;
        }
        let Some((ticket, does)) = self.compiling.waits.pop_front() else { return };
        let Some(root) = app.folder.clone() else { return self.say(ticket, "There is no folder to keep it in.", None) };
        let (pool, what) = (app.builder.cards.clone(), does.clone());
        let begun = Work::begin("an effect compiled", app.waker.clone(), move |_, tell| {
            let cards = match what {
                Does::Card(card) => vec![card],
                Does::Helper(rel) => compile::users(&root, &rel),
            };
            tell.say(cards.into_iter().map(|card| compile::read_one(&root, card, &pool, true)).collect());
        });
        match begun {
            Ok(work) => self.compiling.at_work = Some((ticket, does, work)),
            Err(why) => self.say(ticket, &why, None),
        }
    }

    fn say(&mut self, ticket: u64, words: &str, entry: Option<FxEntry>) {
        self.compiling.said.push_back((ticket, Outcome { words: words.to_string(), entry }));
        while self.compiling.said.len() > KEPT {
            self.compiling.said.pop_front();
        }
    }

    /// What `ticket` came to, once it is known; said once.
    pub(crate) fn outcome(&mut self, ticket: u64) -> Option<Outcome> {
        let at = self.compiling.said.iter().position(|(of, _)| *of == ticket)?;
        self.compiling.said.remove(at).map(|(_, said)| said)
    }

    /// The number of what the file `path` of a world, just written, asked to have compiled.
    pub(crate) fn written(&mut self, path: &str) -> Option<u64> {
        let at = self.compiling.written.iter().position(|(of, ..)| of == path)?;
        Some(self.compiling.written.remove(at).1)
    }

    /// What was compiled taken in. Whether anything changed.
    pub(super) fn take_compiled(&mut self, app: &App) -> bool {
        let mut changed = false;
        while let Some((ticket, does, work)) = &self.compiling.at_work {
            let Some(came) = work.next() else { break };
            let (ticket, does) = (*ticket, does.clone());
            match came {
                Came::Found(entries) => {
                    changed = true;
                    let words = match &does {
                        Does::Card(_) => entries.first().map(|e| told::outcome(e, &app.builder.cards)),
                        Does::Helper(rel) if entries.is_empty() => Some(format!("No card's script uses {rel} yet.")),
                        Does::Helper(rel) => {
                            let (n, s) = (entries.len(), if entries.len() == 1 { "" } else { "s" });
                            Some(format!("Compiled again the {n} card{s} that use {rel}."))
                        }
                    };
                    let one = entries.first().filter(|_| matches!(does, Does::Card(_))).cloned();
                    for entry in entries {
                        self.puts(entry);
                    }
                    self.say(ticket, &words.unwrap_or_default(), one);
                }
                Came::Died(why) => self.say(ticket, &format!("It could not be compiled: {why}"), None),
                Came::Over => {
                    self.compiling.at_work = None;
                    self.next_compiled(app);
                }
            }
        }
        if changed && self.reading.is_some() {
            // A reading under way may have read the card as it was.
            self.load(app);
        }
        changed
    }

    /// A card's entry in the library's place, or gone from it when nothing of it is left.
    fn puts(&mut self, entry: FxEntry) {
        let library = Arc::make_mut(&mut self.shelf);
        let empty = entry.source_hash.is_none() && entry.compiled.is_none() && entry.review.is_none();
        let at = library.entries.binary_search_by_key(&entry.card, |(card, _)| *card);
        match at {
            Ok(at) if empty => drop(library.entries.remove(at)),
            Ok(at) => library.entries[at].1 = entry,
            Err(_) if empty => {}
            Err(at) => library.entries.insert(at, (entry.card, entry)),
        }
        self.revision += 1;
        self.gate_moved();
    }

    /// What a write is judged by, as it is now.
    pub(super) fn gate_moved(&self) {
        let mut gate = self.gate.borrow_mut();
        gate.asked = self.shelf.asked.clone();
        gate.cards = self.shelf.entries.iter().map(|(card, _)| *card).collect();
    }

    pub(super) fn gate_pool(&self, pool: &Arc<CardIndex>) {
        self.gate.borrow_mut().pool = pool.clone();
    }

    // ---- what was asked for ------------------------------------------------------------------------------------------

    /// The asked list as it is to be changed: what its file holds now, which a sync may have brought since the library was read.
    /// One that is there and cannot be read is never written over.
    fn asked_now(&mut self, app: &App) -> Result<FxAsked, String> {
        let there = |root: &neue_profile::DataRoot| {
            root.file_path(&format!("{FOLDER}/{ASKED}")).is_ok_and(|path| path.exists())
        };
        let Some(root) = app.folder.as_ref().filter(|root| there(root)) else { return Ok(self.shelf.asked.clone()) };
        let read = text(root, ASKED);
        let read = read.and_then(|text| kotlinx::decode::<FxAsked>(&text, &fx_library::JSON).ok());
        let asked = read.ok_or_else(|| crate::tools::unread(&format!("{FOLDER}/{ASKED}")))?;
        Arc::make_mut(&mut self.shelf).unread.retain(|name| name != ASKED);
        Ok(asked)
    }

    fn keep_asked(&mut self, app: &App, next: FxAsked) -> Result<(), String> {
        if let Some(root) = &app.folder {
            let written = root
                .create_dir(FOLDER)
                .and_then(|()| root.write(&format!("{FOLDER}/{ASKED}"), next.encode().as_bytes()));
            written.map_err(|why| format!("The list of cards asked for could not be kept: {why}"))?;
        }
        Arc::make_mut(&mut self.shelf).asked = next;
        self.revision += 1;
        self.gate_moved();
        if self.reading.is_some() {
            self.load(app);
        }
        Ok(())
    }

    /// The list changed as its file holds it now, never as it was read: a sync may have just brought what another device asked.
    fn change_asked(&mut self, app: &App, change: impl FnOnce(&FxAsked) -> FxAsked) {
        let kept = self.asked_now(app).and_then(|now| {
            let next = change(&now);
            if next == now { Ok(()) } else { self.keep_asked(app, next) }
        });
        if let Err(why) = kept {
            self.problem = Some(why);
        }
    }

    fn canonical_all(app: &App, request: &FxRequest) -> FxRequest {
        let mut cards: Vec<i32> = Vec::new();
        for card in request.cards.iter().map(|c| canonical(app, *c)) {
            if !cards.contains(&card) {
                cards.push(card);
            }
        }
        FxRequest { cards, ..request.clone() }
    }

    /// `go(request, by)`: **the person's go**: what was asked for put on the list and kept; none for anyone else's, or for no card.
    ///
    /// # Errors
    ///
    /// The list cannot be read or written, in words.
    pub fn go(&mut self, app: &App, request: &FxRequest, by: &str) -> Result<Option<FxRequest>, String> {
        let request = Self::canonical_all(app, request);
        let Some(next) = self.asked_now(app)?.go(&request, by) else { return Ok(None) };
        self.keep_asked(app, next)?;
        Ok(Some(request))
    }

    /// `goProfile(request, crew, budget)`: the same by a crew's profile, within its budget of cards; what is said of it.
    ///
    /// # Errors
    ///
    /// It was not asked for, and why.
    pub fn go_profile(&mut self, app: &App, request: &FxRequest, crew: &str, budget: i32) -> Result<String, String> {
        let request = Self::canonical_all(app, request);
        match self.asked_now(app)?.go_profile(&request, crew, budget) {
            (None, why) => Err(why),
            (Some(next), words) => self.keep_asked(app, next).map(|()| words),
        }
    }

    /// `begin(session, request, spent, model, price)`: a conversation begins writing what was asked for; its rounds from here are
    /// what the cards cost. For whoever starts it, by the person's go.
    pub fn begin(
        &mut self,
        app: &App,
        session: &str,
        request: &FxRequest,
        spent: Usage,
        price: (Option<String>, Option<&'static Price>),
    ) {
        if let Some(was) = self.authoring.as_ref().map(|a| a.session.clone()) {
            self.ended(app, &was);
        }
        let (model, price) = price;
        let (session, request) = (session.to_string(), request.id.clone());
        self.authoring = Some(Authoring { session, request, meter: FxMeter::new(spent), model, price });
    }

    /// The cards it writes.
    pub(super) fn writing(&self) -> &[i32] {
        let of = self.authoring.as_ref().map(|a| &a.request);
        of.and_then(|id| self.shelf.asked.requests.iter().find(|r| r.id == *id)).map_or(&[], |r| &r.cards)
    }

    /// `checked(card, session, spent)`: a card checked in that conversation: the rounds since the last one are what it cost.
    pub fn checked(&mut self, app: &App, card: i32, session: &str, spent: &Usage) {
        let card = canonical(app, card);
        let asked = self.shelf.asked.of(card).is_some();
        let Some(a) = self.authoring.as_mut().filter(|a| a.session == session && asked) else { return };
        let (since, price, model) = (a.meter.since(spent), a.price, a.model.clone());
        self.change_asked(app, |list| list.spent(card, &since, price, model.as_deref()));
    }

    /// `ended(session)`: that conversation's run is over: the cards it never reached stay asked for, marked not started.
    pub fn ended(&mut self, app: &App, session: &str) {
        let Some(a) = self.authoring.take_if(|a| a.session == session) else { return };
        self.change_asked(app, |list| list.stopped(&a.request));
    }

    // ---- as the worlds see it ------------------------------------------------------------------------------------------

    /// `mount`: the library as every world sees it, at `lib/effects/`.
    pub(crate) fn mount(&self) -> Box<dyn WorldMount> {
        Box::new(Mount(self.gate.clone()))
    }

    /// A file of the library written or deleted in a world.
    fn changed(&mut self, app: &App, rel: &str, by: &str, deleted: bool) -> Option<String> {
        let Some(card) = source_of(rel) else {
            if helper(rel) {
                let ticket = self.compiles(app, Does::Helper(rel.to_string()));
                self.waits_for(rel, by, ticket);
            }
            return None;
        };
        if deleted {
            if let Some(root) = &app.folder {
                let _ = root.remove_file(&format!("{FOLDER}/{}", fx_library::json(card)));
            }
            self.puts(FxEntry::new(card));
            return Some(format!("Removed {card}'s script from the library."));
        }
        let own = canonical(app, card);
        if by == AI && self.shelf.asked.of(own).is_some() {
            self.change_asked(app, |list| list.started(own));
        }
        let ticket = self.compile(app, card);
        self.waits_for(rel, by, ticket);
        None
    }

    fn waits_for(&mut self, rel: &str, by: &str, ticket: u64) {
        let path = format!("{MOUNT}{rel}");
        self.compiling.written.retain(|(of, ..)| *of != path);
        self.compiling.written.push((path, ticket, by == AI));
    }

    /// What was compiled for a file the person saved, which nobody waits for and the World's terminal says.
    pub(super) fn unheard(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        let written = std::mem::take(&mut self.compiling.written);
        for (path, ticket, tool) in written {
            // A tool of Ai's asks for its own ([`Effects::written`]).
            match (!tool).then(|| self.outcome(ticket)).flatten() {
                Some(said) => out.push(said.words),
                None => self.compiling.written.push((path, ticket, tool)),
            }
        }
        out
    }
}

/// The library's place in the worlds.
struct Mount(Rc<RefCell<Gate>>);

impl WorldMount for Mount {
    fn prefix(&self) -> &str {
        MOUNT
    }

    fn dir(&self) -> String {
        FOLDER.to_string()
    }

    fn readable(&self, rel: &str) -> bool {
        fx_library::readable(rel)
    }

    fn writable(&self, rel: &str) -> bool {
        fx_library::writable(rel)
    }

    fn refuse(&self, rel: &str, by: &str) -> Option<String> {
        let gate = self.0.borrow();
        let card = source_of(rel);
        if let Some(card) = card {
            let own = gate.pool.by_id(CardId(card)).map_or(card, |c| c.id.0);
            if own != card {
                return Some(format!(
                    "{card} is an alternate artwork of {own}: write lib/effects/{own}.js \u{2014} every printing reads its card's one script."
                ));
            }
            if !gate.cards.contains(&card) && gate.cards.len() >= MOST_SCRIPTS {
                return Some(format!("The library holds at most {MOST_SCRIPTS} scripts."));
            }
        }
        gate.asked.gate(card, by)
    }

    fn listed(&self, app: &App) -> Vec<String> {
        let names = app.folder.as_ref().and_then(|root| root.list(FOLDER).ok()).unwrap_or_default();
        let mut own: Vec<String> = names.into_iter().filter(|name| fx_library::writable(name)).collect();
        own.sort();
        own
    }

    fn changed(&self, app: &mut App, rel: &str, by: &str, deleted: bool) -> Option<String> {
        app.with(|e: &mut Effects, app| e.changed(app, rel, by, deleted))
    }
}
