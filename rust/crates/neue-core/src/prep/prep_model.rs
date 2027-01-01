//! `core/prep/PrepModel.kt`: the words its documents keep, and what is done to a [`PrepDoc`]. The document itself, and
//! how it is read and written, are `crate::stored`'s.

use crate::kotlin;
use crate::stored::generated::{PrepDoc, PrepEvent, TestGame};

/// `PrepEvent.DECKLIST_NEURON`: the list handed in through NEURON.
pub const DECKLIST_NEURON: &str = "NEURON";
/// `PrepEvent.DECKLIST_ONLINE`: handed in on the organiser's page.
pub const DECKLIST_ONLINE: &str = "ONLINE";
/// `PrepEvent.DECKLIST_PAPER`: on paper.
pub const DECKLIST_PAPER: &str = "PAPER";

/// `TestGame.FIRST`: you went first.
pub const FIRST: &str = "FIRST";
/// `TestGame.SECOND`: you went second.
pub const SECOND: &str = "SECOND";
/// `TestGame.WIN`.
pub const WIN: &str = "W";
/// `TestGame.LOSS`.
pub const LOSS: &str = "L";
/// `TestGame.DRAW`.
pub const DRAW: &str = "D";
/// `TestGame.REASON_BRICK`.
pub const REASON_BRICK: &str = "BRICK";
/// `TestGame.REASON_INTERRUPTED`.
pub const REASON_INTERRUPTED: &str = "INTERRUPTED";
/// `TestGame.REASON_OUTPLAYED`.
pub const REASON_OUTPLAYED: &str = "OUTPLAYED";
/// `TestGame.REASON_TIME`.
pub const REASON_TIME: &str = "TIME";
/// `TestGame.REASON_OTHER`.
pub const REASON_OTHER: &str = "OTHER";
/// `TestGame.SOURCE_PERSON`.
pub const SOURCE_PERSON: &str = "person";
/// `TestGame.SOURCE_AI`: Ai held a seat.
pub const SOURCE_AI: &str = "ai";
/// `TestGame.SOURCE_SELF`: both seats one person's.
pub const SOURCE_SELF: &str = "self";
/// `TestGame.SOURCE_LOUNGE`: read off the Lounge's records, never stored on a game.
pub const SOURCE_LOUNGE: &str = "lounge";
/// `TestGame.SOURCE_AI_VS_AI`: read off its record, never stored on a game.
pub const SOURCE_AI_VS_AI: &str = "ai-vs-ai";
/// `TestGame.BY_AI`: Ai logged the game.
pub const BY_AI: &str = "ai";

impl TestGame {
    /// `postSide`: a game after siding.
    #[must_use]
    pub fn post_side(&self) -> bool {
        self.game > 1
    }

    /// Won.
    pub(crate) fn won(&self) -> bool {
        self.result == WIN
    }

    /// Not a draw.
    pub(crate) fn decided(&self) -> bool {
        self.result != DRAW
    }
}

impl PrepDoc {
    /// `event(id)`: the first event with that id.
    #[must_use]
    pub fn event(&self, id: Option<&str>) -> Option<&PrepEvent> {
        id.and_then(|wanted| self.events.iter().find(|e| e.id == wanted))
    }

    /// `activeEvent`: the event being prepared for.
    #[must_use]
    pub fn active_event(&self) -> Option<&PrepEvent> {
        self.event(self.active.as_deref())
    }

    /// `put(event)`: in place of the one with its id, else added; the events by date, equal dates as they stood.
    #[must_use]
    pub fn put(&self, event: PrepEvent) -> Self {
        let mut events: Vec<PrepEvent> = self.events.iter().filter(|e| e.id != event.id).cloned().collect();
        events.push(event);
        events.sort_by(|a, b| kotlin::compare(&a.date, &b.date));
        Self { events, ..self.clone() }
    }

    /// `removeEvent(id)`: its games stay.
    #[must_use]
    pub fn remove_event(&self, id: &str) -> Self {
        Self {
            events: self.events.iter().filter(|e| e.id != id).cloned().collect(),
            active: self.active.clone().filter(|a| a != id),
            ..self.clone()
        }
    }

    /// `record(game)`: logged, or in place of the one with its id; the newest last.
    #[must_use]
    pub fn record(&self, game: TestGame) -> Self {
        let mut games: Vec<TestGame> = self.games.iter().filter(|g| g.id != game.id).cloned().collect();
        games.push(game);
        games.sort_by_key(|g| g.at);
        Self { games, ..self.clone() }
    }

    /// How many games a match of `deck` against `opponent` may have as its games stand written down: three, and one more for each drawn
    /// one, until somebody has won two (Konami's policy, III D; B1818). A Game 1 begins another.
    #[must_use]
    pub fn most_games(&self, deck: Option<&str>, opponent: &str) -> i32 {
        let (mut drawn, mut won, mut lost) = (0, 0, 0);
        let same = |g: &&TestGame| g.opponent == opponent && g.deck_id.as_deref() == deck && g.round.is_none();
        for g in self.games.iter().filter(same) {
            if !g.post_side() {
                (drawn, won, lost) = (0, 0, 0);
            }
            match g.result.as_str() {
                WIN => won += 1,
                LOSS => lost += 1,
                _ => drawn += 1,
            }
        }
        if won >= 2 || lost >= 2 { 3 } else { 3 + drawn }
    }

    /// `removeGame(id)`.
    #[must_use]
    pub fn remove_game(&self, id: &str) -> Self {
        Self { games: self.games.iter().filter(|g| g.id != id).cloned().collect(), ..self.clone() }
    }
}
