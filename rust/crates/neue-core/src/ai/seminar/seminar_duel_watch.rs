//! `core/ai/seminar/SeminarDuelWatch.kt`: the Duel page as a seminar hears it: each look at the game turned into what is
//! new since the last, through the person's seat, so nothing hidden is named, and never the duel's seed.
//!
//! The duel log's own words (`DuelWords.say`) are R6.6's: the watch is handed them as [`Say`], asked with the table
//! before and after, the entry and the person's seat.
//!
//! Parity lane: `seminars`.

use std::rc::Rc;

use super::seminar::{DUEL_MOVE, DUEL_NEW, DUEL_NOTE, OPENING_HAND, REPLAY, REPLAY_ID};
use crate::ai::course::db_replay::or;
use crate::duel::Thrown;
use crate::duel::action::DuelAction;
use crate::duel::log::{DuelEntry, DuelGame};
use crate::duel::rules::{self, Outcome};
use crate::duel::state::DuelState;
use crate::duel::verbs::{DuelCatalog, name_of};
use crate::duel::view::DuelSight;
use crate::kotlin;

/// `DuelWords.say(before, after, entry, viewer, catalog)`, the catalogue the caller's.
pub type Say<'a> = &'a dyn Fn(&DuelState, &DuelState, &DuelEntry, i32) -> String;

/// `SeminarDuelWatch.Said`: one thing to stamp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// Its kind.
    pub kind: &'static str,
    /// Its words.
    pub words: String,
    /// What it points at.
    pub refs: Vec<(String, String)>,
}

impl Said {
    fn new(kind: &'static str, words: String) -> Self {
        Self { kind, words, refs: Vec::new() }
    }
}

/// `SeminarDuelWatch`. Kotlin's asks for the person's seat; here each look is handed it.
#[derive(Debug, Clone, Default)]
pub struct SeminarDuelWatch {
    game_id: Option<String>,
    /// The entries already said, in play order.
    seen: Vec<DuelEntry>,
    state: Option<Rc<DuelState>>,
    hand_said: bool,
}

impl SeminarDuelWatch {
    /// `adopt(game, catalog)`: the duel already on the table as the recording starts: said in a line, its past not retold.
    pub fn adopt(&mut self, game: Option<&DuelGame>, seat: i32, catalog: &dyn DuelCatalog) -> Vec<Said> {
        let Some(game) = game else { return Vec::new() };
        self.game_id = Some(game.header.id.clone());
        self.seen = game.played().to_vec();
        self.state = Some(Rc::clone(&game.state));
        self.hand_said = game.cursor > game.floor;
        let mut out = opened(game, "At the table");
        self.say_hand(&game.state, seat, catalog, &mut out);
        out
    }

    /// `read(game, catalog)`: what is new since the last look, in order.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn read(
        &mut self,
        game: Option<&DuelGame>,
        seat: i32,
        catalog: &dyn DuelCatalog,
        say: Say,
    ) -> Result<Vec<Said>, Thrown> {
        let Some(game) = game else { return Ok(Vec::new()) };
        let mut out = Vec::new();
        if self.state.is_none() || self.game_id.as_deref() != Some(&game.header.id) {
            // A new deal: its opening shuffles and draws are not moves; the hand is said once it can be seen.
            self.game_id = Some(game.header.id.clone());
            self.seen = game.played().iter().take(game.floor).cloned().collect();
            let dealt = game.state_at(self.seen.len())?;
            self.state = Some(Rc::clone(&dealt));
            self.hand_said = false;
            out = opened(game, "A new duel");
            self.say_hand(&dealt, seat, catalog, &mut out);
        }
        out.extend(self.moves(game, seat, catalog, say)?);
        Ok(out)
    }

    fn moves(&mut self, game: &DuelGame, seat: i32, catalog: &dyn DuelCatalog, say: Say) -> Result<Vec<Said>, Thrown> {
        let Some(mut s) = self.state.clone() else { return Ok(Vec::new()) };
        let mut out = Vec::new();
        let now = game.played();
        let same = self.seen.iter().zip(now).take_while(|(a, b)| a == b).count();
        if same < self.seen.len() {
            // A takeback (or an undo and a different move): said, and the table read again from where the two part.
            let n = self.seen.len() - same;
            let words = if n == 1 { "Took back a move".to_string() } else { format!("Took back {n} moves") };
            out.push(Said::new(DUEL_MOVE, words));
            s = game.state_at(same)?;
        }
        for e in &now[same..] {
            let after = match rules::apply(&s, &e.action, e.seat)? {
                Outcome::Ok(next) => next,
                Outcome::Refused(_) => Rc::clone(&s),
            };
            // A note says whose it is: Ai's, the other seat's or the table's is never the person's.
            out.push(match &e.action {
                DuelAction::Note(note) if note.seat.is_none() => {
                    Said::new(DUEL_NOTE, format!("The table's note: {}", note.text))
                }
                DuelAction::Note(_) => Said::new(DUEL_NOTE, say(&s, &after, e, seat)),
                _ => Said::new(DUEL_MOVE, say(&s, &after, e, seat)),
            });
            s = after;
            self.say_hand(&s, seat, catalog, &mut out);
        }
        self.seen = now.to_vec();
        self.state = Some(s);
        out.retain(|x| !kotlin::is_blank(&x.words));
        Ok(out)
    }

    /// The person's opening hand, once, when they can see every card of it.
    fn say_hand(&mut self, s: &DuelState, seat: i32, catalog: &dyn DuelCatalog, out: &mut Vec<Said>) {
        if self.hand_said {
            return;
        }
        let Some(side) = usize::try_from(seat).ok().and_then(|i| s.seats.get(i)) else { return };
        if side.hand.is_empty() || !side.hand.iter().all(|u| DuelSight::sees(s, *u, Some(seat))) {
            return;
        }
        let names: Vec<String> = side.hand.iter().filter_map(|u| s.card(*u)).map(|c| name_of(catalog, c)).collect();
        out.push(Said::new(OPENING_HAND, format!("Opening hand: {}", names.join(", "))));
        self.hand_said = true;
    }
}

/// The duel in a line and its replay's id; never the seed, which is the duel's secret.
fn opened(game: &DuelGame, lead: &str) -> Vec<Said> {
    let decks: Vec<&str> = game.header.seats.iter().map(|s| or(&s.deck_name, or(&s.name, "a deck"))).collect();
    let words = if game.header.solo {
        format!("{lead}: {} alone", decks.first().copied().unwrap_or(""))
    } else {
        format!("{lead}: {}", decks.join(" against "))
    };
    let mut out = vec![Said::new(DUEL_NEW, words)];
    if !kotlin::is_blank(&game.header.id) {
        let refs = vec![(REPLAY_ID.to_string(), game.header.id.clone())];
        out.push(Said { refs, ..Said::new(REPLAY, "Its replay".to_string()) });
    }
    out
}
