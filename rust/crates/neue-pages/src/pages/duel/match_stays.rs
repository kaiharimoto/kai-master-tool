//! Another duel in the place of one that is a game of the person's own match (B1708): a best of three ends only by their word, and Undo
//! brings it back.
//!
//! - **It is a match by what they did**: its second game was dealt, or a deck of it sided. One duel that ended has a score too, and who plays
//!   single duels is asked nothing: that score is put away, which is said, and Undo brings it back the same way.
//! - **Every road that puts another duel on the table comes by [`Duels::match_waits`]**: [`Duels::deals`], of a test hand, a new duel, a
//!   typed one and a hand of Ai's; [`Duels::branch`], of a replay's "what if"; and [`Duels::host`], whose guest is dealt one as they sit
//!   down. What only lies over the table (a replay read, a match of Ai's watched, a table joined) leaves the match under it as it is.
//! - **The next game of the match is no other duel**: it is dealt with the match in hand.

use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::net::net_match;
use neue_core::stored::generated::DuelPrefs;

use super::duels::Duels;
use super::own_match::OwnMatch;
use super::store::Kept;
use crate::shell::{App, Confirm};

/// The match that is played, in the folder no sync and no backup takes along.
const FILE: &str = "net/own.json";

/// A road that waits for the person's word.
#[derive(Clone)]
pub(super) enum Road {
    Deals(Box<DuelHeader>),
    Branches,
    Hosts(SeatSetup, Vec<i32>),
}

/// The question a road waits for: how the match stands, and what would be done.
pub(super) struct Waits {
    stands: String,
    road: Road,
}

/// A match and its game as they left the table.
pub(super) struct Left {
    game: DuelGame,
    own: OwnMatch,
    bottom: i32,
    players: Players,
}

/// What a new duel writes into the settings (`Setup::deals`), as it was before and as it was written: the two decks and names, who plays the
/// other seat and how, and who sees what.
pub(super) struct Players {
    was: DuelPrefs,
    set: DuelPrefs,
}

impl Players {
    /// What was before, but for what the person chose otherwise since.
    fn give(self, to: &mut DuelPrefs) {
        fn back<T: PartialEq>(to: &mut T, was: T, set: &T) {
            if to == set {
                *to = was;
            }
        }
        let Players { was, set } = self;
        back(&mut to.deck_id, was.deck_id, &set.deck_id);
        back(&mut to.opponent_deck_id, was.opponent_deck_id, &set.opponent_deck_id);
        back(&mut to.names, was.names, &set.names);
        back(&mut to.ai_pace, was.ai_pace, &set.ai_pace);
        back(&mut to.knowledge, was.knowledge, &set.knowledge);
        back(&mut to.ai_knowledge, was.ai_knowledge, &set.ai_knowledge);
        // Who sits across is one choice.
        let seat = |of: &DuelPrefs| (of.ai_player.clone(), of.ai_plays, of.ai_seat);
        if seat(to) == seat(&set) {
            (to.ai_player, to.ai_plays, to.ai_seat) = (was.ai_player, was.ai_plays, was.ai_seat);
        }
    }
}

/// The match another duel took the table of, for as long as nothing is done on that one.
pub(super) struct PutBy {
    left: Left,
    /// The duel that took its place, and how far its log was then; and so each hand dealt after it.
    others: Vec<(String, usize)>,
}

impl Duels {
    /// The match kept as it stands while it is played, and let go of as it ends or another duel has its table.
    pub(super) fn keeps_their_match(&mut self) {
        let own = self.own_match.as_ref().filter(|_| self.plays_a_match()).map(|own| net_match::write_own(&own.kept()));
        if own == self.match_kept {
            return;
        }
        let Some(text) = &own else {
            // One that stays names a duel, and is of no other.
            let _ = self.store.remove(FILE);
            self.match_kept = None;
            return;
        };
        match self.store.write(FILE, text) {
            Ok(()) => self.match_kept = own,
            Err(why) => self.unsaid.push(format!("The match could not be kept, should the app close: {why}")),
        }
    }

    /// The match of the duel read back, where the app ended before it did.
    pub(super) fn finds_the_match(&mut self) {
        let Kept::Read(kept) = self.store.read(FILE, net_match::read_own) else { return };
        // Whatever it is of, the file is there: the next look at the table writes it anew or takes it away.
        self.match_kept = Some(String::new());
        if self.origin.is_none() && self.game.as_ref().is_some_and(|g| g.header.id == kept.duel) {
            self.own_match = Some(OwnMatch::read_back(&kept));
        }
    }

    /// How the person's own match stands, where the duel on the table is a game of one that is not over: who leads, in one sentence.
    pub(crate) fn match_at_stake(&self) -> Option<String> {
        let (own, game) = (self.own_match.as_ref()?, self.game.as_ref()?);
        let score = self.own_score().filter(|score| score.games > 0 && !score.over() && own.is_of(game))?;
        let [one, two] = score.wins[..] else { return None };
        Some(if one == two {
            format!("The match stands at {one} to {two}.")
        } else {
            let leads = self.name_at(i32::from(two > one));
            format!("{leads} leads the match {} to {}.", one.max(two), one.min(two))
        })
    }

    /// Whether the person plays a match at this table that is not over, which another duel would end.
    pub(crate) fn plays_a_match(&self) -> bool {
        self.own_match.as_ref().is_some_and(OwnMatch::is_played) && self.match_at_stake().is_some()
    }

    /// Whether `road` waits for the person, who is asked by [`asks`] once the table is put down. Of a match they play, and not of one duel
    /// that has ended, which would be the first game of one.
    pub(super) fn match_waits(&mut self, road: Road) -> bool {
        let given_up = self.own_match.as_ref().is_some_and(|own| own.given_up);
        if given_up || !self.plays_a_match() || self.networked() {
            return false;
        }
        self.waits = self.match_at_stake().map(|stands| Waits { stands, road });
        self.waits.is_some()
    }

    /// The match that another duel is about to take the table of, taken from it. [`Duels::puts_by`] has it next.
    pub(super) fn leaves_the_table(&mut self, app: &App) -> Option<Left> {
        let (bottom, before) = (self.bottom, self.played_by.take());
        self.match_at_stake().filter(|_| !self.networked())?;
        let set = app.settings().duel.clone();
        let players = Players { was: before.unwrap_or_else(|| set.clone()), set };
        Some(Left { game: self.game.clone()?, own: self.own_match.take()?, bottom, players })
    }

    /// Another hand dealt where a match was: the way back goes on from it too.
    pub(super) fn another_hand(&mut self) {
        if let (Some(by), Some(g)) = (&mut self.put_by, &self.game) {
            by.others.push((g.header.id.clone(), g.cursor));
        }
    }

    /// What left the table is kept for Undo, now that the other duel is dealt, and that is said.
    pub(super) fn puts_by(&mut self, left: Option<Left>) {
        let (Some(mut left), Some(g)) = (left, &self.game) else { return };
        left.own.given_up = false;
        let others = vec![(g.header.id.clone(), g.cursor)];
        let went = if left.own.is_played() { "The match" } else { "The score of the last duel" };
        self.unsaid.push(format!("{went} is put away. Undo brings it back."));
        self.put_by = Some(PutBy { left, others });
        self.keeps_their_match();
    }

    /// Their word given: the road gone.
    fn lets_the_match_go(&mut self, app: &App, road: Road) {
        self.gives_up(true);
        match road {
            // It lies under the table until somebody sits down, and goes on if nobody does.
            Road::Hosts(mine, side) => self.host(app, mine, side),
            Road::Deals(header) => self.start(app, &header),
            Road::Branches => self.branch(app),
        }
        self.gives_up(false);
    }

    /// The person's word that another duel may have the match's table, given or used.
    fn gives_up(&mut self, given: bool) {
        if let Some(own) = &mut self.own_match {
            own.given_up = given;
        }
    }

    /// Whether Undo brings a match back: nothing was done on the duel that took its table, or all of it was taken back.
    pub(super) fn match_may_come_back(&self) -> bool {
        let here = |by: &PutBy| {
            let untouched = |g: &DuelGame| by.others.iter().any(|(id, at)| *id == g.header.id && g.cursor <= *at);
            self.game.as_ref().is_some_and(untouched) && self.own_match.is_none()
        };
        self.put_by.as_ref().is_some_and(here) && !self.networked() && !self.spectating() && self.replay.is_none()
    }

    /// The match and its game on the table again, as they were left. Whether they came.
    pub(super) fn match_comes_back(&mut self) -> bool {
        if !self.match_may_come_back() {
            return false;
        }
        let Some(PutBy { left: by, .. }) = self.put_by.take() else { return false };
        self.other_duel(false);
        self.new_topic();
        self.changed(by.game);
        self.origin = None;
        self.cleared();
        (self.auto_turn, self.bottom, self.own_match) = (None, by.bottom, Some(by.own));
        self.gives_back = Some(by.players);
        self.save();
        self.keeps_their_match();
        true
    }
}

/// Who plays now is who played the match that a new duel is about to take the table of: what it writes of them comes before it is dealt.
pub(super) fn remembers_who_plays(duels: &mut Duels, app: &mut App) {
    duels.played_by = Some(app.settings().duel.clone());
}

/// Whether `deals`, which does more than deal, waits for the person's word: then none of it is done before.
pub(super) fn asks_before(app: &mut App, duels: &mut Duels, deals: impl Fn(&mut App) + 'static) -> bool {
    let stands = duels.match_at_stake().filter(|_| duels.plays_a_match() && !duels.networked());
    let Some(stands) = stands else { return false };
    ask(app, &stands, move |app: &mut App| {
        app.with(|duels: &mut Duels, _| duels.gives_up(true));
        deals(app);
        app.with(|duels: &mut Duels, _| duels.gives_up(false));
    });
    true
}

/// What waits for the person is asked, and a match that came back is played by whoever played it.
pub(super) fn asks(app: &mut App, duels: &mut Duels) {
    if let Some(players) = duels.gives_back.take() {
        app.update_settings(|s| players.give(&mut s.duel));
        duels.sits_across(app);
    }
    let Some(Waits { stands, road }) = duels.waits.take() else { return };
    ask(app, &stands, move |app: &mut App| {
        let road = road.clone();
        super::setup::told(app, |duels, app| duels.lets_the_match_go(app, road));
    });
}

/// How the match stands and that it ends, and then *Deal* or *Cancel*.
fn ask(app: &mut App, stands: &str, deed: impl Fn(&mut App) + 'static) {
    let words = format!("{stands} Deal another duel and the match ends.");
    app.open_dialog(Confirm {
        title: "End the match?".into(),
        words,
        does: "Deal".into(),
        width: 460.0,
        deed: std::rc::Rc::new(deed),
    });
}
