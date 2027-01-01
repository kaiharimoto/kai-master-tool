//! `core/duel/record/DuelResults.kt`: a finished duel ([`DuelResult`]), its seats, Ai's play and the file it lives in; how
//! one is read off a game ([`of`], [`ai_vs_ai`]). Counting them is [`super::duel_scores`]'s.
//!
//! Parity lanes: `ai-predict`, `duel-records`.

use crate::ai::evidence::ledger;
use crate::duel::Thrown;
use crate::duel::action::DuelAction;
use crate::duel::ai::brief;
use crate::duel::log::{DuelEntry, DuelGame, DuelHeader, DuelSetup};
use crate::duel::opening::Opening;
use crate::duel::provenance::Provenance;
use crate::duel::state::DuelState;
use crate::kotlin;
use crate::kotlinx::{self, Config, Map};
use crate::kotlinx_class;
use crate::model::card::{Card, CardId};
use crate::model::deck::Deck;

use super::hand_count::HandCount;

/// `DuelResult.VERSION`.
pub const VERSION: i32 = 1;
/// `DuelResult.ROLL`: the dice chose who went first.
pub const ROLL: &str = "roll";
/// `DuelResult.CONCEDE`: a seat gave up.
pub const CONCEDE: &str = "concede";
/// `DuelResult.DRAW`: both seats at nought.
pub const DRAW: &str = "draw";
/// `DuelResult.LIMIT`: a match its limits ended.
pub const LIMIT: &str = "limit";
/// `DuelResult.LOUNGE`: a duel of two people at a table of the Lounge.
pub const LOUNGE: &str = "lounge";
/// `DuelResult.SET`: turn 1 was the table's first seat's.
pub const SET: &str = "set";
/// `DuelResult.LP`: it ended by life points.
pub const LP: &str = "lp";
/// `DuelResult.UNKNOWN`.
pub const UNKNOWN: &str = "unknown";
/// `DuelResult.AI_VS_AI`: two Ai sessions, one a seat.
pub const AI_VS_AI: &str = "ai-vs-ai";
/// `DuelResultCodec.FOLDER`.
pub const FOLDER: &str = "records";

/// `DuelResultCodec.json`.
const JSON: Config = Config {
    ignore_unknown_keys: true,
    is_lenient: true,
    coerce_input_values: true,
    pretty_print: true,
    ..Config::DEFAULT
};

kotlinx_class! {
    /// `DuelResult`: a finished duel.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DuelResult {
        /// `id`.
        "id" => pub id: String = String::new(),
        /// `duel`: the duel's header id.
        "duel" => pub duel: String = String::new(),
        /// `ended`.
        "ended" => pub ended: i64 = 0,
        /// `created`.
        "created" => pub created: i64 = 0,
        /// `seats`.
        "seats" => pub seats: Vec<ResultSeat> = Vec::new(),
        /// `first`.
        "first" => pub first: i32 = 0,
        /// `firstBy`.
        "firstBy" => pub first_by: String = SET.to_string(),
        /// `rolls`.
        "rolls" => pub rolls: Vec<Vec<i32>> = Vec::new(),
        /// `rollWinner`.
        "rollWinner" => pub roll_winner: Option<i32> = None,
        /// `choseFirst`.
        "choseFirst" => pub chose_first: Option<bool> = None,
        /// `chosenBy`.
        "chosenBy" => pub chosen_by: Option<String> = None,
        /// `winner`: none when neither seat won.
        "winner" => pub winner: Option<i32> = None,
        /// `how`.
        "how" => pub how: String = LP.to_string(),
        /// `turns`.
        "turns" => pub turns: i32 = 0,
        /// `ai`.
        "ai" => pub ai: Option<AiPlay> = None,
        /// `net`.
        "net" => pub net: bool = false,
        /// `eyes`.
        "eyes" => pub eyes: Option<String> = None,
        /// `whatIf`: played on from a replay, no game of its own.
        "whatIf" => pub what_if: bool = false,
        /// `version`.
        "version" => pub version: i32 = VERSION,
        /// `kind`: none for a duel at the table.
        "kind" => pub kind: Option<String> = None,
        /// `seed`.
        "seed" => pub seed: Option<i64> = None,
        /// `forkOf`.
        "forkOf" => pub fork_of: Option<String> = None,
        /// `said`.
        "said" => pub said: Option<String> = None,
        /// `series`: the paired series it was planned in.
        "series" => pub series: Option<String> = None,
        /// Not Kotlin's: which game of its match it was; nought where that was not said, as in every older record (B1801).
        "game" => pub game: i32 = 0,
    }
}

kotlinx_class! {
    /// `ResultSeat`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ResultSeat {
        /// `name`.
        "name" => pub name: String = String::new(),
        /// `deckId`.
        "deckId" => pub deck_id: Option<String> = None,
        /// `deckName`.
        "deckName" => pub deck_name: String = String::new(),
        /// `player`.
        "player" => pub player: String = UNKNOWN.to_string(),
        /// `moves`.
        "moves" => pub moves: Map<String, i32> = Map(Vec::new()),
        /// `connection`.
        "connection" => pub connection: Option<String> = None,
        /// `model`.
        "model" => pub model: Option<String> = None,
        /// `deckPrint`.
        "deckPrint" => pub deck_print: Option<String> = None,
        /// Not Kotlin's: the print of the deck brought to the match, which a sided game is a game of (B1802); none where that was not said.
        "brought" => pub brought: Option<String> = None,
        /// `noBrain`: it played without its brain.
        "noBrain" => pub no_brain: bool = false,
        /// Not Kotlin's: what its typed moves came to past the rules' own, in a match of Ai against Ai (B1068).
        "byHand" => pub by_hand: Option<HandCount> = None,
    }
}

kotlinx_class! {
    /// `AiPlay`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AiPlay {
        /// `seat`.
        "seat" => pub seat: i32 = 1,
        /// `knows`.
        "knows" => pub knows: String = brief::SELF.to_string(),
        /// `peeks`.
        "peeks" => pub peeks: i32 = 0,
        /// `moves`.
        "moves" => pub moves: i32 = 0,
        /// `forOther`.
        "forOther" => pub for_other: i32 = 0,
        /// `helped`.
        "helped" => pub helped: i32 = 0,
        /// `engine`.
        "engine" => pub engine: Option<String> = None,
    }
}

/// `DuelResultCodec.encode(r)`.
#[must_use]
pub fn encode(r: &DuelResult) -> String {
    kotlinx::encode(r, &JSON).unwrap_or_default()
}

/// `DuelResultCodec.decode(text)`: none when the text is not a record.
#[must_use]
pub fn decode(text: &str) -> Option<DuelResult> {
    kotlinx::decode::<DuelResult>(text, &JSON).ok().filter(|r| !kotlin::is_blank(&r.id))
}

/// `DuelResultCodec.path(id)`.
#[must_use]
pub fn path(id: &str) -> String {
    let kept: String = id
        .chars()
        .filter(|c| {
            let mut unit = [0; 2];
            matches!(c.encode_utf16(&mut unit), [one] if kotlin::is_letter_or_digit(*one)) || *c == '-' || *c == '_'
        })
        .collect();
    format!("{FOLDER}/{}.json", if kotlin::is_blank(&kept) { "duel" } else { &kept })
}

impl DuelResult {
    /// Game `game` of a match, to which each seat `brought` these decks.
    #[must_use]
    pub fn of_match<'a>(
        mut self,
        game: i32,
        brought: &[Deck],
        cards: Option<&dyn Fn(CardId) -> Option<&'a Card>>,
    ) -> DuelResult {
        self.game = game;
        for (seat, deck) in self.seats.iter_mut().zip(brought) {
            seat.brought = (!deck.main.is_empty()).then(|| ledger::fingerprint(deck, cards));
        }
        self
    }

    /// `player(seat)`: who made most of a seat's moves.
    #[must_use]
    pub fn player(&self, seat: i32) -> &str {
        usize::try_from(seat).ok().and_then(|i| self.seats.get(i)).map_or(UNKNOWN, |s| &s.player)
    }
}

impl ResultSeat {
    /// `engine`: what an Ai vs Ai summary calls the seat's player.
    #[must_use]
    pub fn engine(&self) -> &str {
        let said = |v: &'_ Option<String>| v.as_deref().is_some_and(|x| !kotlin::is_blank(x));
        if said(&self.model) {
            self.model.as_deref().unwrap_or_default()
        } else if said(&self.connection) {
            self.connection.as_deref().unwrap_or_default()
        } else {
            "Ai"
        }
    }
}

impl AiPlay {
    /// `clean`: each side played only its own seat.
    #[must_use]
    pub fn clean(&self) -> bool {
        self.for_other == 0 && self.helped == 0
    }
}

/// `ending(s)`: who won and how, when the table says the duel is over; no winner is a draw.
#[must_use]
pub fn ending(s: &DuelState) -> Option<(Option<i32>, &'static str)> {
    if s.solo {
        return None;
    }
    if let Some(c) = s.conceded {
        return Some((Some(1_i32.wrapping_sub(c)), CONCEDE));
    }
    let mut down = (0_i32..).zip(s.seats.iter()).filter(|(_, x)| x.lp <= 0).map(|(i, _)| i);
    match (down.next(), down.next()) {
        (None, _) => None,
        (Some(loser), None) => Some((Some(1_i32.wrapping_sub(loser)), LP)),
        _ => Some((None, DRAW)),
    }
}

/// `firstSeat(header, s)`: who went first.
#[must_use]
pub fn first_seat(header: &DuelHeader, s: &DuelState) -> i32 {
    s.opening.as_ref().and_then(|o| o.first).unwrap_or(header.first)
}

/// `openingHand(game, seat)`: the cards a seat was dealt.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn opening_hand(game: &DuelGame, seat: i32) -> Result<Vec<i32>, Thrown> {
    let (dealt, _) = DuelSetup::fold_dealt(&game.header, &game.entries[..game.floor.min(game.entries.len())])?;
    let hand = dealt.seat(seat).map(|s| s.hand.clone()).unwrap_or_default();
    Ok(hand.iter().filter_map(|u| dealt.card(*u).map(|c| c.code)).collect())
}

/// How many there are of each, in the order first met.
fn counted<K: PartialEq>(items: impl Iterator<Item = K>) -> Vec<(K, i32)> {
    let mut out: Vec<(K, i32)> = Vec::new();
    for item in items {
        match out.iter_mut().find(|(k, _)| *k == item) {
            Some((_, n)) => *n += 1,
            None => out.push((item, 1)),
        }
    }
    out
}

/// The key with the most, the first of those that tie.
fn most<K: Clone>(counts: &[(K, i32)]) -> Option<(K, i32)> {
    let best = counts.iter().map(|(_, n)| *n).max()?;
    counts.iter().find(|(_, n)| *n == best).cloned()
}

fn size(n: usize) -> i32 {
    i32::try_from(n).expect("a log of a duel")
}

/// `of(game, ended, id, whatIf, end, cards)`: a finished duel's record; none while it is still being played. `end` is how it
/// ended where the table does not say so; `cards` reads a printing as its card for each seat's Deck's print.
#[must_use]
pub fn of<'a>(
    game: &DuelGame,
    ended: i64,
    id: &str,
    what_if: bool,
    end: Option<(Option<i32>, &str)>,
    cards: Option<&dyn Fn(CardId) -> Option<&'a Card>>,
) -> Option<DuelResult> {
    let s = &game.state;
    let (winner, how) = ending(s).or(end)?;
    let played = game.played();
    let moves: Vec<&DuelEntry> = played.iter().filter(|e| e.seat.is_some() && !DuelGame::is_talk(&e.action)).collect();
    // Each seat's moves by who made them; a move with no maker, an older build's, is no one's.
    let by = |e: &DuelEntry| e.by.as_ref().map_or(UNKNOWN.to_string(), |b| b.by.clone());
    let counts: Vec<Vec<(String, i32)>> =
        (0..2).map(|seat| counted(moves.iter().filter(|e| e.seat == Some(seat)).map(|e| by(e)))).collect();
    let players: Vec<String> = counts
        .iter()
        .map(|c| {
            let known = |k: &str| k == Provenance::PERSON || k == Provenance::AI || k == Provenance::GUEST;
            let of: Vec<(String, i32)> = c.iter().filter(|(k, _)| known(k)).cloned().collect();
            most(&of).map_or(UNKNOWN.to_string(), |(k, _)| k)
        })
        .collect();
    let seats = counts
        .into_iter()
        .zip(&players)
        .enumerate()
        .map(|(i, (moves, player))| {
            let h = game.header.seats.get(i);
            let ids = |codes: &[i32]| codes.iter().map(|c| CardId(*c)).collect();
            let deck = |main: &[i32], extra: &[i32]| Deck { main: ids(main), extra: ids(extra), ..Deck::default() };
            ResultSeat {
                name: h.map(|h| h.name.clone()).unwrap_or_default(),
                deck_id: h.and_then(|h| h.deck_id.clone()),
                deck_name: h.map(|h| h.deck_name.clone()).unwrap_or_default(),
                player: player.clone(),
                moves: Map(moves),
                connection: None,
                model: None,
                deck_print: h
                    .filter(|h| !h.main.is_empty())
                    .map(|h| ledger::fingerprint(&deck(&h.main, &h.extra), cards)),
                brought: None,
                no_brain: false,
                by_hand: None,
            }
        })
        .collect();
    let ai = players.iter().position(|p| p == Provenance::AI).map(|seat| ai_play(size(seat), &moves, played));
    let opening = s.opening.as_ref();
    let choice = played.iter().rev().find_map(|e| match &e.action {
        DuelAction::GoFirst(a) => Some((a.first, e.by.as_ref().map(|b| b.by.clone()))),
        _ => None,
    });
    let eyes = played.iter().rev().find_map(|e| {
        let by = e.by.as_ref().filter(|b| b.by == Provenance::PERSON)?;
        by.eyes.clone()
    });
    Some(DuelResult {
        id: id.to_string(),
        duel: game.header.id.clone(),
        ended,
        created: game.header.created,
        seats,
        first: first_seat(&game.header, s),
        first_by: if opening.is_some_and(Opening::decided) { ROLL } else { SET }.to_string(),
        rolls: rounds(played),
        roll_winner: opening.and_then(|o| o.winner),
        chose_first: choice.as_ref().map(|(first, _)| *first),
        chosen_by: choice.and_then(|(_, by)| by),
        winner,
        how: how.to_string(),
        turns: s.turn,
        ai,
        net: played.iter().any(|e| e.by.as_ref().is_some_and(|b| b.net)),
        eyes,
        what_if,
        version: VERSION,
        kind: None,
        seed: None,
        fork_of: None,
        said: None,
        series: None,
        game: 0,
    })
}

/// What Ai played of a duel, from the seat it held.
fn ai_play(seat: i32, moves: &[&DuelEntry], played: &[DuelEntry]) -> AiPlay {
    let made = |e: &DuelEntry| e.by.as_ref().is_some_and(Provenance::by_ai);
    let own: Vec<&&DuelEntry> = moves.iter().filter(|e| e.seat == Some(seat) && made(e)).collect();
    let by = || own.iter().filter_map(|e| e.by.as_ref());
    let knows: Vec<String> = crate::ai::distinct(by().filter_map(|b| b.ai_knows.clone()));
    let knows = knows.join("+");
    let person = |e: &DuelEntry| e.by.as_ref().is_some_and(|b| b.by == Provenance::PERSON);
    // The app's own search, when it made most of the seat's moves: its games are never the language model's.
    let engine = most(&counted(by().filter_map(|b| b.engine.clone())));
    AiPlay {
        seat,
        knows: if kotlin::is_blank(&knows) { brief::SELF.to_string() } else { knows },
        peeks: size(played.iter().filter(|e| e.by.as_ref().is_some_and(|b| b.peek)).count()),
        moves: size(own.len()),
        for_other: size(moves.iter().filter(|e| e.seat != Some(seat) && made(e)).count()),
        helped: size(moves.iter().filter(|e| e.seat == Some(seat) && person(e)).count()),
        engine: engine.filter(|(_, n)| n.wrapping_mul(2) > size(own.len())).map(|(e, _)| e),
    }
}

/// `Engine`: who played a seat of an Ai vs Ai match.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Engine {
    /// `connection`.
    pub connection: String,
    /// `model`.
    pub model: String,
    /// `noBrain`: the seat was given nothing its deck had learned.
    pub no_brain: bool,
}

/// `aiVsAi(game, ended, id, engines, end, said, cards)`: a match of two Ai sessions, its seats' connections and models kept.
#[must_use]
pub fn ai_vs_ai<'a>(
    game: &DuelGame,
    ended: i64,
    id: &str,
    engines: &[Engine],
    (end, said): (Option<(Option<i32>, &str)>, Option<&str>),
    cards: Option<&dyn Fn(CardId) -> Option<&'a Card>>,
) -> Option<DuelResult> {
    let mut r = of(game, ended, id, false, end, cards)?;
    for (seat, e) in r.seats.iter_mut().zip(engines) {
        seat.connection = Some(e.connection.clone());
        seat.model = Some(e.model.clone());
        seat.no_brain = e.no_brain;
    }
    Some(DuelResult {
        kind: Some(AI_VS_AI.to_string()),
        ai: None,
        seed: Some(game.header.seed),
        said: said.map(str::to_string),
        ..r
    })
}

/// `rounds(played)`: the opening roll's rounds, each seat's sum of two dice.
#[must_use]
pub fn rounds(played: &[DuelEntry]) -> Vec<Vec<i32>> {
    let mut out: Vec<[Option<i32>; 2]> = Vec::new();
    for e in played {
        let DuelAction::OpeningRoll(a) = &e.action else { continue };
        let Some(seat) = usize::try_from(a.seat).ok().filter(|i| *i < 2) else { continue };
        let sum = a.values.iter().fold(0_i32, |sum, v| sum.wrapping_add(*v));
        if let Some(round) = out.last_mut().filter(|round| round[seat].is_none()) {
            round[seat] = Some(sum);
        } else {
            let mut round = [None, None];
            round[seat] = Some(sum);
            out.push(round);
        }
    }
    out.into_iter().map(|r| r.map(|n| n.unwrap_or(0)).to_vec()).collect()
}
