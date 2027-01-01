//! `core/world/WorldApi.kt`: what a world's scripts can ask of the app, through one door: a name and a JSON object in,
//! JSON out. Whichever engine runs the scripts binds that door as one function; nothing else of the app is in reach.
//! Everything here only reads: the pool, the decks, the maths, a duel table of the script's own.
//!
//! What a script pins is checked here and collected for the run to place.
//!
//! Parity lanes: `world-api`, `world-table`.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use crate::ai::calc::calc;
use crate::ai::rules::yugipedia::ATTRIBUTION;
use crate::ai::text::chat_chart::Unread;
use crate::ai::{double_to_int, double_to_long, take};
use crate::cards::banlist_store::page_url;
use crate::cards::banlists::{BanlistHistory, BanlistMatch, LimitationList};
use crate::deck::ban_source::BanSource;
use crate::deck::deck_rules::DeckRules;
use crate::deck::deck_validator::{DeckValidation, IssueSeverity, validate};
use crate::deck::legality;
use crate::duel::Thrown;
use crate::duel::ai::combos::{self, Combo, Playing};
use crate::duel::ai::{brief, duel_moves};
use crate::duel::fork::{DuelFork, Source};
use crate::duel::log::{DuelGame, DuelHeader, SeatSetup};
use crate::duel::record::duel_results;
use crate::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use crate::hand::{self, HandConstraint, HandQuery};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::model::card::{BanStatus, Card, CardId, Format};
use crate::model::deck::DeckEntry;
use crate::stored::generated::TestGame;

use super::goldfish_instrument::GoldfishHost;
use super::instruments;
use super::world::BoardKind;
use super::world_codec::safe;
use super::world_limits::{KNOWLEDGE_HITS, SCRIPT_READ_PAGE, WorldPage};
use super::world_show::{self, content, double, entries, object, strings, words};
use super::world_stats as stats;

/// `WorldApi.Shown`: a board a run asked for, checked; the world gives it an id and a place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The id it asked for.
    pub id: Option<String>,
    /// Its title.
    pub title: String,
    /// Its kind.
    pub kind: BoardKind,
    /// The kind's own text.
    pub payload: String,
    /// One line on how it was made.
    pub note: String,
}

/// `WorldApi.Limits`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The boards a run may show.
    pub shows: usize,
    /// The duel tables it may open.
    pub duels: usize,
    /// The cards a search may give.
    pub search: i32,
}

impl Default for Limits {
    fn default() -> Self {
        Self { shows: 24, duels: 8, search: 200 }
    }
}

/// `WorldApi.MAX_SAMPLE`.
pub const MAX_SAMPLE: usize = 1_000_000;
/// `WorldApi.MAX_LISTED`: the documents `ygo.knowledge.list` lists.
pub const MAX_LISTED: usize = 2_000;
/// `WorldApi.SCRIPTED`: what a sandbox table's ending says it is: a script's, never a game.
pub const SCRIPTED: &str = "scripted";
/// `WorldApi.MAX_DECK`: a deck's scale, for every count a host loop walks.
pub const MAX_DECK: i32 = 10_000;
/// `WorldApi.MAX_COMB`.
pub const MAX_COMB: i32 = 100_000;
/// `WorldApi.MAX_HAND`.
pub const MAX_HAND: i32 = 60;
/// `WorldApi.MAX_GROUPS`.
pub const MAX_GROUPS: usize = 16;
/// `WorldApi.MAX_WALK`.
pub const MAX_WALK: f64 = 2_000_000.0;
/// `WorldApi.MAX_BINS`.
pub const MAX_BINS: i32 = 1_000;
/// `WorldApi.MAX_BINOM`.
pub const MAX_BINOM: i32 = 1_000_000;
/// `WorldApi.MAX_TRIALS`.
pub const MAX_TRIALS: i32 = 1_000_000_000;

/// `LibraryDoc`: a document of what Ai knows, as the catalogue lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownDoc {
    /// `path`.
    pub path: String,
    /// `kind`: a `LibraryKind`'s name.
    pub kind: String,
    /// `scope`.
    pub scope: String,
    /// `title`.
    pub title: String,
    /// `bytes`.
    pub bytes: i64,
    /// `updated`.
    pub updated: i64,
}

/// `LibraryHit`: a line of a document that holds what was looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownHit {
    /// `doc`.
    pub doc: KnownDoc,
    /// `offset`.
    pub offset: i64,
    /// `line`.
    pub line: String,
}

/// `WorldKnowledge`: everything Ai knows, as a world's code may read it. Read-only.
pub trait WorldKnowledge {
    /// `list(scope)`.
    fn list(&self, scope: Option<&str>) -> Vec<KnownDoc>;
    /// `read(path, from)`: none when the catalogue has no such document.
    fn read(&self, path: &str, from: i32) -> Option<(KnownDoc, WorldPage)>;
    /// `search(q, scope, limit)`.
    fn search(&self, q: &str, scope: Option<&str>, limit: i32) -> Vec<KnownHit>;
}

/// `WorldHost`: the app behind a world's scripts, read-only: the pool and the library, as the app holds them now.
pub trait WorldHost {
    /// `cardById(id)`.
    fn card_by_id(&self, id: i32) -> Option<&Card>;
    /// `cardNamed(name)`.
    fn card_named(&self, name: &str) -> Option<&Card>;
    /// `search(query, limit)`.
    fn search(&self, query: &str, limit: i32) -> Vec<&Card>;
    /// `deck(id)`: the deck with that id, or the builder's open deck for none.
    fn deck(&self, id: Option<&str>) -> Option<DeckEntry>;
    /// `decks()`.
    fn decks(&self) -> Vec<DeckEntry>;
    /// Every card `cardById` answers with, which the goldfish reads whole.
    fn pool(&self) -> &[Card] {
        &[]
    }
    /// `groups(deckId)`: each group's name and the passcodes in it.
    fn groups(&self, _deck: &str) -> Vec<(String, Vec<i32>)> {
        Vec::new()
    }
    /// `games()`: the practice games of a deck as Prep counts them, or of every one.
    fn games(&self, _deck: Option<&str>) -> Vec<TestGame> {
        Vec::new()
    }
    /// `combos(deckId)`: the deck's saved combos.
    fn combos(&self, _deck: &str) -> Vec<Combo> {
        Vec::new()
    }
    /// `field(deckId)`: each opponent expected and its share in percent.
    fn field(&self, _deck: Option<&str>) -> Vec<(String, i32)> {
        Vec::new()
    }
    /// `file(path)`: a file of the open world by its path under `files/`.
    fn file(&self, _path: &str) -> Option<String> {
        None
    }
    /// `banlists(region)`: the lists the app keeps.
    fn banlists(&self, _region: Format) -> Option<&BanlistHistory> {
        None
    }
    /// `format()`.
    fn format(&self) -> Format {
        Format::Tcg
    }
    /// The rules in force in the app, a chosen day or Genesys included; none where they are the format's list of today.
    fn rules(&self) -> Option<&DeckRules> {
        None
    }
    /// `today()`.
    fn today(&self) -> Option<String> {
        None
    }
    /// `now()`.
    fn now(&self) -> i64 {
        0
    }
    /// `liveDuel()`: the duel in play as the seat Ai would hold reads it.
    fn live_duel(&self) -> Option<Source> {
        None
    }
    /// `knowledge()`.
    fn knowledge(&self) -> Option<&dyn WorldKnowledge> {
        None
    }
    /// `goldfish()`.
    fn goldfish(&self) -> Option<&dyn GoldfishHost> {
        None
    }
}

/// Why a call was not answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unanswered {
    /// `IllegalArgumentException`: its message is the script's error.
    Said(String),
    /// Kotlin throws something else.
    Thrown(Thrown),
}

impl From<String> for Unanswered {
    fn from(words: String) -> Self {
        Self::Said(words)
    }
}

impl From<&str> for Unanswered {
    fn from(words: &str) -> Self {
        Self::Said(words.to_string())
    }
}

impl From<Thrown> for Unanswered {
    fn from(thrown: Thrown) -> Self {
        Self::Thrown(thrown)
    }
}

type Answered = Result<Element, Unanswered>;

fn refuse<T>(words: impl Into<String>) -> Result<T, Unanswered> {
    Err(Unanswered::Said(words.into()))
}

/// The pool as a duel table reads it. A fork's cards its seat never saw read as unknown, never as a passcode.
struct HostCatalog<'h> {
    host: &'h dyn WorldHost,
    known: RefCell<HashMap<i32, Option<DuelCardInfo>>>,
}

impl DuelCatalog for HostCatalog<'_> {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        let read = || {
            if code == DuelFork::UNKNOWN {
                return Some(DuelCardInfo::new("An unknown card", CardKind::Monster));
            }
            self.host.card_by_id(code).map(DuelCardInfo::of)
        };
        self.known.borrow_mut().entry(code).or_insert_with(read).clone()
    }
}

/// `WorldApi`.
pub struct WorldApi<'h> {
    host: &'h dyn WorldHost,
    limits: Limits,
    /// `shown`: the boards the run asked for.
    pub shown: Vec<Shown>,
    print: Box<dyn FnMut(&str) + 'h>,
    fresh: Box<dyn FnMut() -> i32 + 'h>,
    duels: Vec<DuelGame>,
    /// The tables forked from the duel in play: the table's handle and that duel's id.
    forks: HashMap<usize, String>,
    catalog: HostCatalog<'h>,
    matches: HashMap<String, BanlistMatch>,
}

impl<'h> WorldApi<'h> {
    /// `WorldApi(host, limits)`: `print` takes an instrument's lines as they come, and `fresh` gives the seed of a duel
    /// table that names none, from 1.
    #[must_use]
    pub fn new(
        host: &'h dyn WorldHost,
        limits: Limits,
        print: impl FnMut(&str) + 'h,
        fresh: impl FnMut() -> i32 + 'h,
    ) -> Self {
        Self {
            host,
            limits,
            shown: Vec::new(),
            print: Box::new(print),
            fresh: Box::new(fresh),
            duels: Vec::new(),
            forks: HashMap::new(),
            catalog: HostCatalog { host, known: RefCell::default() },
            matches: HashMap::new(),
        }
    }

    /// `call(name, args)`.
    ///
    /// # Errors
    ///
    /// What the script did wrong, in words that say what would do.
    pub fn call(&mut self, name: &str, args: &Object) -> Answered {
        let host = self.host;
        Ok(match name {
            "card" => {
                let by_id = || int_of(args, "id").map(|n| n.to_string());
                let q = str_of(args, "q").or_else(|| str_of(args, "name")).map(str::to_string).or_else(by_id);
                q.and_then(|q| self.find(&q)).map_or(Element::Null, card_json)
            }
            "search" => {
                let limit = int_of(args, "limit").unwrap_or(20).clamp(1, self.limits.search);
                let found = host.search(str_of(args, "q").unwrap_or_default(), limit);
                Element::Array(found.into_iter().map(card_json).collect())
            }
            "decks" => decks(host),
            "deck" => host.deck(str_of(args, "id")).map_or(Element::Null, |d| self.deck_json(&d)),
            "banlist" => self.banlist(args)?,
            "banStatus" => self.ban_status(args)?,
            "legal" => self.legal(args)?,
            "comb" => num(calc::choose(size(args, "n", MAX_COMB)?, size(args, "k", MAX_COMB)?)?),
            "hypergeo" => odds(args, calc::hypergeo)?,
            "atLeast" => odds(args, calc::at_least)?,
            "atMost" => odds(args, calc::at_most)?,
            "handOdds" => num(hand_odds(args)?),
            "stats" => stats_of(args)?,
            "show" => self.show(args)?,
            "duelNew" => self.duel_new(args)?,
            "duelDo" => self.duel_do(args)?,
            "duelBrief" => {
                let (g, seat) = (self.duel(args)?, int_of(args, "seat").unwrap_or(0));
                let told = brief::Told { seat: Some(seat), ..brief::Told::default() };
                Element::string(brief::describe(&g.state, Some(seat), &self.catalog, g.header.seed, &told)?)
            }
            "duelState" => self.duel_state(self.duel(args)?),
            "duelMoves" => self.duel_moves(args)?,
            "duelResult" => ending(self.duel(args)?).unwrap_or(Element::Null),
            "tool" => self.tool(args)?,
            "guide" => Element::string(instruments::GUIDE),
            "file" => {
                let path = str_of(args, "path")
                    .and_then(safe)
                    .ok_or("use needs a path inside the world, like 'lib/brick_rate.js'")?;
                let text = host.file(&path).ok_or_else(|| {
                    format!("there is no {path} in this world: world_write it first (world_state lists the files)")
                })?;
                Element::string(text)
            }
            "read" => read(host, args)?,
            "combos" => {
                let id = str_of(args, "id");
                let d = host.deck(id).ok_or_else(|| {
                    format!("no deck \u{201c}{}\u{201d}: ygo.decks() lists them", id.unwrap_or("open"))
                })?;
                Element::Array(host.combos(&d.id).iter().map(combo_json).collect())
            }
            "knowledgeList" | "knowledgeRead" | "knowledgeSearch" => knowledge(host, name, args)?,
            "tools" => tools(),
            _ => return refuse(format!("ygo has no \u{201c}{name}\u{201d}")),
        })
    }

    /// `pythonData(maxDecks)`: what a Python run reads beside `ygo.py`, since Python cannot call back into the app: the
    /// open deck and every library deck, written out whole; 40 of them, as Kotlin asks.
    #[must_use]
    pub fn python_data(&self, most: usize) -> String {
        let open = self.host.deck(None);
        let id = open.as_ref().map(|d| Element::string(d.id.as_str()));
        let mut all = crate::ai::distinct_by(open.into_iter().chain(self.host.decks()), |d| d.id.clone());
        all.truncate(most);
        let written = all.iter().map(|d| (d.id.as_str(), self.deck_json(d)));
        let mut out = Object::default();
        if let Some(id) = id {
            out.put("open", id);
        }
        out.put("decks_list", decks(self.host));
        out.put("decks", entries(written));
        json::to_text(&Element::Object(out))
    }

    /// `tool(args)`: an instrument run by name: its lines printed, its boards pinned, its answer returned.
    ///
    /// # Errors
    ///
    /// No such instrument, what it refused, or too many boards.
    pub fn tool(&mut self, args: &Object) -> Answered {
        let name =
            str_of(args, "name").ok_or_else(|| format!("tool needs a name: {}", instruments::names_in_line()))?;
        let none = Object::default();
        let given = args.get("args").and_then(Element::as_object).unwrap_or(&none);
        let r = instruments::run(name, given, self.host)?;
        r.lines.iter().for_each(|l| (self.print)(l));
        for b in r.boards {
            self.room()?;
            self.shown.push(b);
        }
        Ok(r.answer)
    }

    fn room(&self) -> Result<(), Unanswered> {
        if self.shown.len() < self.limits.shows {
            return Ok(());
        }
        refuse(format!("a run may show at most {} boards", self.limits.shows))
    }

    fn find(&self, q: &str) -> Option<&'h Card> {
        let host = self.host;
        kotlin::to_int_or_null(kotlin::trim(q)).and_then(|id| host.card_by_id(id)).or_else(|| host.card_named(q))
    }

    // ---- The Forbidden & Limited lists by date: what the app keeps from Yugipedia, never fetched here. ----

    fn region(&self, a: &Object) -> Result<Format, Unanswered> {
        match str_of(a, "region").map(|r| kotlin::lowercase(kotlin::trim(r))).as_deref() {
            None | Some("") => Ok(self.host.format()),
            Some("tcg") => Ok(Format::Tcg),
            Some("ocg") => Ok(Format::Ocg),
            Some(r) => refuse(format!("region is 'tcg' or 'ocg' (it was \u{201c}{r}\u{201d})")),
        }
    }

    fn history(&self, region: Format) -> Result<&'h BanlistHistory, Unanswered> {
        let kept = self.host.banlists(region).filter(|h| !h.is_empty());
        kept.ok_or_else(|| {
            Unanswered::Said(format!(
                "no {} banlists are kept yet: the app reads them from Yugipedia in the background \u{2014} run again in a minute",
                region.name()
            ))
        })
    }

    fn day(&self, a: &Object) -> Option<String> {
        let given = str_of(a, "date").map(kotlin::trim).filter(|d| !d.is_empty());
        given.map(str::to_string).or_else(|| self.host.today())
    }

    /// The list in force on the day asked, today's when none, or none before the first.
    fn list_on(&self, a: &Object, h: &'h BanlistHistory) -> Result<Option<&'h LimitationList>, Unanswered> {
        let Some(day) = self.day(a) else { return Ok(h.latest()) };
        if !legality::is_date(&day) {
            return refuse(format!("a date is yyyy-MM-dd, like '2025-05-01' (it was \u{201c}{day}\u{201d})"));
        }
        Ok(h.as_of(&day))
    }

    fn matched(&mut self, list: &LimitationList) -> &BanlistMatch {
        let host = self.host;
        let key = format!("{}/{}", list.region.name(), list.title);
        self.matches.entry(key).or_insert_with(|| list.matched(&|name| host.card_named(name)))
    }

    fn banlist(&mut self, a: &Object) -> Answered {
        let h = self.history(self.region(a)?)?;
        let Some(list) = self.list_on(a, h)? else { return Ok(Element::Null) };
        let names = |s: BanStatus| Element::Array(list.at(s).into_iter().map(Element::string).collect::<Vec<_>>());
        let unmatched = strings(&self.matched(list).unmatched);
        Ok(entries([
            ("title", Element::string(list.title.as_str())),
            ("region", low(list.region.name())),
            ("start", Element::string(list.start.as_str())),
            ("end", list.end.as_deref().map_or(Element::Null, Element::string)),
            ("forbidden", names(BanStatus::Forbidden)),
            ("limited", names(BanStatus::Limited)),
            ("semiLimited", names(BanStatus::SemiLimited)),
            ("offList", names(BanStatus::Unlimited)),
            ("unmatched", unmatched),
            ("source", Element::string(ATTRIBUTION)),
            ("url", Element::string(page_url(&list.title))),
        ]))
    }

    fn ban_status(&mut self, a: &Object) -> Answered {
        let h = self.history(self.region(a)?)?;
        let title = str_of(a, "title").ok_or("status needs the list's title")?;
        let list = h.named(title).ok_or_else(|| format!("no list \u{201c}{title}\u{201d} is kept"))?;
        let name = str_of(a, "name").ok_or("status needs a card's name")?;
        let status = match self.find(name) {
            Some(card) => self.matched(list).status_of(card),
            None => list.status_of(name),
        };
        Ok(low(status.name()))
    }

    fn legal(&mut self, a: &Object) -> Answered {
        let region = self.region(a)?;
        let id = str_of(a, "id");
        let d = self.host.deck(id).ok_or_else(|| {
            id.map_or_else(
                || "no deck is open: give legal a deck from ygo.decks()".to_string(),
                |id| format!("no deck \u{201c}{id}\u{201d}: ygo.decks() lists them"),
            )
        })?;
        let asked = |key| str_of(a, key).is_some_and(|said| !kotlin::is_blank(said));
        if let Some(rules) = self.host.rules().filter(|_| !asked("date") && !asked("region")) {
            return Ok(self.legal_now(&d, rules));
        }
        let h = self.history(region)?;
        let list = self.list_on(a, h)?.ok_or_else(|| {
            let (title, start) = h.lists().first().map_or(("", ""), |l| (&l.title, &l.start));
            format!("no {} list was in force then: the first kept is {title}, from {start}", region.name())
        })?;
        let day = self.day(a);
        let host = self.host;
        let limits = self.matched(list);
        let v = validate(&d.deck, |id| host.card_by_id(id.0), region, day.as_deref(), Some(limits));
        let mut out = Object::default();
        out.put("deck", Element::string(d.name));
        out.put("legal", flag(v.is_legal()));
        out.put("list", Element::string(list.title.as_str()));
        if let Some(day) = day {
            out.put("date", Element::string(day));
        }
        out.put("issues", issues(&v));
        out.put("source", Element::string(ATTRIBUTION));
        Ok(Element::Object(out))
    }

    /// A deck by the rules in force, which are a chosen day's or Genesys.
    fn legal_now(&self, d: &DeckEntry, rules: &DeckRules) -> Element {
        let today = self.host.today().unwrap_or_default();
        let v = rules.validate(&d.deck, |id| self.host.card_by_id(id.0), &today);
        let mut out = Object::default();
        out.put("deck", Element::string(d.name.as_str()));
        out.put("legal", flag(v.is_legal()));
        out.put("list", Element::string(rules.list_name.clone().unwrap_or_else(|| rules.words())));
        let day = rules.as_of.as_deref().unwrap_or(&today);
        if !day.is_empty() {
            out.put("date", Element::string(day));
        }
        out.put("issues", issues(&v));
        if rules.limits.is_some() {
            out.put("source", Element::string(ATTRIBUTION));
        }
        Element::Object(out)
    }

    fn show(&mut self, a: &Object) -> Answered {
        self.room()?;
        let kind = str_of(a, "kind").ok_or("show needs a kind")?;
        let body = match a.get("body") {
            None | Some(Element::Null) => return refuse("show needs a body"),
            Some(Element::Primitive { content, .. }) => content.clone(),
            Some(b) => json::to_text(b),
        };
        let (kind, payload) = world_show::parse(kind, &body).map_err(|why| match why {
            Unread::Said(words) => format!("show({kind}): {words}"),
            Unread::Json => format!("show({kind}): not a JSON object"),
        })?;
        let plain = |u: &u16| kotlin::is_letter_or_digit(*u) || *u == 0x2d || *u == 0x5f;
        let id = str_of(a, "id")
            .map(|raw| take(&crate::ai::text_of(&raw.encode_utf16().filter(plain).collect::<Vec<_>>()), 40))
            .filter(|id| !id.is_empty());
        let title = str_of(a, "title").map_or_else(|| title_of(kind, &payload), str::to_string);
        let note = take(str_of(a, "note").unwrap_or_default(), 400);
        self.shown.push(Shown { id: id.clone(), title: take(&title, 120), kind, payload, note });
        Ok(Element::string(id.unwrap_or_else(|| format!("#{}", self.shown.len()))))
    }

    // ---- A duel table of the script's own: the real rules, headless, both seats the script's. ----
    //
    // A sandbox for scripts: a table to test lines on, never a game. Its moves go through the line Ai plays the person
    // with, made by no one, and a table that ends says how, kept nowhere.

    fn duel_new(&mut self, a: &Object) -> Answered {
        let table = self.duels.len();
        if table >= self.limits.duels {
            return refuse(format!("a run may open at most {} duel tables", self.limits.duels));
        }
        let seed = number(a, "seed").map_or_else(|| i64::from((self.fresh)()), double_to_long);
        let now = self.host.now();
        let id = format!("world-{now}-{table}");
        let is_true = |key: &str| a.get(key).map(|e| content(Some(e)) == Some("true"));
        let game = if is_true("fork") == Some(true) {
            let src = self.host.live_duel().ok_or(
                "there is no duel in play to fork: one is started on the Duel page (a networked table is the two players', never forked)",
            )?;
            self.forks.insert(table, src.header.id.clone());
            DuelFork::table(&src, seed, &id)
        } else {
            let solo = is_true("solo").unwrap_or_else(|| str_of(a, "b").is_none());
            let first = int_of(a, "first").unwrap_or(0);
            if first != 0 && first != 1 {
                return refuse("first is the seat that has turn 1: 0 or 1");
            }
            if solo && first != 0 {
                return refuse("a one-player table is seat 0's");
            }
            let seats = vec![
                self.seat(str_of(a, "a"), "seat 0")?,
                if solo { SeatSetup::default() } else { self.seat(str_of(a, "b"), "seat 1")? },
            ];
            let hand_size = if a.get("hand").is_none() { 5 } else { double_to_int(size(a, "hand", MAX_HAND)?) };
            let header = DuelHeader { id, seed, seats, first, solo, hand_size, created: now, ..Default::default() };
            DuelGame::start(&header, 0)?
        };
        let mut out = Object::default();
        out.put("h", whole(table));
        out.put("seed", whole(seed));
        out.put("first", whole(game.header.first));
        out.put("active", whole(game.state.active));
        self.forks.get(&table).into_iter().for_each(|of| out.put("forkOf", Element::string(of.as_str())));
        self.duels.push(game);
        Ok(Element::Object(out))
    }

    fn seat(&self, id: Option<&str>, label: &str) -> Result<SeatSetup, Unanswered> {
        let d = self
            .host
            .deck(id.filter(|id| *id != "open"))
            .ok_or_else(|| Unanswered::Said(format!("no deck \u{201c}{}\u{201d} for {label}", id.unwrap_or("open"))))?;
        let codes = |ids: &[CardId]| ids.iter().map(|id| id.0).collect();
        Ok(SeatSetup {
            main: codes(&d.deck.main),
            extra: codes(&d.deck.extra),
            deck_id: Some(d.id),
            deck_name: d.name.clone(),
            name: d.name,
        })
    }

    fn duel(&self, a: &Object) -> Result<&DuelGame, Unanswered> {
        let h = usize::try_from(int_of(a, "h").unwrap_or(-1)).ok();
        h.and_then(|h| self.duels.get(h)).ok_or_else(|| {
            let h = a.get("h").map_or_else(|| "null".to_string(), json::to_text);
            Unanswered::Said(format!("no duel table {h} \u{2014} open one with ygo.duel.start"))
        })
    }

    fn duel_do(&mut self, a: &Object) -> Answered {
        let game = self.duel(a)?;
        let seat = seat_of(a)?;
        let line = str_of(a, "line")
            .ok_or("duel.do needs a line, like \u{201c}draw\u{201d} or \u{201c}summon ash to m3\u{201d}")?;
        if duel_results::ending(&game.state).is_some() {
            return Ok(refused("the duel is over: duel.result() says how it ended"));
        }
        // The line Ai plays the person with: planned whole on the table first, then each step made as that seat's move.
        let with =
            Playing { catalog: &self.catalog, secret: game.header.seed, shortcuts: None, guess: None, over: false };
        let plan = combos::plan(&game.state, seat, &[line.to_string()], with)?;
        if let Some(problem) = &plan.problem {
            let why = problem.split_once("): ").map_or(problem.as_str(), |(_, why)| why);
            if why.contains("a question or the table's chrome") {
                return Ok(refused(&format!(
                    "\u{201c}{line}\u{201d} asks the table something; ygo.duel takes moves \u{2014} read the table with brief() or state()"
                )));
            }
            return Ok(refused(why));
        }
        let mut g = game.clone();
        for (_, actions) in &plan.steps {
            let r = g.act(actions, Some(seat), self.host.now(), false, None, &[])?;
            if let Some(problem) = r.problem {
                return Ok(refused(&problem));
            }
            g = r.game;
        }
        let said: Vec<&str> = plan.steps.iter().map(|(s, _)| s.as_str()).collect();
        let mut out = Object::default();
        out.put("ok", flag(true));
        out.put("said", Element::string(said.join("; ")));
        if let Some(e) = ending(&g) {
            out.put("ended", e);
        }
        if let Some(h) = int_of(a, "h").and_then(|h| usize::try_from(h).ok()) {
            self.duels[h] = g;
        }
        Ok(Element::Object(out))
    }

    /// The moves a seat may make now, each line exactly as `do` takes it.
    fn duel_moves(&self, a: &Object) -> Answered {
        let g = self.duel(a)?;
        let seat = seat_of(a)?;
        let menu = duel_moves::menu(&g.state, seat, &self.catalog, g.header.seed, duel_moves::Asked::default())?;
        let one = |title: &str, m: &duel_moves::Move| {
            entries([
                ("line", Element::string(m.line.as_str())),
                ("what", Element::string(m.what.as_str())),
                ("group", Element::string(title)),
            ])
        };
        Ok(Element::Array(menu.iter().flat_map(|g| g.moves.iter().map(|m| one(&g.title, m))).collect()))
    }

    fn duel_state(&self, g: &DuelGame) -> Element {
        let s = &g.state;
        let name = |uid: Option<i32>| {
            let card = uid.and_then(|u| s.card(u));
            card.map_or(Element::Null, |c| {
                let known = self.host.card_by_id(c.code).map(|k| k.name.clone());
                Element::string(known.unwrap_or_else(|| format!("#{}", c.code)))
            })
        };
        let pile = |uids: &[i32]| Element::Array(uids.iter().map(|u| name(Some(*u))).collect());
        let row = |uids: &[Option<i32>]| Element::Array(uids.iter().map(|u| name(*u)).collect());
        let seats = s.seats.iter().map(|seat| {
            entries([
                ("lp", whole(seat.lp)),
                ("hand", pile(&seat.hand)),
                ("deck", whole(seat.deck.len())),
                ("extra", whole(seat.extra.len())),
                ("gy", pile(&seat.gy)),
                ("banished", pile(&seat.banished)),
                ("monsters", row(&seat.monsters)),
                ("spells", row(&seat.spells)),
                ("field", name(seat.field)),
            ])
        });
        entries([
            ("turn", whole(s.turn)),
            ("active", whole(s.active)),
            ("phase", low(s.phase.serial_name())),
            ("chain", whole(s.chain.len())),
            ("seats", Element::Array(seats.collect())),
        ])
    }

    // ---- JSON shapes ----

    fn deck_json(&self, d: &DeckEntry) -> Element {
        let all = d.deck.main.iter().chain(&d.deck.extra).chain(&d.deck.side);
        let cards: Vec<&Card> =
            crate::ai::distinct(all).into_iter().filter_map(|id| self.host.card_by_id(id.0)).collect();
        // A copy held by an alternate artwork's number is that card by name too (B139).
        let name = |code: i32| {
            let known = self.host.card_by_id(code).map(|c| c.name.clone());
            Element::string(known.unwrap_or_else(|| format!("#{code}")))
        };
        let names = |ids: &[CardId]| Element::Array(ids.iter().map(|id| name(id.0)).collect());
        let codes = |ids: &[CardId]| Element::Array(ids.iter().map(|id| whole(id.0)).collect());
        let groups = self.host.groups(&d.id);
        let group = |(g, ids): &(String, Vec<i32>)| (g.clone(), Element::Array(ids.iter().map(|c| name(*c)).collect()));
        let groups: Vec<(String, Element)> = groups.iter().map(group).collect();
        entries([
            ("id", Element::string(d.id.as_str())),
            ("name", Element::string(d.name.as_str())),
            ("main", names(&d.deck.main)),
            ("extra", names(&d.deck.extra)),
            ("side", names(&d.deck.side)),
            (
                "ids",
                entries([
                    ("main", codes(&d.deck.main)),
                    ("extra", codes(&d.deck.extra)),
                    ("side", codes(&d.deck.side)),
                ]),
            ),
            ("groups", entries(groups.iter().map(|(g, ids)| (g.as_str(), ids.clone())))),
            ("cards", entries(cards.iter().map(|c| (c.name.as_str(), card_json(c))))),
        ])
    }
}

/// `args.str(key)`: a word, a number or a truth as its text; none for `null`, a list or an object.
pub(crate) fn str_of<'a>(args: &'a Object, key: &str) -> Option<&'a str> {
    content(args.get(key))
}

/// `args.num(key)`.
pub(crate) fn number(args: &Object, key: &str) -> Option<f64> {
    str_of(args, key).and_then(kotlin::to_double_or_null)
}

fn int_of(args: &Object, key: &str) -> Option<i32> {
    number(args, key).map(double_to_int)
}

fn need(args: &Object, key: &str) -> Result<f64, String> {
    number(args, key).ok_or_else(|| format!("needs {key}, a number"))
}

/// `args.size(key, max)`: a count a host loop will walk, held to a deck's scale at the door.
fn size(args: &Object, key: &str, max: i32) -> Result<f64, String> {
    let v = need(args, key)?;
    if !v.is_finite() || v < 0.0 || v > f64::from(max) || v.fract() != 0.0 {
        let was = kotlin::double_to_string(v);
        return Err(format!("{key} must be a whole number from 0 to {max} (it was {was})"));
    }
    Ok(v)
}

fn whole_size(args: &Object, key: &str, max: i32) -> Result<i32, String> {
    size(args, key, max).map(double_to_int)
}

fn seat_of(a: &Object) -> Result<i32, String> {
    let seat = int_of(a, "seat").unwrap_or(0);
    if seat == 0 || seat == 1 { Ok(seat) } else { Err("seat is 0 or 1".to_string()) }
}

fn num(x: f64) -> Element {
    if x.is_finite() { double(x) } else { Element::Null }
}

fn whole(n: impl ToString + Copy) -> Element {
    Element::literal(n.to_string())
}

/// What is wrong with a deck, each with how much it matters.
fn issues(v: &DeckValidation) -> Element {
    let issue = |i: &crate::deck::deck_validator::DeckIssue| {
        let severity = match i.severity {
            IssueSeverity::Error => "error",
            IssueSeverity::Warning => "warning",
        };
        entries([("severity", Element::string(severity)), ("message", Element::string(i.message.as_str()))])
    };
    Element::Array(v.issues.iter().map(issue).collect())
}

fn flag(on: bool) -> Element {
    Element::literal(on.to_string())
}

/// A constant's name in lower case.
fn low(name: &str) -> Element {
    Element::string(kotlin::lowercase(name))
}

type Odds = fn(f64, f64, f64, f64) -> Result<f64, String>;

fn odds(a: &Object, of: Odds) -> Result<Element, String> {
    let [total, held, drawn, hits] = ["N", "K", "n", "k"].map(|key| size(a, key, MAX_DECK));
    of(total?, held?, drawn?, hits?).map(num)
}

fn hand_odds(a: &Object) -> Result<f64, String> {
    let Some(Element::Object(given)) = a.get("groups") else {
        return Err("handOdds needs groups: {name: copies}".to_string());
    };
    let copies = |(k, v): (&str, &Element)| {
        let n = content(Some(v)).and_then(kotlin::to_double_or_null);
        n.filter(|n| (0.0..=f64::from(MAX_DECK)).contains(n))
            .map(|n| (k.to_string(), double_to_int(n)))
            .ok_or_else(|| format!("groups.{k} is a count, 0 to {MAX_DECK}"))
    };
    let groups = given.entries().map(copies).collect::<Result<BTreeMap<String, i32>, _>>()?;
    if groups.len() > MAX_GROUPS {
        return Err(format!("handOdds takes at most {MAX_GROUPS} groups"));
    }
    let Some(Element::Array(asked)) = a.get("need") else {
        return Err("handOdds needs need: [{group, min, max}]".to_string());
    };
    let constraint = |e: &Element| {
        let o = e.as_object().ok_or("each need is {group, min, max}")?;
        Ok::<_, &str>(HandConstraint {
            group_key: str_of(o, "group").ok_or("each need names a group")?.to_string(),
            min: int_of(o, "min").unwrap_or(0),
            max: int_of(o, "max").unwrap_or(60),
        })
    };
    let constraints = asked.iter().map(constraint).collect::<Result<Vec<_>, _>>()?;
    let deck = whole_size(a, "deck", MAX_DECK)?;
    let hand = if a.get("hand").is_none() { 5 } else { whole_size(a, "hand", MAX_HAND)? };
    // The odds walk every count of every constrained group: bound the walk before it starts.
    let keys = crate::ai::distinct(constraints.iter().map(|c| c.group_key.as_str()));
    let walk = keys.iter().fold(1.0, |acc, g| {
        let of = || constraints.iter().filter(|c| c.group_key == *g);
        let least = of().map(|c| c.min).max().unwrap_or(0).max(0);
        let most = of().map(|c| c.max).min().unwrap_or(0).min(groups.get(*g).copied().unwrap_or(0)).min(hand);
        acc * f64::from(most.wrapping_sub(least).wrapping_add(1).max(1))
    });
    if walk > MAX_WALK {
        return Err(format!(
            "handOdds would weigh {} hands' shapes: ask about fewer groups, or narrower counts",
            double_to_long(walk)
        ));
    }
    Ok(hand::probability(&groups, deck, hand, &HandQuery { constraints }))
}

fn sample(a: &Object, key: &str) -> Result<Vec<f64>, String> {
    let items = world_show::list(a.get(key)).unwrap_or_default();
    let one = |e: &Element| content(Some(e)).and_then(kotlin::to_double_or_null);
    items.iter().map(|e| one(e).ok_or_else(|| format!("{key} are numbers"))).collect()
}

fn stats_of(a: &Object) -> Result<Element, String> {
    let (xs, ys) = (sample(a, "xs")?, sample(a, "ys")?);
    if xs.len() > MAX_SAMPLE || ys.len() > MAX_SAMPLE {
        return Err(format!("at most {MAX_SAMPLE} numbers at once"));
    }
    let nums = |xs: &[f64]| Element::Array(xs.iter().map(|x| num(*x)).collect());
    Ok(match str_of(a, "f") {
        Some("mean") => num(stats::mean(&xs)),
        Some("sd") => num(stats::sd(&xs)),
        Some("variance") => num(stats::variance(&xs)),
        Some("median") => num(stats::median(&xs)),
        Some("quantile") => num(stats::quantile(&xs, need(a, "q")?)),
        Some("correlation") => num(stats::correlation(&xs, &ys)),
        Some("histogram") => {
            let bins = if a.get("bins").is_none() { 10 } else { whole_size(a, "bins", MAX_BINS)?.max(1) };
            let (edges, counts) = stats::histogram(&xs, bins);
            entries([("edges", nums(&edges)), ("counts", Element::Array(counts.into_iter().map(whole).collect()))])
        }
        Some("wilson") => {
            let (k, n) = (whole_size(a, "k", MAX_TRIALS)?, whole_size(a, "n", MAX_TRIALS)?);
            let (low, high) = stats::wilson(k, n, number(a, "z").unwrap_or(1.96));
            nums(&[low, high])
        }
        Some("binomPmf") => {
            let (n, k) = (whole_size(a, "n", MAX_BINOM)?, whole_size(a, "k", MAX_BINOM)?);
            num(stats::binom_pmf(n, k, need(a, "p")?))
        }
        Some("binomCdf") => {
            let (n, k) = (whole_size(a, "n", MAX_BINOM)?, whole_size(a, "k", MAX_BINOM)?);
            num(stats::binom_cdf(n, k, need(a, "p")?))
        }
        Some("normalCdf") => num(stats::normal_cdf(need(a, "z")?)),
        Some("chiSquare") => {
            let c = stats::chi_square(&xs, &ys)?;
            entries([("statistic", double(c.statistic)), ("df", whole(c.df)), ("p", double(c.p))])
        }
        f => return Err(format!("ygo.stats has no \u{201c}{}\u{201d}", f.unwrap_or("null"))),
    })
}

/// A board's title: a chart's own, else a stat's label, else its kind.
fn title_of(kind: BoardKind, payload: &str) -> String {
    let own = object(payload).ok().map(|o| {
        let title = words(&o, &["title"]);
        if title.is_empty() { words(&o, &["label"]) } else { title }
    });
    own.filter(|t| !t.is_empty()).unwrap_or_else(|| {
        let id = kind.serial_name();
        id[..1].to_ascii_uppercase() + &id[1..]
    })
}

fn refused(why: &str) -> Element {
    entries([("ok", flag(false)), ("problem", Element::string(why))])
}

/// How a sandbox table ended, for the script alone: never a duel record. None while it goes on.
fn ending(g: &DuelGame) -> Option<Element> {
    if g.state.solo {
        return None;
    }
    let (winner, how) = duel_results::ending(&g.state)?;
    Some(entries([
        ("winner", winner.map_or(Element::Null, whole)),
        ("how", Element::string(how)),
        ("turns", whole(g.state.turn)),
        ("first", whole(duel_results::first_seat(&g.header, &g.state))),
        ("kind", Element::string(SCRIPTED)),
        ("seed", whole(g.header.seed)),
    ]))
}

fn decks(host: &dyn WorldHost) -> Element {
    let one = |d: DeckEntry| {
        entries([
            ("id", Element::string(d.id)),
            ("name", Element::string(d.name)),
            ("main", whole(d.deck.main.len())),
            ("extra", whole(d.deck.extra.len())),
            ("side", whole(d.deck.side.len())),
        ])
    };
    Element::Array(host.decks().into_iter().map(one).collect())
}

fn combo_json(c: &Combo) -> Element {
    entries([
        ("name", Element::string(c.name.as_str())),
        ("needs", strings(&c.needs)),
        ("steps", strings(&c.steps)),
        ("notes", Element::string(c.notes.as_str())),
    ])
}

fn tools() -> Element {
    let one = |t: &instruments::Spec| {
        entries([
            ("name", Element::string(t.name)),
            ("summary", Element::string(t.summary)),
            ("args", Element::string(t.args)),
            ("short", Element::string(t.short)),
        ])
    };
    Element::Array(instruments::SPECS.iter().map(one).collect())
}

fn page_json(more: impl IntoIterator<Item = (&'static str, Element)>, p: WorldPage) -> Element {
    let page = [
        ("text", Element::string(p.text)),
        ("from", whole(p.from)),
        ("next", p.next.map_or(Element::Null, whole)),
        ("total", whole(p.total)),
    ];
    entries(more.into_iter().chain(page))
}

/// `ygo.read(path, from)`: a page of a file of this world.
fn read(host: &dyn WorldHost, a: &Object) -> Result<Element, String> {
    let path = str_of(a, "path").and_then(safe).ok_or("read needs a path inside the world, like 'notes/plan.md'")?;
    let text =
        host.file(&path).ok_or_else(|| format!("there is no {path} in this world (world_state lists the files)"))?;
    let page = WorldPage::of(&text, int_of(a, "from").unwrap_or(0).max(0), SCRIPT_READ_PAGE);
    Ok(page_json([("path", Element::string(path))], page))
}

fn doc_json(d: &KnownDoc) -> Element {
    entries([
        ("path", Element::string(d.path.as_str())),
        ("kind", low(&d.kind)),
        ("scope", Element::string(d.scope.as_str())),
        ("title", Element::string(d.title.as_str())),
        ("bytes", whole(d.bytes)),
        ("updated", whole(d.updated)),
    ])
}

fn hit_json(h: &KnownHit) -> Element {
    entries([
        ("path", Element::string(h.doc.path.as_str())),
        ("title", Element::string(h.doc.title.as_str())),
        ("offset", whole(h.offset)),
        ("line", Element::string(h.line.as_str())),
    ])
}

/// `ygo.knowledge`: what Ai knows, listed, read a page at a time, or searched.
fn knowledge(host: &dyn WorldHost, name: &str, a: &Object) -> Result<Element, String> {
    let known = || host.knowledge().ok_or("what Ai knows is not open to code here");
    Ok(match name {
        "knowledgeList" => {
            let docs = known()?.list(str_of(a, "scope"));
            Element::Array(docs.iter().take(MAX_LISTED).map(doc_json).collect())
        }
        "knowledgeRead" => {
            let path = str_of(a, "path").ok_or("knowledge.read needs a path from knowledge.list()")?;
            let (doc, page) = known()?.read(path, int_of(a, "from").unwrap_or(0).max(0)).ok_or_else(|| {
                format!("no document \u{201c}{path}\u{201d} in what Ai knows: knowledge.list() names them")
            })?;
            page_json([("title", Element::string(doc.title)), ("kind", low(&doc.kind))], page)
        }
        _ => {
            let q = str_of(a, "q").ok_or("knowledge.search needs words to look for")?;
            let limit = int_of(a, "limit").unwrap_or(KNOWLEDGE_HITS);
            let hits = known()?.search(q, str_of(a, "scope"), limit);
            Element::Array(hits.iter().map(hit_json).collect())
        }
    })
}

fn card_json(c: &Card) -> Element {
    let mut out = Object::default();
    out.put("id", whole(c.id.0));
    out.put("name", Element::string(c.name.as_str()));
    out.put("type", Element::string(c.type_name.as_str()));
    out.put("frame", Element::string(c.frame_type.as_str()));
    out.put("text", Element::string(c.description.as_str()));
    c.race.iter().for_each(|r| out.put("race", Element::string(r.as_str())));
    out.put("attribute", low(c.attribute.name()));
    for (key, n) in [("atk", c.atk), ("def", c.def), ("level", c.level), ("link", c.link_value)] {
        if let Some(n) = n {
            out.put(key, whole(n));
        }
    }
    if !c.link_markers.is_empty() {
        out.put("arrows", strings(&c.link_markers));
    }
    c.pendulum_scale.into_iter().for_each(|n| out.put("scale", whole(n)));
    c.archetype.iter().for_each(|a| out.put("archetype", Element::string(a.as_str())));
    out.put("tcg", low(c.tcg_ban_status.name()));
    out.put("ocg", low(c.ocg_ban_status.name()));
    out.put("extraDeck", flag(c.is_extra_deck()));
    out.put("category", low(c.category().name()));
    Element::Object(out)
}
