//! `WorldSnapshot.kt`: the app as a world's scripts read it, taken once as a run starts. Plain values, so a script's thread
//! reads them while the app goes on changing its own. A deck's combos, a goldfish's targets and the world's own files are
//! read from the folder on that thread, when they are asked for.

use std::collections::HashMap;
use std::sync::Arc;

use neue_core::ai::library::library_catalog::{self, LibraryCatalog};
use neue_core::ai::library::library_knowledge::LibraryKnowledge;
use neue_core::cards::banlists::BanlistHistory;
use neue_core::deck::deck_groups_codec;
use neue_core::deck::deck_rules::DeckRules;
use neue_core::duel::ai::combos::{self, Combo, ComboBook};
use neue_core::duel::effects::fx_library::FOLDER;
use neue_core::duel::effects::fx_trust::FxTrust;
use neue_core::duel::effects::goldfish::goldfish::{DESK_HANDS, PHONE_HANDS};
use neue_core::duel::effects::goldfish::goldfish_result::{self, GoldfishDoc};
use neue_core::duel::fork::{DuelFork, Source};
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::net::net_match;
use neue_core::model::card::{Card, CardId, Format};
use neue_core::model::deck::DeckEntry;
use neue_core::prep::test_stats;
use neue_core::search::card_filter::CardFilter;
use neue_core::search::card_index::CardIndex;
use neue_core::search::search_query::SearchScope;
use neue_core::stored::generated::{DeckWeb, PrepDoc, TestGame, WebLibrary};
use neue_core::world::goldfish_instrument::GoldfishHost;
use neue_core::world::world_api::{KnownDoc, KnownHit, WorldHost, WorldKnowledge};
use neue_core::world::world_codec::safe;
use neue_core::world::world_limits::WorldPage;
use neue_profile::DataRoot;
use neue_script::Host;
use neue_store::decks::StoredDeck;

use super::known::Shelves;
use crate::banlists::{self, Banlists};
use crate::builder::Form;
use crate::pages::duel::duels::Duels;
use crate::pages::duel::store::CURRENT;
use crate::prep::Prep;
use crate::prep::ledgers::Ledgers;
use crate::saved_groups;
use crate::shell::App;
use crate::webs::Webs;
use crate::{effects, library};

/// A folder of the app's own, as a script's `ygo.use` reaches it.
#[derive(Debug, Clone)]
pub(super) struct Mounted {
    pub prefix: String,
    pub dir: String,
    /// The paths it lets a world read.
    pub listed: Vec<String>,
}

/// `WorldSnapshot`.
pub(super) struct WorldSnapshot {
    index: Arc<CardIndex>,
    open: Option<DeckEntry>,
    library: Vec<DeckEntry>,
    groups: HashMap<String, Vec<(String, Vec<i32>)>>,
    counted: Counted,
    shares: Vec<(String, i32)>,
    bans: [Option<BanlistHistory>; 2],
    region: Format,
    /// What is in force where it is not the region's list of today.
    rules: Option<DeckRules>,
    day: String,
    fork: Fork,
    root: Option<DataRoot>,
    /// The world's own files, `world/<id>/files`.
    files: Option<String>,
    mounts: Vec<Mounted>,
    phone: bool,
    /// What the Library lists, once it has been read.
    known: Option<Arc<LibraryCatalog>>,
}

/// What the games are counted from, when a script asks for them.
struct Counted {
    doc: PrepDoc,
    saved: Vec<StoredDeck>,
    webs: WebLibrary,
    /// The deck of the event prepared for, and that event's web.
    mine: Option<String>,
    web: Option<DeckWeb>,
}

/// Where a world's own files are, the folders its scripts reach by name, and what the Library lists.
pub(super) struct Reaches {
    pub files: Option<String>,
    pub mounts: Vec<Mounted>,
    pub known: Option<Arc<LibraryCatalog>>,
}

/// The pool shared with the scripts, copied once for as long as it stays the pool.
#[derive(Default)]
pub(super) struct SharedPool(Option<(Read, Arc<CardIndex>)>);

/// Which reading of the pool it was: where it stands, how large it is, and how often one was read before it, since a new one may
/// stand where the last did.
type Read = (*const Card, usize, u64);

impl SharedPool {
    fn of(&mut self, cards: &CardIndex, loads: u64) -> Arc<CardIndex> {
        let read = (cards.cards().as_ptr(), cards.size(), loads);
        match &self.0 {
            Some((was, pool)) if *was == read => Arc::clone(pool),
            _ => {
                let pool = Arc::new(cards.clone());
                self.0 = Some((read, Arc::clone(&pool)));
                pool
            }
        }
    }
}

/// The app read now for a script of a world's.
pub(super) fn take(app: &mut App, pool: &mut SharedPool, reaches: Reaches, kept: bool) -> Host {
    // Where the outside is not allowed, a script reads the lists there are.
    for region in [Format::Tcg, Format::Ocg].into_iter().filter(|_| !kept) {
        if region == app.builder.format || app.held::<Banlists>().is_some_and(|b| b.of(region).is_some()) {
            banlists::ask(app, region);
        }
    }
    let bans = [Format::Tcg, Format::Ocg].map(|region| {
        let lists = app.held::<Banlists>().and_then(|b| b.of(region));
        lists.and_then(|l| l.history.as_deref().cloned())
    });
    let (stored, (web, webs)) = app.with(|webs: &mut Webs, app| {
        webs.follow(app);
        let event = app.with(|prep: &mut Prep, _| prep.active().and_then(|e| e.web_id.clone()));
        let web = event.and_then(|id| webs.library().webs.iter().find(|w| w.id == id).cloned());
        (webs.saved().to_vec(), (web, webs.library().clone()))
    });
    let b = &app.builder;
    let open_id = b.deck_id.clone().unwrap_or_else(|| "open".to_string());
    let mut groups: HashMap<String, Vec<(String, Vec<i32>)>> = HashMap::new();
    for deck in &stored {
        groups.insert(
            deck.entry.id.clone(),
            named(&saved_groups::stored(&b.cards, &deck.entry.deck, deck.extended.as_ref())),
        );
    }
    groups.insert(open_id.clone(), named(&b.groups));
    let prep = app.held::<Prep>();
    let mine = prep.and_then(Prep::active).and_then(|e| e.deck_id.clone());
    let doc = prep.map_or_else(|| neue_core::kotlinx::constant("{}"), |p| p.doc().clone());
    let open = (!b.deck.is_empty()).then(|| DeckEntry {
        id: open_id,
        name: b.name.clone(),
        deck: b.deck.clone(),
        created_at: 0,
        updated_at: 0,
        notes: String::new(),
    });
    Arc::new(WorldSnapshot {
        index: pool.of(&b.cards, b.loads),
        open,
        library: stored.iter().map(|d| d.entry.clone()).collect(),
        groups,
        shares: test_stats::field(web.as_ref().map_or(&[], |w| &w.entries)),
        counted: Counted { doc, saved: stored, webs, mine, web },
        bans,
        region: b.format,
        rules: Some(b.rules()).filter(|rules| !rules.is_default()),
        day: b.today.clone(),
        fork: fork(app),
        root: app.folder.clone(),
        files: reaches.files,
        mounts: reaches.mounts,
        known: reaches.known,
        phone: matches!(b.form, Form::Phone { .. }),
    })
}

/// Each group's name and the cards in it, in the deck's own order.
fn named(groups: &deck_groups_codec::StoredGroups) -> Vec<(String, Vec<i32>)> {
    let g = &groups.groups;
    let of = |id: &str| g.assignments.iter().filter(|(_, group)| group == id).map(|(card, _)| card.0).collect();
    let mut out: Vec<(String, Vec<i32>)> = Vec::new();
    for group in g.ordered() {
        // Two groups of one name are one, the later's cards, as Kotlin's map has it.
        match out.iter_mut().find(|(name, _)| *name == group.name) {
            Some((_, cards)) => *cards = of(&group.id),
            None => out.push((group.name.clone(), of(&group.id))),
        }
    }
    out
}

/// The duel in play, for a script to fork. A table is this thread's alone, so its record is handed over as it would be
/// written, and the script's thread makes of it the one thing a script is given: what the seat Ai would hold sees.
struct Fork {
    kept: Duel,
    seat: i32,
    knows: String,
}

enum Duel {
    /// There is none, or it is two people's.
    None,
    /// The page's, as it stands.
    Told(String),
    /// The one left on disk, read when a script asks.
    Left,
}

fn fork(app: &App) -> Fork {
    let prefs = &app.settings().duel;
    let kept = match app.held::<Duels>() {
        Some(duels) if duels.networked() => Duel::None,
        Some(duels) => duels
            .game
            .as_ref()
            .and_then(|g| DuelCodec::encode(&g.record("", None, None, 0)).ok())
            .map_or(Duel::None, Duel::Told),
        None => Duel::Left,
    };
    let knows = app.held::<Duels>().map_or(prefs.ai_knowledge.as_str(), |duels| duels.ai_knows(app));
    Fork { kept, seat: prefs.ai_seat, knows: knows.to_string() }
}

impl WorldSnapshot {
    fn text(&self, path: &str) -> Option<String> {
        self.root.as_ref()?.read(path).ok().map(|bytes| neue_core::kotlin::decode_to_string(&bytes))
    }
}

impl WorldHost for WorldSnapshot {
    fn card_by_id(&self, id: i32) -> Option<&Card> {
        self.index.by_id(CardId(id))
    }
    fn card_named(&self, name: &str) -> Option<&Card> {
        self.index.by_name(name)
    }
    fn search(&self, query: &str, limit: i32) -> Vec<&Card> {
        let limit = usize::try_from(limit).unwrap_or(0);
        self.index.search(query, &CardFilter::default(), SearchScope::Names, limit, || false).cards
    }
    fn deck(&self, id: Option<&str>) -> Option<DeckEntry> {
        match id {
            None => self.open.clone(),
            Some(id) => self.open.iter().chain(&self.library).find(|d| d.id == id).cloned(),
        }
    }
    fn decks(&self) -> Vec<DeckEntry> {
        self.library.clone()
    }
    fn pool(&self) -> &[Card] {
        self.index.cards()
    }
    fn groups(&self, deck: &str) -> Vec<(String, Vec<i32>)> {
        self.groups.get(deck).cloned().unwrap_or_default()
    }
    fn games(&self, deck: Option<&str>) -> Vec<TestGame> {
        let Counted { doc, saved, webs, mine, web } = &self.counted;
        let its =
            deck.and_then(|deck| if mine.as_deref() == Some(deck) { web.as_ref() } else { webs.web_of(Some(deck)) });
        let mut games = Ledgers::new(doc, saved, &self.index, self.root.as_ref()).read(deck, its).games;
        // A real round is a match's result, and never a first game of practice.
        games.retain(|g| g.round.is_none());
        let own = saved.iter().find(|d| Some(&d.entry.id) == mine.as_ref()).map(|d| d.entry.name.as_str());
        test_stats::mirrored(&net_match::as_told(games), mine.as_deref(), &Vec::from_iter(own))
    }
    fn combos(&self, deck: &str) -> Vec<Combo> {
        self.text(&format!("duel/{}", combos::path(deck))).map(|t| ComboBook::decode(&t).combos).unwrap_or_default()
    }
    fn field(&self, _: Option<&str>) -> Vec<(String, i32)> {
        self.shares.clone()
    }
    fn file(&self, path: &str) -> Option<String> {
        let safe = safe(path)?;
        match self.mounts.iter().find(|m| safe.starts_with(&m.prefix)) {
            Some(m) => {
                let rel = &safe[m.prefix.len()..];
                m.listed.iter().any(|l| l == rel).then(|| self.text(&format!("{}/{rel}", m.dir))).flatten()
            }
            None => self.text(&format!("{}/{safe}", self.files.as_deref()?)),
        }
    }
    fn banlists(&self, region: Format) -> Option<&BanlistHistory> {
        self.bans[usize::from(region == Format::Ocg)].as_ref()
    }
    fn format(&self) -> Format {
        self.region
    }
    fn rules(&self) -> Option<&DeckRules> {
        self.rules.as_ref()
    }
    fn today(&self) -> Option<String> {
        Some(self.day.clone())
    }
    fn now(&self) -> i64 {
        library::now()
    }
    fn live_duel(&self) -> Option<Source> {
        let text = match &self.fork.kept {
            Duel::None => return None,
            Duel::Told(text) => text.clone(),
            Duel::Left => self.text(&format!("duel/{CURRENT}"))?,
        };
        let game = DuelGame::of(&DuelCodec::decode(&text)?).ok()?;
        // A networked table's seats are two people's: its entries say so, on disk too.
        if game.entries.iter().any(|e| e.by.as_ref().is_some_and(|by| by.net)) {
            return None;
        }
        let seat = if game.state.solo { 0 } else { self.fork.seat };
        DuelFork::source(&game, seat, &self.fork.knows).ok()
    }
    fn goldfish(&self) -> Option<&dyn GoldfishHost> {
        Some(self)
    }
    fn knowledge(&self) -> Option<&dyn WorldKnowledge> {
        Some(self)
    }
}

impl WorldSnapshot {
    /// Asks what the Library lists, and nothing it does not (`WorldLibrary.knowledge`).
    fn knows<T>(&self, ask: impl FnOnce(&LibraryKnowledge<'_>) -> T) -> Option<T> {
        let shelves = Shelves(self.root.clone()?);
        let listed = || match &self.known {
            Some(known) => LibraryCatalog::clone(known),
            None => library_catalog::build(&shelves, &[], &[]),
        };
        Some(ask(&LibraryKnowledge::new(&shelves, &listed)))
    }
}

impl WorldKnowledge for WorldSnapshot {
    fn list(&self, scope: Option<&str>) -> Vec<KnownDoc> {
        self.knows(|known| known.list(scope)).unwrap_or_default()
    }
    fn read(&self, path: &str, from: i32) -> Option<(KnownDoc, WorldPage)> {
        self.knows(|known| known.read(path, from))?
    }
    fn search(&self, q: &str, scope: Option<&str>, limit: i32) -> Vec<KnownHit> {
        self.knows(|known| known.search(q, scope, limit)).unwrap_or_default()
    }
}

impl GoldfishHost for WorldSnapshot {
    fn trust(&self) -> FxTrust {
        effects::trust(self.root.as_ref(), &self.index)
    }
    fn doc(&self, deck: &str) -> GoldfishDoc {
        GoldfishDoc::decode(self.text(&format!("{FOLDER}/{}", goldfish_result::path(deck))).as_deref())
    }
    fn default_hands(&self) -> i32 {
        if self.phone { PHONE_HANDS } else { DESK_HANDS }
    }
}
