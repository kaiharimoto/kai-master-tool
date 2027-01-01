//! The duel on the Duel page for as long as the app is open (`Duels.kt`): the game, which is its log and the table it folds
//! to; who sits at the bottom; what is selected, pointed at and open. Every change to the table goes through [`Duels::act`],
//! one group to the log, so undo, the log in words and what comes later all see the same thing.
//!
//! The duel in play is kept in `duel/current.json` after every change, so closing the window in the middle of one loses
//! nothing. A file this version cannot read is left alone ([`super::store`]).
//!
//! Its parts are beside it, as Kotlin's are: [`super::focus`] (the arrows), [`super::picking`] (several cards),
//! [`super::opening`] (how a turn opens), [`super::line`] (a typed line), [`super::effects`] (the written effects),
//! [`super::shortcuts`] (their window), [`super::replays`] (duels kept and watched again), [`super::records`] (how the
//! finished ones ended), [`super::solve`] (the best turn from here), [`super::reviews`] (what a replay's decisions gave up),
//! [`super::net`] (two players over the network), [`super::search_seat`] (the app's own search in Ai's seat),
//! [`super::matches`] (two of Ai's playing each other, watched).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::Thrown;
use neue_core::duel::action::{self, DuelAction, Ping, Place, Zone};
use neue_core::duel::ai::brief;
use neue_core::duel::battle::{BattleOutcome, DuelBattle};
use neue_core::duel::effects::card_script::FxTag;
use neue_core::duel::effects::fx_facts::FxFacts;
use neue_core::duel::effects::fx_scribe::FactsCatalog;
use neue_core::duel::house_rulings::{self, HouseRuling, HouseRulingBook};
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, DuelRecord};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::replay::replays::ReplayUnit;
use neue_core::duel::replay::{past, replays};
use neue_core::duel::rules;
use neue_core::duel::seats::{DuelSeats, KNOW_ALL, KNOW_SEAT};
use neue_core::duel::selection;
use neue_core::duel::state::{Attack, DuelState, PileKind, ZoneKind};
use neue_core::duel::tally::{DuelTally, Tally};
use neue_core::duel::text::words::seat_name;
use neue_core::duel::verbs::{self, Cancels, DuelCardInfo, DuelCatalog, DuelVerb, With, name_of};
use neue_core::kotlin;
use neue_core::kotlinx;
use neue_core::layout::duel_focus::{Eyes, FocusSlot};
use neue_core::layout::duel_frames;
use neue_core::layout::duel_layout::DuelLayout;
use neue_core::layout::duel_layout::LogPlace;
use neue_core::model::card::CardId;
use neue_core::search::card_index::CardIndex;

use super::brain_pairs::BrainPairs;
use super::combos::PlayOut;
use super::dice::{ChanceCarry, DiceCarry};
use super::effects::Effects;
use super::matches::{Matches, ON_THE_TABLE};
use super::net::{Net, OTHERS, Role};
use super::own_match::OwnMatch;
use super::records::Records;
use super::replays::{HeldUp, InItsPlace, Left, Library, Replay};
use super::reviews::Reviews;
use super::room;
use super::saves::{A_MOMENT, LONGEST, NOT_KEPT, Saves};
use super::search_seat::SearchSeat;
use super::setup::THE_APP;
use super::shortcuts::Part;
use super::solve::Solver;
use super::spotlight::{LINES, Spot, read_lines};
use super::store::{CURRENT, Kept, Opens, Store};
use super::voice::Voice;
use super::with_ai::WithAi;
use crate::free_id;
use crate::library::now;
use crate::shell::{App, Held};

/// `Duels.SHUFFLE_OFFER_MS`: how long "Shuffle Deck" stands by a deck after it was looked through.
pub const SHUFFLE_OFFER_MS: i64 = 6_000;
/// `Duels.PLACED_MS`: how long a number moves the card just placed to the zone meant.
pub const PLACED_MS: i64 = 2_500;

/// What the pool says of the cards the table asks about.
type Known = Rc<RefCell<HashMap<i32, Option<DuelCardInfo>>>>;

/// The pool as the table reads it (`Duels.useIndex`): each card read off it once. A card it does not hold is read off the
/// facts of the written effects, whose samples it never holds.
pub struct Pool<'a> {
    cards: &'a CardIndex,
    facts: Option<Rc<FxFacts>>,
    known: Known,
}

impl DuelCatalog for Pool<'_> {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        if let Some(info) = self.known.borrow().get(&code) {
            return info.clone();
        }
        let written = || FactsCatalog(self.facts.as_ref()?).info(code);
        let info = self.cards.by_id(CardId(code)).map(DuelCardInfo::of).or_else(written);
        self.known.borrow_mut().insert(code, info.clone());
        info
    }
}

/// The pool a catalogue was made from, by where it lies, and the written effects beside it.
type Pooled = (usize, u64);

/// `Provenance.VIA_OPERATOR`: said of a move of the person's seat that Claude made at their desk, for them.
const VIA_OPERATOR: &str = "operator";
/// How long a ping stands, and how far back one is looked for.
const PING_MS: i64 = 3_000;
const PINGS: usize = 12;

/// `Placed`: a card just put in a zone by a key or a click: for a moment a number moves it to another zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    /// The card.
    pub uid: i32,
    /// The kind of zone it went to, an Extra Monster Zone as a Monster Zone.
    pub kind: ZoneKind,
    /// Whose.
    pub seat: i32,
    /// Until when, on the wall's clock.
    pub until: i64,
}

/// `Duels.Ordering`: the ordering strip, the cards top first, where they go, and the one the arrows have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ordering {
    /// The cards, top first.
    pub order: Vec<i32>,
    /// To the Deck's bottom.
    pub bottom: bool,
    /// The one the arrows have.
    pub cursor: usize,
}

/// On a narrow window, the rail shown as a drawer (`Duels.drawer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawer {
    /// The card read.
    Card,
    /// The log.
    Log,
}

/// Where a verb is aimed, each what [`Duels::verb`] takes by name with a default in Kotlin.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Aim {
    /// The zone it goes to.
    pub zone: Option<Zone>,
    /// The card it goes under, or the monster it attacks.
    pub host: Option<i32>,
    /// The seat that makes it, when not the card's own.
    pub seat: Option<i32>,
    /// An attack made directly.
    pub direct: bool,
}

/// How a move of Ai's is made (`aiActing`, `aiEngine`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Acting {
    /// By its own hand: the dice it throws, and who it lets go first.
    Hand,
    /// By its own hand, and it is a look at a hidden card.
    Peek,
    /// By the app's own search, of this name.
    Engine(String),
}

/// The turn's tally, with the turn of the log and the eyes it was read for.
type Tallied = (u64, Option<i32>, Rc<Tally>);

/// What the person chose for a duel against the app, by that duel's id: it is forgotten with the next one.
#[derive(Debug, Default)]
struct Its {
    /// The duel whose hands both lie open.
    open: Option<String>,
    /// The duel the app knows more of than its own hand, and what.
    knows: Option<(String, String)>,
}

/// The duel's holder.
#[allow(clippy::struct_excessive_bools)] // Kotlin's own flags, each read alone.
pub struct Duels {
    /// The duel in play.
    pub game: Option<DuelGame>,
    /// The replay open on the table, which shows it in place of the duel in play.
    pub replay: Option<Replay>,
    /// What the person chose for one duel against the app alone.
    its: Its,
    /// The replays kept.
    pub library: Library,
    /// The finished duels' results.
    pub records: Records,
    /// The reviews of replays.
    pub reviews: Reviews,
    /// The turn being solved, and what came of it.
    pub solver: Solver,
    /// The table over the network, when it is one.
    pub net: Net,
    /// The match the duel on this screen's own table is of, once a game has ended.
    pub(super) own_match: Option<OwnMatch>,
    /// The app's own search in Ai's seat.
    pub search: SearchSeat,
    /// A match of two of Ai's, watched in place of the duel in play.
    pub matches: Matches,
    /// A series of them, played by themselves.
    pub pairs: BrainPairs,
    /// What Ai has at the table.
    pub ai: WithAi,
    /// The move being made is Ai's.
    pub(super) acting: Option<Acting>,
    /// The seat drawn at the bottom of the table: the one acting, at one screen for two.
    pub bottom: i32,
    /// The cards selected, in the order they were picked.
    pub selection: Vec<i32>,
    /// The card under the pointer, which the keys act on.
    pub hovered: Option<i32>,
    /// The card read: the last clicked.
    pub inspected: Option<i32>,
    /// The pile laid open over the field.
    pub strip: Option<(i32, PileKind)>,
    /// The first row of a long open pile in view.
    pub strip_row: i32,
    /// A card is being carried across the table.
    pub carrying: bool,
    /// A seat's two dice in the hand, before they are thrown for the first turn.
    pub dice_carry: Option<DiceCarry>,
    /// The table's own die or coin in the hand.
    pub chance_carry: Option<ChanceCarry>,
    /// A deck looked through and closed: "Shuffle Deck" stands by it until this time.
    pub offer_shuffle: Option<(i32, i64)>,
    /// A card waiting for the card it goes under.
    pub attaching: Option<i32>,
    /// A monster waiting for what it attacks.
    pub attacking: Option<i32>,
    /// The card just placed.
    pub placed: Option<Placed>,
    /// What the table refused, said once.
    pub problem: Option<String>,
    /// The seat whose life points are being changed.
    pub lp_pad: Option<i32>,
    /// What is typed in the life points' pad.
    pub lp_typed: String,
    /// What is typed in the log's box.
    pub chat: String,
    /// The rail shown as a drawer.
    pub drawer: Option<Drawer>,
    /// Where the log is a tab of the card's rail, whether it is the one shown.
    pub log_tab: bool,
    /// The table was turned to the other person, who has not yet said that they are the one looking: nothing of it is shown.
    pub covered: bool,
    /// What the person said of the cover, where they did: that there is to be none.
    pub(super) uncovered: Option<bool>,
    /// The verbs beside the card read are shown.
    verb_strip: bool,
    /// How many menus beside a card have been opened: each scrolls by itself.
    menus: u32,
    /// The verb the arrows have in them, once Enter gave them the keys.
    pub verb_cursor: Option<usize>,
    /// Where the arrows stand.
    pub(super) focus: Option<FocusSlot>,
    /// The card the focus was put on, which it goes with.
    pub(super) focus_card: Option<i32>,
    /// The keys moved last, not the pointer (`lastInput`).
    pub keys_last: bool,
    /// A card picked up by the keys, put down where Enter is pressed next.
    pub picked: Option<i32>,
    /// The person was shown its face as they picked it up: a card of their own open Deck, which may be shut since.
    pub(super) picked_shown: bool,
    /// Lines of the log picked, by their entries.
    pub log_pick: Vec<i32>,
    /// The next move goes into the log after this entry, not at its end.
    pub insert_after: Option<i32>,
    /// A combo being played out on the table (`playing`).
    pub playing: Option<PlayOut>,
    /// The link, from 0, whose menu is open in the chain's well.
    pub chain_menu: Option<usize>,
    /// The item the arrows have in it.
    pub chain_cursor: usize,
    /// It was opened by a finger's hold, and offers Clear the chain too.
    pub chain_menu_by_hold: bool,
    /// A link's card waiting for what it targets.
    pub link_target: Option<i32>,
    /// A finger's select mode.
    pub selecting: bool,
    /// The ordering strip.
    pub ordering: Option<Ordering>,
    /// The verb the arrows have in the selection's bar.
    pub sel_cursor: Option<usize>,
    /// The rulings agreed at this table.
    pub rulings: HouseRulingBook,
    /// The last answer to a question asked on a line.
    pub answer: Option<String>,
    /// The Spotlight's box and the lines made from it.
    pub spot: Spot,
    /// The voice a command is spoken by.
    pub voice: Voice,
    /// The written effects.
    pub effects: Effects,
    /// The Shortcut window and what it asks.
    pub choice: Part,
    /// The opening's group in the log: its steps are one gesture.
    pub(super) auto_group: Option<i32>,
    /// A step of a turn's opening is being made.
    pub(super) auto_acting: bool,
    /// The turn whose opening is still to be made; none when none is.
    pub(super) auto_turn: Option<i32>,
    /// The table as last drawn: the focus's grid is read off its shape.
    pub layout: RefCell<Option<Rc<DuelLayout>>>,
    /// What is typed to Ai at a Lounge room's table goes to this player alone (`askPrivately`).
    pub(super) asks_alone: bool,
    /// How many lines the log had as last drawn.
    pub log_lines: Cell<i32>,
    /// Changed with everything the log or the table is: what is worked out from them is kept against it.
    turn: Cell<u64>,
    tally: RefCell<Option<Tallied>>,
    known: RefCell<(Pooled, Known)>,
    /// Where a what-if branched from: carried from the file to the file.
    pub(super) origin: Option<(String, i32)>,
    /// The test hands before the one on the table, the latest last, and those after it, the next last. Not Kotlin's.
    pub(super) hands: (Vec<DuelGame>, Vec<DuelGame>),
    /// What the duels left since the app opened were kept as.
    pub(super) left: Vec<Left>,
    /// The kept replays whose last edit the disk refused, as they are now.
    pub(super) unwritten: Vec<(String, DuelRecord)>,
    /// What waits for the duel on the table to be kept, and whether that is still to be said.
    pub(super) held_up: Option<HeldUp>,
    pub(super) says_held_up: bool,
    /// The note of it, until that is so no more.
    pub(super) held_note: Option<String>,
    /// The duel the person let go unkept, as it stood then.
    pub(super) lets_go: Option<(String, usize)>,
    /// A duel of two devices the person has broken off, by its id.
    pub(super) broken_off: Option<String>,
    /// The duel on the table is in no file and goes for none that is read.
    pub(super) stays: bool,
    pub(super) store: Store,
    /// The duel in play on its way to its file.
    saves: Saves,
    /// The files that are there and cannot be read, which are never written.
    unread: Vec<&'static str>,
    /// What of that is still to be said.
    pub unsaid: Vec<String>,
    /// The turn of the log whose battle's chip was let go.
    pub battle_let_go: Option<u64>,
    /// The wall's clock, in milliseconds.
    pub clock: fn() -> i64,
    /// How many pings stood on the table when its moments were last looked at.
    pinged: usize,
}

/// `DuelRulings.HELD`.
const HELD: &str = "The house rulings are there but could not be read just now, so nothing was written and they \
                               are as they were. Try again in a moment.";
/// `DuelRulings.REFUSED`.
const REFUSED: &str =
    "The house rulings could not be written just now, so they are as they were. Try again in a moment.";

/// `Duels.SET_ASIDE`.
const SET_ASIDE: &str = "The duel left in play could not be read, and the table goes on without it. Nothing was deleted: it is \
                                    kept in backups/unread in the data folder. If a newer version wrote it, update Neue and put it back as \
                                    duel/current.json.";

impl Held for Duels {
    /// The duel left in play and the rulings, read from their files (`Duels.load`).
    fn make(app: &App) -> Self {
        let mut duels = Duels::new(Store::new(app.folder.clone()));
        duels.saves = Saves::new(app.builder.away.clone());
        duels.effects = Effects::new(app.folder.clone());
        duels.read_cover();
        let files = Opens::of(app);
        match files.read(&duels.store, house_rulings::PATH, HouseRulingBook::read) {
            Kept::Read(book) => duels.rulings = book,
            Kept::None => {}
            Kept::Unread => duels.leave(house_rulings::PATH, "The table's house rulings"),
        }
        match files.read(&duels.store, LINES, |text| Some(read_lines(text))) {
            Kept::Read(lines) => duels.spot = Spot::of(lines),
            Kept::None => {}
            Kept::Unread => duels.leave(LINES, "The lines made before"),
        }
        let read = |text: &str| -> Option<(DuelGame, DuelRecord)> {
            let record = DuelCodec::decode(text)?;
            Some((DuelGame::of(&record).ok()?, record))
        };
        let (left, aside) = files.read_or_aside(&duels.store, CURRENT, read);
        if aside {
            duels.unsaid.push(SET_ASIDE.into());
        }
        match left {
            Kept::Read((game, record)) => {
                duels.origin = record.parent.map(|id| (id, record.parent_at.unwrap_or(0)));
                // Read with moves taken back, it stands as Undo left it.
                duels.ai.answer.put_back = game.can_redo();
                duels.game = Some(game);
                duels.read_back();
                duels.finds_the_table();
                duels.begins_covered(app);
            }
            Kept::None => {}
            Kept::Unread => duels.leave(CURRENT, "The duel left in play"),
        }
        duels
    }
}

/// How many test hands are kept to go back to.
const HANDS_KEPT: usize = 50;

/// The log and the card's words, wherever the table has them.
impl Duels {
    /// `logPlace`: where the table as last drawn has its log; none before it was.
    pub(super) fn log_place(&self) -> Option<LogPlace> {
        self.layout.borrow().as_ref().map(|l| l.log_place())
    }

    /// `logOpen`: whether the log is on screen because it was asked for.
    pub(super) fn log_open(&self) -> bool {
        if self.log_place() == Some(LogPlace::Tab) { self.log_tab } else { self.drawer == Some(Drawer::Log) }
    }

    /// `read(log)`: the card's words or the log brought up; beside the table they are there already.
    pub(super) fn read(&mut self, what: Drawer) {
        match self.log_place() {
            Some(LogPlace::Tab) => self.log_tab = what == Drawer::Log,
            Some(LogPlace::Rail) => {}
            Some(LogPlace::Drawer) | None => self.drawer = Some(what),
        }
    }

    /// `toggleLog()`: the bar's Log on a phone: up, or away again.
    pub(super) fn toggle_log(&mut self) {
        if !self.log_open() {
            self.read(Drawer::Log);
        } else if self.log_place() == Some(LogPlace::Tab) {
            self.log_tab = false;
        } else {
            self.drawer = None;
        }
    }
}

impl Duels {
    /// The library, the results, the reviews and the rulings read again: a sync may have put others in their place. The duel
    /// in play does not travel.
    pub(crate) fn read_again(&mut self, app: &App) {
        let fresh = Duels::make(app);
        self.rulings = fresh.rulings;
        self.unread.retain(|file| *file != house_rulings::PATH);
        self.unread.extend(fresh.unread.iter().filter(|file| **file == house_rulings::PATH));
        self.library.files_came();
        self.load_replays();
        self.read_results_again();
        self.read_reviews_again();
    }

    /// The folder is one another computer played in meanwhile: the duel it left in play is kept as a replay before the one on this
    /// table is written over it, and one that cannot be read is set aside. Whether there is a duel here that stays.
    pub(crate) fn beside_anothers(&mut self) -> bool {
        let Some(own) = &self.game else { return false };
        // A move not written yet is not to land on the other's duel before that is kept.
        let owed = self.saves.hold();
        let (id, played) = (own.header.id.clone(), own.entries.len());
        let (left, aside) = self.store.read_or_aside(CURRENT, DuelCodec::decode);
        if aside {
            self.unsaid.push(SET_ASIDE.into());
        }
        match left {
            Kept::Read(record) if record.header.id != id || record.entries.len() > played => {
                let now = self.now();
                let record = DuelRecord { name: "Left in play on the drive".into(), saved: now, ..record };
                if self.write_replay(&self.free_id(now), &record) {
                    self.unsaid.push("The duel another computer left in play is kept among your replays.".into());
                } else {
                    // Kept nowhere else, it is not written over.
                    self.unread.push(CURRENT);
                }
            }
            Kept::Unread if !self.unread.contains(&CURRENT) => self.leave(CURRENT, "The duel left in play"),
            _ => {}
        }
        if owed {
            self.save();
        }
        true
    }

    /// A table with nothing on it.
    pub fn new(store: Store) -> Self {
        Duels {
            game: None,
            replay: None,
            its: Its::default(),
            library: Library::default(),
            records: Records::default(),
            reviews: Reviews::default(),
            solver: Solver::default(),
            net: Net::default(),
            own_match: None,
            search: SearchSeat::default(),
            matches: Matches::default(),
            pairs: BrainPairs::default(),
            ai: WithAi::default(),
            acting: None,
            bottom: 0,
            selection: Vec::new(),
            hovered: None,
            inspected: None,
            strip: None,
            strip_row: 0,
            carrying: false,
            dice_carry: None,
            chance_carry: None,
            offer_shuffle: None,
            attaching: None,
            attacking: None,
            placed: None,
            problem: None,
            lp_pad: None,
            lp_typed: String::new(),
            chat: String::new(),
            drawer: None,
            log_tab: false,
            covered: false,
            uncovered: None,
            verb_strip: false,
            menus: 0,
            verb_cursor: None,
            focus: None,
            focus_card: None,
            keys_last: false,
            picked: None,
            picked_shown: false,
            log_pick: Vec::new(),
            insert_after: None,
            playing: None,
            chain_menu: None,
            chain_cursor: 0,
            chain_menu_by_hold: false,
            link_target: None,
            selecting: false,
            ordering: None,
            sel_cursor: None,
            rulings: HouseRulingBook::default(),
            answer: None,
            spot: Spot::default(),
            effects: Effects::default(),
            voice: Voice::default(),
            choice: Part::default(),
            auto_group: None,
            auto_acting: false,
            auto_turn: None,
            layout: RefCell::default(),
            asks_alone: false,
            log_lines: Cell::default(),
            turn: Cell::new(0),
            tally: RefCell::default(),
            known: RefCell::default(),
            origin: None,
            hands: (Vec::new(), Vec::new()),
            left: Vec::new(),
            unwritten: Vec::new(),
            held_up: None,
            says_held_up: false,
            held_note: None,
            lets_go: None,
            broken_off: None,
            stays: false,
            store,
            saves: Saves::default(),
            unread: Vec::new(),
            unsaid: Vec::new(),
            battle_let_go: None,
            clock: now,
            pinged: 0,
        }
    }

    /// The time on the wall.
    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    /// A backup is being put back. Where the duel's last moves are in no file, the disk having refused them or the file there being
    /// another version's, the duel that comes would take its place and it was lost (B1885): it is put among the replays, or stays on
    /// the table where it cannot be. What came of it, for the report of the restore.
    pub(crate) fn makes_way_for_a_backup(&mut self, app: &App) -> String {
        let in_its_file = !self.unread.contains(&CURRENT) && !self.saves.owed();
        if self.networked() || self.game.is_none() || in_its_file {
            return String::new();
        }
        let played = self.game.as_ref().is_some_and(|g| g.begun(0));
        match self.puts_away(app) {
            Ok(()) => {
                // Nor is it written over the one that came.
                self.saves.owes_nothing();
                if played {
                    ". The duel on the table could not be written, and is among the replays now".into()
                } else {
                    String::new()
                }
            }
            Err(why) => {
                self.stays = true;
                format!(". The duel on the table could not be kept ({why}), so it stays there, and not the backup's")
            }
        }
    }

    /// `reload()`, `reloadRulings()` and `reloadResults()`: the duel in play, the rulings and the results are the ones in
    /// their files, which something else has written; what was held of them is let go of, so it is never written over them.
    ///
    /// A duel with another person across the network goes on as it stands: the other device is playing it, and only what is
    /// beside it, the rulings, the results and the replays, is read again.
    pub fn reload(&mut self, app: &App) {
        self.saves.hold();
        self.other_duel(false);
        let ends = self.ai.ends.take();
        // What is being watched goes on: it is no part of what was written.
        let (matches, pairs) = (std::mem::take(&mut self.matches), std::mem::take(&mut self.pairs));
        let fresh = Duels { clock: self.clock, matches, pairs, ..Duels::make(app) };
        if std::mem::take(&mut self.stays) || self.net.role.is_some() {
            (self.rulings, self.records, self.library) = (fresh.rulings, fresh.records, fresh.library);
            (self.matches, self.pairs, self.unread) = (fresh.matches, fresh.pairs, fresh.unread);
        } else {
            *self = fresh;
        }
        self.ai.ends = ends;
    }

    fn leave(&mut self, file: &'static str, what: &str) {
        self.unread.push(file);
        self.unsaid.push(format!("{what} cannot be read by this version. The file is left as it is, in duel/{file}."));
    }

    /// The cards, as the table reads them.
    pub fn pool<'a>(&self, app: &'a App) -> Pool<'a> {
        let cards = &app.builder.cards;
        let at = (cards.cards().as_ptr() as usize, self.effects.revision());
        let mut known = self.known.borrow_mut();
        // A new pool is a new catalogue, and so are new written effects: a miss kept from before them would hide their names.
        if known.0 != at {
            *known = (at, Known::default());
        }
        Pool { cards, facts: self.effects.written().map(|w| w.facts.clone()), known: known.1.clone() }
    }

    /// What the table shows (`shown`): the guest's view of the host's duel, a match of Ai's being watched, the replay open on
    /// it where it stands, or the duel in play.
    pub fn shown(&self) -> Option<&DuelGame> {
        if let Some(live) = self.matches.live().filter(|_| self.spectating()) {
            return Some(live);
        }
        let played =
            if self.net.guest() { self.net.deck.game().or(self.net.remote.as_ref()) } else { self.game.as_ref() };
        self.replay.as_ref().map(Replay::game).or(played)
    }

    /// The attack whose arrow stands on what is [`Self::shown`]: a guest has no log to read it from, and keeps it (B1077).
    pub(super) fn attack_shown(&self) -> Option<Attack> {
        let guests = self.net.guest() && self.replay.is_none();
        if guests { self.net.attack.clone() } else { DuelBattle::arrow(self.shown()?) }
    }

    /// What the deck `seat` sat down with is called, where it has a name.
    pub(super) fn deck_at(&self, seat: i32) -> Option<String> {
        let name = &self.shown()?.header.seats.get(usize::try_from(seat).ok()?)?.deck_name;
        (!kotlin::is_blank(name)).then(|| name.clone())
    }

    /// The game of the table shown where it is no replay: a match being watched, else the duel in play.
    pub(super) fn in_play(&self) -> Option<&DuelGame> {
        self.matches.live().or(self.game.as_ref())
    }

    /// The table shown.
    pub fn state(&self) -> Option<&Rc<DuelState>> {
        self.shown().map(|g| &g.state)
    }

    /// The duel's secret, which orders a hidden hand.
    pub fn secret(&self) -> i64 {
        self.shown().map_or(0, |g| g.header.seed)
    }

    /// Whatever changes with the log or the table is kept against this.
    pub fn turn(&self) -> u64 {
        self.turn.get()
    }

    /// The table's duel is this one now: another put there, or the same a move on.
    pub fn changed(&mut self, game: DuelGame) {
        let was = self.game.replace(game);
        self.turned();
        self.follow_the_table(was.as_ref());
    }

    /// The table shows something else: what was worked out of it is worked out again.
    pub(super) fn turned(&mut self) {
        self.turn.set(self.turn.get().wrapping_add(1));
    }

    /// `Duels.verbStrip`: the verbs beside the card read are shown.
    pub fn verbs_shown(&self) -> bool {
        self.verb_strip
    }

    /// What the menu beside a card is called where it scrolls: another name for each one opened, so that it begins at its top.
    pub fn menu_scroll(&self) -> String {
        format!("scroll:duel:verbs:{}", self.menus)
    }

    /// Shown or put away, their keyboard cursor goes.
    pub fn show_verbs(&mut self, on: bool) {
        self.verb_strip = on;
        self.menus = self.menus.wrapping_add(u32::from(on));
        self.verb_cursor = None;
    }

    /// `Duels.start(header)`: a new duel.
    pub fn start(&mut self, app: &App, header: &DuelHeader) {
        self.deals(app, header, false);
    }

    /// The same, dealt `by_ai`'s own answer, which goes on, or by anybody else's hand.
    pub(crate) fn deals(&mut self, app: &App, header: &DuelHeader, by_ai: bool) {
        // It would lie unseen under the table of others, and turn that one round.
        if self.net.guest() {
            return self.refuse(OTHERS);
        }
        let game = match DuelGame::start(header, self.now()) {
            Ok(game) => game,
            Err(thrown) => return self.refuse(thrown.what),
        };
        if !self.makes_way(app, InItsPlace::Deal(Box::new(header.clone()), by_ai)) {
            return;
        }
        // One that is dealt is another duel, though it is called as one that was left.
        self.left.retain(|left| left.duel != header.id);
        // A match of Ai's that is over and being read is put away for the new duel; one under way stays on the table.
        self.close_match();
        self.replay = None;
        self.other_duel(by_ai);
        self.new_topic();
        self.changed(game);
        self.origin = None;
        self.cleared();
        // Across from Ai, where it deals for its own seat or plays there.
        let its = app.settings().duel.ai_seat;
        self.bottom = i32::from(by_ai && its == 0 && !header.solo);
        self.sits_across(app);
        self.warn_unkept();
        self.save();
        // Turn 1 opens by itself too.
        self.begin_turn(app);
        self.begins_covered(app);
    }

    /// A game dealt at one shared screen begins covered, with whoever goes first at the bottom: the one who dealt it may be the other.
    /// So does one the app finds again as it opens, whoever's turn it is.
    fn begins_covered(&mut self, app: &App) {
        if self.takes_turns(app) {
            self.bottom = self.state().filter(|s| !s.before_turn_one()).map_or(0, |s| s.active);
            self.cover(app);
        }
    }

    /// Whether two people share this screen behind a cover.
    pub(super) fn shares_the_screen(&self, app: &App) -> bool {
        self.covers() && self.takes_turns(app)
    }

    /// Whether the cover is what stands on the page: a replay, or a table on two devices, is nobody's turn to look away from, and the
    /// covered table under it waits.
    pub(super) fn is_covered(&self) -> bool {
        self.covered && self.replay.is_none() && !self.between_two()
    }

    /// Nothing of the last table's in hand, chosen or laid open: another stands there.
    fn cleared(&mut self) {
        self.dealt();
        self.covered = false;
        self.close_spotlight();
        self.close_choice();
        self.choice.resolve_strip = false;
        self.clear_selection();
        self.chain_menu = None;
        self.link_target = None;
        self.strip = None;
        self.attaching = None;
        self.attacking = None;
        self.placed = None;
        self.problem = None;
        self.inspected = None;
        self.log_pick = Vec::new();
        self.insert_after = None;
    }

    /// Another test hand from `header`, the one on the table and those round it kept as they were left, until another duel is
    /// begun or the app closes.
    pub(super) fn next_hand(&mut self, app: &App, header: &DuelHeader) {
        if DuelGame::start(header, self.now()).is_err() {
            // Refused, and said why: the hand on the table is not kept beside itself.
            return self.start(app, header);
        }
        // Kept first: where it cannot be, the hands stay as they are.
        if !self.makes_way(app, InItsPlace::Deal(Box::new(header.clone()), false)) {
            return;
        }
        let (mut before, after) = std::mem::take(&mut self.hands);
        before.extend(self.game.clone());
        before.extend(after.into_iter().rev());
        let over = before.len().saturating_sub(HANDS_KEPT);
        before.drain(..over);
        self.start(app, header);
        self.hands = (before, Vec::new());
    }

    /// Whether there is a hand before the one on the table, and one after it.
    pub fn other_hands(&self) -> (bool, bool) {
        (!self.hands.0.is_empty(), !self.hands.1.is_empty())
    }

    /// "Hand 2 of 3", once there is more than one.
    pub(super) fn which_hand(&self) -> Option<String> {
        let (before, after) = (self.hands.0.len(), self.hands.1.len());
        (before + after > 0).then(|| format!("Hand {} of {}", before + 1, before + after + 1))
    }

    /// The hand before the one on the table, or the one after it, as it was left.
    pub(super) fn turn_to_hand(&mut self, app: &App, back: bool) {
        // It may be the last that is seen of this one: another duel lets go of them all. Not kept, it is still among them.
        if let Err(why) = self.keep_left(app) {
            self.unsaid.push(format!("The replay could not be kept: {why}"));
        }
        let mut hands = std::mem::take(&mut self.hands);
        let (from, to) = if back { (&mut hands.0, &mut hands.1) } else { (&mut hands.1, &mut hands.0) };
        if let Some(game) = from.pop() {
            to.extend(self.game.take());
            self.other_duel(false);
            self.changed(game);
            self.cleared();
            self.save();
        }
        self.hands = hands;
    }

    /// The duel put on the table is not kept, where the file holds one that cannot be read: that is said.
    pub(super) fn warn_unkept(&mut self) {
        if self.unread.contains(&CURRENT) {
            self.unsaid.push(format!(
                "This duel is not kept: duel/{CURRENT} holds one this version cannot read, and is left as it is."
            ));
        }
    }

    pub(super) fn refuse(&mut self, why: impl Into<String>) {
        self.problem = Some(why.into());
    }

    /// `seatFor(uid)`: the seat acting on a card: its controller on the field, its owner anywhere else.
    pub fn seat_for(&self, uid: i32) -> i32 {
        let Some(s) = self.state() else { return self.bottom };
        let Some(card) = s.card(uid) else { return self.bottom };
        if matches!(s.place_of(uid), Some(Place::Zone(_))) { card.controller } else { card.owner }
    }

    /// `provenance()`: who is making the move and how the table is set, for the log.
    pub(super) fn provenance(&self, app: &App) -> Provenance {
        // A turn's opening is the table's, even when Ai's End Turn began it.
        let acting = self.acting.as_ref().filter(|_| !self.auto_acting);
        let who = match acting {
            Some(_) => Provenance::AI,
            None if self.auto_acting => Provenance::TABLE,
            None => Provenance::PERSON,
        };
        let (net, prefs) = (self.networked(), &app.settings().duel);
        // The seat Ai holds, and what it may know, while it sits here.
        let sits =
            !net && app.settings().ai.enabled && (prefs.ai_plays || acting.is_some() || self.ai.session.is_some());
        Provenance {
            by: who.to_string(),
            // At one player's table the only seat is the first.
            ai_seat: sits.then_some(if self.state().is_some_and(|s| s.solo) { 0 } else { prefs.ai_seat }),
            ai_knows: sits.then(|| self.ai_knows(app).to_string()),
            eyes: (!net).then(|| self.hands(app).to_string()),
            net,
            engine: match acting {
                Some(Acting::Engine(name)) => Some(name.clone()),
                Some(Acting::Hand | Acting::Peek) | None => None,
            },
            peek: matches!(acting, Some(Acting::Peek)),
            via: app.at_desk.then(|| VIA_OPERATOR.to_string()),
            ..Provenance::default()
        }
    }

    /// `act(actions, seat)`: one group by `seat`. False, and the reason said, when the table refuses.
    pub fn act(&mut self, app: &App, actions: &[DuelAction], seat: Option<i32>) -> bool {
        let left = self.leaves(app, actions);
        let was = self.turn();
        let done = self.act_tagged(app, actions, seat, &[]);
        // A change held for Ai has not been made: it is said as it is.
        if done && self.turn() != was {
            // Among what is still to be said, which neither the Spotlight nor the next move of a line takes back (B1272).
            self.unsaid.extend(left);
        }
        done
    }

    /// What is said as the person's `actions` leave the Battle Phase with its last attack's battle not applied (B1248):
    /// nothing once it is applied, or let go with its cross.
    fn leaves(&self, app: &App, actions: &[DuelAction]) -> Option<String> {
        let ends = |a: &DuelAction| match a {
            DuelAction::EndTurn => true,
            DuelAction::Phase(to) => to.phase != DuelPhase::Battle,
            _ => false,
        };
        let hand = self.acting.is_none() && !self.auto_acting && self.replay.is_none() && !self.spectating();
        if !hand || self.insert_after.is_some() || !actions.iter().any(ends) {
            return None;
        }
        let game = self.game.as_ref().filter(|_| self.battle_let_go != Some(self.turn()))?;
        let pool = self.pool(app);
        let outcome = DuelBattle::pending(game, &pool)?;
        // What it comes to, not the chip's words: those say to do it, and its time is past.
        let s = &game.state;
        let hurt = outcome.damaged.filter(|_| outcome.damage > 0);
        let mut left: Vec<String> =
            hurt.map(|seat| format!("{} damage to {}", outcome.damage, seat_name(s, seat))).into_iter().collect();
        let gone = outcome.destroyed.iter().filter_map(|uid| s.card(*uid));
        left.extend(gone.map(|card| format!("{} destroyed", name_of(&pool, card))));
        let left = left.join(", ");
        Some(format!("The last attack\u{2019}s battle was not applied: {left}. Undo goes back to it."))
    }

    /// [`Duels::act`], each action with the tag of the written effect that made it: a Shortcut's, or a move of the app's own
    /// search. At this table alone.
    pub(super) fn act_tagged(
        &mut self,
        app: &App,
        actions: &[DuelAction],
        seat: Option<i32>,
        tags: &[Option<FxTag>],
    ) -> bool {
        // A match of Ai's on the table is watched, never played into.
        if self.spectating() {
            self.refuse(ON_THE_TABLE);
            return false;
        }
        if let Some(why) = self.by_hand_only().filter(|_| tags.iter().any(Option::is_some)) {
            self.problem = Some(why.to_string());
            return false;
        }
        if self.replay.is_some() {
            return self.insert(app, actions, seat);
        }
        if let Some(why) = self.late_move(app, actions) {
            self.refuse(why);
            return false;
        }
        // Insert here takes the person's next move only, never a step of a combo.
        if let Some(at) = self.insert_after
            && !self.networked()
            && !self.plays_out()
            && !self.releases()
            && actions.iter().any(|a| !a.social())
        {
            self.insert_after = None;
            return self.insert_past(app, at, actions, seat);
        }
        match self.net.role {
            Some(Role::Guest) => return self.ask_the_host(actions),
            Some(Role::Host) => return self.host_acts(app, actions, seat.unwrap_or(self.bottom)),
            None => {}
        }
        let Some(g) = &self.game else { return false };
        if actions.is_empty() {
            return false;
        }
        let before = g.clone();
        let watched = self.watched(app, actions, seat);
        if let Some(at) = watched {
            match self.holds(app, actions, seat, at) {
                Ok(None) => {}
                Ok(Some(taken)) => return taken,
                Err(thrown) => {
                    self.refuse(thrown.what);
                    return false;
                }
            }
        }
        let g = &before;
        let last = g.cursor.checked_sub(1).and_then(|k| g.entries.get(k)).map(|e| e.group);
        let join = self.auto_acting && self.auto_group.is_some() && last == self.auto_group;
        let acted = match g.act(actions, seat, self.now(), join, Some(&self.provenance(app)), tags) {
            Ok(acted) => acted,
            Err(thrown) => {
                self.refuse(thrown.what);
                return false;
            }
        };
        if let Some(why) = acted.problem {
            self.refuse(why);
            return false;
        }
        self.problem = None;
        self.changed(acted.game);
        // Whatever moves the table but Ai's seat is the person's; a word is no move.
        if self.acting.is_none() && !self.auto_acting && actions.iter().any(|a| !a.social()) {
            self.person_moved(&before);
        }
        if self.auto_acting && self.auto_group.is_none() {
            self.auto_group = self.game.as_ref().and_then(|g| g.entries.get(g.cursor.checked_sub(1)?)).map(|e| e.group);
        }
        // An attack armed and never made ends with its phase.
        if actions.iter().any(|a| matches!(a, DuelAction::Phase(_) | DuelAction::EndTurn)) {
            self.attacking = None;
        }
        // Something moved: a pending Attach and the verbs beside the last card are done with.
        if actions.iter().any(|a| !a.social() && !matches!(a, DuelAction::Counter(_))) {
            self.show_verbs(false);
            if !actions.iter().any(|a| matches!(a, DuelAction::Move(m) if matches!(m.to, Place::Under(_)))) {
                self.attaching = None;
            }
        }
        self.save();
        // What it sets off waits before the next turn opens.
        if let Some(Err(thrown)) = watched.map(|at| self.sets_off(app, &before, at)) {
            self.refuse(thrown.what);
        }
        // The turn passed: the next one opens by itself. So does turn 1, once the opening roll's winner has chosen.
        if actions.iter().any(|a| matches!(a, DuelAction::EndTurn | DuelAction::GoFirst(_))) {
            self.begin_turn(app);
        }
        true
    }

    /// [`Duels::act`] with one action, by the seat at the bottom.
    pub fn do_one(&mut self, app: &App, action: DuelAction) -> bool {
        let seat = Some(self.bottom);
        self.act(app, &[action], seat)
    }

    /// `DuelReplays.insertPast(at, actions, seat)`: a move put into a phase gone by. It never re-deals what was dealt since.
    pub fn insert_past(&mut self, app: &App, at: i32, actions: &[DuelAction], seat: Option<i32>) -> bool {
        if let Some(why) = self.late_move(app, actions) {
            self.refuse(why);
            return false;
        }
        let before = self.game.clone();
        match self.past(app, at, actions, seat) {
            Ok(Ok(game)) => {
                self.problem = None;
                self.changed(game);
                if let Some(before) = before.filter(|_| self.acting.is_none()) {
                    self.person_moved(&before);
                }
                self.save();
                true
            }
            Ok(Err(why)) => {
                self.problem = why;
                false
            }
            Err(thrown) => {
                self.refuse(thrown.what);
                false
            }
        }
    }

    fn past(
        &self,
        app: &App,
        at: i32,
        actions: &[DuelAction],
        seat: Option<i32>,
    ) -> Result<Result<DuelGame, Option<String>>, Thrown> {
        let Some(g) = &self.game else { return Ok(Err(self.problem.clone())) };
        let int = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let k = at.max(int(g.floor)).min(int(g.cursor));
        let stamped = past::stamp(&g.header, g.played(), k, actions);
        let before = g.state_at(usize::try_from(k).unwrap_or(0))?;
        if let Err(why) = rules::apply_all(&before, &stamped, seat)? {
            return Ok(Err(Some(why)));
        }
        if let Some(why) = past::redeals(&g.header, g.played(), k, &stamped, seat)? {
            return Ok(Err(Some(why)));
        }
        let record = DuelRecord { entries: g.played().to_vec(), ..g.record("", None, None, 0) };
        let inserted = replays::insert(&record, k, &stamped, seat, self.now(), Some(&self.provenance(app)))?;
        DuelGame::of(&inserted).map(Ok)
    }

    /// `verb(uid, verb, …)` on a card, or on the whole selection when it is part of it. A verb that puts a card in a zone
    /// remembers it for a moment, so the number keys can move it to the zone meant.
    pub fn verb(&mut self, app: &App, uid: i32, verb: DuelVerb, aim: Aim) -> bool {
        let Some(before) = self.state().cloned() else { return false };
        // Any verb puts a waiting attack away; an attack arms it again below.
        self.attacking = None;
        // A card whose face the person is not shown takes the verbs that need not know it, and any other says the same whatever it
        // is; its default is to point at it. One of their own Deck is theirs to play, but its written effect is not told of. A seat
        // named by whoever asks plays what it sees itself.
        let several = self.selection.len() > 1 && self.selection.contains(&uid);
        let blind = aim.seat.is_none() && !self.shows(app, uid) && !several;
        let told = blind && !selection::blind_verbs(&before, uid).contains(&verb);
        if blind {
            let own = self.own_deck(app, uid);
            if verb == DuelVerb::Default && aim.zone.is_none() && !own {
                let seat = Some(self.bottom);
                return self.verb(app, uid, DuelVerb::Target, Aim { seat, ..Aim::default() });
            }
            if told && (!own || verb == DuelVerb::Shortcut) {
                self.refuse(verbs::UNSEEN);
                return false;
            }
        }
        let actor = aim.seat.unwrap_or_else(|| self.seat_for(uid));
        // The card's written effect, its choices asked in the window: never a verb made by hand.
        if verb == DuelVerb::Shortcut {
            return self.use_shortcut(app, uid, None);
        }
        if several && verb != DuelVerb::Attack {
            return self.verb_all(app, verb, aim.host);
        }
        // A card that plays itself: its default gesture uses its Shortcut, asked in the window like any other.
        if !blind && verb == DuelVerb::Default && self.default_verb(app, uid, actor) == DuelVerb::Shortcut {
            return self.use_shortcut(app, uid, None);
        }
        let pool = self.pool(app);
        let with = With { zone: aim.zone, host: aim.host, direct: aim.direct, over: true, ..With::default() };
        let r = match verbs::actions(&before, actor, uid, verb, &pool, &with, &mut Cancels) {
            Ok(r) => r,
            Err(thrown) => {
                self.refuse(thrown.what);
                return false;
            }
        };
        if r.needs_host {
            self.attaching = Some(uid);
            self.problem = None;
            return false;
        }
        if r.needs_target {
            self.attacking = Some(uid);
            self.attaching = None;
            self.inspected = Some(uid);
            self.show_verbs(false);
            self.problem = None;
            return false;
        }
        if let Some(why) = r.problem {
            // Why it cannot be done to a card nobody was shown would say what it is.
            self.refuse(if told { verbs::UNSEEN.to_string() } else { why.clone() });
            return false;
        }
        let ok = self.act(app, &r.actions, Some(actor));
        if !ok {
            return false;
        }
        // A finger's select mode ends with the move it led to.
        if self.selecting {
            self.clear_selection();
        }
        let was_zoned = matches!(before.place_of(uid), Some(Place::Zone(_)));
        // The duel in play says where it went, as Kotlin has it, whatever a replay shows. A guest's has gone nowhere yet.
        self.placed = match self.game.as_ref().filter(|_| !self.net.guest()).and_then(|g| g.state.place_of(uid)) {
            Some(Place::Zone(z)) if aim.zone.is_none() && !was_zoned && z.kind != ZoneKind::Field => {
                Some(Placed { uid, kind: monster(z.kind), seat: z.seat, until: self.now() + PLACED_MS })
            }
            _ => None,
        };
        true
    }

    /// `resolveAll()`: the whole chain, newest link first, as one group.
    pub fn resolve_all(&mut self, app: &App) -> bool {
        let Some(s) = self.state().cloned() else { return false };
        if s.chain.is_empty() {
            self.refuse("There is no chain to resolve");
            return false;
        }
        self.chain_menu = None;
        // A written link stands: by hand, or by Shortcut, on a strip of two.
        if self.written_link(&s) {
            self.choice.resolve_strip = true;
            return false;
        }
        self.resolve_by_hand(app)
    }

    /// `byHandAll()`: the whole chain by hand, newest link first, as one group.
    pub fn resolve_by_hand(&mut self, app: &App) -> bool {
        self.choice.resolve_strip = false;
        let Some(s) = self.state().cloned().filter(|s| !s.chain.is_empty()) else { return false };
        match verbs::resolve_all(&s, &self.pool(app)) {
            Ok(actions) => self.act(app, &actions, Some(self.bottom)),
            Err(thrown) => {
                self.refuse(thrown.what);
                false
            }
        }
    }

    /// `negate(link)`: a link, from 1, negated: it stays and resolves doing nothing.
    pub fn negate(&mut self, app: &App, link: i32) -> bool {
        let Some(s) = self.state().cloned() else { return false };
        let r = verbs::negate(&s, self.bottom, link, &self.pool(app));
        if let Some(why) = r.problem {
            self.refuse(why);
            return false;
        }
        self.chain_menu = None;
        self.act(app, &r.actions, Some(self.bottom))
    }

    /// `targetFromLink(uid)`: the link's card's arrow to a card.
    pub fn target_from_link(&mut self, app: &App, uid: i32) -> bool {
        let Some(from) = self.link_target.take() else { return false };
        if from == uid {
            return false;
        }
        let target = action::Target { seat: self.bottom, from: Some(from), to: vec![uid], on: true };
        self.do_one(app, DuelAction::Target(target))
    }

    /// `pass()`: No response, while a chain stands or a window waits.
    pub fn pass(&mut self, app: &App) -> bool {
        let Some(s) = self.state() else { return false };
        if s.chain.is_empty() && s.window.is_none() {
            self.refuse("Nothing to pass on: no chain stands");
            return false;
        }
        let seat = self.bottom;
        self.do_one(app, DuelAction::Answer(action::Answer { seat, respond: false }))
    }

    /// `attack(target)`: the waiting attack declared, on a monster, or directly.
    pub fn attack(&mut self, app: &App, target: Option<i32>) -> bool {
        let Some(attacker) = self.attacking.take() else { return false };
        let aim = Aim { host: target, direct: target.is_none(), ..Aim::default() };
        let ok = self.verb(app, attacker, DuelVerb::Attack, aim);
        if ok {
            self.inspected = Some(attacker);
        }
        ok
    }

    /// `replace(kind, index)`: a number just after a card was placed: the same placement, in the zone meant instead, undone
    /// and done again, so the log keeps one entry.
    pub fn replace(&mut self, app: &App, kind: ZoneKind, index: i32) -> bool {
        if self.replay.is_some() || self.networked() || self.spectating() {
            return false;
        }
        let Some(p) = self.placed.filter(|p| self.now() < p.until) else { return false };
        let Some(g) = &self.game else { return false };
        let Some(last) = g.cursor.checked_sub(1).and_then(|k| g.entries.get(k)) else { return false };
        let group: Vec<&DuelAction> = g.entries.iter().filter(|e| e.group == last.group).map(|e| &e.action).collect();
        let places =
            |a: &DuelAction| matches!(a, DuelAction::Move(m) if m.uid == p.uid && matches!(m.to, Place::Zone(_)));
        // Only the placement itself.
        if last.by.as_ref().is_some_and(Provenance::by_ai) || !group.iter().any(|a| places(a)) {
            return false;
        }
        let card = g.state.card(p.uid).filter(|_| kind == ZoneKind::Field);
        if let Some(why) = card.and_then(|card| verbs::field_zone(Some(&**card), &self.pool(app))) {
            self.refuse(why);
            return false;
        }
        let zone = Place::zone(p.seat, kind, index);
        let moved: Vec<DuelAction> = group
            .into_iter()
            .map(|a| match a {
                DuelAction::Move(m) if places(a) => DuelAction::Move(action::Move { to: zone, ..m.clone() }),
                other => other.clone(),
            })
            .collect();
        let again = g.undo().and_then(|undone| undone.act(&moved, last.seat, self.now(), false, last.by.as_ref(), &[]));
        let acted = match again {
            Ok(acted) => acted,
            Err(thrown) => {
                self.refuse(thrown.what);
                return false;
            }
        };
        if let Some(why) = acted.problem {
            self.refuse(why);
            return false;
        }
        self.changed(acted.game);
        self.placed = Some(Placed { kind: monster(kind), until: self.now() + PLACED_MS, ..p });
        self.save();
        true
    }

    /// `say(text)`: a word across the table.
    pub fn say(&mut self, app: &App, text: &str) {
        let text = kotlin::trim(text);
        if text.is_empty() {
            return;
        }
        let chat = action::Chat { seat: self.bottom, text: text.to_string() };
        if self.do_one(app, DuelAction::Chat(chat)) {
            self.chat = String::new();
        }
    }

    /// `undo()`: the last move taken back; talk stays. While the Shortcut window asks, one choice back, as Esc.
    pub fn undo(&mut self, app: &App) {
        if self.choosing().is_some() {
            return self.choice_back(app);
        }
        if self.spectating() {
            return self.refuse(ON_THE_TABLE);
        }
        if self.replay.is_some() {
            return self.step(ReplayUnit::Group, false);
        }
        // Over the network the last move is the other player's to give back.
        if self.networked() {
            return self.ask_to_take_back(app);
        }
        if self.undoes_the_wait() {
            return;
        }
        let Some(was) = self.game.clone().filter(DuelGame::can_undo) else { return };
        self.auto_turn = None;
        let g = &was;
        let next = match g.undo_move() {
            Ok(next) => next,
            Err(thrown) => return self.refuse(thrown.what),
        };
        // Talk moved to before the move taken back: lines picked by number would now be other lines.
        if next.entries != g.entries {
            self.log_pick = Vec::new();
            self.insert_after = None;
        }
        self.changed(next);
        self.reads_from(&was);
        self.placed = None;
        self.problem = None;
        self.attacking = None;
        self.follow_uses();
        self.table_put_back(app);
        self.save();
    }

    /// `redo()`.
    pub fn redo(&mut self, app: &App) {
        if self.spectating() {
            return;
        }
        if self.replay.is_some() {
            return self.step(ReplayUnit::Group, true);
        }
        if self.networked() {
            return;
        }
        if self.waits_on_ai() {
            return self.refuse("Ai is answering your move \u{2014} Don't wait first.");
        }
        let Some(g) = &self.game else { return };
        if !g.can_redo() {
            return;
        }
        match g.redo_move() {
            Ok(next) => self.changed(next),
            Err(thrown) => return self.refuse(thrown.what),
        }
        self.placed = None;
        self.attacking = None;
        self.follow_uses();
        self.table_put_back(app);
        self.save();
    }

    /// Whether the other seat is the person's to sit at too: a duel of two seats at this screen, neither of them Ai's.
    pub fn sits_at_either(&self, app: &App) -> bool {
        let two = self.game.as_ref().is_some_and(|g| !g.state.solo);
        two && !self.networked() && !self.looks_on() && self.ai_engaged(app).is_none()
    }

    /// `swap()`: sit at the other seat.
    pub fn swap(&mut self, app: &App) {
        if self.between_two() || self.spectating() || self.game.as_ref().is_none_or(|g| g.state.solo) {
            return;
        }
        if self.ai_engaged(app).is_some_and(|its| its != self.bottom) {
            self.refuse("Ai plays the other seat: sitting there would show you its hand.");
            return;
        }
        self.attacking = None;
        // What the box shows, an answer about a hand or a line typed, was the other seat's.
        self.close_spotlight();
        self.bottom = 1 - self.bottom;
        self.strip = None;
        self.cover(app);
    }

    /// The duel in `game` dealt against the app, by its id. What is so in it alone never goes into the settings, where two people
    /// at one screen would find it after.
    fn against_the_app(game: Option<&DuelGame>) -> Option<&str> {
        let header = &game.filter(|g| !g.state.solo)?.header;
        (header.seats.get(1)?.name == THE_APP).then_some(header.id.as_str())
    }

    /// Whose hands this screen shows: against the app the person's own, until they open both for that duel; else as they chose.
    pub(super) fn hands<'a>(&self, app: &'a App) -> &'a str {
        match Self::against_the_app(self.shown()).filter(|_| !self.networked()) {
            Some(duel) if self.its.open.as_deref() == Some(duel) => KNOW_ALL,
            Some(_) => KNOW_SEAT,
            None => &app.settings().duel.knowledge,
        }
    }

    /// Both hands shown, or only this seat's: for this duel alone where it is against the app.
    pub(super) fn turn_hands(&mut self, app: &mut App) {
        let shut = self.hands(app) == KNOW_ALL;
        if let Some(duel) = Self::against_the_app(self.shown()).filter(|_| !self.networked()) {
            self.its.open = (!shut).then(|| duel.to_string());
        } else {
            let to = if shut { KNOW_SEAT } else { KNOW_ALL };
            app.update_settings(|s| s.duel.knowledge = to.into());
        }
    }

    /// What whoever plays the other seat may know: the app its own hand alone, unless the person lets it see more in that duel;
    /// else as they chose for Ai.
    pub fn ai_knows<'a>(&'a self, app: &'a App) -> &'a str {
        match Self::against_the_app(self.game.as_ref()) {
            Some(duel) => match &self.its.knows {
                Some((of, knows)) if of == duel => knows,
                _ => brief::SELF,
            },
            None => &app.settings().duel.ai_knowledge,
        }
    }

    /// It may know `what` from now on: in this duel alone where it is against the app.
    pub(super) fn lets_ai_know(&mut self, app: &mut App, what: &str) {
        if let Some(duel) = Self::against_the_app(self.game.as_ref()) {
            self.its.knows = Some((duel.to_string(), what.to_string()));
        } else {
            app.update_settings(|s| s.duel.ai_knowledge = what.into());
        }
    }

    /// Whether one screen shows this table through one seat's eyes at a time, for two people who take turns at it.
    pub fn takes_turns(&self, app: &App) -> bool {
        let alone =
            !self.between_two() && !self.spectating() && self.replay.is_none() && self.ai_engaged(app).is_none();
        alone && self.hands(app) == KNOW_SEAT && self.game.as_ref().is_some_and(|g| !g.state.solo)
    }

    /// The table just turned covered until its next player takes the cover off, and what the last one had open put away.
    fn cover(&mut self, app: &App) {
        if !self.shares_the_screen(app) {
            return;
        }
        self.covered = true;
        app.says(&super::around::cover_words(self, app.builder.form.touch()).join(" "));
        self.drawer = None;
        self.hovered = None;
        self.inspected = None;
        self.picked = None;
        self.lp_pad = None;
        self.chain_menu = None;
        self.log_pick = Vec::new();
        self.clear_selection();
        self.show_verbs(false);
    }

    /// `openPile(seat, kind)`: a pile laid open, or shut when it was.
    pub fn open_pile(&mut self, seat: i32, kind: PileKind) {
        if self.strip == Some((seat, kind)) {
            self.close_strip();
        } else {
            self.strip = Some((seat, kind));
            self.strip_row = 0;
        }
    }

    /// `closeStrip()`: a Deck looked through leaves "Shuffle Deck" standing by it for a few seconds.
    pub fn close_strip(&mut self) {
        let Some((seat, kind)) = self.strip.take() else { return };
        self.pile_shut();
        if kind == PileKind::Deck {
            self.offer_shuffle = Some((seat, self.now() + SHUFFLE_OFFER_MS));
        }
    }

    /// What a moment that has passed leaves. Whether anything drawn went.
    pub fn moments(&mut self, app: &App) -> bool {
        let now = self.now();
        let mut went = false;
        if self.offer_shuffle.is_some_and(|(_, until)| until <= now) {
            self.offer_shuffle = None;
            went = true;
        }
        if self.placed.is_some_and(|p| p.until <= now) {
            self.placed = None;
            went = true;
        }
        let had = self.own_match.is_some();
        self.follow_the_match(app);
        went |= had != self.own_match.is_some();
        let pings = self.pings().len();
        went |= pings < self.pinged;
        self.pinged = pings;
        went |= self.keep_look(app) | self.looks_in_the_deck(app);
        went |= self.pass_by_itself(app) | self.minute_turned();
        went |= self.says_it_is_on_its_way();
        went |= self.play_on(app);
        went |= self.hear_the_voice(app);
        self.read_their_moves(app);
        went |= self.hear_the_search(app) | self.roll_for_the_search(app);
        went | self.replay_tick(now) | self.hear_the_solver() | self.hear_the_review() | self.hear_the_library()
    }

    /// When something that stands only for a moment goes next, on the wall's clock.
    pub fn next_moment(&self, app: &App) -> Option<i64> {
        let next = [
            self.offer_shuffle.map(|(_, until)| until),
            self.placed.map(|p| p.until),
            self.replay_due(),
            self.step_due(),
            self.voice_due(),
            self.aloud_due(app),
        ];
        next.into_iter()
            .flatten()
            .chain(self.passes_at(app))
            .chain(self.slow_at())
            .chain(self.minute_turns())
            .chain(self.rolls_at())
            .chain(self.pings().into_iter().map(|(_, until)| until))
            .min()
    }

    /// A deck shuffled.
    pub fn shuffle(&mut self, app: &App, seat: i32) {
        self.act(app, &[DuelAction::Shuffle(action::Shuffle { seat, pile: PileKind::Deck, salt: 0 })], Some(seat));
    }

    /// What the attack declared last comes to, by the numbers on the cards, for this seat to press: all of it at a table of one's own,
    /// and at a room's what is this player's part.
    pub(super) fn battle_owed(&self, app: &App) -> Option<BattleOutcome> {
        if self.replay.is_some() || self.battle_let_go == Some(self.turn()) {
            return None;
        }
        if self.in_room() {
            let battle = self.net.battle.as_ref().filter(|_| !self.watching())?;
            return battle.part(self.state()?, self.my_seat());
        }
        DuelBattle::pending(self.in_play()?, &self.pool(app))
    }

    /// Settled by hand instead: it is not offered again.
    pub(super) fn lets_the_battle_go(&mut self) {
        self.net.battle = None;
        self.battle_let_go = Some(self.turn());
    }

    /// What an attack declared does, by the numbers on the cards, once its player applies it.
    pub fn apply_battle(&mut self, app: &App) {
        let (Some(outcome), Some(state)) = (self.battle_owed(app), self.state()) else { return };
        let actions = DuelBattle::actions(state, &outcome);
        self.act(app, &actions, Some(self.bottom));
    }

    /// The rows of a long open pile turned by so many, from the first in view.
    pub fn turn_rows(&mut self, by: i32) {
        let grid = self.strip.and_then(|(seat, kind)| {
            let n = self.state()?.seat(seat).ok()?.pile(kind).len();
            Some(duel_frames::strip_grid(n, self.layout.borrow().as_ref()?))
        });
        if let Some(grid) = grid {
            let last = (grid.rows - grid.visible_rows).max(0);
            self.strip_row = (self.strip_row.clamp(0, last) + by).clamp(0, last);
        }
    }

    /// The pings still on the table, each with when it goes: of the last dozen moves, those not three seconds old.
    pub fn pings(&self) -> Vec<(Ping, i64)> {
        let Some(g) = self.shown() else { return Vec::new() };
        let (played, now) = (g.played(), self.now());
        let last = played.len().saturating_sub(PINGS);
        let pinged = played[last..].iter().filter_map(|e| match &e.action {
            DuelAction::Ping(p) if now - e.at < PING_MS => Some((p.clone(), e.at + PING_MS)),
            _ => None,
        });
        pinged.collect()
    }

    /// The duel in play written to its file, away from the window ([`Saves`]). One this version could not read is never written
    /// over.
    pub(super) fn save(&mut self) {
        let Some(g) = &self.game else { return };
        if self.unread.contains(&CURRENT) {
            return;
        }
        self.saves.keep(&self.store, g, self.origin.as_ref());
        self.hear_the_saves();
    }

    /// That it could not be kept is so no more, once it was.
    pub(super) fn was_kept(&self, app: &mut App) {
        if !self.saves.owed() {
            app.notes.no_more(NOT_KEPT);
        }
    }

    /// Why the duel in play could not be kept, said once.
    pub(super) fn hear_the_saves(&mut self) {
        if let Some(why) = self.saves.refused() {
            self.unsaid.push(format!("{NOT_KEPT}{why}. It will be tried again."));
        }
    }

    /// The app is closing, or its files are about to be written by something else: the duel's last move is in its file before
    /// this returns, one that was refused tried once more, or five seconds have gone. Whether it is there.
    pub fn close(&mut self) -> bool {
        let edits = self.writes_the_rest();
        if !self.saves.settle(LONGEST) {
            return false;
        }
        if self.saves.owed() {
            self.save();
            self.saves.settle(LONGEST);
        }
        edits && !self.saves.owed()
    }

    /// Whether the duel's last move is in its file, waited for a moment.
    pub(super) fn is_kept(&self) -> bool {
        !self.unread.contains(&CURRENT) && self.saves.settle(A_MOMENT) && !self.saves.owed()
    }

    /// Whether the disk refused the duel as it stands.
    pub fn is_owed(&self) -> bool {
        self.saves.owed()
    }

    /// Whether a move of the duel's, or an edit of a kept replay, is not in its file yet.
    pub fn unsaved(&self) -> bool {
        !self.unwritten.is_empty() || self.saves.owed() || !self.saves.settle(std::time::Duration::ZERO)
    }

    /// `keepRuling(code, card, text)`: a ruling agreed at the table.
    ///
    /// None where the rulings kept cannot be read: nothing is written over them.
    ///
    /// # Errors
    ///
    /// Why it was not kept, to be said: it is not on the table either.
    pub fn keep_ruling(&mut self, code: Option<i32>, card: Option<String>, text: &str) -> Result<HouseRuling, String> {
        let at = self.now();
        let mut ruling = HouseRuling { id: String::new(), text: text.to_string(), code, card, at };
        self.change_rulings(|book| {
            let taken = |id: &str| book.rulings.iter().any(|r| r.id == id);
            ruling.id = free_id::at(at, taken, |at| format!("r{at}"));
            book.add(ruling.clone())
        })?;
        Ok(ruling)
    }

    /// Why the house rulings on the table may not be all there are: their file is there and does not read.
    pub(crate) fn rulings_held(&self) -> Option<&'static str> {
        self.unread.contains(&house_rulings::PATH).then_some(HELD)
    }

    /// `forgetRuling(id)`.
    pub fn forget_ruling(&mut self, id: &str) -> bool {
        if !self.rulings.rulings.iter().any(|r| r.id == id) {
            return false;
        }
        let kept = self.change_rulings(|rulings| rulings.remove(id));
        kept.map_err(|why| self.unsaid.push(why)).is_ok()
    }

    /// The last thing that could not be done and is still to be said, for whoever asked for it to say as well.
    pub(crate) fn last_unsaid(&self) -> Option<&str> {
        self.unsaid.last().map(String::as_str)
    }

    /// `DuelRulings.change(to)`: made to what the file holds now, and to nothing where it is there and cannot be read (B430).
    /// One that could not be written is not on the table either.
    fn change_rulings(&mut self, to: impl FnOnce(&HouseRulingBook) -> HouseRulingBook) -> Result<(), String> {
        let held = match self.store.read(house_rulings::PATH, HouseRulingBook::read) {
            Kept::Read(book) => book,
            // Nothing of theirs is kept yet, or nothing here is: what is on the table is all there is.
            Kept::None => self.rulings.clone(),
            Kept::Unread => return Err(HELD.into()),
        };
        self.unread.retain(|file| *file != house_rulings::PATH);
        let changed = to(&held);
        self.store.write(house_rulings::PATH, &changed.encode()).map_err(|_| REFUSED.to_string())?;
        self.rulings = changed;
        Ok(())
    }

    /// `text` kept in `file`, never over one this version could not read; said where it could not be.
    pub(super) fn keep(&mut self, file: &'static str, text: &str, what: &str) {
        if self.unread.contains(&file) {
            return;
        }
        if let Err(why) = self.store.write(file, text) {
            self.unsaid.push(format!("{what} could not be kept: {why}"));
        }
    }

    /// `tally(viewer)`: this turn's counts and locks, as `viewer` may read them.
    pub fn tally(&self, app: &App, viewer: Option<i32>) -> Option<Rc<Tally>> {
        let g = self.shown()?;
        let turn = self.turn.get();
        if let Some((of, whose, tally)) = &*self.tally.borrow()
            && *of == turn
            && *whose == viewer
        {
            return Some(tally.clone());
        }
        // A guest has no log of its own: the locks it was sent, and nothing counted.
        let tally = if self.net.guest() && self.replay.is_none() {
            let (none, never) = (vec![0, 0], vec![kotlinx::Map::default(), kotlinx::Map::default()]);
            let locks = g.state.locks.to_vec();
            Tally { turn: g.state.turn, normal: none.clone(), special: none, activations: never, locks }
        } else {
            DuelTally::of(g, &self.pool(app), viewer).ok()?
        };
        let tally = Rc::new(tally);
        *self.tally.borrow_mut() = Some((turn, viewer, tally.clone()));
        Some(tally)
    }

    /// `goPhase(phase, end)`: the phase moved on, or the turn ended, by the turn player; over the network the player whose
    /// turn it is not asks instead.
    pub fn go_phase(&mut self, app: &App, phase: Option<DuelPhase>, end: bool) -> bool {
        let Some((active, solo)) = self.state().map(|s| (s.active, s.solo)) else { return false };
        let seat = if self.networked() { self.my_seat() } else { active };
        if !solo && seat != active {
            return self.act(app, &[DuelAction::Propose(action::Propose { seat, phase, end })], Some(seat));
        }
        if let Some(why) = self.not_theirs_to_end(app) {
            self.refuse(why);
            return false;
        }
        match phase {
            _ if end => self.act(app, &[DuelAction::EndTurn], Some(seat)),
            Some(phase) => self.act(app, &[DuelAction::Phase(action::Phase { phase })], Some(seat)),
            None => false,
        }
    }

    /// `answerProposal(yes)`: the turn player's answer to an ask.
    pub fn answer_proposal(&mut self, app: &App, yes: bool) -> bool {
        let Some(s) = self.state() else { return false };
        let Some(p) = s.proposal.clone() else { return false };
        let (seat, phase) = (if self.networked() { self.my_seat() } else { s.active }, s.phase);
        let action = if !yes {
            DuelAction::Decline(action::Decline { seat })
        } else if p.end {
            DuelAction::EndTurn
        } else {
            DuelAction::Phase(action::Phase { phase: p.phase.unwrap_or(phase) })
        };
        self.act(app, &[action], Some(seat))
    }

    /// `resolveChain(keep)`: the newest link: a Normal Spell or Trap goes to the GY with it, unless `keep`.
    pub fn resolve_chain(&mut self, app: &App, keep: bool) -> bool {
        let Some(s) = self.state().cloned() else { return false };
        if s.chain.is_empty() {
            return false;
        }
        let actions = verbs::resolve(&s, &self.pool(app), keep);
        self.act(app, &actions, Some(self.bottom))
    }

    /// `pickLine(i)`: a line of the log picked or let go; two at most, for a span.
    pub fn pick_line(&mut self, i: i32) {
        if self.log_pick.contains(&i) {
            self.log_pick.retain(|p| *p != i);
        } else {
            self.log_pick.push(i);
            if self.log_pick.len() > 2 {
                self.log_pick.remove(0);
            }
        }
        if self.log_pick.len() != 1 {
            self.insert_after = None;
        }
    }

    /// `viewers(prefs)`: whose eyes the table is drawn through: both seats', or the bottom seat's alone.
    pub fn viewers(&self, app: &App) -> Vec<i32> {
        if self.watching() {
            room::SIGHTS[self.watch_sight()].1.to_vec()
        } else if self.spectating() {
            // Whoever watches a match sees both hands; neither session is ever handed that view.
            vec![0, 1]
        } else if self.between_two() {
            // Each player sees with their own seat's eyes, whatever this screen's setting is.
            vec![self.my_seat()]
        } else if self.state().is_some_and(|s| s.solo) {
            vec![0]
        } else if self.hands(app) == KNOW_SEAT {
            vec![self.bottom]
        } else {
            vec![0, 1]
        }
    }

    /// The same as the focus and a hidden hand's order read them (`Duels.eyes`).
    pub fn eyes<'a>(&self, viewers: &'a [i32]) -> Eyes<'a> {
        Eyes { viewers, secret: self.secret(), viewer: Some(self.bottom) }
    }

    /// Whether the table's eyes see a card.
    pub fn sees(&self, app: &App, uid: i32) -> bool {
        use neue_core::duel::view::DuelSight;
        let viewers = self.viewers(app);
        self.state().is_some_and(|s| viewers.iter().any(|v| DuelSight::sees(s, uid, Some(*v))))
    }

    /// Whether the person is shown a card's face now ([`DuelSeats::shown`]): what a verb, a menu and a carried card's words go
    /// by.
    pub fn shows(&self, app: &App, uid: i32) -> bool {
        self.state().is_none_or(|s| DuelSeats::shown(s, uid, &self.viewers(app), self.strip))
    }

    /// Whether a card's default is read as it is: a card shown, or one of their own Deck, whose default is by its place.
    pub fn reads(&self, app: &App, uid: i32) -> bool {
        self.shows(app, uid) || self.own_deck(app, uid)
    }

    /// Whether the card lies in their own Deck ([`DuelSeats::own_deck`]).
    pub fn own_deck(&self, app: &App, uid: i32) -> bool {
        self.state().is_some_and(|s| DuelSeats::own_deck(s, uid, &self.viewers(app)))
    }
}

/// An Extra Monster Zone's kind as the numbers count it.
fn monster(kind: ZoneKind) -> ZoneKind {
    if kind == ZoneKind::Emz { ZoneKind::Monster } else { kind }
}
