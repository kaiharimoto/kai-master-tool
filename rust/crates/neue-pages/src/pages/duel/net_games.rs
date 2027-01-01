//! Game after game at a table of two devices (B176; `docs/rust/handoff/two-device-match.md`): what the line that says who won offers, the
//! next game dealt, and what each device counts of its own. The rules are the core's ([`net_match`]), and the host's alone to apply.
//!
//! - **What a friend sided is shown to nobody.** The host's app holds it, as it holds their hand, and says of it only that they are ready.
//! - **The host's record of a game waits for the end of its match** ([`Games::held`]), in this app's memory alone: it holds the whole deck
//!   the other is still to play. Kept or read before, it would be theirs laid open.
//! - **Each device counts its own games**, on its own Prep, from its own table; the host's score is a line to show.

use neue_core::ai::web::one_line;
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::lounge::lounge_match::{self, MatchScore};
use neue_core::duel::lounge::lounge_wire::Siding;
use neue_core::duel::net::duel_wire::{Next, Played, Refused, Wire};
use neue_core::duel::net::net_match::{self, Brought, Ended, NetMatch};
use neue_core::duel::net::net_replay;
use neue_core::duel::record::duel_results;
use neue_core::duel::record::duel_scores::{self, Practised};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::prep::prep_model;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Node};
use neue_kit::press::Press;

use super::chrome::action;
use super::duels::Duels;
use crate::lounge::sides::Sides;
use crate::prep::{self, Prep};
use crate::shell::{App, Note};

const NEXT: &str = "duel:games:next";
const SIDE: &str = "duel:games:side";
const NOT_YET: &str = "duel:games:not-yet";
const FIRST: &str = "duel:games:first:";
const SAY: &str = "duel:games:say";
const LEAVE: &str = "duel:games:leave";

/// Why nothing of a match's games is kept or looked through yet.
pub const TWO_PEOPLES: &str = "These games are two people's until the match is over: keep them, or look through them, once it has \
                               ended or the table is left.";
/// How long the line goes on counting the minutes since a game.
const COUNTED: i64 = 10;
const MINUTE: i64 = 60_000;
/// What is usual between two games, in minutes.
const USUAL: i64 = 3;

/// How the game on the table ended: its winner, and how.
type End = (Option<i32>, &'static str);

/// A game of this table on this device's own Prep.
struct Logged {
    deal: u32,
    /// Its id there; empty for one that is not to be logged.
    id: String,
    result: String,
}

/// What the other said they played, once for a table.
#[derive(Default)]
enum Named {
    #[default]
    Not,
    /// It is to be told of.
    Heard(String),
    Told,
}

/// The games of a table of two devices, as this device has them.
#[derive(Default)]
pub struct Games {
    /// The match, which the host alone holds.
    host: Option<NetMatch>,
    /// How the match stands, as the host counts it.
    score: Option<MatchScore>,
    /// This player's own seat, and the Side Deck they brought.
    mine: Option<(SeatSetup, Vec<i32>)>,
    /// Their deck as they last sided it.
    sides: Option<Sides>,
    /// Whether they go first, where they choose.
    second: bool,
    /// How many games were dealt here; none until a table is seen.
    deal: u32,
    /// The guest's: which game its table is, by the host.
    on: Option<i32>,
    end: Option<End>,
    /// Who went first in the game on the table.
    went: Option<i32>,
    /// Who won each game of this match, by this device's own table.
    own: Vec<Option<i32>>,
    /// When the game on the table ended, and the minutes since that the line says.
    since: Option<(i64, i64)>,
    logs: Vec<Logged>,
    /// This player said what they played.
    said: bool,
    named: Named,
    /// The host's games of a match that is not over.
    held: Vec<DuelGame>,
    /// Those of one that is, for the replays and the results to be given.
    owed: Vec<DuelGame>,
}

fn is_extra(app: &App, id: CardId) -> Option<bool> {
    app.builder.cards.by_id(id).map(Card::is_extra_deck)
}

fn ids(codes: &[i32]) -> Vec<CardId> {
    codes.iter().map(|c| CardId(*c)).collect()
}

fn deck(main: &[i32], extra: &[i32], side: &[i32]) -> Deck {
    Deck { main: ids(main), extra: ids(extra), side: ids(side) }
}

impl Games {
    /// This player sits down at a table, with a seat and a Side Deck of their own; what an earlier one owes stays owed.
    pub(super) fn sits(&mut self, mine: SeatSetup, side: Vec<i32>) {
        *self = Games { mine: Some((mine, side)), owed: std::mem::take(&mut self.owed), ..Games::default() };
    }

    /// The table is left: nothing of it waits for anybody any more.
    pub(super) fn leaves(&mut self) {
        self.owed.append(&mut self.held);
        *self = Games { owed: std::mem::take(&mut self.owed), ..Games::default() };
    }

    /// The host's match as its table is kept: the game on it, both decks as brought with the score before it, and whether both know of
    /// matches.
    pub(super) fn kept(&self) -> Option<(i32, ([Brought; 2], MatchScore), bool)> {
        let host = self.host.as_ref()?;
        Some((i32::try_from(self.deal).ok()?, host.kept(), host.plays()))
    }

    /// A match gone on with by an app that ended: `game` is on the table, and whether it was `over` by then, which was counted.
    pub(super) fn goes_on(&mut self, rules: NetMatch, mine: (SeatSetup, Vec<i32>), game: i32, over: bool) {
        let deal = u32::try_from(game).unwrap_or(1);
        let logs = over.then(|| Logged { deal, id: String::new(), result: String::new() }).into_iter().collect();
        *self = Games {
            host: Some(rules),
            mine: Some(mine),
            deal,
            logs,
            owed: std::mem::take(&mut self.owed),
            ..Games::default()
        };
    }

    /// The host's table has its guest, whose deck and Side Deck these are; `side` none from an app of before.
    pub(super) fn meets(&mut self, guest: &SeatSetup, side: Option<&[i32]>) {
        let Some((mine, own)) = &self.mine else { return };
        let brought = [deck(&mine.main, &mine.extra, own), deck(&guest.main, &guest.extra, side.unwrap_or_default())];
        self.host = Some(NetMatch::new(brought, side.is_some()));
        self.deals(true);
    }

    pub(super) fn seat(&self) -> Option<&SeatSetup> {
        self.mine.as_ref().map(|(mine, _)| mine)
    }

    pub(super) fn score(&self) -> Option<&MatchScore> {
        self.score.as_ref()
    }

    pub(super) fn side(&self) -> Option<Vec<i32>> {
        self.mine.as_ref().map(|(_, side)| side.clone())
    }

    /// Another game on the table; `fresh` for the first of a match.
    fn deals(&mut self, fresh: bool) {
        self.deal += 1;
        (self.end, self.went, self.since) = (None, None, None);
        self.second = false;
        if fresh {
            (self.own, self.sides) = (Vec::new(), None);
        }
    }

    /// The score and the game a guest was sent with a table. Whether that is another game than the one it had.
    pub(super) fn told(&mut self, score: Option<&MatchScore>, game: Option<i32>) -> bool {
        self.score = score.and_then(net_match::believed);
        let another = self.on.is_some() && self.on != game;
        self.on = game;
        if another || self.deal == 0 {
            // How many games of the match were over before this one.
            let before = self.score.as_ref().map_or(0, |s| s.games - i32::from(s.siding || s.over()));
            self.deals(before == 0);
        }
        another
    }

    /// The game on the table, as both devices call it; none where the host's app does not say.
    pub(super) fn game(&self) -> Option<i32> {
        if self.host.is_some() { i32::try_from(self.deal).ok() } else { self.on }
    }

    /// Whether something said names the game on the table, or none, as an app of before.
    pub(super) fn is_on(&self, game: Option<i32>) -> bool {
        game.is_none() || game == self.game()
    }

    /// Whether what the host keeps of these games is not to be looked at yet.
    fn hides(&self) -> bool {
        self.host.as_ref().is_some_and(NetMatch::hides)
    }

    /// The minutes since the game ended.
    fn minutes(&self, now: i64) -> i64 {
        self.since.map_or(0, |(since, _)| ((now - since) / MINUTE).clamp(0, COUNTED))
    }
}

impl Duels {
    /// Whether the end of the game on the table may still be taken back, so that nothing is written of it: what is written cannot be
    /// unwritten. It is with the next match, or as the table is left.
    pub(super) fn waits_to_keep(&self) -> bool {
        self.networked() && !self.left() && self.net.games.host.is_some() && self.net.games.end.is_some()
    }

    /// Whether the host's player is shown nothing of its games yet, for the other is still to play their deck.
    pub(super) fn hides_its_games(&self) -> bool {
        self.networked() && !self.left() && self.net.games.hides() && self.net.games.end.is_some()
    }

    /// The game this table waits to deal, by its number; none while one is played, or where no match is.
    pub(super) fn waits_to_deal(&self) -> Option<i32> {
        let games = &self.net.games;
        if self.in_room() || self.left() {
            return None;
        }
        match &games.host {
            Some(host) => host.waits_for(),
            None => games.score.as_ref().filter(|s| s.siding || s.over()).map(|s| if s.over() { 1 } else { s.game() }),
        }
    }

    /// How the game on the table ended, as it stands for the match: life points set up again since say nothing.
    pub(super) fn ended_here(&self) -> Option<End> {
        self.waits_to_deal().and(self.net.games.end)
    }

    /// Whether a seat is ready for the next game.
    fn ready_for_it(&self, seat: i32) -> bool {
        let score = self.net.games.score.as_ref();
        usize::try_from(seat).ok().and_then(|i| score?.sided.get(i).copied()).unwrap_or(false)
    }

    /// Whether this player says who goes first.
    fn chooses(&self) -> bool {
        self.net.games.score.as_ref().is_some_and(|s| s.siding && s.chooser == Some(self.my_seat()))
    }

    /// What this player sides from for the game waited for: none for a match's first, which is played with what was brought.
    pub(super) fn siding(&self) -> Option<Siding> {
        let game = self.waits_to_deal().filter(|game| *game > 1 && self.guest_plays())?;
        let (mine, side) = self.net.games.mine.as_ref()?;
        Some(Siding {
            room: String::new(),
            game,
            main: mine.main.clone(),
            extra: mine.extra.clone(),
            side: side.clone(),
            choose: self.chooses(),
        })
    }

    /// Whether both apps know of matches.
    fn guest_plays(&self) -> bool {
        self.net.games.host.as_ref().is_none_or(NetMatch::plays)
    }

    /// This player's deck for the game waited for, as they last had it.
    pub(super) fn sides(&self) -> Option<Sides> {
        let (siding, games) = (self.siding()?, &self.net.games);
        let own = games.sides.as_ref();
        let mut sides =
            own.map_or_else(|| Sides::of(&siding), |s| if s.is_of(&siding) { s.clone() } else { s.again(&siding) });
        sides.first = !games.second;
        Some(sides)
    }

    pub(super) fn sides_as(&mut self, sides: Sides) {
        self.net.games.second = !sides.first;
        self.net.games.sides = Some(sides);
    }

    /// The name of this player's own deck in the library, whose plans the board offers.
    pub(super) fn my_deck(&self) -> Option<&str> {
        self.net.games.mine.as_ref()?.0.deck_id.as_deref()
    }

    /// This player is ready for the next game, or no longer is.
    pub(super) fn says_ready(&mut self, app: &App, ready: bool) {
        let Some(game) = self.waits_to_deal() else { return };
        let sides = self.sides();
        let first = self.chooses().then_some(sides.as_ref().map_or(!self.net.games.second, |sides| sides.first));
        let (main, extra, side) =
            sides.map(|sides| sides.side()).map(|of| (of.main, of.extra, of.side)).unwrap_or_default();
        let next = Next { game, ready, main, extra, side, first };
        if self.net.guest() {
            if self.net.gone {
                self.problem = Some("Not connected to the table".into());
            } else {
                self.net.say(&Wire::Next(next));
            }
        } else if let Err(why) = self.hears_ready(app, 0, &next) {
            self.problem = Some(why);
        }
    }

    /// What a seat says of the next game, at the host's table: the other is told, and the game dealt once both are ready.
    fn hears_ready(&mut self, app: &App, seat: i32, next: &Next) -> Result<(), String> {
        let Some(host) = &mut self.net.games.host else { return Ok(()) };
        let changed = host.next(seat, next, &|id| is_extra(app, id))?;
        if !self.next_game(app) && changed {
            self.send_the_table(app);
        }
        Ok(())
    }

    /// The guest's word on it; a deck that is not the one they brought is refused to them alone.
    pub(super) fn guest_ready(&mut self, app: &App, next: &Next) {
        if let Err(reason) = self.hears_ready(app, 1, next) {
            self.net.say(&Wire::Refused(Refused { seq: 0, reason }));
        }
    }

    /// The next game dealt, once both are ready and there. Whether it was.
    pub(super) fn next_game(&mut self, app: &App) -> bool {
        let (there, seed) = (self.net.there(), (self.net.chance)().cast_signed());
        let hid = self.net.games.hides();
        let Some(deal) = self.net.games.host.as_mut().and_then(|host| host.deals(there, seed)) else { return false };
        let Some(last) = self.game.clone() else { return false };
        let games = &mut self.net.games;
        games.held.push(last.clone());
        if !hid {
            // Before the match that begins hides its own.
            games.owed.append(&mut games.held);
        }
        // No two games of a table have one name, whatever this device's clock does.
        let at = self.now().max(last.header.created.saturating_add(1));
        let dealt = last.header.seats.iter().zip(deal.decks);
        let seats = dealt.map(|(seat, (main, extra))| SeatSetup { main, extra, ..seat.clone() }).collect();
        let header = DuelHeader {
            id: net_replay::id(at),
            seed: (self.net.chance)().cast_signed(),
            seats,
            created: at,
            first: deal.first.unwrap_or(0),
            opening_roll: deal.first.is_none() && app.settings().duel.opening_roll,
            ..DuelHeader::default()
        };
        self.net.games.deals(deal.first.is_none());
        self.deals_to_the_guest(app, &header);
        true
    }

    /// The table looked at after it changed: whether the game on it is over, or was taken back.
    pub(super) fn follow_the_games(&mut self) {
        if self.net.games.deal == 0 || self.in_room() {
            return;
        }
        let (Some(state), now) = (self.playing().map(|g| g.state.clone()), self.now()) else { return };
        let end = duel_results::ending(&state);
        let games = &mut self.net.games;
        if state.turn == 1 {
            games.went = Some(state.active);
        }
        if let (Some((winner, _)), None) = (end, games.end) {
            // One that was over as this device came to it was counted before.
            if games.deal == 1 && games.own.is_empty() && self.net.arriving() {
                self.net.games.logs.push(Logged { deal: 1, id: String::new(), result: String::new() });
            }
            let first = self.game.as_ref().map_or(0, |g| duel_results::first_seat(&g.header, &g.state));
            let games = &mut self.net.games;
            (games.end, games.since) = (end, Some((now, 0)));
            games.own.push(winner);
            if let Some(host) = &mut games.host {
                host.ends(Ended { winner, first });
            }
        } else if end.is_none() && games.end.is_some() {
            // At the host's only a take-back says so ([`Self::games_taken_back`]), and the guest hears of it with the score.
            let stands = games.host.is_some() || games.score.as_ref().is_some_and(|s| s.siding || s.over());
            if !stands {
                (games.end, games.since) = (None, None);
                games.own.pop();
            }
        }
        let games = &mut self.net.games;
        if let Some(host) = &games.host {
            games.score = host.score();
        }
    }

    /// A move taken back at the host's table, as both agreed: the game is over as the table says now, or goes on, and nobody is ready.
    pub(super) fn games_taken_back(&mut self) {
        let Some(g) = &self.game else { return };
        let (end, first) = (duel_results::ending(&g.state), duel_results::first_seat(&g.header, &g.state));
        let games = &mut self.net.games;
        let Some(host) = &mut games.host else { return };
        host.taken_back(end.map(|(winner, _)| Ended { winner, first }));
        if games.end.take().is_some() {
            games.own.pop();
        }
        games.since = None;
        self.follow_the_games();
    }

    /// How the match stands, to this player: "1–0 to you, game 2 of 3".
    pub(super) fn match_words(&self) -> Option<String> {
        let score = self.net.games.score.as_ref().filter(|_| !self.in_room())?;
        let game = score.games.saturating_add(i32::from(score.siding || self.net.games.end.is_none()));
        let (me, them) = (self.my_seat(), self.net.them().to_string());
        let name =
            |seat: i32| if seat == me { ("You".to_string(), "you".to_string()) } else { (them.clone(), them.clone()) };
        stands(score, game, &name)
    }

    /// Where the host's count is not this table's own, what this one has.
    fn another_count(&self) -> Option<String> {
        let games = &self.net.games;
        let score = games.score.as_ref().filter(|_| games.host.is_none())?;
        let whole = usize::try_from(score.games).is_ok_and(|n| n == games.own.len());
        let won = |seat: i32| i32::try_from(games.own.iter().filter(|w| **w == Some(seat)).count()).unwrap_or(0);
        (whole && score.wins != [won(0), won(1)])
            .then(|| format!("By your own table it is {}\u{2013}{} to you.", won(1), won(0)))
    }

    /// The minute that has turned since the game ended, while the next waits. Whether the line says another.
    pub(super) fn minute_turned(&mut self) -> bool {
        let now = self.now();
        let minutes = self.net.games.minutes(now);
        let waits = self.waits_to_deal().is_some();
        let Some((_, said)) = self.net.games.since.as_mut().filter(|_| waits) else { return false };
        std::mem::replace(said, minutes) != minutes
    }

    /// When the next one does.
    pub(super) fn minute_turns(&self) -> Option<i64> {
        self.waits_to_deal()?;
        let (since, said) = self.net.games.since.filter(|(_, said)| *said < COUNTED)?;
        Some(since + (said + 1) * MINUTE)
    }

    /// The other player said what they played: once for a table, and only after a game of it.
    pub(super) fn hears_played(&mut self, played: &Played) {
        let games = &mut self.net.games;
        if matches!(games.named, Named::Not)
            && games.end.is_some()
            && let Some(name) = net_match::named(played)
        {
            games.named = Named::Heard(name);
        }
    }

    /// Whether this player may say what they played: once the match is over, and once.
    fn may_say(&self) -> bool {
        let games = &self.net.games;
        let named = games.mine.as_ref().is_some_and(|(mine, _)| !kotlin::is_blank(&mine.deck_name));
        named && !games.said && !self.net.gone && games.score.as_ref().is_some_and(MatchScore::over)
    }

    fn says_played(&mut self) {
        let Some(name) = self.net.games.mine.as_ref().map(|(mine, _)| mine.deck_name.clone()) else { return };
        if self.may_say() {
            self.net.games.said = true;
            self.net.say(&Wire::Played(Played { name }));
        }
    }

    /// What only the whole app can do of all this: the games counted on Prep, what the other played told, and the records of a match that is
    /// over given to the replays and the results.
    pub(super) fn settles_the_games(&mut self, app: &mut App) {
        if crate::GUESTS_ALONE {
            return;
        }
        self.counts_on_prep(app);
        if let Named::Heard(name) = &self.net.games.named {
            let name = name.clone();
            self.net.games.named = Named::Told;
            self.tells_what_they_played(app, &name);
        }
        self.gives_back(app);
    }

    /// The records of games no longer hidden, given to the replays and the results.
    fn gives_back(&mut self, app: &App) {
        if self.net.guest() {
            return;
        }
        for game in std::mem::take(&mut self.net.games.owed) {
            if let Err(why) = self.keep_one_left(app, &game, 0) {
                self.unsaid.push(format!("The replay could not be kept: {why}"));
            }
            self.note_result(app, &game, &game.header.id.clone());
        }
    }

    /// The app closes, and every table with it: nothing waits for the end of a match any more.
    pub fn gives_back_all(&mut self, app: &App) {
        let games = &mut self.net.games;
        games.owed.append(&mut games.held);
        self.gives_back(app);
    }

    /// A finished game of this table on this device's own Prep, taken out again where its end was taken back.
    fn counts_on_prep(&mut self, app: &mut App) {
        let games = &self.net.games;
        let logged = games.logs.last().filter(|l| l.deal == games.deal);
        let Some(end) = games.end else {
            if let Some(id) = logged.map(|l| l.id.clone()) {
                self.net.games.logs.pop();
                if !id.is_empty() {
                    app.with(|prep: &mut Prep, app| prep.remove_game(app, &id));
                }
            }
            return;
        };
        if self.net.role.is_none() || self.left() || !app.settings().duel.log_games {
            return;
        }
        let me = self.my_seat();
        let (word, result) = match end.0 {
            None => ("draw", prep_model::DRAW),
            Some(w) if w == me => ("win", prep_model::WIN),
            Some(_) => ("loss", prep_model::LOSS),
        };
        // One that was over before this device came to it is nobody's to count again.
        if logged.is_some_and(|l| l.id.is_empty() || l.result == result) {
            return;
        }
        let Some((mine, _)) = &games.mine else { return };
        let (Some(game), Some(deck_id)) = (self.playing(), mine.deck_id.as_deref()) else { return };
        let them = one_line::flat(self.net.them(), usize::MAX);
        let id = logged.map_or_else(|| net_match::logged(self.now(), games.deal), |l| l.id.clone());
        let print = (!mine.main.is_empty()).then(|| prep::print_of(app, &deck(&mine.main, &mine.extra, &[]))).flatten();
        let with = Practised {
            id: &id,
            at: self.now(),
            opponent: &them,
            opponent_name: &them,
            deck_id: Some(deck_id),
            note: &format!("From a table of two devices, turn {}", game.state.turn),
            deck_print: print.as_deref(),
            source: Some(prep_model::SOURCE_PERSON),
        };
        let Some(mut logs) = duel_scores::practice(game, me, &with) else { return };
        // Life points set up again since do not say otherwise.
        logs.result = result.to_string();
        if let Some(went) = games.went {
            logs.turn = if went == me { prep_model::FIRST } else { prep_model::SECOND }.to_string();
        }
        logs.game = games.score.as_ref().map_or(1, |s| s.games.max(1));
        let deal = games.deal;
        self.net.games.logs.retain(|l| l.deal != deal);
        self.net.games.logs.push(Logged { deal, id: id.clone(), result: result.to_string() });
        app.with(|prep: &mut Prep, app| prep.log(app, logs));
        app.notes.say(Note::new(format!("Logged to Prep: a {word} against {them}")).with("Undo", move |app| {
            app.with(|prep: &mut Prep, app| prep.remove_game(app, &id));
        }));
    }

    /// The other's own word for their deck, and Prep's games of this table given it where this player says so.
    fn tells_what_they_played(&self, app: &mut App, name: &str) {
        let logged: Vec<String> =
            self.net.games.logs.iter().map(|l| l.id.clone()).filter(|id| !id.is_empty()).collect();
        let words = format!("{} says they played {name}.", self.net.them());
        if logged.is_empty() {
            return app.notes.say(Note::new(words));
        }
        let name = name.to_string();
        app.notes.say(Note::new(words).lasting(20_000).with("Use it on Prep", move |app| {
            app.with(|prep: &mut Prep, app| {
                let games: Vec<_> = prep.doc().games.iter().filter(|g| logged.contains(&g.id)).cloned().collect();
                for mut game in games {
                    (game.opponent, game.opponent_name) = (name.clone(), name.clone());
                    prep.log(app, game);
                }
            });
        }));
    }

    /// Whether the screen is needed between two games: the other sides, or waits.
    pub(super) fn waits_with_somebody(&self) -> bool {
        self.waits_to_deal().is_some() && self.net.games.score.as_ref().is_some_and(|s| s.siding)
    }
}

/// "1–0 to you, game 2 of 3", or who won it: each seat as it is called, before what it did and after "to".
pub(super) fn stands(score: &MatchScore, game: i32, name: &dyn Fn(i32) -> (String, String)) -> Option<String> {
    let [one, two] = score.wins[..] else { return None };
    let (high, low) = (one.max(two), one.min(two));
    if let Some(winner) = score.winner() {
        return Some(format!("{} won the match {high}\u{2013}{low}", name(winner).0));
    }
    let to = if one == two { String::new() } else { format!(" to {}", name(i32::from(two > one)).1) };
    Some(format!("{high}\u{2013}{low}{to}, game {}", lounge_match::numbered(game, score.best_of)))
}

/// What stands under who won: how the match is, who is ready, and what this player can do next.
pub(super) fn offers(kit: &Kit, duels: &Duels, app: &App) -> Vec<Node> {
    let Some(game) = duels.waits_to_deal() else { return Vec::new() };
    let quiet = |words: &str| kit.words(words, false, true);
    let (me, them) = (duels.my_seat(), duels.net.them());
    let (ready, theirs) = (duels.ready_for_it(me), duels.ready_for_it(1 - me));
    let mut said: Vec<Node> = duels.match_words().into_iter().map(|words| kit.words(&words, false, false)).collect();
    if duels
        .playing()
        .is_some_and(|g| duel_results::ending(&g.state).map(|end| end.0) != duels.net.games.end.map(|end| end.0))
    {
        said.push(quiet("The game counts as it ended: only a move taken back changes that."));
    }
    if game == 1 && duels.net.guest() {
        said.push(quiet(&format!("{them} may look at this match's games now, with both your decks in them.")));
    }
    said.extend(duels.another_count().map(|words| quiet(&words)));
    let what = if game == 1 { "another match".to_string() } else { format!("game {game}") };
    let minutes = duels.net.games.minutes(duels.now());
    if !duels.guest_plays() {
        said.push(quiet(&format!(
            "{them}'s app is of before matches: the next game is dealt as you press it, with the decks you both came with."
        )));
    } else if theirs {
        said.push(kit.words(&format!("{them} is ready for {what}"), !ready, false));
    } else if ready {
        said.push(quiet(&format!("You are ready for {what}. {them} is not yet.")));
    } else {
        said.push(quiet(&format!("{them} is not ready yet")));
    }
    if minutes > 0 && game > 1 {
        let usual = if minutes >= USUAL { ": three are usual" } else { "" };
        let s = if minutes == 1 { "" } else { "s" };
        said.push(quiet(&format!("{minutes} minute{s} since the game{usual}")));
    }
    let sided = duels.sides().map_or(0, |sides| sides.out());
    if sided > 0 {
        said.push(quiet(&format!("Your deck is sided: {sided} out, {sided} in")));
    }
    let plain = ActionStyle::default;
    let mut does = Vec::new();
    if duels.chooses() && !ready {
        let second = duels.net.games.second;
        for (i, words) in ["Go first", "Go second"].iter().enumerate() {
            let now = (i == 1) == second;
            does.push(kit.chosen_word(words, now, now).pressing(Press::new(format!("{FIRST}{i}"))));
        }
    }
    if ready {
        does.push(action(kit, NOT_YET, "Not ready after all", plain(), None));
    } else {
        if duels.siding().is_some() {
            does.push(action(kit, SIDE, "Side first", ActionStyle { opens: true, ..plain() }, None));
        }
        let words = if game == 1 { "Another match" } else { "Next game" };
        does.push(action(kit, NEXT, words, ActionStyle { primary: true, ..plain() }, None));
    }
    if duels.may_say() {
        does.push(action(kit, SAY, "Say what you played", plain(), None));
    }
    // A friend's page has a way out of its own.
    if !app.guest {
        does.push(action(kit, LEAVE, "Leave the table", plain(), None));
    }
    said.push(Node::flow(0, Along::Start, 0, does).outside(vec![kit.flush_start()]));
    said
}

/// What is pressed there is done; whether it was one of these.
pub(super) fn chose(app: &mut App, duels: &mut Duels, name: &str) -> bool {
    match name {
        NEXT => duels.says_ready(app, true),
        NOT_YET => duels.says_ready(app, false),
        SIDE => super::net_siding::open(app, duels),
        SAY => duels.says_played(),
        LEAVE => duels.leave_table(),
        _ => match name.strip_prefix(FIRST) {
            Some(way) => duels.net.games.second = way == "1",
            None => return false,
        },
    }
    true
}
