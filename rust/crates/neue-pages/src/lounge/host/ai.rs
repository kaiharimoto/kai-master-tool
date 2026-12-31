//! Ai at the Lounge's tables (`LoungeHost.kt`'s part of L5, `docs/LOUNGE.md`): it plays its seats of a room's duel while it is
//! owed a move, one cue after another until a person's turn, and answers what is asked of it in the room's log.
//!
//! - **Only where the person lets it.** A room whose switch is off asks no model; turned off, whatever its Ai was doing ends.
//! - **The day's tokens are held here**, for every room together, before each cue and each answer. What a session spends is
//!   counted a request at a time, however it ends.
//! - **Nothing of a session reaches another but the table.** A seat is told its own view, by the core; the room's conversation
//!   sees what is face-up; a private one sees what its asker's seat sees, for as long as they sit there, and its words are sent
//!   to them alone. What went wrong is told a room in words of ours, and to the person at this computer in full.
//!
//! The models are waited for on threads of their own ([`super::super::speaker`]); the table is moved here, a call at a time,
//! and while one is made a person's move waits, so neither is lost.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::tool_spec;
use neue_core::duel::action::{DuelAction, Note};
use neue_core::duel::log::DuelGame;
use neue_core::duel::lounge::ai_spend::AiSpend;
use neue_core::duel::lounge::lounge_rules::{LoungeAsk, SeatAi};
use neue_core::duel::lounge::lounge_wire::{AiSeat, AskAi, LoungeWire, Talk, TalkEntry};
use neue_core::duel::lounge::room_ai::{self, Cued, Next, RoomAiMemo};
use neue_core::duel::lounge::room_table::{PUBLIC, RoomTable};
use neue_core::duel::lounge::rooms::Room;
use neue_core::duel::lounge::{lounge_decks, lounge_talk};
use neue_core::duel::matches::ai_match::{CueResult, Cut};
use neue_core::duel::matches::match_prompt;
use neue_core::duel::matches::match_table::{MatchTable, Reaches};
use neue_core::duel::net::duel_wire;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::record::duel_results;
use neue_core::duel::search::seat_door::CueKind;
use neue_core::{kotlin, kotlinx};

use super::{Around, LoungeHost, refused};
use crate::lounge::speaker::{Meter, SeatOf, Speaker, Tells, answered, no_more};
use crate::work::Came;

/// `ai-spend.json`: what the day has spent.
const SPEND: &str = "ai-spend.json";

/// Whose conversation of a room's: everyone's, or one member's own.
type Whose = (String, Option<String>);

/// What the rooms have of Ai.
#[derive(Default)]
pub(super) struct RoomsAi {
    /// What the file says is spent; none while it is there and cannot be read, when nothing more is spent either.
    spend: Option<AiSpend>,
    meter: Arc<Meter>,
    tables: BTreeMap<String, Playing>,
    /// Why Ai stopped at a room, said once in its log.
    stopped: BTreeMap<String, String>,
    talks: BTreeMap<String, VecDeque<TalkEntry>>,
    talkers: BTreeMap<Whose, Talking>,
    cues: i32,
}

/// Ai at one room's table: its thread, its seats' sessions, and what is under way.
struct Playing {
    speaker: Speaker,
    /// The seats whose sessions have sat down, and each one's own deck's playbook.
    sat: [bool; 2],
    books: [Option<Playbook>; 2],
    memo: RoomAiMemo,
    /// The thread was asked for something and has not said it is done.
    busy: bool,
    cue: Option<Cue>,
}

/// A cue under way.
struct Cue {
    table: MatchTable,
    seat: i32,
    kind: CueKind,
    /// The table as it was cued at.
    start: DuelGame,
    /// Each table the call under way has made, in order.
    made: Rc<RefCell<VecDeque<DuelGame>>>,
    call: Option<(u64, Result<ToolResult, String>)>,
}

/// One conversation, and the answer under way.
struct Talking {
    speaker: Speaker,
    answering: bool,
    writing: String,
    /// The seat whose eyes it answers with, or [`PUBLIC`], and the duel they are of.
    sight: i32,
    duel: Option<String>,
}

fn by_the_table() -> Provenance {
    Provenance { by: Provenance::TABLE.into(), ..Provenance::default() }
}

/// The day's spending, and whether more may be spent.
impl LoungeHost {
    /// Why Ai is at no table.
    fn ai_off(&self) -> String {
        format!("Ai is off on {}'s computer", self.lounge.host())
    }

    /// Why Ai sits or answers nowhere in a room.
    fn not_in(&self) -> String {
        format!("Ai is not on in this room: {} turns it on", self.lounge.host())
    }

    /// `AiSpend`, as it is kept. One this version cannot make anything of counts as all of today's, and tomorrow starts at
    /// nothing (`NeueLoungeAi.allSpent`).
    fn spend(&mut self, today: &str) -> Option<&AiSpend> {
        if self.ai.spend.is_none() {
            let kept = self.files.to_change(SPEND, 1, |text| {
                let read = kotlinx::decode::<AiSpend>(text, &duel_wire::JSON).ok();
                Some(read.ok_or(()))
            });
            self.ai.spend = match kept {
                Ok(None) => Some(AiSpend::default()),
                Ok(Some(Ok(spend))) => Some(spend),
                Ok(Some(Err(()))) => {
                    let all = AiSpend { day: today.into(), tokens: i64::MAX / 2 };
                    self.keep_spend(&all);
                    Some(all)
                }
                Err(_) => None,
            };
        }
        self.ai.spend.as_ref()
    }

    fn keep_spend(&self, spend: &AiSpend) {
        if let Ok(text) = kotlinx::encode(spend, &duel_wire::JSON) {
            // Kept here all the same: the day's cap holds while the app is open.
            let _ = self.files.write(SPEND, &text);
        }
    }

    /// `spent(tokens)`: what the sessions have spent since this was last asked, written down against today.
    fn book(&mut self, around: &Around<'_>) {
        let Some(players) = &around.ai else { return };
        let tokens = self.ai.meter.take();
        if tokens <= 0 {
            return;
        }
        let today = players.today(around.now);
        match self.spend(&today).map(|spend| spend.add(&today, tokens)) {
            Some(spend) => {
                self.keep_spend(&spend);
                self.ai.spend = Some(spend);
            }
            None => self.ai.meter.put_back(tokens),
        }
    }

    /// `unavailable()`: why Ai cannot play or answer now; none when it can.
    pub(super) fn ai_unavailable(&mut self, around: &Around<'_>) -> Option<String> {
        let Some(players) = &around.ai else { return Some(self.ai_off()) };
        if let Some(why) = players.why_not() {
            return Some(why);
        }
        self.book(around);
        let (today, cap) = (players.today(around.now), players.cap());
        // What is asked now counts by its size until it is over.
        let open = self.ai.meter.open();
        let Some(spend) = self.spend(&today).map(|spend| spend.add(&today, open)) else {
            return Some("what Ai has spent here today cannot be read just now; try again in a moment".into());
        };
        spend
            .spent(&today, cap)
            .then(|| format!("today's Ai budget is spent ({}k tokens); it comes back tomorrow", cap / 1000))
    }
}

/// Ai at the rooms' tables.
impl LoungeHost {
    /// `seatAi(s, me, w)`: Ai sat down with one of a member's decks, or stood up.
    pub(super) fn seat_ai(&mut self, session: u64, me: &str, w: &AiSeat, around: &Around<'_>) {
        let ask = if w.on {
            match self.ai_sits(me, w, around) {
                Ok(ask) => ask,
                Err(why) => return self.send(session, refused(why)),
            }
        } else {
            SeatAi { by: me.into(), seat: w.seat, ..SeatAi::default() }
        };
        if !self.act(session, &LoungeAsk::SeatAi(ask)) {
            return;
        }
        let room = self.lounge.member(me).and_then(|m| self.lounge.room(m.room.as_deref()));
        if let Some(room) = room.filter(|room| room.can_start()).map(|room| room.id.clone()) {
            self.start(&room, around);
        }
    }

    fn ai_sits(&mut self, me: &str, w: &AiSeat, around: &Around<'_>) -> Result<SeatAi, String> {
        if let Some(why) = self.ai_unavailable(around) {
            return Err(why);
        }
        let room = self.lounge.member(me).and_then(|m| self.lounge.room(m.room.as_deref()));
        if !room.is_some_and(|room| room.ai) {
            return Err(self.not_in());
        }
        let id = w.deck.clone().ok_or("Choose the deck Ai plays")?;
        let kept = self.read_deck(me, &id).ok_or("That deck is gone")?;
        let deck = lounge_decks::read(&kept.text).filter(|deck| !deck.main.is_empty());
        let deck = deck.ok_or("Bring a deck with a Main Deck")?;
        if let Some(why) = lounge_decks::too_large(&deck).or_else(|| self.not_legal_here(me, &deck, around)) {
            return Err(why);
        }
        Ok(SeatAi { by: me.into(), seat: w.seat, on: true, deck: Some(id), deck_name: kept.name })
    }

    /// `driveAi`: Ai plays its seats wherever one is owed a move; a room it is let into no more has none of it.
    pub(super) fn drive_ai(&mut self, around: &Around<'_>) {
        let here = |room: &Room| around.ai.is_some() && room.ai;
        let off: Vec<Room> = self.lounge.rooms.iter().filter(|r| !here(r)).cloned().collect();
        for room in off {
            self.ai.tables.remove(&room.id);
            self.hush(&room.id, around);
            // Whoever sits across is told why nothing more comes of it, while there is a duel to go on with.
            let goes_on = |t: &RoomTable| duel_results::ending(&t.game.state).is_none();
            let waits = room.ai && room.playing && room.seats.iter().any(|s| s.ai);
            if waits && self.tables.get(&room.id).is_some_and(goes_on) {
                self.ai_stops(&room.id, format!("Ai stops here: {}", self.ai_off()), around);
            }
        }
        let plays = |r: &&Room| here(r) && r.playing && r.seats.iter().any(|s| s.ai);
        // One that stands again after a crash has nobody at it yet, and nothing is spent on that.
        let rooms = self.lounge.rooms.iter().filter(plays).filter(|r| !self.nobody_back(&r.id));
        let rooms: Vec<Room> = rooms.cloned().collect();
        for room in rooms {
            if self.ai.tables.get(&room.id).is_none_or(|playing| !playing.busy) {
                self.ai_moves(&room, around);
            }
        }
    }

    /// `aiLoop`, one step of it: what Ai's seats are owed at a room now, begun.
    fn ai_moves(&mut self, room: &Room, around: &Around<'_>) {
        let (Some(players), Some(table)) = (&around.ai, self.tables.get(&room.id)) else { return };
        let seats: Vec<i32> = (0..).zip(&room.seats).filter(|(_, seat)| seat.ai).map(|(i, _)| i).collect();
        let memo = self.ai.tables.get(&room.id).map(|playing| playing.memo.clone()).unwrap_or_default();
        match room_ai::next(&table.game, &seats, &memo, &players.rules) {
            Ok(Next::Wait | Next::Over { .. }) => {}
            Ok(Next::Table(does)) => {
                let begun = self.ai_table(&room.id, &does, around) && self.ai_at(&room.id, around);
                if let Some(playing) = self.ai.tables.get_mut(&room.id).filter(|_| begun) {
                    playing.busy = true;
                    playing.speaker.rest(players.rules.pace_ms);
                }
            }
            Ok(Next::Cue { seat, kind }) => {
                if let Some(why) = self.ai_unavailable(around) {
                    return self.ai_stops(&room.id, format!("{} stops here: {why}", players.name()), around);
                }
                if let Err(why) = self.ai_cue(room, seat, kind, around) {
                    self.ai_cannot(&room.id, &why, around);
                }
            }
            Err(_) => self.ai_stops(&room.id, "Ai stopped: the table could not go on.".into(), around),
        }
    }

    /// Whether a room's thread is there, begun when it was not.
    fn ai_at(&mut self, room: &str, around: &Around<'_>) -> bool {
        let Some(players) = &around.ai else { return false };
        if self.ai.tables.contains_key(room) {
            return true;
        }
        match Speaker::begin("Ai at a Lounge table", players.waker(), &players.rules, self.ai.meter.clone()) {
            Ok(speaker) => {
                let (sat, books, memo) = ([false; 2], [None, None], RoomAiMemo::default());
                self.ai.tables.insert(room.into(), Playing { speaker, sat, books, memo, busy: false, cue: None });
                true
            }
            Err(why) => {
                self.ai_cannot(room, &why, around);
                false
            }
        }
    }

    /// `aiTable`: the table's own move for Ai's seat (its dice, its draw, a turn ended or a pass made for it), its note first.
    fn ai_table(&mut self, room: &str, does: &room_ai::Does, around: &Around<'_>) -> bool {
        let Some(table) = self.tables.get(room) else { return false };
        let by = by_the_table();
        let mut game = table.game.clone();
        if let Some(text) = &does.note {
            let note = DuelAction::Note(Note { text: text.clone(), seat: None });
            if let Ok(said) = game.act(&[note], None, around.now, false, Some(&by), &[])
                && said.problem.is_none()
            {
                game = said.game;
            }
        }
        if !does.actions.is_empty() {
            let made = game.act(&does.actions, Some(does.seat), around.now, false, Some(&by), &[]);
            let Some(made) = made.ok().filter(|made| made.problem.is_none()) else {
                let name = around.ai.as_ref().map_or("Ai", |players| players.name());
                self.ai_stops(room, format!("The table could not move for {name}."), around);
                return false;
            };
            game = made.game;
        }
        self.table_is(room, game);
        true
    }

    fn table_is(&mut self, room: &str, game: DuelGame) {
        if let Some(table) = self.tables.get_mut(room) {
            table.game = game;
            self.dirty.insert(room.into());
        }
    }

    /// `aiCue`: a seat of Ai's cued with the table as it sees it, its session sat down first.
    fn ai_cue(&mut self, room: &Room, seat: i32, kind: CueKind, around: &Around<'_>) -> Result<(), String> {
        let (Some(players), Some(table)) = (&around.ai, self.tables.get(&room.id)) else { return Ok(()) };
        let start = table.game.clone();
        let windows = table.windows.clone();
        let at = usize::try_from(seat).map_err(|_| "There is no such seat")?;
        if !self.ai_at(&room.id, around) {
            return Ok(());
        }
        let there = self.ai.tables.get(&room.id).and_then(|playing| playing.sat.get(at).copied());
        if there == Some(false) {
            let across = room.seats.get(1 - at).and_then(|s| s.member.as_deref());
            let library = self.library_of(room, at);
            let dealt = start.header.seats.get(at).cloned();
            let named = dealt.as_ref().map(|s| s.name.clone());
            let ready = players.player(&SeatOf {
                seat,
                name: named.as_deref().unwrap_or_else(|| players.name()),
                deck: room.seats.get(at).map_or("", |s| s.deck_name.as_str()),
                dealt: &dealt.unwrap_or_default(),
                against: across.and_then(|m| self.lounge.member(m)).map(|m| m.nick.as_str()),
                library: library.as_deref(),
                strength: &room.ai_strength,
            })?;
            if let Some(playing) = self.ai.tables.get_mut(&room.id) {
                playing.sat[at] = true;
                playing.books[at].clone_from(&ready.playbook);
                playing.speaker.sits(at, ready);
            }
        }
        let Some(playing) = self.ai.tables.get_mut(&room.id) else { return Ok(()) };
        // What Ai studied of the deck at this seat, and only for this seat: never the other's.
        let book = playing.books.get(at).cloned().flatten();
        let now = around.now;
        let reaches = Reaches {
            card_text: players.texts(),
            now: Box::new(move || now),
            playbook: Box::new(move |of| book.clone().filter(|_| of == seat)),
            seat_windows: Some(Box::new(move |of| {
                let theirs = usize::try_from(of).ok().and_then(|i| windows.get(i));
                theirs.cloned().unwrap_or_else(|| duel_wire::ACTIVATIONS.into())
            })),
            ..Reaches::default()
        };
        let mut table = MatchTable::new(start.clone(), players.catalog(), players.rules.clone(), reaches);
        let made: Rc<RefCell<VecDeque<DuelGame>>> = Rc::default();
        let makes = made.clone();
        table.on_move = Box::new(move |game| makes.borrow_mut().push_back(game.clone()));
        table.begin_cue(seat, Some(kind));
        self.ai.cues = self.ai.cues.wrapping_add(1);
        let read = playing.memo.read.get(at).copied().flatten();
        let text = match_prompt::cue(&table, seat, kind, self.ai.cues, read, None).map_err(|t| t.what.to_string())?;
        playing.cue = Some(Cue { table, seat, kind, start, made, call: None });
        playing.busy = true;
        playing.speaker.cue(at, text);
        Ok(())
    }

    /// `libraryOf(room, seat)`: the person's own library deck Ai plays at a seat, when it is one.
    fn library_of(&self, room: &Room, seat: usize) -> Option<String> {
        let seat = room.seats.get(seat).filter(|s| s.ai)?;
        self.read_deck(seat.ai_deck_of.as_deref()?, seat.deck.as_deref()?)?.library
    }

    /// Whether Ai's move is being made on a room's table this moment: a call of its, not its thinking.
    pub(super) fn ai_moving(&self, room: &str) -> bool {
        self.ai.tables.get(room).and_then(|playing| playing.cue.as_ref()).is_some_and(|cue| cue.call.is_some())
    }

    /// A tool a seat calls: made on the table as it is now, for a person may have moved while Ai thought.
    fn ai_calls(&mut self, room: &str, number: u64, call: &ToolUse, around: &Around<'_>) {
        let Some(table) = self.tables.get(room) else { return };
        let Some(cue) = self.ai.tables.get_mut(room).and_then(|playing| playing.cue.as_mut()) else { return };
        let (game, windows, now) = (table.game.clone(), table.windows.clone(), around.now);
        cue.table.reaches.now = Box::new(move || now);
        cue.table.reaches.seat_windows = Some(Box::new(move |of| {
            let theirs = usize::try_from(of).ok().and_then(|i| windows.get(i));
            theirs.cloned().unwrap_or_else(|| duel_wire::ACTIVATIONS.into())
        }));
        cue.table.adopt(game);
        let said = cue.table.tool(cue.seat, &call.name, &call.input);
        cue.call = Some((number, answered(call, said)));
        self.ai_shows(room, number);
    }

    /// The next move of the call under way put on the table for everyone to see, or, when there is none, its answer given.
    fn ai_shows(&mut self, room: &str, number: u64) {
        let Some(playing) = self.ai.tables.get_mut(room) else { return };
        let Some(cue) = playing.cue.as_mut().filter(|cue| cue.call.as_ref().is_some_and(|(n, _)| *n == number)) else {
            return;
        };
        let next = cue.made.borrow_mut().pop_front();
        if let Some(game) = next {
            playing.speaker.shown(number);
            self.table_is(room, game);
        } else if let Some((number, answer)) = cue.call.take() {
            playing.speaker.answer(number, answer);
        }
    }

    /// A cue is over: what it came to, and what the table does for Ai's seat because of it.
    fn ai_cued(&mut self, room: &str, came: Result<CueResult, Cut>, around: &Around<'_>) {
        let (Some(players), Some(live)) = (&around.ai, self.tables.get(room).map(|t| t.game.clone())) else { return };
        let Some(playing) = self.ai.tables.get_mut(room) else { return };
        playing.busy = false;
        let Some(mut cue) = playing.cue.take() else { return };
        if no_more(came.as_ref().ok().and_then(|result| result.failed.as_deref())) {
            // No failure of the seat's: it sits down anew, on what the person has now, or is told to have stopped.
            if let Some(sat) = usize::try_from(cue.seat).ok().and_then(|at| playing.sat.get_mut(at)) {
                *sat = false;
            }
            return;
        }
        let result = match came {
            Ok(result) => result,
            Err(Cut::TimedOut) => {
                let failed = Some(format!("no answer in {} s", players.rules.cue_millis / 1000));
                CueResult { failed, ..CueResult::default() }
            }
            Err(Cut::Stopped) => return,
            Err(Cut::Threw(why)) => CueResult { failed: Some(why), ..CueResult::default() },
        };
        // Moves nobody was shown before its time ran out were never made.
        if !cue.made.borrow().is_empty() {
            cue.table.adopt(live.clone());
        }
        let cued = Cued {
            seat: cue.seat,
            kind: cue.kind,
            moves: cue.table.moves_since(cue.start.cursor, cue.seat),
            failed: result.failed,
            tokens: result.tokens,
        };
        let (memo, does) = room_ai::after(&cue.start, &live, &cued, &playing.memo, &players.rules);
        playing.memo = memo;
        if let Some(does) = does {
            self.ai_table(room, &does, around);
        }
    }

    /// A session that could not be begun: the room is told so, and the person at this computer why.
    fn ai_cannot(&mut self, room: &str, why: &str, around: &Around<'_>) {
        let words = "Ai stopped: its connection cannot be used now.";
        if self.ai.stopped.get(room).is_none_or(|said| said != words) {
            self.unsaid.push(format!("Ai could not play in the Lounge: {why}"));
        }
        self.ai_stops(room, words.into(), around);
    }

    /// `aiStop`: Ai stops at a room, saying why in its log once.
    fn ai_stops(&mut self, room: &str, why: String, around: &Around<'_>) {
        if self.ai.stopped.get(room) == Some(&why) {
            return;
        }
        if let Some(table) = self.tables.get(room) {
            let note = DuelAction::Note(Note { text: why.clone(), seat: None });
            let said = table.game.act(&[note], None, around.now, false, Some(&by_the_table()), &[]);
            if let Ok(said) = said
                && said.problem.is_none()
            {
                self.table_is(room, said.game);
            }
        }
        self.ai.stopped.insert(room.into(), why);
    }

    /// `stopAi`: Ai let go of at a room: its thread, its sessions, what it remembered.
    pub(super) fn stop_ai(&mut self, room: &str) {
        self.ai.tables.remove(room);
        self.ai.stopped.remove(room);
    }

    /// Every room's, as the Lounge closes: what was spent is written down.
    pub(super) fn close_ai(&mut self, around: &Around<'_>) {
        // Nobody waits for the requests under way, which are ended.
        self.ai.meter.put_back(self.ai.meter.open());
        self.book(around);
        let had = std::mem::take(&mut self.ai);
        self.ai = RoomsAi { spend: had.spend, ..RoomsAi::default() };
    }
}

/// What Ai's threads told, and the rooms' conversations with it.
impl LoungeHost {
    /// Whether any thread of Ai's is there to be heard.
    pub(crate) fn has_ai(&self) -> bool {
        !(self.ai.tables.is_empty() && self.ai.talkers.is_empty())
    }

    /// What Ai's threads have told since this was last asked, answered. Whether there was anything.
    pub fn hear_ai(&mut self, around: &Around<'_>) -> bool {
        let mut heard = false;
        let rooms: Vec<String> = self.ai.tables.keys().cloned().collect();
        let mut fell = Vec::new();
        for room in rooms {
            while let Some(came) = self.ai.tables.get(&room).and_then(|playing| playing.speaker.next()) {
                heard = true;
                match came {
                    Came::Found(Tells::Calls(number, call)) => self.ai_calls(&room, number, &call, around),
                    Came::Found(Tells::Shown(number)) => self.ai_shows(&room, number),
                    Came::Found(Tells::Said(_, came)) => self.ai_cued(&room, came, around),
                    Came::Found(Tells::Rested) => {
                        if let Some(playing) = self.ai.tables.get_mut(&room) {
                            playing.busy = false;
                        }
                    }
                    Came::Found(Tells::Words(_)) => {}
                    Came::Died(_) => {
                        self.ai_stops(&room, "Ai stopped: something went wrong.".into(), around);
                        fell.push(room.clone());
                        break;
                    }
                    Came::Over => {
                        fell.push(room.clone());
                        break;
                    }
                }
            }
        }
        // One that died is begun again by the next thing that happens in the Lounge, never by its own end.
        for room in &fell {
            if let Some(playing) = self.ai.tables.get_mut(room) {
                playing.busy = true;
            }
        }
        heard |= self.hear_the_talkers(around);
        if heard {
            self.book(around);
            self.push(around);
        }
        for room in fell {
            self.ai.tables.remove(&room);
        }
        heard
    }

    fn hear_the_talkers(&mut self, around: &Around<'_>) -> bool {
        let mut heard = false;
        let whose: Vec<Whose> = self.ai.talkers.keys().cloned().collect();
        for of in whose {
            while let Some(came) = self.ai.talkers.get(&of).and_then(|talking| talking.speaker.next()) {
                heard = true;
                match came {
                    Came::Found(Tells::Calls(number, call)) => {
                        let answer = self.talk_tool(&of, &call, around);
                        if let Some(talking) = self.ai.talkers.get(&of) {
                            talking.speaker.answer(number, answer);
                        }
                    }
                    Came::Found(Tells::Words(words)) => {
                        if let Some(talking) = self.ai.talkers.get_mut(&of) {
                            talking.writing = words;
                        }
                        self.send_talk(&of);
                    }
                    Came::Found(Tells::Said(reply, came)) => {
                        let failed = match came {
                            Ok(result) => result.failed,
                            Err(Cut::TimedOut) => Some("no answer in time".into()),
                            Err(Cut::Stopped) => Some("it was stopped".into()),
                            Err(Cut::Threw(why)) => Some(why),
                        };
                        // One whose time ran out answered nothing, whatever it had written by then.
                        let reply = reply.filter(|_| failed.as_deref() != Some("no answer in time"));
                        let reply = reply.map(|text| kotlin::trim(&text).to_string()).filter(|text| !text.is_empty());
                        let none = || format!("(No answer: {}.)", failed.as_deref().unwrap_or("it said nothing"));
                        self.ai_answers(&of, reply.unwrap_or_else(none), around);
                        // Whoever asks next is answered on what the person has now.
                        if no_more(failed.as_deref()) {
                            self.ai.talkers.remove(&of);
                        }
                    }
                    Came::Found(Tells::Shown(_) | Tells::Rested) => {}
                    Came::Died(_) => {
                        self.ai_answers(&of, "(No answer: something went wrong.)".into(), around);
                        self.ai.talkers.remove(&of);
                    }
                    Came::Over => drop(self.ai.talkers.remove(&of)),
                }
            }
        }
        heard
    }

    /// `askAi(s, me, w)`: something asked of Ai in a room's log: for everyone there, or for a player's own seat alone.
    pub(super) fn ask_ai(&mut self, session: u64, me: &str, w: &AskAi, around: &Around<'_>) {
        let Some(m) = self.lounge.member(me).cloned() else { return };
        let Some(room) = self.lounge.room(m.room.as_deref()).cloned() else {
            return self.send(session, refused("Go into a room first"));
        };
        if !room.ai {
            return self.send(session, refused(self.not_in()));
        }
        if let Some(why) = self.ai_unavailable(around) {
            return self.send(session, refused(why));
        }
        let Some(players) = &around.ai else { return };
        let units: Vec<u16> = kotlin::trim(&w.text).encode_utf16().take(lounge_talk::MAX_ASK).collect();
        let text = String::from_utf16_lossy(&units);
        if text.is_empty() {
            return;
        }
        // Alone only from a seat, whose eyes it is answered with; and never made the room's to hear.
        let seat = room.seated(me).filter(|_| w.private).and_then(|seat| i32::try_from(seat).ok());
        if w.private && seat.is_none() {
            return self.send(session, refused("Only a player at the table asks for themselves alone"));
        }
        let of: Whose = (room.id.clone(), seat.map(|_| me.to_string()));
        if self.ai.talkers.get(&of).is_some_and(|talking| talking.answering) {
            let why = format!("{} is answering: ask again in a moment", players.name());
            return self.send(session, refused(why));
        }
        let sight = seat.unwrap_or(PUBLIC);
        let entry = TalkEntry { at: around.now, who: m.nick.clone(), ai: false, text: text.clone(), to: of.1.clone() };
        self.add_talk(&room.id, entry);
        match self.ai_is_asked(&of, &room, &m.nick, &text, sight, around) {
            Ok(()) => self.send_talk(&of),
            Err(why) => {
                self.unsaid.push(format!("Ai could not answer in the Lounge: {why}"));
                self.ai_answers(&of, "(No answer: its connection cannot be used now.)".into(), around);
            }
        }
    }

    fn ai_is_asked(
        &mut self,
        of: &Whose,
        room: &Room,
        nick: &str,
        text: &str,
        sight: i32,
        around: &Around<'_>,
    ) -> Result<(), String> {
        let Some(players) = &around.ai else { return Err(self.ai_off()) };
        let game = self.tables.get(&room.id).map(|table| &table.game);
        let duel = game.map(|game| game.header.id.clone());
        let cue = lounge_talk::cue(nick, text, game, sight, around.catalog).map_err(|t| t.what.to_string())?;
        if !self.ai.talkers.contains_key(of) {
            let ready = players.talker(&room.name, of.1.as_ref().map(|_| nick), &room.ai_strength)?;
            let begun =
                Speaker::begin("Ai in a Lounge room's log", players.waker(), &players.rules, self.ai.meter.clone());
            let speaker = begun?;
            speaker.sits(0, ready);
            let talking = Talking { speaker, answering: false, writing: String::new(), sight, duel: None };
            self.ai.talkers.insert(of.clone(), talking);
        }
        if let Some(talking) = self.ai.talkers.get_mut(of) {
            (talking.answering, talking.sight, talking.duel) = (true, sight, duel);
            talking.speaker.cue(0, cue);
        }
        Ok(())
    }

    fn ai_answers(&mut self, of: &Whose, text: String, around: &Around<'_>) {
        if let Some(talking) = self.ai.talkers.get_mut(of) {
            (talking.answering, talking.writing) = (false, String::new());
        }
        let who = around.ai.as_ref().map_or("Ai", |players| players.name()).to_string();
        self.add_talk(&of.0, TalkEntry { at: around.now, who, ai: true, text, to: of.1.clone() });
        self.send_talk(of);
    }

    /// `talkTool`: the table as its reader may see it, and a card's printed text. Nothing else.
    fn talk_tool(&self, of: &Whose, call: &ToolUse, around: &Around<'_>) -> Result<ToolResult, String> {
        let said = |text: &str| ToolResult::new(&call.id, &call.name, text);
        match call.name.strip_prefix("mcp__neue__").unwrap_or(&call.name) {
            "duel_state" => {
                let Some(table) = self.tables.get(&of.0) else {
                    return Ok(said("No duel is on at this room's table."));
                };
                // A seat's eyes are its player's alone, in the duel they asked in: past either, what everyone sees.
                let sits = of.1.as_deref().and_then(|me| self.lounge.room(Some(&of.0))?.seated(me));
                let same = |talking: &&Talking| talking.duel.as_ref() == Some(&table.game.header.id);
                let sight = self.ai.talkers.get(of).filter(same).map_or(PUBLIC, |talking| talking.sight);
                let sight = if sits.and_then(|seat| i32::try_from(seat).ok()) == Some(sight) { sight } else { PUBLIC };
                lounge_talk::table(&table.game, sight, around.catalog)
                    .map(|text| said(&text))
                    .map_err(|thrown| thrown.what.to_string())
            }
            "card_info" => {
                let asked = tool_spec::strings(&call.input, "cards");
                let texts = around.ai.as_ref().map(|players| players.texts());
                let one = |name: &String| {
                    let name = kotlin::trim(name);
                    let name = name.strip_prefix("[[").unwrap_or(name);
                    let name = name.strip_suffix("]]").unwrap_or(name);
                    texts.as_ref().and_then(|text| text(name)).map_or_else(
                        || format!("No card named \u{201c}{name}\u{201d}."),
                        |text| format!("{name}\n{text}"),
                    )
                };
                let read: Vec<String> = asked.iter().take(8).map(one).collect();
                Ok(if read.is_empty() { said("Name the cards to read.") } else { said(&read.join("\n\n")) })
            }
            _ => {
                let why = "Only duel_state and card_info are answered in a room's conversation.";
                Ok(ToolResult { is_error: true, ..said(why) })
            }
        }
    }

    fn add_talk(&mut self, room: &str, entry: TalkEntry) {
        let kept = self.ai.talks.entry(room.into()).or_default();
        kept.push_back(entry);
        while kept.len() > lounge_talk::KEEP {
            kept.pop_front();
        }
    }

    /// `talkFor(member, roomId)`: a room's conversation as one of its members may read it: everyone's, and their own private
    /// asks; and what Ai is writing now, to whoever may read that.
    pub(super) fn talk_for(&self, member: &str, room: &str) -> Talk {
        let entries: Vec<TalkEntry> = self.ai.talks.get(room).into_iter().flatten().cloned().collect();
        let of = |to: Option<&str>| self.ai.talkers.get(&(room.to_string(), to.map(str::to_string)));
        let theirs = [of(Some(member)), of(None)];
        let mut answering = theirs.iter().flatten().filter(|talking| talking.answering).peekable();
        Talk {
            room: room.into(),
            entries: lounge_talk::visible(&entries, member),
            thinking: answering.peek().is_some(),
            streaming: answering.map(|talking| talking.writing.clone()).find(|words| !kotlin::is_blank(words)),
        }
    }

    /// A conversation sent to whoever of its room may read it.
    fn send_talk(&mut self, (room, to): &Whose) {
        for member in self.in_room(Some(room)) {
            if to.as_ref().is_none_or(|to| *to == member) {
                let talk = self.talk_for(&member, room);
                self.tell(&member, LoungeWire::Talk(talk));
            }
        }
    }

    /// A room's sessions of conversation let go of, what was said in it staying: whatever was being answered is not.
    fn hush(&mut self, room: &str, around: &Around<'_>) {
        let theirs: Vec<Whose> = self.ai.talkers.keys().filter(|(r, _)| r == room).cloned().collect();
        for of in theirs {
            if self.ai.talkers.get(&of).is_some_and(|talking| talking.answering) {
                self.ai_answers(&of, "(No answer: Ai was turned off.)".into(), around);
            }
            self.ai.talkers.remove(&of);
        }
    }

    /// `stopTalk`: a room's conversations gone with it.
    pub(super) fn stop_talk(&mut self, room: &str) {
        self.ai.talks.remove(room);
        self.ai.talkers.retain(|(r, _), _| r != room);
    }
}
