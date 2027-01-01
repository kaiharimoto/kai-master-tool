//! Tournament prep for as long as the app is open (`prep/Prep.kt`, `prep/Ledgers.kt`): the one [`PrepDoc`] — the events, the
//! games logged, the drills, the decklist's details — read once and written whole on every change; and what is worked out
//! from it for a deck: its games from the one ledger, its versions, and its odds at an event. The Prep page and Format's event
//! read the same reading, so a number is the same wherever it is shown.
//!
//! A click is written at once. What is typed is written a moment after the last key ([`keep`]), and as the window closes. A
//! stored document this build cannot read whole is never written over (`BUGS.md`, B1): the store refuses, and that is said.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::ai::evidence::ledger::fingerprint;
use neue_core::deck::deck_versions::{self, DeckVersion};
use neue_core::duel::coach::misplay_drills::{self, Item};
use neue_core::duel::coach::review;
use neue_core::duel::log::DuelCodec;
use neue_core::duel::record::duel_results;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::model::deck::Deck;
use neue_core::prep::backtest;
use neue_core::prep::drill::{self, Score};
use neue_core::prep::event_odds::{self, Reading};
use neue_core::prep::ledger_record::Record;
use neue_core::prep::matchup_ledger;
use neue_core::prep::next_round::{self, NextRound};
use neue_core::prep::opponent_match::{self, Folded, Opponent};
use neue_core::prep::test_stats::{Prior, Rate, match_against};
use neue_core::prep::{policy, prep_plan};
use neue_core::siding::deck_siding;
use neue_core::stored::generated::{DeckWeb, DrillStat, PrepDoc, PrepEvent, PrepProfile, TestGame};
use neue_core::world::match_math::{self, FieldDraws};
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};
use neue_store::prefs;
use neue_store::shelf::{Answer, Asked};

use crate::library::{self, now};
use crate::shell::{App, Held, PageId};
use crate::webs::Webs;

/// The page's tabs, in the order an event is prepared for (`PrepTab`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    /// The event, its countdown, what the policy asks, and whether the deck is ready.
    #[default]
    Plan,
    /// Games logged against the field, and what they come to.
    Practice,
    /// Siding from memory, and the mistakes a review found.
    Drills,
    /// The decklist to hand in.
    Decklist,
    /// What to bring, and the rounds as they are played.
    Day,
}

impl Tab {
    /// `PrepTab.entries`.
    pub const ALL: [Tab; 5] = [Tab::Plan, Tab::Practice, Tab::Drills, Tab::Decklist, Tab::Day];

    /// Its words.
    pub fn title(self) -> &'static str {
        match self {
            Tab::Plan => "Plan",
            Tab::Practice => "Practice",
            Tab::Drills => "Drills",
            Tab::Decklist => "Decklist",
            Tab::Day => "The day",
        }
    }
}

/// `ALL_VERSIONS`: the version filter's word for none.
pub const ALL_VERSIONS: &str = "*";
/// What an event is called until it is given its name.
pub const NEW_EVENT: &str = "New event";
/// `EventOdds.read`'s draws.
const DRAWS: i32 = 4_000;

/// `LedgerRead`: a deck's games as every reading takes them, before the choice of sources, by source, and the earlier lists
/// found; and the deck's versions.
pub struct Ledger {
    /// The people's games, the sources the person added, and earlier lists when they count.
    pub games: Vec<TestGame>,
    /// Every source's, before that choice.
    pub all: Vec<TestGame>,
    /// How many each source has.
    pub sources: Vec<(&'static str, Rate)>,
    /// Today's opponents' earlier lists; none with no field to find them in.
    pub earlier: Option<Folded>,
    /// The deck's versions, the oldest first.
    pub versions: Vec<DeckVersion>,
}

impl Ledger {
    /// `ofVersion(version)`: the games of one version, [`ALL_VERSIONS`] for all, "" for those of none known.
    pub fn of_version(&self, version: &str) -> Vec<TestGame> {
        let print = |g: &&TestGame| version == ALL_VERSIONS || g.deck_print.as_deref().unwrap_or("") == version;
        self.games.iter().filter(print).cloned().collect()
    }
}

/// What a ledger was read from: how often the games, the webs and the files had changed, the deck and the web.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LedgerKey([u64; 3], usize, Option<String>, Option<String>);

/// What odds were read from: the ledger, the version, and what of the event they turn on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OddsKey(LedgerKey, String, (i32, i32, bool, i32, i32));

/// `EventRows`' `Line`: a deck of the field as the event is read: how far the person beats it, and what it costs them.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// The deck.
    pub deck: String,
    /// Its share of the room; 0 for one not said.
    pub share: i32,
    /// The match win against it, and its 95 % range.
    pub win: f64,
    /// The range's foot.
    pub low: f64,
    /// Its top.
    pub high: f64,
    /// Games behind it.
    pub games: i32,
    /// Its share times the matches lost to it, in points of the event's match win.
    pub cost: f64,
}

/// `EventRows`' draws, an opponent at a time.
const LINE_DRAWS: i32 = 1_500;

/// The drills from the person's own mistakes (`MistakeSource`): only replays still kept, and only reviews that still line up
/// with them.
#[derive(Debug, Clone, Default)]
pub struct Mistakes {
    /// The drills, the oldest duel's first.
    pub items: Vec<Item>,
    /// The replays' names, by their ids.
    names: Vec<(String, String)>,
    /// The duel each replay is of, by the replay's id.
    duels: Vec<(String, String)>,
}

impl Mistakes {
    /// The duel a replay is of.
    pub fn duel(&self, replay: &str) -> Option<&str> {
        self.duels.iter().find(|(id, _)| id == replay).map(|(_, duel)| duel.as_str())
    }

    /// What a replay is called.
    pub fn name(&self, replay: &str) -> &str {
        self.names.iter().find(|(id, _)| id == replay).map_or("a replay", |(_, name)| name)
    }
}

/// How many of each are kept: Prep's deck and Format's, at every version and at one.
const KEPT: usize = 4;

/// The last few of something worked out, by what it was worked out from.
struct Memo<K, V>(RefCell<Vec<(K, Rc<V>)>>);

impl<K: PartialEq, V> Memo<K, V> {
    fn of(&self, key: K, worked: impl FnOnce() -> V) -> Rc<V> {
        if let Some((_, had)) = self.0.borrow().iter().find(|(k, _)| *k == key) {
            return Rc::clone(had);
        }
        let made = Rc::new(worked());
        let mut kept = self.0.borrow_mut();
        kept.truncate(KEPT - 1);
        kept.insert(0, (key, Rc::clone(&made)));
        made
    }
}

impl<K, V> Default for Memo<K, V> {
    fn default() -> Self {
        Memo(RefCell::default())
    }
}

/// Whether `typed` is the deck called `name`: a phone's keyboard puts a space after a word it finishes, and no capital letter is asked for.
pub(crate) fn called(name: &str, typed: &str) -> bool {
    kotlin::equals_ignore_case(kotlin::trim(name), kotlin::trim(typed))
}

/// How far a small file is from what the window has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owed {
    /// It says the same.
    No,
    /// It does not, and the window was not told.
    New,
    /// The window was told, and writes it in a moment.
    Told,
    /// The disk refused it: tried again with the next thing written.
    Refused,
}

/// The document, and what is worked out from it.
#[allow(clippy::struct_excessive_bools)] // Each a fact of the document or the page, read alone.
pub struct Prep {
    doc: PrepDoc,
    /// The document kept could not be read: nothing is written over it.
    unread: bool,
    /// The last write failed, and the person was told.
    failed: bool,
    /// The last write, until it is heard of.
    writing: Option<Asked<Result<(), prefs::SaveError>>>,
    /// A typed change is still to be written, and whether the window was told since it was made.
    typed: bool,
    told: bool,
    /// Who the next round is against, and the event it is of: kept while a siding plan is looked up.
    against: (String, String),
    /// Who that is while the same words are lent to a round being mended; none while they are not.
    waits: Option<String>,
    /// Whether [`next_round::PATH`] is still to say so.
    round: Owed,
    /// The page's tab, kept while another page is looked at.
    pub tab: Tab,
    /// The Drills tab shows the drills from one's own mistakes rather than the siding plans.
    pub drill_mistakes: bool,
    /// The time, in epoch milliseconds.
    pub clock: fn() -> i64,
    /// How far this computer's clock is ahead of UTC at a moment (`App::zone`).
    pub zone: fn(i64) -> i64,
    /// How often the games, or which of them count, changed.
    games: u64,
    /// How often the files other pages keep were looked at again.
    files: u64,
    ledgers: Memo<LedgerKey, Ledger>,
    odds: Memo<OddsKey, Reading>,
    lines: Memo<OddsKey, Vec<Line>>,
    scored: Memo<u64, backtest::Score>,
    mistakes: Memo<u64, Mistakes>,
}

impl Held for Prep {
    fn make(app: &App) -> Self {
        let read = app.library.as_deref().map(prefs::prep);
        let unread = matches!(read, Some(Err(_)));
        let doc = read.and_then(Result::ok).map_or_else(|| neue_core::kotlinx::constant("{}"), |read| read.value);
        let mut prep = Prep {
            doc,
            unread,
            failed: false,
            writing: None,
            typed: false,
            told: false,
            against: (String::new(), String::new()),
            waits: None,
            round: Owed::No,
            tab: Tab::Plan,
            drill_mistakes: false,
            clock: now,
            zone: app.zone,
            games: 0,
            files: 0,
            ledgers: Memo::default(),
            odds: Memo::default(),
            lines: Memo::default(),
            scored: Memo::default(),
            mistakes: Memo::default(),
        };
        prep.comes_to_its_day();
        prep.next_round_read(app);
        prep
    }
}

impl Prep {
    /// The document as it is now, what was typed a moment ago included.
    pub fn doc(&self) -> &PrepDoc {
        &self.doc
    }

    /// `active`: the event being prepared for, else the first.
    pub fn active(&self) -> Option<&PrepEvent> {
        self.doc.active_event().or_else(|| self.doc.events.first())
    }

    /// Opened on the day of the event, and until its last round is written down, it is on that day (B1901): the app may have been open
    /// since the day before. So it is the day after, where the event has a second day or goes on past midnight. Whoever goes to another
    /// tab stays there until the page is opened again.
    pub fn comes_to_its_day(&mut self) {
        let Some(event) = self.active() else { return };
        let day = |date: &str| prep_plan::epoch_day(Some(date));
        let Some(gone) = day(&self.today()).zip(day(&event.date)).map(|(today, its)| today - its) else { return };
        let written = |g: &&TestGame| g.event_id.as_ref() == Some(&event.id) && g.round.is_some();
        // How many rounds there are nobody knows before the players are.
        let swiss = (event.attendance > 0).then(|| policy::swiss(event.tier, event.attendance));
        let round = |n| self.doc.games.iter().filter(written).any(|g| g.round == Some(n));
        let over = swiss.is_some_and(|swiss| (1..=swiss.rounds).all(round));
        let goes_on = || swiss.is_some_and(policy::Swiss::two_days) || self.doc.games.iter().any(|g| written(&g));
        if !over && (gone == 0 || gone == 1 && goes_on()) {
            self.tab = Tab::Day;
        }
    }

    /// `today()`: by the app's clock, where the person is (B142).
    pub fn today(&self) -> String {
        let at = (self.clock)();
        prep_plan::iso_of(at.saturating_add((self.zone)(at)).div_euclid(86_400_000))
    }

    /// `newId(prefix)`.
    pub fn new_id(&self, prefix: &str) -> String {
        // `(0..0xffff).random()`, from the first half of a random id's digits.
        let random = u64::from_str_radix(&library::new_id()[..4], 16).unwrap_or(0);
        format!("{prefix}-{}-{}", library::base36(u64::try_from((self.clock)()).unwrap_or(0)), library::base36(random))
    }

    /// `commit(next, typing)`: the document made `next`, written now, or a moment after the last key.
    pub fn commit(&mut self, app: &mut App, next: PrepDoc, typing: bool) {
        let same = next.games == self.doc.games && next.sources == self.doc.sources && next.earlier == self.doc.earlier;
        if !same {
            self.games += 1;
        }
        self.doc = next;
        (self.typed, self.told) = (typing, false);
        if !typing {
            self.write(app);
        }
    }

    fn write(&mut self, app: &mut App) {
        self.typed = false;
        if self.unread {
            app.note_lasting(
                "Prep could not be read, so nothing is written over it. Open the app again to go on",
                30_000,
            );
            return;
        }
        let doc = self.doc.clone();
        self.writing = app.library.as_mut().map(|library| library.ask("prep", move |l| prefs::save_prep(l, &doc)));
        self.hear(app);
    }

    /// What came of the last write, once it is known.
    fn hear(&mut self, app: &mut App) {
        let came = match self.writing.as_ref().map(Asked::now) {
            None | Some(Answer::Waits) => return,
            Some(Answer::Came(came)) => came,
            Some(Answer::Never) => Err(prefs::SaveError::broke_down()),
        };
        self.writing = None;
        if let Err(why) = came {
            // Said once, and still owed where only the disk refused it: the window tries again.
            if !std::mem::replace(&mut self.failed, true) {
                app.note_lasting(format!("Prep was not saved: {why}"), 20_000);
            }
            (self.typed, self.told) = (matches!(why, prefs::SaveError::Sqlite(_)), false);
        } else {
            self.failed = false;
        }
    }

    /// `putEvent(event, activate, typing)`.
    pub fn put_event(&mut self, app: &mut App, event: PrepEvent, activate: bool, typing: bool) {
        let id = event.id.clone();
        let mut next = self.doc.put(event);
        if activate {
            next.active = Some(id);
        }
        self.commit(app, next, typing);
    }

    /// `newEvent`: a fortnight out, on the web and the deck in view.
    pub fn new_event(&mut self, app: &mut App) {
        let today = prep_plan::epoch_day(Some(&self.today())).unwrap_or(0);
        // Never on the field of another event: a deck written on the one would be on the other too. That field can still be
        // chosen by its name.
        let taken = |id: &str| self.doc.events.iter().any(|e| e.web_id.as_deref() == Some(id));
        let web = app.held::<Webs>().and_then(|webs| webs.selected().filter(|w| !taken(&w.id)).cloned());
        let starred = web.as_ref().and_then(|w| w.entries.iter().find(|e| e.mine)).map(|e| e.deck_id.clone());
        let event = PrepEvent {
            id: self.new_id("ev"),
            name: NEW_EVENT.to_string(),
            date: prep_plan::iso_of(today + 14),
            web_id: web.map(|w| w.id),
            deck_id: starred.or_else(|| app.builder.deck_id.clone()),
            ..neue_core::kotlinx::constant(r#"{"id":"","name":"","date":""}"#)
        };
        self.put_event(app, event, true, false);
        self.tab = Tab::Plan;
        app.says("New event, a fortnight out.");
    }

    /// `select(id)`.
    pub fn select(&mut self, app: &mut App, id: &str) {
        self.commit(app, PrepDoc { active: Some(id.to_string()), ..self.doc.clone() }, false);
    }

    /// `removeEvent(id)`: its games stay.
    pub fn remove_event(&mut self, app: &mut App, id: &str) {
        self.commit(app, self.doc.remove_event(id), false);
    }

    /// `log(game)`: a game kept, with the opponent's list as it is now (`withOpponentCards`), so it is found again later.
    pub fn log(&mut self, app: &mut App, game: TestGame) {
        let game = with_opponent_cards(app, game);
        self.commit(app, self.doc.record(game), false);
    }

    /// `removeGame(id)`.
    pub fn remove_game(&mut self, app: &mut App, id: &str) {
        self.commit(app, self.doc.remove_game(id), false);
    }

    /// `profile(p, typing)`.
    pub fn set_profile(&mut self, app: &mut App, profile: PrepProfile) {
        self.commit(app, PrepDoc { profile, ..self.doc.clone() }, true);
    }

    /// A game taken out a moment ago put back as it was.
    pub fn put_back(&mut self, app: &mut App, game: TestGame) {
        self.commit(app, self.doc.record(game), false);
    }

    /// Who the next round of the event is against, as it is chosen or typed; nothing for nobody yet.
    pub fn against(&self) -> &str {
        self.active().filter(|event| event.id == self.against.0).map_or("", |_| &self.against.1)
    }

    /// The next round is against `who`.
    pub fn set_against(&mut self, who: &str) {
        self.against = (self.active().map(|event| event.id.clone()).unwrap_or_default(), who.to_string());
        if self.waits.is_none() {
            self.round = Owed::New;
        }
    }

    /// The next round is against `who`, whatever is being mended meanwhile.
    pub fn next_against(&mut self, who: &str) {
        if let Some(waits) = &mut self.waits {
            *waits = who.to_string();
            self.round = Owed::New;
        } else {
            self.set_against(who);
        }
    }

    /// The words are `who`'s of a round being mended, until [`Prep::mended`]. What is kept for a phone that ends the app is who is next.
    pub fn mends(&mut self, who: &str) {
        let waits = self.waits.take().unwrap_or_else(|| self.against().to_string());
        self.waits = Some(waits);
        self.set_against(who);
    }

    /// No round is being mended any more: the words are the next one's again.
    pub fn mended(&mut self) {
        if let Some(waits) = self.waits.take() {
            self.set_against(&waits);
        }
    }

    /// Who is next, and the event it is of.
    fn who_is_next(&self) -> (String, String) {
        let (event, against) = &self.against;
        (event.clone(), self.waits.as_ref().unwrap_or(against).clone())
    }

    /// Who the next round was against when the app was last there, where it is still to be played.
    fn next_round_read(&mut self, app: &App) {
        let Some(Ok(bytes)) = app.folder.as_ref().map(|root| root.read(next_round::PATH)) else { return };
        let Some(kept) = String::from_utf8(bytes).ok().and_then(|text| next_round::read(&text)) else { return };
        let event = self.doc.event(Some(&kept.event));
        // Its web as the library has it: the page's own may not be read yet.
        let webs = app.library.as_deref().filter(|_| kept.deck.is_some()).and_then(|library| prefs::webs(library).ok());
        let web = webs.as_ref().and_then(|read| read.value.by_id(event?.web_id.as_deref()));
        if self.unread || kept.stands(event, &self.today(), web) {
            // The deck may have another name by now, and a round is written of the deck of that name.
            let deck = kept.deck.as_deref().zip(app.library.as_deref());
            let deck = deck.and_then(|(id, library)| decks::by_id(library, id).ok().flatten());
            self.against = (kept.event, deck.map_or(kept.against, |deck| deck.entry.name));
        } else {
            self.round = Owed::New;
        }
    }

    /// The same written down, or taken away once there is nobody. A file that is there and does not read is a later build's, and is left.
    fn next_round_kept(&mut self, app: &mut App) {
        let Some(root) = app.folder.clone().filter(|_| self.round != Owed::No) else { return };
        let nobody = neue_core::kotlin::is_blank(&self.who_is_next().1);
        let text = root.read(next_round::PATH).ok().and_then(|bytes| String::from_utf8(bytes).ok());
        let kept = if !root.is_none(next_round::PATH) && text.and_then(|text| next_round::read(&text)).is_none() {
            if !nobody {
                let path = next_round::PATH;
                app.note(format!("Who the round is against is not kept if the app ends: {path} does not read, and is not written over"));
            }
            true
        } else if nobody {
            root.remove_file(next_round::PATH).is_ok()
        } else {
            self.next_round_write(app, &root)
        };
        self.round = if kept { Owed::No } else { Owed::Refused };
    }

    fn next_round_write(&self, app: &mut App, root: &DataRoot) -> bool {
        let (event, against) = self.who_is_next();
        let web = self.doc.event(Some(&event)).and_then(|event| event.web_id.as_deref());
        let deck = app.held::<Webs>().and_then(|webs| {
            // One the page has not read yet, where the disk is slow, is asked of the library.
            let kept = |id: &String| decks::by_id(app.library.as_deref()?, id).ok().flatten();
            let named = |id: &String| {
                let name = webs.deck(id).map(|deck| deck.entry.name.clone()).or_else(|| Some(kept(id)?.entry.name));
                name.is_some_and(|name| called(&name, &against))
            };
            webs.library().by_id(web)?.entries.iter().map(|entry| &entry.deck_id).find(|id| named(id)).cloned()
        });
        let text = match next_round::write(&NextRound { event, against, deck }) {
            Ok(text) => text,
            // The same the next time too: said once, and what the file holds is left.
            Err(why) => {
                app.note(format!("Who the round is against is not kept if the app ends: {why}"));
                return true;
            }
        };
        root.create_dir(next_round::FOLDER).and_then(|()| root.write(next_round::PATH, text.as_bytes())).is_ok()
    }

    /// `check(event, item, on)`.
    pub fn check(&mut self, app: &mut App, event: &str, item: &str, on: bool) {
        let Some(mut event) = self.doc.event(Some(event)).cloned() else { return };
        if !on {
            event.checked.retain(|i| i != item);
        } else if !event.checked.iter().any(|i| i == item) {
            event.checked.push(item.to_string());
        }
        self.put_event(app, event, false, false);
    }

    /// A source counted beside the people's games, or left out.
    pub fn count_source(&mut self, app: &mut App, source: &str) {
        let mut sources = self.doc.sources.clone();
        if sources.iter().any(|s| s == source) {
            sources.retain(|s| s != source);
        } else {
            sources.push(source.to_string());
        }
        self.commit(app, PrepDoc { sources, ..self.doc.clone() }, false);
    }

    /// Earlier lists of today's opponents counted, or left out.
    pub fn count_earlier(&mut self, app: &mut App) {
        self.commit(app, PrepDoc { earlier: !self.doc.earlier, ..self.doc.clone() }, false);
    }

    /// How a drill stands.
    pub fn stat(&self, key: &str) -> Option<&DrillStat> {
        self.doc.drills.0.iter().find(|(k, _)| k == key).map(|(_, stat)| stat)
    }

    fn box_moves(&mut self, app: &mut App, key: &str, moved: impl FnOnce(&DrillStat, i64) -> DrillStat) {
        let stat = self.stat(key).cloned().unwrap_or_else(|| neue_core::kotlinx::constant("{}"));
        let mut next = self.doc.clone();
        let moved = moved(&stat, (self.clock)());
        match next.drills.0.iter_mut().find(|(k, _)| k == key) {
            Some((_, stat)) => *stat = moved,
            None => next.drills.0.push((key.to_string(), moved)),
        }
        self.commit(app, next, false);
    }

    /// `drilled(key, score)`: a siding drill answered, its box moved.
    pub fn drilled(&mut self, app: &mut App, key: &str, score: Score) {
        self.box_moves(app, key, |stat, now| drill::update(stat, score, now));
    }

    /// `answered(key, right)`: a drill from a mistake answered.
    pub fn answered(&mut self, app: &mut App, key: &str, right: bool) {
        self.box_moves(app, key, |stat, now| drill::answered(stat, right, now));
    }

    /// The files other pages keep (the duels' records, the decks' versions) looked at again when they are next wanted.
    pub fn look_again(&mut self) {
        self.files += 1;
    }

    /// `ledger(deckId, web, doc)`: a deck's games from the one ledger, worked out once for what it is read from. With no
    /// deck, Prep's games of every deck.
    pub fn ledger(&self, app: &App, deck: Option<&str>, web: Option<&DeckWeb>) -> Rc<Ledger> {
        self.ledgers.of(self.ledger_key(app, deck, web), || self.read_ledger(app, deck, web))
    }

    fn ledger_key(&self, app: &App, deck: Option<&str>, web: Option<&DeckWeb>) -> LedgerKey {
        let webs = app.held::<Webs>().map_or(0, |webs| webs.revision);
        let pool = app.builder.cards.size();
        LedgerKey([self.games, webs, self.files], pool, deck.map(String::from), web.map(|w| w.id.clone()))
    }

    /// The event's reading from the ledger's games of `version`, worked out once.
    pub fn odds(
        &self,
        app: &App,
        deck: Option<&StoredDeck>,
        web: Option<&DeckWeb>,
        event: &PrepEvent,
        version: &str,
    ) -> Rc<Reading> {
        let id = deck.map(|d| d.entry.id.as_str());
        self.odds.of(self.odds_key(app, id, web, event, version), || {
            let games = self.ledger(app, id, web).of_version(version);
            let entries = web.map(|w| w.entries.as_slice()).unwrap_or_default();
            let called = |id: &str| app.held::<Webs>().and_then(|webs| webs.deck(id)).map(|d| d.entry.name.clone());
            event_odds::read(&games, entries, event, id, deck.map(|d| d.entry.name.as_str()), DRAWS).named(called)
        })
    }

    fn odds_key(
        &self,
        app: &App,
        deck: Option<&str>,
        web: Option<&DeckWeb>,
        event: &PrepEvent,
        version: &str,
    ) -> OddsKey {
        let turns_on = (event.other_share, event.other_win, event.count_time, event.attendance, event.tier);
        OddsKey(self.ledger_key(app, deck, web), version.to_string(), turns_on)
    }

    /// Each deck of `web` but `me`, from the event's reading: the dearest first.
    pub fn lines(&self, app: &App, me: &StoredDeck, web: &DeckWeb, event: &PrepEvent) -> Rc<Vec<Line>> {
        let id = me.entry.id.as_str();
        self.lines.of(self.odds_key(app, Some(id), Some(web), event, ALL_VERSIONS), || {
            let r = self.odds(app, Some(me), Some(web), event, ALL_VERSIONS);
            let total = r.shares.iter().map(|(_, share)| share).sum::<i32>() + r.other.map_or(0, |o| o.share);
            let decks = app.held::<Webs>().map(|webs| webs.decks_of(web)).unwrap_or_default();
            let mut lines: Vec<Line> = decks
                .iter()
                .filter(|o| o.entry.id != id)
                .map(|o| {
                    let share = web.entry(&o.entry.id).and_then(|e| e.share).unwrap_or(0);
                    let row = r.rows.iter().rev().find(|row| row.opponent == o.entry.id);
                    let rows: Vec<_> = row.cloned().into_iter().collect();
                    let how = FieldDraws { draws: LINE_DRAWS, ..FieldDraws::default() };
                    let range = match_math::field(&rows, &[(o.entry.id.clone(), 100)], how);
                    let win = match_against(row, Prior::default(), false);
                    let cost = 100.0 * f64::from(share) / f64::from(total) * (1.0 - win);
                    Line {
                        deck: o.entry.id.clone(),
                        share,
                        win,
                        low: range.low,
                        high: range.high,
                        games: row.map_or(0, |row| row.all.games),
                        cost: if total > 0 { cost } else { 0.0 },
                    }
                })
                .collect();
            lines.sort_by(|a, b| b.cost.total_cmp(&a.cost));
            lines
        })
    }

    /// Every round logged at an event against what the games before it said (`Backtest.score`).
    pub fn scored(&self) -> Rc<backtest::Score> {
        self.scored.of(self.games, || {
            let sources: Vec<&str> = self.doc.sources.iter().map(String::as_str).collect();
            backtest::score_games(&matchup_ledger::select(&self.doc.games, &sources), None)
        })
    }

    /// The drills a review of the person's own duels found (`rememberMistakes`).
    pub fn mistakes(&self, app: &App) -> Rc<Mistakes> {
        self.mistakes.of(self.files, || {
            let mut duels = Vec::new();
            let kept: Vec<(String, String, (i32, String))> = files(app, "duel/replays")
                .into_iter()
                .filter_map(|(id, text)| {
                    let replay = DuelCodec::decode(&text)?;
                    let blank = neue_core::kotlin::is_blank(&replay.name);
                    // Every step, the deal's own included, as a review counts them.
                    let steps = (i32::try_from(replay.entries.len()).unwrap_or(i32::MAX), DuelCodec::print(&replay));
                    duels.push((id.clone(), replay.header.id.clone()));
                    let name = if blank { "Untitled duel".to_string() } else { replay.name };
                    Some((id, name, steps))
                })
                .collect();
            let books: Vec<review::ReviewBook> = files(app, &format!("duel/{}", review::FOLDER))
                .into_iter()
                .filter_map(|(_, text)| review::decode(&text))
                .filter(|b| kept.iter().any(|(id, _, (steps, print))| *id == b.replay && b.fits(*steps, print)))
                .collect();
            Mistakes {
                items: misplay_drills::items(&books, "person"),
                names: kept.into_iter().map(|(id, name, _)| (id, name)).collect(),
                duels,
            }
        })
    }

    /// [`Prep::ledger`], from the files as they are this moment.
    pub fn read_ledger(&self, app: &App, deck: Option<&str>, web: Option<&DeckWeb>) -> Ledger {
        let sources: Vec<&str> = self.doc.sources.iter().map(String::as_str).collect();
        let read = |all: Vec<TestGame>, earlier: Option<Folded>, versions: Vec<DeckVersion>| Ledger {
            games: matchup_ledger::select(&all, &sources),
            sources: matchup_ledger::by_source(&all),
            all,
            earlier,
            versions,
        };
        let Some(deck) = deck else { return read(self.doc.games.clone(), None, Vec::new()) };
        let versions = |id: &str| app.folder.as_ref().map(|root| library::versions(root, id)).unwrap_or_default();
        let lineage = deck_versions::lineage(deck, versions);
        let lineage: Vec<(&str, &str)> = lineage.iter().map(|(d, p)| (d.as_str(), p.as_str())).collect();
        let gathered = matchup_ledger::gather(&self.doc.games, &records(app), deck, &lineage);
        let saved: &[StoredDeck] = app.held::<Webs>().map(Webs::saved).unwrap_or_default();
        let by_id = |id: &str| saved.iter().find(|d| d.entry.id == id);
        let cards_of = |id: &str| by_id(id).map(|d| distinct(app, &d.entry.deck));
        let matchups = by_id(deck).map(|d| deck_siding::read(d.extended.as_ref()).matchups).unwrap_or_default();
        let opponents: Vec<Opponent> = web
            .map(|w| w.entries.as_slice())
            .unwrap_or_default()
            .iter()
            .filter(|e| e.deck_id != deck)
            .filter_map(|e| {
                let them = by_id(&e.deck_id)?;
                let known = matchups.iter().find(|m| m.deck_id.as_deref() == Some(&*e.deck_id));
                Some(Opponent {
                    id: e.deck_id.clone(),
                    name: them.entry.name.clone(),
                    cards: distinct(app, &them.entry.deck),
                    covers: known.map(|m| m.covers.clone()).unwrap_or_default(),
                })
            })
            .collect();
        let earlier =
            (!opponents.is_empty()).then(|| opponent_match::fold(&gathered, &opponents, cards_of, self.doc.earlier));
        let all = earlier.as_ref().map_or(gathered, |f| f.games.clone());
        read(all, earlier, versions(deck))
    }
}

/// `ledgerWords(read, counted)`: "Games counted: People 34 (20 won). Beside them, not counted: Against Ai 12 (8 won). 6 games
/// from earlier lists counted."
pub fn ledger_words(read: &Ledger, counted: &[String]) -> String {
    let one = |(source, rate): &(&str, Rate)| {
        format!("{} {} ({} won)", matchup_ledger::source_name(source), rate.games, rate.wins)
    };
    let counts = |source: &str| source == matchup_ledger::PEOPLE || counted.iter().any(|c| c == source);
    let (on, off): (Vec<_>, Vec<_>) = read.sources.iter().partition(|(source, _)| counts(source));
    let said = |of: &[&(&str, Rate)]| of.iter().map(|s| one(s)).collect::<Vec<_>>().join("; ");
    let mut out = format!("Games counted: {}.", said(&on));
    let off: Vec<_> = off.into_iter().filter(|(_, rate)| rate.games > 0).collect();
    if !off.is_empty() {
        out += &format!(" Beside them, not counted: {}.", said(&off));
    }
    let earlier = read.earlier.as_ref().and_then(|f| opponent_match::words(f.earlier_total(), f.included));
    if let Some(words) = earlier {
        out += &format!(" {words}.");
    }
    out
}

/// A deck's distinct Main and Extra Deck cards, by card once the pool is read.
fn distinct(app: &App, deck: &Deck) -> Vec<CardId> {
    let both: Vec<CardId> = deck.main.iter().chain(&deck.extra).copied().collect();
    let cards = &app.builder.cards;
    // With no pool every passcode is its own card.
    card_identity::distinct(&both, |id| cards.by_id(id))
}

/// `readRecords()`: every finished duel's record under `<data>/duel/records/`.
fn records(app: &App) -> Vec<Record> {
    let dir = format!("duel/{}", duel_results::FOLDER);
    files(app, &dir).into_iter().filter_map(|(_, text)| duel_results::decode(&text)).map(|r| Record::from(&r)).collect()
}

/// The `.json` files of one of the preview's own folders, by their names, and what each says; one that cannot be read is
/// passed by.
pub fn files(app: &App, dir: &str) -> Vec<(String, String)> {
    let Some(root) = &app.folder else { return Vec::new() };
    let mut names = root.files(dir).unwrap_or_default();
    names.sort();
    let read = |path: String| {
        let text = String::from_utf8(root.read(&path).ok()?).ok()?;
        let name = path.rsplit('/').next()?.strip_suffix(".json")?.to_string();
        Some((name, text))
    };
    names.into_iter().filter_map(read).collect()
}

/// `withOpponentCards(game)`: the opponent's list as it is now, when it is a deck of the library and the game did not say.
fn with_opponent_cards(app: &App, game: TestGame) -> TestGame {
    let them = app.held::<Webs>().and_then(|webs| webs.deck(&game.opponent));
    let Some(them) = them.filter(|_| game.opponent_cards.is_none()) else { return game };
    let mut cards: Vec<i32> = distinct(app, &them.entry.deck).iter().map(|id| id.0).collect();
    cards.sort_unstable();
    TestGame { opponent_cards: Some(cards).filter(|cards| !cards.is_empty()), ..game }
}

/// The deck's own line of `items` said to wait while there is no card pool to check it by (`waiting`; B1014).
pub(crate) fn waiting(mut items: Vec<prep_plan::Item>, why: Option<&str>) -> Vec<prep_plan::Item> {
    if let (Some(why), Some(own)) = (why, items.first_mut()) {
        *own = prep_plan::Item {
            ok: true,
            title: "The deck is not checked yet".to_string(),
            detail: format!("{why}."),
            warning: true,
        };
    }
    items
}

/// A deck's print as a game keeps it; none for one with no Main Deck.
pub fn print_of(app: &App, deck: &Deck) -> Option<String> {
    let cards = &app.builder.cards;
    (!deck.main.is_empty()).then(|| fingerprint(deck, Some(&|id| cards.by_id(id))))
}

/// Whether the event's day is what the window shows, with the time left beside its round.
pub fn day_on_show(app: &App) -> bool {
    app.page() == PageId::Prep && app.held::<Prep>().is_some_and(|prep| prep.tab == Tab::Day)
}

/// The document read, for the pages that show it without asking: once the library is there.
pub fn start(app: &mut App) {
    app.with(|_: &mut Prep, _| ());
}

/// Whether something was typed since this was last asked that is still to be written: the window writes it a moment after the
/// last key ([`keep`]).
pub fn typed(app: &mut App) -> bool {
    let fresh = app.held::<Prep>().is_some_and(|prep| (prep.typed && !prep.told) || prep.round == Owed::New);
    if fresh {
        app.with(|prep: &mut Prep, _| {
            prep.told = true;
            if prep.round == Owed::New {
                prep.round = Owed::Told;
            }
        });
    }
    fresh
}

/// Whether something the disk refused is still to be written.
pub fn owes(app: &App) -> bool {
    app.held::<Prep>().is_some_and(|of| of.typed && of.failed)
}

/// Whether anything typed is not in the library yet, for whatever reason.
pub fn owed(app: &App) -> bool {
    let waits = |of: &Prep| matches!(of.round, Owed::New | Owed::Told);
    app.held::<Prep>().is_some_and(|of| of.typed || of.writing.is_some() || waits(of))
}

/// Whether a write is under way.
pub fn writes(app: &App) -> bool {
    app.held::<Prep>().is_some_and(|of| of.writing.is_some())
}

/// What came of a write that was under way, and whether any is still.
pub fn hear(app: &mut App) -> bool {
    if app.held::<Prep>().is_none_or(|prep| prep.writing.is_none()) {
        return false;
    }
    app.with(|prep: &mut Prep, app| {
        prep.hear(app);
        prep.writing.is_some()
    })
}

/// What was typed written now: a moment after the last key, and as the window closes (`flush`). Whether anything was.
pub fn keep(app: &mut App) -> bool {
    let owed = app.held::<Prep>().is_some_and(|prep| prep.typed);
    if owed {
        app.with(|prep: &mut Prep, app| prep.write(app));
    }
    if app.held::<Prep>().is_some_and(|prep| prep.round != Owed::No) {
        app.with(|prep: &mut Prep, app| prep.next_round_kept(app));
    }
    owed
}
