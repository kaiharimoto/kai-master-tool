//! The Lounge's rooms on the disk, so that an app that crashes or is ended by force loses no more of a duel than its last moves (LATER 60).
//! What a room's file holds, and who may read it, is `neue-core`'s ([`room_kept`]); this writes one after every change, away
//! from the window, takes it away with the duel, and has the rooms stand again as the Lounge is next opened.
//!
//! Without a key to seal them with ([`LoungeHost::keeps_rooms`]) none is kept.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use neue_core::duel::log::DuelGame;
use neue_core::duel::lounge::room_kept::{self, Cards, KEY, Player, RoomKept};
use neue_core::duel::lounge::room_table::RoomTable;
use neue_core::duel::lounge::rooms::Room;
use neue_core::duel::net::duel_wire;
use neue_core::duel::record::duel_results;
use neue_core::model::deck::Deck;

use super::{Around, Decks, HOST, LoungeHost, of_the_lounge};
use crate::pages::duel::saves::{Copied, Saves, UNWRITTEN};
use crate::pages::duel::store::Kept;
use crate::shell::Waker;

/// What the rooms' files are written with.
#[derive(Clone)]
pub struct Keeps {
    /// What they are sealed with: another each time the Lounge opens.
    pub key: [u8; KEY],
    /// What those of before may be sealed with, until each is written anew.
    pub older: Vec<[u8; KEY]>,
    /// Woken where one is refused; none where the window writes them itself.
    pub away: Option<Waker>,
    /// How far the host's clock is ahead of UTC.
    pub zone: fn(i64) -> i64,
}

/// What a room says once it stands again, `at` the time its last move was kept.
fn goes_on(at: i64, zone: fn(i64) -> i64) -> String {
    let minutes = at.saturating_add(zone(at)).div_euclid(60_000).rem_euclid(24 * 60);
    let at = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    format!(
        "The host's app was opened again, and the duel goes on as it was last kept, at {at} by the host's clock. Moves made after \
         that are missing: look at the log."
    )
}
/// The same between two games of a match.
const SIDING: &str = "The host's app was opened again, and the match goes on.";

/// The rooms' files.
#[derive(Default)]
pub(super) struct RoomsKept {
    /// None where none is kept.
    how: Option<Keeps>,
    /// Each room there is a file of, by its number, with the thread that writes it.
    files: HashMap<String, Saves>,
    /// Each as it was last written.
    was: HashMap<String, (Room, Vec<Player>)>,
    /// The rooms whose table changed since.
    changed: BTreeSet<String>,
    /// The rooms that stand again and nobody has come back to: Ai asks no model there.
    empty: BTreeSet<String>,
    /// Their players who have not come back yet: a seat waits for each as long as it does after a crash.
    waits: BTreeSet<String>,
}

/// The name a duel of the Lounge's is kept under among the replays.
pub(super) fn replay_name(room: &str, game: &DuelGame) -> String {
    let names: Vec<&str> = game.header.seats.iter().map(|s| s.name.as_str()).collect();
    format!("Lounge \u{b7} {room} \u{b7} {}", names.join(" v "))
}

impl LoungeHost {
    /// From now on every room with a duel in it is kept.
    pub fn keeps_rooms(&mut self, how: Keeps) {
        self.rooms.how = Some(how);
    }

    /// Whether nothing is sealed with an older key any more, once: every room found is written anew, or its file is gone. Asked
    /// after [`Self::keep_rooms`].
    pub fn older_keys_are_done(&mut self) -> bool {
        let Some(how) = self.rooms.how.as_mut().filter(|how| !how.older.is_empty()) else { return false };
        let done = self.rooms.files.values().all(|saves| saves.settle(Duration::ZERO) && !saves.owed());
        if done {
            how.older.clear();
        }
        done
    }

    /// This computer slept after a crash: whoever has not been back since has as long again as they had then.
    pub(super) fn waits_anew(&mut self, now: i64) {
        let until = now.saturating_add(room_kept::HOLD_MS);
        for seat in self.lounge.rooms.iter_mut().flat_map(|room| &mut room.seats) {
            if seat.held_until.is_some() && seat.member.as_ref().is_some_and(|id| self.rooms.waits.contains(id)) {
                seat.held_until = Some(until);
            }
        }
    }

    pub(super) fn room_changed(&mut self, room: &str) {
        self.rooms.changed.insert(room.to_string());
    }

    /// Whether a room stands again and nobody has come back to it.
    pub(super) fn nobody_back(&self, room: &str) -> bool {
        self.rooms.empty.contains(room)
    }

    pub(super) fn see_who_is_back(&mut self) {
        let back = |room: &String| self.lounge.members.iter().any(|m| m.online && m.room.as_ref() == Some(room));
        let empty: BTreeSet<String> = self.rooms.empty.iter().filter(|room| !back(room)).cloned().collect();
        self.rooms.empty = empty;
        let away = |id: &String| self.lounge.member(id).is_some_and(|m| !m.online);
        self.rooms.waits = self.rooms.waits.iter().filter(|id| away(id)).cloned().collect();
    }

    /// The rooms as they are now in their files, and the files of those that are over taken away. Asked once their duels are among
    /// the replays, so there is no moment in which one is in neither.
    pub fn keep_rooms(&mut self, now: i64) {
        let Some(how) = self.rooms.how.clone() else { return };
        let changed = std::mem::take(&mut self.rooms.changed);
        let rooms: Vec<Room> = self.lounge.rooms.iter().filter(|r| room_kept::keeps(r)).cloned().collect();
        for room in &rooms {
            let sits = |id: &str| room.seated(id).is_some();
            let players = self.lounge.members.iter().filter(|m| sits(&m.id));
            let players: Vec<Player> =
                players.map(|m| Player { id: m.id.clone(), nick: m.nick.clone(), host: m.host }).collect();
            let as_it_was = self.rooms.was.get(&room.id).is_some_and(|(r, p)| (r, p) == (room, &players));
            if as_it_was && !changed.contains(&room.id) {
                continue;
            }
            self.keep_room(room, &players, &how, now);
            self.rooms.was.insert(room.id.clone(), (room.clone(), players));
        }
        let over: Vec<String> =
            self.rooms.files.keys().filter(|id| !rooms.iter().any(|r| r.id == **id)).cloned().collect();
        for id in over {
            self.rooms.was.remove(&id);
            if let Some(saves) = self.rooms.files.remove(&id) {
                saves.hold();
            }
            if let Some(Err(why)) = room_kept::file(&id).map(|file| self.files.remove(&file)) {
                self.unsaid
                    .push(format!("A room of the Lounge that is over could not be taken off this computer: {why}"));
            }
        }
        let refused: Vec<(String, String)> =
            self.rooms.files.iter().filter_map(|(id, saves)| Some((id.clone(), saves.refused()?))).collect();
        for (id, why) in refused {
            let name = self.lounge.room(Some(&id)).map(|r| r.name.clone()).unwrap_or_default();
            self.unsaid.push(format!(
                "The duel in {name} could not be kept on this computer, so it would be lost if the app were to end now: {why}"
            ));
        }
    }

    fn keep_room(&mut self, room: &Room, players: &[Player], how: &Keeps, now: i64) {
        let Some(file) = room_kept::file(&room.id) else { return };
        let table = self.tables.get(&room.id);
        let duel = table.map(|t| Copied::of(&t.game, None));
        let recorded = table.is_some_and(|t| self.recorded.contains(&t.game.header.id));
        let decks = self.decks.get(&room.id);
        let registered = decks.map(|d| d.registered.iter().map(Cards::from).collect()).unwrap_or_default();
        let sided =
            decks.map(|d| d.sided.iter().map(|deck| deck.as_ref().map(Cards::from)).collect()).unwrap_or_default();
        let mut nonce = [0; 16];
        for eight in nonce.chunks_exact_mut(8) {
            eight.copy_from_slice(&(self.chance)().to_be_bytes());
        }
        let key = how.key;
        let (room, players, files) = (room.clone(), players.to_vec(), self.files.clone());
        let saves = self.rooms.files.entry(room.id.clone()).or_insert_with(|| Saves::new(how.away.clone()));
        saves.writes(Box::new(move || {
            let duel = duel.map(Copied::record).transpose()?;
            let version = room_kept::VERSION;
            let kept = RoomKept { version, at: now, room, players, duel, recorded, registered, sided };
            files.write(&file, &room_kept::sealed(&kept, &key, &nonce).map_err(|_| UNWRITTEN)?)
        }));
    }

    /// The rooms the app ended in the middle of, before anybody is let in: each stands again, its players' seats held for them; one that
    /// is too old, or that there is no room for, goes among the replays. A file that does not read is left as it is.
    pub fn resume(&mut self, around: &Around<'_>) {
        let Some(how) = self.rooms.how.clone() else { return };
        let opens = |text: &str| [how.key].iter().chain(&how.older).find_map(|key| room_kept::opened(text, key));
        let (mut found, mut unread) = (Vec::new(), 0);
        for name in self.files.list("rooms", room_kept::ENDS) {
            let file = format!("rooms/{}", name.name);
            match self.files.read(&file, opens) {
                // A room is under its own number, and nothing in a file says otherwise.
                Kept::Read(kept) if room_kept::file(&kept.room.id).as_ref() == Some(&file) => found.push(kept),
                Kept::Read(_) | Kept::Unread => unread += 1,
                Kept::None => drop(self.files.remove(&file)),
            }
        }
        found.sort_by(|a, b| (a.at, &a.room.id).cmp(&(b.at, &b.room.id)));
        for kept in found {
            let game = kept.duel.as_ref().map(DuelGame::of);
            let Ok(game) = game.transpose() else {
                unread += 1;
                continue;
            };
            // Whatever comes of it, the file is this Lounge's again: written anew, or taken away.
            self.rooms.files.insert(kept.room.id.clone(), Saves::new(how.away.clone()));
            self.takes_up(&kept, game, how.zone, around);
        }
        if unread > 0 {
            let (rooms, are) = if unread == 1 { ("One room", "is") } else { ("Some rooms", "are") };
            self.unsaid.push(format!(
                "{rooms} of the Lounge from before the app ended cannot be read, and {are} left as {} in lounge/rooms.",
                if unread == 1 { "it is" } else { "they are" }
            ));
        }
    }

    fn takes_up(&mut self, kept: &RoomKept, game: Option<DuelGame>, zone: fn(i64) -> i64, around: &Around<'_>) {
        let late = around.now.saturating_sub(kept.at) >= room_kept::LATE_MS;
        let known = |id: &str| id == HOST || self.known.iter().any(|k| k.id == id);
        let until = around.now.saturating_add(room_kept::HOLD_MS);
        let stands = room_kept::again(&self.lounge, kept, &known, until);
        let stands = stands.filter(|_| !late && kept.room.playing == game.is_some());
        let (id, name) = (kept.room.id.clone(), kept.room.name.clone());
        if let Some(game) = game.as_ref().filter(|_| kept.recorded) {
            self.recorded.insert(game.header.id.clone());
        }
        let Some(lounge) = stands else {
            match game {
                Some(game) => self.keep_what_is_left(kept, game, around),
                None => self.unsaid.push(format!(
                    "The app ended with the Lounge open. The match in {name} was between two of its games, and is not gone on with."
                )),
            }
            return;
        };
        self.lounge = lounge;
        let sat = self.lounge.members.iter().filter(|m| !m.online && m.id != HOST && m.room.as_ref() == Some(&id));
        let sat: Vec<String> = sat.map(|m| m.id.clone()).collect();
        self.away.extend(sat.iter().map(|id| (id.clone(), around.now)));
        self.rooms.waits.extend(sat);
        let words = if game.is_some() { goes_on(kept.at, zone) } else { SIDING.to_string() };
        if let Some(game) = game {
            let windows = [(); 2].map(|()| duel_wire::ACTIVATIONS.to_string());
            self.tables.insert(id.clone(), RoomTable { game, windows, take_back_from: None });
        }
        if !kept.registered.is_empty() {
            let mut sided = kept.sided.iter().map(|deck| deck.as_ref().map(Into::into));
            let sided = [sided.next().flatten(), sided.next().flatten()];
            self.decks
                .insert(id.clone(), Decks { registered: kept.registered.iter().map(Into::into).collect(), sided });
        }
        self.rooms.empty.insert(id.clone());
        // A duel that had ended has its end to stand yet, and is written down after it, whoever comes.
        self.dirty.insert(id.clone());
        self.room_says(&id, words, around);
        self.unsaid.push(format!(
            "The app ended with the Lounge open. {name} goes on where it was last kept, and its seats wait fifteen minutes for its players."
        ));
    }

    /// A duel that is not gone on with, among the replays, and its result, if it had ended, among the records.
    fn keep_what_is_left(&mut self, kept: &RoomKept, game: DuelGame, around: &Around<'_>) {
        if game.cursor <= game.floor {
            return;
        }
        let (id, room) = (game.header.id.clone(), kept.room.name.as_str());
        let result = duel_results::of(&game, around.now, &id, false, None, around.cards);
        if let Some(result) = result.filter(|_| self.recorded.insert(id)) {
            let brought: Vec<Deck> = kept.registered.iter().map(Into::into).collect();
            self.results.push(of_the_lounge(result, kept.room.score.as_ref(), &brought, around));
        }
        self.kept.push((replay_name(room, &game), game));
        self.unsaid.push(format!(
            "The app ended with the Lounge open. The duel in {room} is among your replays, as it was last kept."
        ));
    }
}
