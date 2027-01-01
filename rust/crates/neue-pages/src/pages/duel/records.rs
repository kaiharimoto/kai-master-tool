//! The finished duels as results (`DuelRecords.kt`) in `duel/records/`, a file a duel: written as the duel in play ends and
//! taken away again when Undo takes the end back, never for a replay on the table nor a guest's side of another's duel. With
//! it, a finished duel against a known deck is a practice game on Prep (`logFinishedDuel`).
//!
//! A record this version cannot read is left as it is: its duel is not written over it, and is not counted.

use neue_core::ai::evidence::ledger;
use neue_core::duel::log::DuelGame;
use neue_core::duel::record::duel_results::{self, AI_VS_AI, DuelResult, FOLDER};
use neue_core::duel::record::duel_scores::{self, Practised};
use neue_core::kotlin::trim;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::prep::prep_model;
use neue_core::stored::generated::TestGame;

use super::duels::Duels;
use super::store::{Kept, Store};
use crate::prep::Prep;
use crate::shell::{App, Note};

/// What of a duel its result turns on: its record's id, who conceded and each seat's life points.
type Looked = (String, Option<i32>, Vec<i32>);

/// The practice game last logged from the duel in play (`Duels.LOGGED`), so one the person took out of Prep is not put back
/// when the app opens on that duel again (B140).
const LOGGED: &str = "logged.txt";

/// The results kept.
#[derive(Default)]
pub struct Records {
    /// Every one, newest first.
    pub results: Vec<DuelResult>,
    /// The ids of those that are there and cannot be read.
    unread: Vec<String>,
    read: bool,
    looked: Option<Looked>,
    /// The game last logged to Prep ([`LOGGED`]), empty for none; none until the file is read.
    logged: Option<String>,
}

/// Whether a record can be counted: a winner is one of its seats.
fn sound(r: &DuelResult) -> bool {
    r.winner.is_none_or(|w| usize::try_from(w).is_ok_and(|w| w < r.seats.len()))
}

impl Records {
    /// How many are there and cannot be read.
    pub fn unread(&self) -> usize {
        self.unread.len()
    }
}

/// The results kept, newest first, and the ids of those that cannot be read.
pub(super) type Read = (Vec<DuelResult>, Vec<String>);

/// Every one read.
pub(super) fn read(store: &Store) -> Read {
    let (mut found, mut unread) = (Vec::new(), Vec::new());
    for file in store.list(FOLDER, ".json") {
        match store.read(&format!("{FOLDER}/{}", file.name), |text| duel_results::decode(text).filter(sound)) {
            Kept::Read(result) => found.push(result),
            Kept::Unread => unread.push(file.name.strip_suffix(".json").unwrap_or(&file.name).to_string()),
            Kept::None => {}
        }
    }
    found.sort_by_key(|r| std::cmp::Reverse(r.ended));
    (found, unread)
}

/// A record's file without its folder and its end.
fn file_of(id: &str) -> String {
    let path = duel_results::path(id);
    path.trim_start_matches(FOLDER).trim_matches('/').trim_end_matches(".json").to_string()
}

impl Duels {
    /// `load()`: the results kept, read once.
    pub fn load_results(&mut self) {
        if !self.records.read {
            self.take_results(read(&self.store));
        }
    }

    /// The results as they were read, unless they are known already: those were kept up to date since.
    pub(super) fn take_results(&mut self, (results, unread): Read) {
        if !std::mem::replace(&mut self.records.read, true) {
            (self.records.results, self.records.unread) = (results, unread);
        }
    }

    /// `reload()`: read again, where they were read.
    pub(super) fn read_results_again(&mut self) {
        if std::mem::take(&mut self.records.read) {
            self.load_results();
        }
    }

    /// The duel in play, looked at again where its life points or a concession are others than they were.
    pub(super) fn look_at_the_end(&mut self, app: &mut App) {
        self.settles_the_games(app);
        // Two people's until their match is over: looked at again then.
        if self.waits_to_keep() {
            return;
        }
        let Some(id) = self.result_id() else { return };
        let Some(g) = &self.game else { return };
        let looked = (id, g.state.conceded, g.state.seats.iter().map(|s| s.lp).collect());
        if self.records.looked.as_ref() == Some(&looked) {
            return;
        }
        let game = g.clone();
        self.follow_the_match(app);
        self.log_to_prep(app, &game, &looked.0);
        self.note_result(app, &game, &looked.0);
        self.records.looked = Some(looked);
    }

    /// `idOf(g, origin)`: what the result of the duel in play is kept under: its own name, and for a what if the replay and the
    /// moment it was played on from, with when it was made (B1670): one moment may be played on from as often as one likes, and
    /// each time is a result and a game on Prep of its own. One an older version began has the day of its deal in `created`, and
    /// keeps the name it has there.
    fn result_id(&self) -> Option<String> {
        let g = self.game.as_ref()?;
        let (own, created) = (&g.header.id, g.header.created);
        let Some((from, at)) = &self.origin else { return Some(own.clone()) };
        let old = format!("{own}-w{from}-{at}");
        // Before the deal there is nothing to tell its age by, and a name of its own loses nothing.
        let named = *at == 0 || g.entries.first().is_some_and(|dealt| created > dealt.at);
        Some(if named { format!("{old}-{created}") } else { old })
    }

    /// `noteRead(g, origin)`: ended, its result is written, again only when it ended differently; no longer ended, it goes.
    pub(super) fn note_result(&mut self, app: &App, game: &DuelGame, id: &str) {
        // A guest's own duel lies under the table it sits at.
        if self.net.guest() {
            return;
        }
        self.load_results();
        let find = |id: CardId| app.builder.cards.by_id(id);
        let result = duel_results::of(game, self.now(), id, self.origin.is_some(), None, Some(&find));
        let brought = self.brought_to_the_match(game);
        let of_match = if brought.is_empty() { 0 } else { self.game_of_the_match(game) };
        let result = result.map(|r| r.of_match(of_match, &brought, Some(&find)));
        let kept = self.records.results.iter().find(|r| r.id == id);
        // The match is forgotten with the app: what its record said of it stands.
        let result = result.map(|mut r| {
            if let Some(kept) = kept.filter(|k| k.game > 0) {
                r.game = kept.game;
                for (seat, was) in r.seats.iter_mut().zip(&kept.seats) {
                    seat.brought.clone_from(&was.brought);
                }
            }
            r
        });
        // A match of two Ai sessions keeps its own record: the table's reading never replaces it.
        if kept.is_some_and(|r| r.kind.as_deref() == Some(AI_VS_AI)) {
            return;
        }
        match result {
            None if kept.is_some() => self.forget_result(id),
            None => {}
            // The same end looked at again.
            Some(r) if kept.is_some_and(|k| DuelResult { ended: r.ended, ..k.clone() } == r) => {}
            Some(r) => self.write_result(r),
        }
    }

    /// The results kept, read when they were not yet.
    pub(crate) fn results_read(&mut self) -> &[DuelResult] {
        self.load_results();
        &self.records.results
    }

    /// `keep(r)`: a duel's record that was never this table's.
    pub(crate) fn keep_result(&mut self, r: DuelResult) {
        self.load_results();
        self.write_result(r);
    }

    pub(super) fn write_result(&mut self, r: DuelResult) {
        if self.records.unread.contains(&file_of(&r.id)) {
            self.unsaid.push(format!(
                "This duel's result is not kept: duel/{} holds one this version cannot read, and is left as it is.",
                duel_results::path(&r.id)
            ));
            return;
        }
        if let Err(why) = self.store.write(&duel_results::path(&r.id), &duel_results::encode(&r)) {
            self.unsaid.push(format!("The duel's result could not be kept: {why}"));
        }
        self.records.results.retain(|k| k.id != r.id);
        self.records.results.insert(0, r);
    }

    fn forget_result(&mut self, id: &str) {
        self.records.results.retain(|k| k.id != id);
        if let Err(why) = self.store.remove(&duel_results::path(id)) {
            self.unsaid.push(format!("The duel's result could not be taken back: {why}"));
        }
    }

    /// `logFinishedDuel`: a duel that has ended with known decks on both sides is a practice game on Prep, once. The note
    /// that says so has Undo. The game is named after its duel, so an end taken back takes it out again, another end is written
    /// in its place, and a finished duel still on the table when the app opens is not logged twice.
    fn log_to_prep(&mut self, app: &mut App, g: &DuelGame, result: &str) {
        if crate::GUESTS_ALONE {
            return;
        }
        let s = &g.state;
        if s.solo || self.networked() || !app.settings().duel.log_games || self.replay.is_some() {
            return;
        }
        let id = format!("g-{result}");
        let kept = app.with(|prep: &mut Prep, _| {
            let of = |game: &TestGame| (game.result.clone(), game.turn == prep_model::FIRST, game.deck_id.clone());
            prep.doc().games.iter().find(|game| game.id == id).map(of)
        });
        if duel_results::ending(s).is_none() {
            if kept.is_some() {
                app.with(|prep: &mut Prep, app| prep.remove_game(app, &id));
            }
            self.logs("");
            return;
        }
        // The person's seat: the one Ai does not play, else the bottom.
        let ai_sat = self.ai_engaged(app);
        // A game kept is its own seat's for good, whoever sits at the bottom when it is looked at again.
        let first = duel_results::first_seat(&g.header, s);
        let whose = kept.as_ref().map(|(_, went_first, deck)| (if *went_first { first } else { 1 - first }, deck));
        let seat = |i: i32| usize::try_from(i).ok().and_then(|i| g.header.seats.get(i));
        let whose = whose.filter(|(at, deck)| seat(*at).is_some_and(|s| s.deck_id == **deck)).map(|(at, _)| at);
        let me = whose.unwrap_or_else(|| ai_sat.map_or(self.bottom, |seat| 1 - seat));
        let (Some(mine), Some(theirs)) = (seat(me), seat(1 - me)) else { return };
        let Some(deck_id) = mine.deck_id.as_deref() else { return };
        // One deck in both the person's hands is nobody's win: it would count as a loss, or a win, of the deck against itself (B705).
        if ai_sat.is_none() && theirs.deck_id == mine.deck_id {
            return;
        }
        let (ours, foe) = (mine.deck_name.as_str(), theirs.deck_name.as_str());
        let ids = |codes: &[i32]| codes.iter().map(|c| CardId(*c)).collect();
        let dealt = Deck { main: ids(&mine.main), extra: ids(&mine.extra), ..Deck::default() };
        let brought = self.brought_to_the_match(g);
        let deck = usize::try_from(me).ok().and_then(|at| brought.get(at)).unwrap_or(&dealt);
        let find = |id: CardId| app.builder.cards.by_id(id);
        let print = (!mine.main.is_empty()).then(|| ledger::fingerprint(deck, Some(&find)));
        let with = Practised {
            id: &id,
            at: self.now(),
            opponent: theirs.deck_id.as_deref().unwrap_or(foe),
            opponent_name: foe,
            deck_id: Some(deck_id),
            note: &format!("From the Duel page, turn {}", s.turn),
            deck_print: print.as_deref(),
            source: Some(if ai_sat.is_some() { prep_model::SOURCE_AI } else { prep_model::SOURCE_SELF }),
        };
        let Some(game) = duel_scores::practice(g, me, &with) else { return };
        let opening = duel_results::opening_hand(g, me).ok().filter(|hand| !hand.is_empty());
        let game = TestGame { opening, game: self.game_of_the_match(g), ..game };
        // The same end looked at again; or one the person took out of Prep themselves.
        if kept.is_none() && self.logged() == id {
            return;
        }
        self.logs(&id);
        if kept.as_ref().is_some_and(|(result, ..)| *result == game.result) {
            return;
        }
        let word = match game.result.as_str() {
            prep_model::WIN => "win",
            prep_model::LOSS => "loss",
            _ => "draw",
        };
        app.with(|prep: &mut Prep, app| prep.log(app, game));
        // At one screen both players read it: whose it is, by the deck.
        let ours = if ours.is_empty() { String::new() } else { format!(" for {ours}") };
        let note = Note::new(format!("Logged to Prep: a {word}{ours} against {foe}"));
        app.notes.say(note.with("Undo", move |app| {
            app.with(|prep: &mut Prep, app| prep.remove_game(app, &id));
        }));
    }

    /// The game last logged to Prep, empty for none (`loggedDuel`).
    fn logged(&mut self) -> &str {
        let store = &self.store;
        self.records.logged.get_or_insert_with(|| match store.read(LOGGED, |text| Some(trim(text).to_string())) {
            Kept::Read(id) => id,
            Kept::None | Kept::Unread => String::new(),
        })
    }

    /// `id` is the game last logged; empty for none.
    fn logs(&mut self, id: &str) {
        if self.logged() != id {
            self.records.logged = Some(id.to_string());
            self.keep(LOGGED, id, "Which duel was logged");
        }
    }
}
