//! `core/ai/exam/ExamTable.kt`: the table an exam position stands on, as its author saw it: their hand as far as the
//! record is sure of it, both fields, the graveyards and the life points. The other player's hidden cards are never
//! shown.
//!
//! Kotlin keeps each game's last fold; that is a cache which changes no answer, so the log is folded here each time.
//!
//! Parity lane: `author-exam`.

use crate::ai::course::plural;
use crate::ai::course::replay_stats::tally;
use crate::board::board_card::CardPosition;
use crate::duel::Thrown;
use crate::duel::action::DuelAction;
use crate::duel::log::DuelSetup;
use crate::duel::replay::db_convert::{self, Game};
use crate::duel::state::DuelState;
use crate::kotlin;

/// `ExamTable`.
#[derive(Debug, Clone)]
pub struct ExamTable {
    games: Vec<Game>,
    author: String,
}

/// `ExamTable.Hand`: the cards the record is sure of, by name, and how many more it never shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hand {
    /// The cards named.
    pub named: Vec<String>,
    /// How many more.
    pub unshown: usize,
}

impl Hand {
    /// `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.named.len() + self.unshown
    }

    /// `words()`.
    #[must_use]
    pub fn words(&self) -> String {
        if self.size() == 0 {
            return "no cards".to_string();
        }
        let mut all: Vec<String> = tally(self.named.iter().map(String::as_str))
            .into_iter()
            .map(|(n, k)| if k > 1 { format!("{n} ×{k}") } else { n })
            .collect();
        if self.unshown > 0 {
            all.push(format!("{} card{} the record never shows", self.unshown, plural(self.unshown)));
        }
        match all.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => all.concat(),
        }
    }
}

/// `ExamTable.Seen`: what a position shows of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// The author's hand.
    pub hand: Hand,
    /// The rest of what they saw, in lines.
    pub lines: Vec<String>,
}

impl ExamTable {
    /// `ExamTable.of(raw, author)`: the replay document read for `author`; none when it is not one the converter reads.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn of(raw: Option<&str>, author: &str) -> Result<Option<Self>, Thrown> {
        let Some(raw) = raw.filter(|r| !kotlin::is_blank(r)) else { return Ok(None) };
        let Some(read) = db_convert::convert(raw, "", &|_| None)? else { return Ok(None) };
        if !read.players.iter().any(|p| p == author) {
            return Ok(None);
        }
        Ok(Some(Self { games: read.games, author: author.to_string() }))
    }

    /// `at(at)`: the table just before the document's play `at`, from the author's seat; none when the record cannot say.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn at(&self, at: i32) -> Result<Option<Seen>, Thrown> {
        let moment = |g: &Game| g.before.iter().find(|(place, _)| *place == at).map(|(_, n)| *n);
        let Some((g, moment)) = self.games.iter().find_map(|g| moment(g).map(|m| (g, m))).filter(|_| at >= 0) else {
            return Ok(None);
        };
        let header = &g.record.header;
        let Some(seat) = header.seats.iter().position(|s| s.name == self.author) else { return Ok(None) };
        // Without DuelingBook's card numbers only the cards seen were dealt: a hand's size would be a guess.
        if !g.numbered || header.seats[seat].main.is_empty() {
            return Ok(None);
        }
        let entries = &g.record.entries[..moment];
        let state = DuelSetup::fold_dealt(header, entries)?.0;
        // Cards that came into a hand by a move the record shows, after the deal: a draw, a search, a card returned.
        let came = |uid: i32| {
            entries
                .iter()
                .any(|e| matches!(&e.action, DuelAction::Move(m) if m.uid == uid && m.how.as_deref() != Some("deal")))
        };
        let sure = |uid: &i32| name(g, *uid).filter(|_| g.from_hand.contains(uid) || came(*uid));
        let held = &state.seats[seat].hand;
        let named: Vec<String> = held.iter().filter_map(sure).map(str::to_string).collect();
        let hand = Hand { unshown: held.len() - named.len(), named };
        Ok(Some(Seen { hand, lines: lines(&state, seat, g) }))
    }
}

fn name(g: &Game, uid: i32) -> Option<&str> {
    g.names.iter().find(|(u, _)| *u == uid).map(|(_, n)| n.as_str())
}

const NEVER_NAMED: &str = "a card the record never names";

fn label(s: &DuelState, seat: i32, g: &Game, uid: i32) -> String {
    let Some(c) = s.card(uid) else { return "a card".to_string() };
    let mine = c.owner == seat && c.controller == seat;
    let known =
        if c.token { Some(c.name.as_deref().or_else(|| name(g, uid)).unwrap_or("a token")) } else { name(g, uid) };
    let shown = if c.face_up() {
        let defense = if c.pos == CardPosition::FaceUpDef { " (defense)" } else { "" };
        format!("{}{defense}", known.unwrap_or(NEVER_NAMED))
    } else if mine {
        format!("{} (set)", known.unwrap_or(NEVER_NAMED))
    } else {
        "a set card".to_string()
    };
    if c.under.is_empty() { shown } else { format!("{shown} with {} material{}", c.under.len(), plural(c.under.len())) }
}

/// One player's field, each card with its zone.
fn field(s: &DuelState, seat: i32, who: usize, g: &Game) -> String {
    let Some(side) = s.seats.get(who) else { return "nothing".to_string() };
    let shown = |uid: i32| label(s, seat, g, uid);
    let theirs = |uid: i32| s.card(uid).is_some_and(|c| usize::try_from(c.controller) == Ok(who));
    let mut out: Vec<String> = Vec::new();
    for (i, uid) in s.emz.iter().enumerate() {
        if let Some(uid) = uid.filter(|u| theirs(*u)) {
            out.push(format!("{} in the {} Extra Monster Zone", shown(uid), if i == 0 { "left" } else { "right" }));
        }
    }
    for (zones, letter) in [(&side.monsters, 'M'), (&side.spells, 'S')] {
        for (i, uid) in zones.iter().enumerate() {
            if let Some(uid) = uid {
                out.push(format!("{} in {letter}{}", shown(*uid), i + 1));
            }
        }
    }
    out.extend(side.field.map(|uid| format!("{} in the Field Zone", shown(uid))));
    if out.is_empty() { "nothing".to_string() } else { out.join("; ") }
}

/// A pile's cards: a graveyard is public, a card banished face-down its owner's alone.
fn pile(s: &DuelState, seat: i32, cards: &[i32], g: &Game) -> String {
    if cards.is_empty() {
        return "nothing".to_string();
    }
    let shown = |uid: &i32| {
        match s.card(*uid) {
            None => "a card",
            Some(c) if !c.face_up() && c.owner != seat => "a face-down card",
            Some(c) => name(g, *uid).or(c.name.as_deref()).unwrap_or(NEVER_NAMED),
        }
        .to_string()
    };
    cards.iter().map(shown).collect::<Vec<_>>().join(", ")
}

/// Both fields, the graveyards, the life points and the other hand's size, as the author saw them.
fn lines(s: &DuelState, seat: usize, g: &Game) -> Vec<String> {
    let other = 1 - seat;
    let me = i32::try_from(seat).unwrap_or(0);
    let them = s.seats.get(other).map(|t| t.name.as_str()).filter(|n| !kotlin::is_blank(n)).unwrap_or("They");
    let mine = &s.seats[seat];
    let banished = |whose: &str, cards: &[i32]| {
        if cards.is_empty() { String::new() } else { format!(" {whose} banished: {}.", pile(s, me, cards, g)) }
    };
    let mut out = vec![
        format!("Your field: {}.", field(s, me, seat, g)),
        format!("{them}'s field: {}.", field(s, me, other, g)),
        format!("Your GY: {}.{}", pile(s, me, &mine.gy, g), banished("Your", &mine.banished)),
    ];
    if let Some(theirs) = s.seats.get(other) {
        let whose = format!("{them}'s");
        out.push(format!("{whose} GY: {}.{}", pile(s, me, &theirs.gy, g), banished(&whose, &theirs.banished)));
        out.push(format!(
            "Life points: you {}, {them} {}. {them} hold{} {} card{}.",
            mine.lp,
            theirs.lp,
            if them == "They" { "" } else { "s" },
            theirs.hand.len(),
            plural(theirs.hand.len())
        ));
    }
    out
}
